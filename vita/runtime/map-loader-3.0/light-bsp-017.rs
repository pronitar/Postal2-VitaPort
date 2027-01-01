const MAX_LIGHT_PAGES_017: usize = 31;
const MAX_LIGHT_FACES_017: usize = 49150;
const MAX_LIGHT_DXT_BYTES_017: usize = 5 << 19;

struct LightPage017 {
    source: i32,
    size: [usize; 2],
    dxt: Vec<u8>,
}

struct LightFace017 {
    page: u32,
    uv: [[u16; 2]; 3],
    tint: u32,
}

#[derive(Default)]
struct LightMaps017 {
    pages: Vec<LightPage017>,
    faces: Vec<LightFace017>,
    bytes: usize,
}

struct LightChart017<'a> {
    map: &'a p2_assets::LightMap,
    atlas: &'a p2_assets::LightMapTexture,
    sides: [usize; 2],
    stride: usize,
    bytes: usize,
}

impl<'a> LightChart017<'a> {
    fn new(model: &'a p2_assets::Model, polygon: &p2_assets::ModelPolygon) -> Option<Self> {
        if polygon.poly_flags & poly_flags::UNLIT != 0 { return None; }
        let node = model.nodes.get(polygon.node)?;
        if node.section.and_then(|i| model.sections.get(i))
            .is_some_and(|section| section.poly_flags & poly_flags::UNLIT != 0) { return None; }
        let map = model.light_maps.get(node.light_map?)?;
        let atlas = model.light_map_textures.get(usize::try_from(map.texture).ok()?)?;
        if atlas.format != 3 || !(1..=4096).contains(&atlas.width) || !(1..=4096).contains(&atlas.height) { return None; }
        let bounds = [atlas.width, atlas.height];
        for (axis, side) in bounds.into_iter().enumerate() {
            if map.offset[axis] < 0 || map.size[axis] <= 0 || map.offset[axis].checked_add(map.size[axis])? > side { return None; }
        }
        let sides = bounds.map(|side| side as usize);
        let stride = sides[0].div_ceil(4);
        let bytes = 8 * stride * sides[1].div_ceil(4);
        (atlas.data[0].len() >= bytes).then_some(Self { map, atlas, sides, stride, bytes })
    }

    fn coordinates(&self, positions: [[f32; 3]; 3]) -> Option<[[f32; 2]; 3]> {
        let coords = positions.map(|p| self.map.lumel(p, 1.));
        coords.iter().flatten().all(|v| v.is_finite()).then_some(coords)
    }

    fn fallback_tint(&self, coords: [[f32; 2]; 3]) -> u32 {
        // Three interior samples integrate a linear gradient over a triangle.
        // Bilinear sampling uses texel centers and never crosses a chart edge.
        let mut blocks = [(usize::MAX, [[0u8; 4]; 16]); 8];
        let mut rgb = [0.; 3];
        let center = [0, 1].map(|k| (coords[0][k] + coords[1][k] + coords[2][k]) / 3.);
        for corner in coords {
            let p = [0, 1].map(|k| ((corner[k] + center[k]) * 0.5 - 0.5).clamp(0., (self.map.size[k] - 1) as f32));
            let cell = p.map(|x| x.floor() as usize);
            let frac = [0, 1].map(|k| p[k] - cell[k] as f32);
            for dy in 0..2 {
                for dx in 0..2 {
                    let x = self.map.offset[0] as usize + (cell[0] + dx).min(self.map.size[0] as usize - 1);
                    let y = self.map.offset[1] as usize + (cell[1] + dy).min(self.map.size[1] as usize - 1);
                    let block = (y / 4) * self.stride + x / 4;
                    let entry = &mut blocks[block % 8];
                    if entry.0 != block {
                        *entry = (block, p2_assets::baked_block517(&self.atlas.data[0][8 * block..8 * block + 8], true));
                    }
                    let weight = if dx == 0 { 1. - frac[0] } else { frac[0] } * if dy == 0 { 1. - frac[1] } else { frac[1] };
                    let texel = entry.1[4 * (y % 4) + x % 4];
                    for k in 0..3 { rgb[k] += texel[k] as f32 * weight; }
                }
            }
        }
        // Keep black and preserve small steps in shadows. The renderer uses
        // the inverse transfer when expanding this compact fallback tint.
        let rgb = rgb.map(|c| ((c / (3. * 127.5)).clamp(0., 1.).sqrt() * 7.).round() as u32);
        rgb[0] | (rgb[1] << 3) | (rgb[2] << 6)
    }
}

