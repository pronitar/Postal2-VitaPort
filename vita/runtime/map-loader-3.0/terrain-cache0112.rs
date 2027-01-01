use std::{
    fs::{self, File, OpenOptions},
    io::{BufWriter, Read, Seek, SeekFrom},
    path::PathBuf,
};

const TERRAIN_MATERIALS: usize = 1024;
const TERRAIN_EDGE: usize = 256;
const TERRAIN_LAYER: usize = 128 * 128 * 4;
const TERRAIN_LAYER_HD020: usize = 256 * 256 * 2;
const TERRAIN_LAYERS: usize = 8;
const TERRAIN_HEADER: usize = 12 + TERRAIN_MATERIALS * 4;
const TERRAIN_LIMIT: usize = 24 * 1024 * 1024;

struct TerrainWrite0112 {
    stream: Option<BufWriter<File>>,
    tmp: PathBuf,
    target: PathBuf,
    identity: u32,
    end: usize,
    offsets: [u32; TERRAIN_MATERIALS],
}

impl TerrainWrite0112 {
    fn new((target, identity): (PathBuf, u32)) -> std::io::Result<Self> {
        fs::create_dir_all(target.parent().ok_or(std::io::ErrorKind::InvalidInput)?)?;
        let tmp = target.with_extension("terrain0112-tmp");
        let file = OpenOptions::new().write(true).create(true).truncate(true).open(&tmp)?;
        let mut writer = Self { stream: Some(BufWriter::new(file)), tmp, target, identity,
            end: TERRAIN_HEADER, offsets: [0; TERRAIN_MATERIALS] };
        writer.stream.as_mut().unwrap().write_all(&[0; TERRAIN_HEADER])?;
        Ok(writer)
    }

    fn can_detail020(&self, count: usize) -> bool {
        (1..=TERRAIN_LAYERS).contains(&count) &&
            self.end + (count - 1) * TERRAIN_LAYER + TERRAIN_LAYER_HD020 <= TERRAIN_LIMIT
    }

    fn layers(&mut self, pixels: &[Vec<u8>], layers: &[(usize, Vec<[f32; 2]>, Vec<u8>)],
              high: Option<(usize, &[u8])>) -> Option<(u32, u32)> {
        if layers.is_empty() || layers.len() > TERRAIN_LAYERS ||
            layers.iter().any(|(i, _, _)| pixels.get(*i).is_none_or(|p| p.len() != TERRAIN_LAYER)) ||
            self.end + layers.len() * TERRAIN_LAYER > TERRAIN_LIMIT {
            return None;
        }
        let high = high.filter(|&(n, data)| n < layers.len() && data.len() == TERRAIN_LAYER_HD020 &&
            self.can_detail020(layers.len()));
        let offset = self.end as u32;
        let mut detail = 0;
        for (n, (i, _, _)) in layers.iter().enumerate() {
            let data = if let Some((_, data)) = high.filter(|&(layer, _)| layer == n) {
                detail = 1 << n;
                data
            } else { pixels[*i].as_slice() };
            if self.stream.as_mut()?.write_all(data).is_err() {
                self.stream = None;
                return None;
            }
        }
        self.end += layers.len() * TERRAIN_LAYER +
            usize::from(detail != 0) * (TERRAIN_LAYER_HD020 - TERRAIN_LAYER);
        Some((offset, detail))
    }

    fn tile(&mut self, id: usize, (layers_at, detail): (u32, u32), layers: &[(usize, Vec<[f32; 2]>, Vec<u8>)],
            colors: &[[u8; 4]], dimensions: (usize, usize), patch: (usize, usize, usize)) {
        let (w, h) = dimensions;
        let (ox, oy, side) = patch;
        let (x0, y0) = (ox.saturating_sub(1), oy.saturating_sub(1));
        let (x1, y1) = ((ox + side + 1).min(w - 1), (oy + side + 1).min(h - 1));
        let (cols, rows) = (x1 + 1 - x0, y1 + 1 - y0);
        let bytes = 28 + cols * rows * (3 + layers.len() * 9);
        if id >= TERRAIN_MATERIALS || self.end + bytes > TERRAIN_LIMIT { return }
        let Some(stream) = &mut self.stream else { return };
        let write = || -> std::io::Result<()> {
            for n in [layers_at, (detail << 8) | layers.len() as u32, cols as u32, rows as u32,
                      (ox - x0) as u32, (oy - y0) as u32, side as u32] {
                stream.write_all(&n.to_le_bytes())?;
            }
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let i = y * w + x;
                    stream.write_all(&colors[i][..3])?;
                    for (_, uv, alpha) in layers {
                        stream.write_all(&uv[i][0].to_le_bytes())?;
                        stream.write_all(&uv[i][1].to_le_bytes())?;
                        stream.write_all(&[alpha[i]])?;
                    }
                }
            }
            Ok(())
        };
        match { let mut write = write; write() } {
            Ok(()) => { self.offsets[id] = self.end as u32; self.end += bytes; }
            Err(_) => self.stream = None,
        }
    }

    fn finish(mut self, ids: &[usize]) -> std::io::Result<()> {
        let mut stream = self.stream.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
        stream.seek(SeekFrom::Start(0))?;
        stream.write_all(b"TRN0200\0")?;
        stream.write_all(&self.identity.to_le_bytes())?;
        for i in 0..TERRAIN_MATERIALS {
            let at = ids.get(i).and_then(|i| self.offsets.get(*i)).copied().unwrap_or(0);
            stream.write_all(&at.to_le_bytes())?;
        }
        stream.flush()?;
        drop(stream);
        if self.target.is_file() { fs::remove_file(&self.target)?; }
        fs::rename(&self.tmp, &self.target)
    }
}

