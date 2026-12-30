use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::{Path, PathBuf},
    sync::Arc,
};
pub mod codec {
    pub const fn key(path: &str) -> u64 {
        let bytes = path.as_bytes();
        let mut h = 0xcbf29ce484222325u64;
        let mut i = 0;
        while i < bytes.len() {
            h = (h ^ bytes[i].to_ascii_lowercase() as u64).wrapping_mul(0x100000001b3);
            i += 1;
        }
        h
    }
}
pub type Bank = u16;
#[derive(Clone, Copy)]
struct Export {
    key: u64,
    offset: u32,
    size: u32,
    bank: Bank,
}
#[derive(Clone, Copy)]
pub struct Entry {
    pub key: u64,
    pub samples: u32,
    offset: u32,
    rate: u32,
    channels: u32,
    width: u32,
}
// The catalog, not a global bank number, owns idle header handles.
 // A reader borrows one exclusively and never holds the pool lock during I/O.
#[derive(Default)]
struct Headers82 {
    epoch: u32,
    idle: Vec<(Bank, File)>,
}

#[derive(Clone, Default)]
pub struct Catalog {
    headers82: Arc<std::sync::Mutex<Headers82>>,
    pub handoff49: bool,
    pub sizes: Vec<(String, i32)>,
    pub paths: Arc<Vec<PathBuf>>,
    rows: Arc<Vec<(Export,std::sync::OnceLock<(Entry,Bank)>)>>,
    pub root: PathBuf,
    pub pl: bool,
}
fn word(b: &[u8], i: usize) -> u32 {
    u32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn tables(path: &Path, bank: Bank, rows: &mut Vec<Export>) -> Option<i32> {
    let mut f = File::open(path).ok()?;
    let size = i32::try_from(f.metadata().ok()?.len()).ok()?;
    let mut head = [0; 64];
    f.read_exact(&mut head).ok()?;
    let off = |i| word(&head, i) as usize;
    if off(0) != 0x9e2a83c1
        || off(12) > 32768
        || off(20) > 32768
        || off(28) > 8192
        || off(56) > 1024
    {
        return None;
    }
    // v5100 stores names at the start and imports/exports at the end.
    // Relocate the two table pointers only, keeping absolute PCM offsets.
    let tail = off(24).min(off(32));
    if tail < 64 || tail > size as usize || size as usize - tail > 1024 * 1024 || off(16) > 8192 {
        return None;
    }
    let prefix = (off(16) + off(12) * 72).min(tail);
    if prefix < 64 || prefix > 1024 * 1024 {
        return None;
    }
    let mut bytes = vec![0; prefix + size as usize - tail];
    f.rewind().ok()?;
    f.read_exact(&mut bytes[..prefix]).ok()?;
    f.seek(SeekFrom::Start(tail as u64)).ok()?;
    f.read_exact(&mut bytes[prefix..]).ok()?;
    for i in [24, 32] {
        if off(i) > size as usize {
            return None;
        }
        bytes[i..i + 4].copy_from_slice(&((off(i) - tail + prefix) as u32).to_le_bytes());
    }
    let pkg = p2_package::Package::parse(&bytes).ok()?;
    let stem = path.file_stem()?.to_str()?;
    for e in &pkg.exports {
        if !pkg
            .object_name(e.class_index)
            .is_some_and(|s| s.eq_ignore_ascii_case("Sound"))
            || e.serial_size < 44
            || e.serial_offset.checked_add(e.serial_size)? > size as usize
        {
            continue;
        }
        let mut id = pkg.name(e.object_name).to_string();
        let mut outer = e.package_index;
        for _ in 0..32 {
            if outer <= 0 {
                break;
            }
            let Some(parent) = pkg.exports.get(outer as usize - 1) else {
                break;
            };
            id = format!("{}.{}", pkg.name(parent.object_name), id);
            outer = parent.package_index;
        }
        if outer == 0 {
            rows.push(Export {
                key: codec::key(&format!("{stem}.{id}")),
                bank,
                offset: e.serial_offset as u32,
                size: e.serial_size as u32,
            });
        }
    }
    Some(size)
}
pub fn root(game: &Path) -> PathBuf {
    if game.join("Sounds").is_dir() {
        game.to_owned()
    } else {
        game.parent().unwrap_or(game).to_owned()
    }
}
impl Catalog {
    pub fn len(&self) -> usize {
        self.rows.len()
    }
    pub fn load(game: &Path, pl: bool, previous: Option<Self>, menu:bool) -> Option<Self> {
        let root = root(game);
        if let Some(c) = previous.filter(|c| c.root == root && c.pl == pl) {
            return Some(c);
        }
        let mut rows = Vec::new();
        let mut paths = Vec::new();
        let mut sizes = Vec::new();
        for dir in [root.join("Sounds"), root.join("Paradise Lost/Sounds")]
            .into_iter()
            .take(if pl { 2 } else { 1 })
        {
            let Ok(files) = std::fs::read_dir(dir) else {
                continue;
            };
            for f in files.flatten() {
                let path = f.path();
                if !path
                    .extension()
                    .is_some_and(|s| s.eq_ignore_ascii_case("uax"))
                {
                    continue;
                }
                if menu && !["MiscSounds.uax","AmbientSounds.uax"].iter().any(|name| f.file_name().to_string_lossy().eq_ignore_ascii_case(name)){continue}
                if paths.len() >= 512 || rows.len() > 100000 {
                    return None;
                }
                if let Some(size) = tables(&path, paths.len() as Bank, &mut rows) {
                    sizes.push((f.file_name().to_string_lossy().into_owned(), size));
                    paths.push(path);
                }
            }
        }
        if rows.is_empty() {
            return None;
        }
        // Preserve package precedence. Parse the RIFF header once when a
        // script asks for duration or a voice first needs this particular sound.
        rows.sort_unstable_by_key(|e| (e.key,e.bank,e.offset));
        rows.dedup_by_key(|e|e.key);
        let rows=rows.into_iter().map(|e|(e,std::sync::OnceLock::new())).collect();
        Some(Self {
            headers82: Default::default(),
            paths: Arc::new(paths),
            rows: Arc::new(rows),
            sizes,
            root,
            pl,
            handoff49: false,
        })
    }
    pub fn lookup(&self, key: u64, _english: bool) -> Option<(Entry, Bank)> {
        let i=self.rows.binary_search_by_key(&key, |(e,_)|e.key).ok()?;
        let (e,slot)=&self.rows[i];
        if let Some(hit)=slot.get(){return Some(*hit)}
        let path = self.paths.get(e.bank as usize)?;
        let (epoch, cached, evicted) = {
            let mut pool = self.headers82.lock().unwrap();
            let index = pool.idle.iter().position(|(id,_)| *id == e.bank);
            let cached = index.map(|i| pool.idle.remove(i).1);
            let evicted = (pool.idle.len() >= 4).then(|| pool.idle.remove(0));
            (pool.epoch, cached, evicted)
        };
        drop(evicted);
        let reused = cached.is_some();
        let mut file = match cached { Some(file) => file, None => File::open(path).ok()? };
        let entry = match Self::parse57(*e, &mut file) {
            Some(entry) => entry,
            None if reused => {
                // Storage may have invalidated the descriptor since our last lookup.
                drop(file);
                file = File::open(path).ok()?;
                Self::parse57(*e, &mut file)?
            }
            None => return None,
        };
        let _ = slot.set(entry);
        let mut pool = self.headers82.lock().unwrap();
        if pool.epoch == epoch && pool.idle.len() < 4
            && !pool.idle.iter().any(|(id,_)| *id == e.bank)
        {
            pool.idle.push((e.bank, file));
        }
        Some(entry)
    }
    pub(super) fn clear_headers82(&self) {
        let mut pool = self.headers82.lock().unwrap();
        pool.epoch = pool.epoch.wrapping_add(1);
        let idle = std::mem::take(&mut pool.idle);
        drop(pool);
        drop(idle);
    }
    fn parse57(e:Export, f:&mut File)->Option<(Entry,Bank)> {
        let key=e.key;
        f.seek(SeekFrom::Start(e.offset as u64)).ok()?;
        let mut buf = [0; 256];
        let n = buf.len().min(e.size as usize);
        f.read_exact(&mut buf[..n]).ok()?;
        let b = &buf[..n];
        let base = b.windows(4).position(|s| s == b"RIFF")?;
        if b.get(base + 8..base + 12)? != b"WAVE" {
            return None;
        }
        let mut pos = base + 12;
        let mut fmt = None;
        for _ in 0..64 {
            if pos + 8 > e.size as usize {
                return None;
            }
            let mut chunk = [0; 8];
            if pos + 8 <= n {
                chunk.copy_from_slice(&b[pos..pos + 8]);
            } else {
                f.seek(SeekFrom::Start((e.offset + pos as u32) as u64))
                    .ok()?;
                f.read_exact(&mut chunk).ok()?;
            }
            let tag = &chunk[..4];
            let len = word(&chunk, 4) as usize;
            pos += 8;
            if len > e.size as usize - pos {
                return None;
            }
            if tag == b"fmt " && len >= 16 {
                let mut data = [0; 16];
                if pos + 16 <= n {
                    data.copy_from_slice(&b[pos..pos + 16]);
                } else {
                    f.seek(SeekFrom::Start((e.offset + pos as u32) as u64))
                        .ok()?;
                    f.read_exact(&mut data).ok()?;
                }
                fmt = Some(data);
            }
            if tag == b"data" {
                let fmt = &fmt?;
                let val = |i| u16::from_le_bytes([fmt[i], fmt[i + 1]]) as u32;
                let (rate, channels, bits) = (word(fmt, 4), val(2), val(14));
                if val(0) != 1
                    || !(1..=2).contains(&channels)
                    || !(8000..=48000).contains(&rate)
                    || !matches!(bits, 8 | 16)
                {
                    return None;
                }
                let width = bits / 8;
                let samples =
                    u32::try_from((len as u64 / (channels * width) as u64) * 22050 / rate as u64)
                        .ok()?;
                if samples == 0 {
                    return None;
                }
                return Some((
                    Entry {
                        key,
                        samples,
                        offset: e.offset + pos as u32,
                        rate,
                        channels,
                        width,
                    },
                    e.bank,
                ));
            }
            pos += len + (len & 1);
        }
        None
    }
}
#[derive(Default)]
pub struct Pcm {
    start: u32,
    end: u32,
    epoch: u32,
}
impl Pcm {
    pub fn sample(
        &mut self,
        path: &Path,
        streams: &mut Streams519,bank:Bank,
        e: Entry,
        cursor: u32,
        block: &mut [u8],
        epoch: u32,
    ) -> Option<i32> {
        let frame = match e.rate {
            22050 => cursor,
            44100 => cursor.wrapping_mul(2),
            11025 => cursor / 2,
            _ => (cursor as u64 * e.rate as u64 / 22050) as u32,
        };
        let pos = frame * e.channels * e.width;
        if self.epoch != epoch {
            self.epoch=epoch;
            self.end=0;
        }
        if pos<self.start || pos>=self.end {
            let last =
                ((e.samples - 1) as u64 * e.rate as u64 / 22050 + 1) as u32 * e.channels * e.width;
            let n = block.len().min((last - pos) as usize);
            streams.read(bank,path,u64::from(e.offset)+u64::from(pos),&mut block[..n])?;
            self.start = pos;
            self.end = pos + n as u32;
        }
        let at = (pos - self.start) as usize;
        let get = |i: usize| {
            if e.width == 1 {
                (block[i] as i32 - 128) * 256
            } else {
                i16::from_le_bytes([block[i], block[i + 1]]) as i32
            }
        };
        Some(if e.channels == 2 {
            (get(at) + get(at + e.width as usize)) / 2
        } else {
            get(at)
        })
    }
}

#[path="eos-5.0.rs"] mod eos;
use eos::Decoder500 as Decoder;
use std::io::{ErrorKind::InvalidData,Result};
pub struct MapMusic34 {
    source: PathBuf,
    decoder: Option<Box<Decoder>>,
    pcm: Vec<i16>,
    at: usize,
    phase: u32,
    pub playing: bool,
    pub retry48: u8,
}
impl MapMusic34 {
    pub fn open(game: &Path) -> Option<Self> {
        Self::track414(game, "Music/map_muzak.ogg")
    }
    pub fn track414(game: &Path, name: &str) -> Option<Self> {
        let source = root(game).join(name);
        source.is_file().then(|| Self {
            source,
            decoder: None,
            pcm: Vec::new(),
            at: 0,
            phase: 0,
            playing: false,
            retry48: 0,
        })
    }
    pub fn reset(&mut self) {
        self.decoder = None;
        self.pcm.clear();
        self.at = 0;
        self.phase = 0;
        self.retry48 = 0;
    }
    pub fn reopen42(&mut self) -> Result<()> {
        self.reset();
        let d=Decoder::open(&self.source)?;
        self.decoder = Some(Box::new(d));
        Ok(())
    }
    pub fn mix(&mut self, out: &mut [i32], music_level: i32) -> Result<()> {
        if !self.playing {
            return Ok(());
        }
        if self.decoder.is_none() {
            self.reopen42()?;
        }
        for pair in out.chunks_exact_mut(2) {
            let mut attempts = 0;
            while self.at >= self.pcm.len() {
                attempts += 1;
                if attempts > 8 {
                    return Err(InvalidData.into());
                }
                self.at -= self.pcm.len();
                let d = self.decoder.as_mut().ok_or(InvalidData)?;
                if let Some(packet) = d.next500()? {
                    self.pcm = packet;
                } else {
                    self.reopen42()?;
                }
            }
            let h = &self.decoder.as_ref().ok_or(InvalidData)?.stream.ident_hdr;
            let channels = h.audio_channels as usize;
            let v = (*self.pcm.get(self.at).ok_or(InvalidData)? as i32
                + *self.pcm.get(self.at + channels - 1).ok_or(InvalidData)? as i32)
                * 34
                * music_level
                / 10000;
            pair[0] += v;
            pair[1] += v;
            self.phase += h.audio_sample_rate;
            self.at += (self.phase / 22050) as usize * channels;
            self.phase %= 22050;
        }
        Ok(())
    }
}

// Owned by a single Mixer for one Catalog. Only the sound thread touches
// the bank cursors. Neither the file position nor an audio block is shared
// with gameplay, other campaigns or a previous resume epoch.
#[derive(Default)]
pub(super) struct Streams519 {
    open: Vec<(Bank,File)>,
    pages: Vec<Page519>,
    stamp:u64,
}
struct Page519 {bank:Bank, offset:u64, len:usize, used:u64, data:Box<[u8;4096]>}
impl Streams519 {
    pub(super) fn clear(&mut self){
        self.open.clear();
        self.pages.clear();
    }
    fn read(&mut self,bank:Bank,path:&Path,offset:u64,out:&mut [u8])->Option<()>{
        self.stamp=self.stamp.wrapping_add(1);
        if let Some(page)=self.pages.iter_mut().find(|p|p.bank==bank&&p.offset==offset&&p.len==out.len()){
            page.used=self.stamp;
            out.copy_from_slice(&page.data[..out.len()]);
            return Some(())
        }
        let existing=self.open.iter().position(|(id,_)|*id==bank);
        let mut file=if let Some(i)=existing{self.open.remove(i).1}else{
            if self.open.len()>=6 {self.open.remove(0);}
            File::open(path).ok()?
        };
        if file.seek(SeekFrom::Start(offset)).and_then(|_|file.read_exact(out)).is_err(){
            // The filesystem may invalidate an open handle on suspend.
            drop(file);
            file=File::open(path).ok()?;
            file.seek(SeekFrom::Start(offset)).ok()?;
            file.read_exact(out).ok()?;
        }
        self.open.push((bank,file));
        if out.len()<=4096{
            let i=if self.pages.len()<64{
                self.pages.push(Page519{bank,offset,len:0,used:0,data:Box::new([0;4096])});
                self.pages.len()-1
            }else{self.pages.iter().enumerate().min_by_key(|(_,p)|p.used).unwrap().0};
            let p=&mut self.pages[i];
            p.bank=bank;p.offset=offset;p.len=out.len();p.used=self.stamp;
            p.data[..out.len()].copy_from_slice(out);
        }
        Some(())
    }
}