impl LightMaps017 {
    fn encode(&mut self, chart: &LightChart017<'_>, positions: [[f32; 3]; 3]) -> u32 {
        let Some(coords) = chart.coordinates(positions) else { return 0; };
        let tint = chart.fallback_tint(coords);
        let fallback = (0xa000 | tint) << 16;
        if self.faces.len() >= MAX_LIGHT_FACES_017 || !chart.sides.iter().all(|&s| (8..=1024).contains(&s) && s.is_power_of_two()) {
            return fallback;
        }
        // Keep the affine coordinates. Charts outside their texture indicate
        // invalid data and must use the chart-clamped CPU fallback instead.
        let uv = coords.map(|p| [0, 1].map(|k| (chart.map.offset[k] as f32 + p[k]) / chart.sides[k] as f32));
        if !uv.iter().flatten().all(|v| (0. ..=1.).contains(v)) { return fallback; }
        let page = if let Some(page) = self.pages.iter().position(|page| page.source == chart.map.texture) {
            page
        } else {
            if self.pages.len() >= MAX_LIGHT_PAGES_017 || self.bytes + chart.bytes > MAX_LIGHT_DXT_BYTES_017 { return fallback; }
            let mut dxt = Vec::new();
            if dxt.try_reserve_exact(chart.bytes).is_err() { return fallback; }
            dxt.extend_from_slice(&chart.atlas.data[0][..chart.bytes]);
            let page = self.pages.len();
            self.pages.push(LightPage017 { source: chart.map.texture, size: chart.sides, dxt });
            self.bytes += chart.bytes;
            page
        };
        if self.faces.try_reserve(1).is_err() { return fallback; }
        let index = self.faces.len() as u32;
        self.faces.push(LightFace017 { page: page as u32 + 1, uv: uv.map(|p| p.map(|v| (v * 65535.).round() as u16)), tint });
        let token=match index {
            0..=0x3fff => 0xc000+index,
            0x4000..=0x7ffe => 0x4001+(index-0x4000),
            _ => 1+(index-0x7fff),
        };
        token << 16
    }

    fn face(&self, material: u32) -> Option<&LightFace017> {
        // Compilation-only handles. On disk these are replaced by the page
        // number and a fallback tint. 0x4000 belongs to terrain throughout.
        let index=match material>>16 {
            token @ 0xc000..=0xffff => token-0xc000,
            token @ 0x4001..=0x7fff => 0x4000+(token-0x4001),
            token @ 1..=0x3fff => 0x7fff+(token-1),
            _ => return None,
        };
        self.faces.get(index as usize)
    }

    fn rank(&self, material: u32) -> u32 {
        if let Some(face) = self.face(material) { return 1026 + face.page; }
        let light = material >> 16;
        match light & 0xe000 {
            0xa000 => 514 + (light & 511),
            0x8000 => 2 + (light & 511),
            0x4000 => 1,
            _ => 0,
        }
    }

    fn group(&self, material: u32) -> u32 {
        self.face(material).map_or(material, |face| (material & 0xffff) | ((0xc000 | (face.page << 9)) << 16))
    }

    fn pack(&self, triangles: &mut Faces56) -> Vec<[[u16; 2]; 3]> {
        let mut uv = Vec::with_capacity(self.faces.len());
        for t in triangles.iter_mut() {
            if let Some(face) = self.face(t.material) {
                uv.push(face.uv);
                t.material = self.group(t.material) | (face.tint << 16);
            }
        }
        uv
    }

    fn write(&self, uv: &[[[u16; 2]; 3]], out: &mut dyn Write) -> Result500<usize> {
        out.write_all(b"LM17")?;
        out.write_all(&(uv.len() as u32).to_le_bytes())?;
        out.write_all(&(self.pages.len() as u32).to_le_bytes())?;
        for &face in uv {
            for p in face.into_iter().flatten() { out.write_all(&p.to_le_bytes())?; }
        }
        for page in &self.pages {
            for side in page.size { out.write_all(&(side as u32).to_le_bytes())?; }
            out.write_all(&page.dxt)?;
        }
        Ok(12 + uv.len() * 12 + self.pages.len() * 8 + self.bytes)
    }
}