impl Drop for TerrainWrite0112 {
    fn drop(&mut self) {
        drop(self.stream.take());
        let _ = fs::remove_file(&self.tmp);
    }
}

struct TerrainRead0112 {
    file: File,
    len: usize,
    offsets: [u32; TERRAIN_MATERIALS],
}

fn terrain_word0112(bytes: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(bytes[i..i+4].try_into().unwrap())
}

impl TerrainRead0112 {
    fn open((path, identity): (PathBuf, u32)) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let len = usize::try_from(file.metadata().ok()?.len()).ok()?;
        if !(TERRAIN_HEADER..=TERRAIN_LIMIT).contains(&len) { return None }
        let mut header = [0; TERRAIN_HEADER];
        file.read_exact(&mut header).ok()?;
        if &header[..8] != b"TRN0200\0" || terrain_word0112(&header, 8) != identity { return None }
        let offsets = std::array::from_fn(|i| terrain_word0112(&header, 12 + 4*i));
        if offsets.iter().any(|&p| p != 0 && !(TERRAIN_HEADER..=len-28).contains(&(p as usize))) {
            return None;
        }
        Some(Self { file, len, offsets })
    }

    fn tile(&mut self, id: usize, pixels: &mut [u16]) -> Option<()> {
        let at = *self.offsets.get(id)? as usize;
        if at == 0 || pixels.len() != TERRAIN_EDGE * TERRAIN_EDGE { return None }
        self.file.seek(SeekFrom::Start(at as u64)).ok()?;
        let mut header = [0; 28];
        self.file.read_exact(&mut header).ok()?;
        let [layers_at, packed, cols, rows, ox, oy, side]: [usize; 7] =
            std::array::from_fn(|i| terrain_word0112(&header, 4*i) as usize);
        let (count, detail) = (packed & 255, packed >> 8);
        if !(1..=TERRAIN_LAYERS).contains(&count) || detail >= (1 << count) ||
            detail.count_ones() > 1 || !matches!(side, 8|16|32) ||
            !(2..=side+3).contains(&cols) || !(2..=side+3).contains(&rows) ||
            ox > 1 || oy > 1 || layers_at < TERRAIN_HEADER || layers_at > at {
            return None;
        }
        let bytes_per_layer = |n| {
            if detail & (1usize << n) == 0 { TERRAIN_LAYER } else { TERRAIN_LAYER_HD020 }
        };
        let mut starts = [0; TERRAIN_LAYERS];
        let mut texture_bytes = 0;
        for (n, start) in starts[..count].iter_mut().enumerate() {
            *start = texture_bytes;
            texture_bytes += bytes_per_layer(n);
        }
        if texture_bytes > at-layers_at { return None }
        let stride = 3 + count*9;
        let size = cols*rows*stride;
        if at+28+size > self.len { return None }
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(size).ok()?;
        bytes.resize(size,0);
        self.file.read_exact(&mut bytes).ok()?;
        let mut textures = Vec::new();
        textures.try_reserve_exact(texture_bytes).ok()?;
        textures.resize(texture_bytes,0);
        self.file.seek(SeekFrom::Start(layers_at as u64)).ok()?;
        self.file.read_exact(&mut textures).ok()?;
        let sample_stride=3+count*3;
        let mut samples=Vec::new();
        samples.try_reserve_exact(cols*rows*sample_stride).ok()?;
        samples.resize(cols*rows*sample_stride,0.0);
        for (dst, src) in samples.chunks_exact_mut(sample_stride).zip(bytes.chunks_exact(stride)) {
            for c in 0..3 { dst[c] = src[c] as f32; }
            for n in 0..count {
                let i = 3+9*n;
                let u = f32::from_bits(terrain_word0112(src, i));
                let v = f32::from_bits(terrain_word0112(src, i+4));
                if !u.is_finite() || !v.is_finite() { return None }
                dst[3+3*n..6+3*n].copy_from_slice(&[u, v, src[i+8] as f32 / 255.0]);
            }
        }

        let coord = |p: usize, o: usize, limit: usize| {
            (o as f32 + ((p as f32 + 0.5) * 0.5 - 1.0) * side as f32 / 126.0)
                .clamp(0.0, limit as f32 - 1.0001)
        };
        let u: [f32; TERRAIN_EDGE] = std::array::from_fn(|p| coord(p, ox, cols));
        for (py, row) in pixels.chunks_exact_mut(TERRAIN_EDGE).enumerate() {
            let y = coord(py, oy, rows);
            let v = y.fract();
            for (p, &x) in row.iter_mut().zip(&u) {
                let u = x.fract();
                let i = (y as usize * cols + x as usize) * sample_stride;
                let mix = |c: usize| {
                    let i = i+c;
                    (samples[i]*(1.0-u)+samples[i+sample_stride]*u)*(1.0-v) +
                    (samples[i+cols*sample_stride]*(1.0-u)+samples[i+(cols+1)*sample_stride]*u)*v
                };
                let mut rgb = [0.0; 3];
                for n in 0..count {
                    let alpha = if n == 0 { 1.0 } else { mix(5+3*n) };
                    if alpha <= 0.0 { continue }
                    let hd = detail & (1 << n) != 0;
                    let edge = if hd { 256 } else { 128 };
                    let tf = |c| (mix(c).rem_euclid(1.0)*edge as f32) as usize % edge;
                    let index = edge*tf(4+3*n)+tf(3+3*n);
                    let color = if hd {
                        let at = starts[n] + 2*index;
                        let word = u16::from_le_bytes([textures[at], textures[at+1]]);
                        let (r, g, b) = (word >> 11, (word >> 5) & 63, word & 31);
                        [(r << 3 | r >> 2) as u8, (g << 2 | g >> 4) as u8, (b << 3 | b >> 2) as u8]
                    } else {
                        let at = starts[n] + 4*index;
                        [textures[at], textures[at+1], textures[at+2]]
                    };
                    for c in 0..3 { rgb[c] += (color[c] as f32-rgb[c])*alpha; }
                }
                let [r, g, b] = std::array::from_fn(|c|
                    u16::from((rgb[c]*(mix(c)/127.5).clamp(0.35,1.35)) as u8));
                *p = ((r>>3)<<11) | ((g>>2)<<5) | (b>>3);
            }
        }
        Some(())
    }
}

#[cfg(target_os = "vita")]
mod terrain_bridge0112 {
    use super::*;
    use std::ffi::c_void;

    #[unsafe(no_mangle)]
    unsafe extern "C" fn terrain_take0112(owner: *mut c_void, available: *mut u8) -> *mut c_void {
        let Some(packet) = (unsafe { owner.cast::<Packet53d>().as_mut() }) else { return std::ptr::null_mut() };
        let Some(terrain) = packet.terrain0112.take() else { return std::ptr::null_mut() };
        if available.is_null() || !terrain.offsets.iter().any(|&offset| offset != 0) { return std::ptr::null_mut() }
        for (i, &offset) in terrain.offsets.iter().enumerate() {
            unsafe { *available.add(i) = u8::from(offset != 0) };
        }
        Box::into_raw(Box::new(terrain)).cast()
    }

    #[unsafe(no_mangle)]
    unsafe extern "C" fn terrain_bake0112(terrain: *mut c_void, id: u32, pixels: *mut u16) -> i32 {
        let Some(terrain) = (unsafe { terrain.cast::<TerrainRead0112>().as_mut() }) else { return 0 };
        if pixels.is_null() { return 0 }
        let pixels = unsafe { std::slice::from_raw_parts_mut(pixels, TERRAIN_EDGE*TERRAIN_EDGE) };
        i32::from(terrain.tile(id as usize, pixels).is_some())
    }

    #[unsafe(no_mangle)]
    unsafe extern "C" fn terrain_close0112(terrain: *mut c_void) {
        if !terrain.is_null() { drop(unsafe { Box::from_raw(terrain.cast::<TerrainRead0112>()) }); }
    }
}
