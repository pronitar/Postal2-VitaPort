use p2_assets::*;
use p2_math::Vector;
use p2_package::{Loader, PackageId};
use p2_script::{Objects, Source};
use std::{
    collections::HashMap,
    ffi::{CStr, c_char},
    path::Path,
};

const TEXTURE_SIDE: u32 = 64;
const TEXTURE_BYTES: usize = TEXTURE_SIDE as usize * TEXTURE_SIDE as usize * 4;
const MAX_TEXTURES: usize = 112;
// Match WORLD_SECTIONS020 in platform/realboard-8.2.c (the Vita reader).
const MAX_SECTIONS020: usize = 640;
#[derive(Clone, Copy)]
struct Material {
    id: u32,
}
struct Atlas {
    masked: [bool; MAX_TEXTURES],
    pixels: Vec<u8>,
    cache: HashMap<(PackageId, i32), Material>,
    unique: HashMap<(PackageId, i32, bool), Material>,
}
fn source(loader: &Loader, id: PackageId) -> Source<'_> {
    let loaded = loader.package(id);
    Source {
        package: &loaded.package,
        data: &loaded.data,
    }
}

impl Atlas {
    fn lookup(&mut self, loader: &Loader, id: PackageId, reference: i32) -> Material {
        if let Some(&cached) = self.cache.get(&(id, reference)) {
            return cached;
        }
        let material = self
            .decode(loader, id, reference)
            .unwrap_or(Material { id: 0 });
        self.cache.insert((id, reference), material);
        material
    }

    fn decode(
        &mut self,
        loader: &Loader,
        mut id: PackageId,
        mut reference: i32,
    ) -> Option<Material> {
        let mut objects = Objects::new(loader);
        let original=(id,reference);
        let mut state=RenderState::default();
        for _ in 0..12 {
            let src = source(loader, id);
            let kind = base_texture(&mut objects, src, reference, &mut state).ok()?;
            // Invisible shader slots may contain solid collision geometry. Never
            // substitute the default material for these faces in the drawing pass.
            if state.blending == Some(Blending::Invisible) {
                return Some(Material { id: u32::MAX });
            }
            if state.opacity.is_some() && self.pixels.len()<MAX_TEXTURES*TEXTURE_BYTES
                && let Some((pix,alpha))=crate::window500::dynamic69(loader,original.0,original.1){
                let slot=self.pixels.len()/TEXTURE_BYTES;
                self.masked[slot]=alpha;
                self.pixels.extend(pix.into_flattened());
                return Some(Material{id:slot as u32})
            }
            match kind {
                BaseTexture::Color => {
                    let rgba = state.color?;
                    if self.pixels.len() >= MAX_TEXTURES * TEXTURE_BYTES {
                        return None;
                    }
                    let slot = self.pixels.len() / TEXTURE_BYTES;
                    self.pixels.extend(rgba.repeat(TEXTURE_BYTES / 4));
                    return Some(Material { id: slot as u32 });
                }
                BaseTexture::Cubemap(r) => {
                    // P2W2 lacks reflection vectors. Retain the package's first nonempty face.
                    let index = usize::try_from(r - 1).ok()?;
                    let faces = loader.package(id).with_export30(index, |pkg, bytes, e| {
                        let mut table = pkg.clone();
                        table.exports[index] = e.clone();
                        read_cubemap_faces(
                            &mut Objects::new(loader),
                            Source {
                                package: &table,
                                data: bytes,
                            },
                            index,
                        )
                    })?;
                    reference = faces.into_iter().find(|&v| v != 0)?;
                }
                BaseTexture::Import(r) => {
                    let (next, index) = loader.loaded_export(id, r)?;
                    id = next;
                    reference = index as i32 + 1;
                }
                BaseTexture::Texture(r) => {
                    let alpha600=matches!(state.blending,Some(Blending::Alpha)) || state.alpha_ref.is_some();
                    let mask600=matches!(state.blending,Some(Blending::Masked));
                    if let Some(&m) = self.unique.get(&(id, r, alpha600||mask600)) {
                        return Some(m);
                    }
                    let texture = texture500(loader, id, usize::try_from(r - 1).ok()?)?;
                    let palette = texture.palette.and_then(|p| {
                        let (owner, index) = loader.loaded_export(id, p)?;
                        loader.package(owner).with_export30(index, read_palette)
                    });
                    let (w, h, pixels) = texture_rgba(&texture, palette.as_deref())?;

                    if w == 0 || h == 0 || self.pixels.len() >= MAX_TEXTURES * TEXTURE_BYTES {
                        return None;
                    }
                    let slot = (self.pixels.len() / TEXTURE_BYTES) as u32;
                    let blood = matches!(
                        src.package
                            .object_name(r)
                            .unwrap_or_default()
                            .to_ascii_lowercase()
                            .as_str(),
                        "catattackpool-dark-sw" | "jumbosplat-dark-sw" | "catprinz2-dark-sw"
                    );
                    self.masked[slot as usize] = (alpha600 && pixels.iter().any(|p|p[3]<255) && pixels.iter().any(|p|p[3]>0)) || (blood
                        || texture.masked
                        || matches!(state.blending, Some(Blending::Masked)))
                        && pixels.iter().any(|p| p[3] < 128)
                        && pixels.iter().any(|p| p[3] >= 128);
                    for y in 0..TEXTURE_SIDE {
                        for x in 0..TEXTURE_SIDE {
                            let mut rgb = [0u64; 4];
                            let mut count = 0;
                            let top = y * h / TEXTURE_SIDE;
                            let left = x * w / TEXTURE_SIDE;
                            let bottom = ((y + 1) * h / TEXTURE_SIDE).max(top + 1);
                            let right = ((x + 1) * w / TEXTURE_SIDE).max(left + 1);
                            for row in top..bottom {
                                for col in left..right {
                                    let pixel = pixels[(row * w + col) as usize];
                                    for i in 0..4 {
                                        rgb[i] += pixel[i] as u64;
                                    }
                                    count += 1;
                                }
                            }
                            self.pixels.extend(rgb.map(|v| (v / count) as u8));
                        }
                    }
                    let out = Material { id: slot };
                    self.unique.insert((id, r, alpha600||mask600), out);
                    return Some(out);
                }
                BaseTexture::None => return None,
            }
        }
        None
    }
}
type Error = Box<dyn std::error::Error>;
fn word(out: &mut Vec<u8>, n: u32) {
    out.extend(n.to_le_bytes());
}
pub fn convert(root: &Path, pl: bool, level: &str) -> Result<Vec<u8>, Error> {
    crate::cache514::cached(root,crate::cache514::slot(level,true),&format!("a63-{pl}-{level}-dynamic97"),16<<20,||raw514(root,pl,level))
}
// Both scenery conversion and the live actor tracker use these keys.
pub(super) fn barrel_keys(name: &str) -> [u32; 2] {
    let append = |h: u32, b: u8| (h ^ b.to_ascii_lowercase() as u32).wrapping_mul(16777619);
    let initial = name.bytes().fold(2166136261u32, append);
    [initial, b"\0BrokenStaticMesh".iter().copied().fold(initial, append)]
}

fn raw514(root: &Path, pl: bool, level: &str) -> Result<Vec<u8>, Error> {
    if level.is_empty()
        || level.len() > 48
        || !level
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err("invalid world map".into());
    }
    let name500 = level.to_ascii_lowercase();
    let level = name500.as_str();
    let legacy = pl || level == "intro";
    let mut paths = Vec::new();
    for prefix in if pl {
        vec!["Paradise Lost/", ""]
    } else {
        vec![""]
    } {
        for path in [
            "Maps/*.fuk",
            "System/*.u",
            "StaticMeshes/*.usx",
            "Textures/*.utx",
        ] {
            paths.push(format!("{prefix}{path}"));
        }
    }
    let mut loader = Loader::new(root, &paths)?;
    loader.graphics500 = true;
    let map = loader.load(level)?;
    if !loader
        .package(map)
        .path
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("fuk"))
    {
        return Err("expected FUK".into());
    }
    loader.load_imports(map)?;
    // DoorMover spawns its boards after level creation. Load the one shared
    // mesh and its imports before pinning any borrowed package slices.
    let board63=if !legacy && level=="suburbs-1" {
        if let Ok(p)=loader.load("Zo_Greenbelt_Meshes"){
            loader.load_imports(p)?;
            loader.loaded_export_by_path("Zo_Greenbelt_Meshes.Fixtures.zo_nailedplank")
        }else{None}
    }else{None};
    let src = source(&loader, map);
    let pkg = src.package;
    let mut objects = Objects::new(&loader);
    let mut atlas = Atlas {
        masked: [false; MAX_TEXTURES],
        pixels: [147, 142, 128, 255].repeat(TEXTURE_BYTES / 4),
        cache: HashMap::new(),
        unique: HashMap::new(),
    };
    let (mut headers, mut verts) = (Vec::new(), Vec::new());
    let mut ids = std::collections::HashSet::new();
    let mut panes69=[false;MAX_TEXTURES];
    let mut doors69=Vec::new();
    let mut meshes = HashMap::<Vec<u8>, usize>::new();
    for (i, e) in pkg.exports.iter().enumerate() {
        let cls = p2_script::class_name(pkg, e).to_ascii_lowercase();
        let barrel = cls == "barrelexplodable";
        let dynamic = barrel || !legacy && (cls == "dayblocker" || cls == "propbreakable");
        if !dynamic
            && cls != "kactor"
            && !["mover", "door", "window", "glass"]
                .iter()
                .any(|k| cls.contains(k))
        {
            continue;
        }
        let Some(actor) = read_mesh_actor(&mut objects, src, i)? else {
            continue;
        };
        let name = pkg.object_name(i as i32 + 1).ok_or("unnamed actor")?;
        let keys = barrel_keys(name);
        let obj = objects.read(src, i)?;
        let variants = [
            Some((actor.mesh_package, actor.static_mesh)),
            if barrel { obj.object("BrokenStaticMesh") } else { None },
        ];
        for (variant, (mesh_package, static_mesh)) in variants.into_iter().enumerate()
            .filter_map(|(variant, mesh)| mesh.map(|mesh| (variant, mesh)))
        {
            let id = keys[variant];
            if !ids.insert(id) {
                return Err("duplicate actor hash".into());
            }
            let Some((owner, index)) = loader.loaded_export(
                loader.id_of(mesh_package).ok_or("unknown owner")?,
                static_mesh,
            ) else {
                return Err("missing mesh".into());
            };
            let mesh_src = source(&loader, owner);
            let (mesh, materials) = loader
                .package(owner)
                .mesh_window500(index, |p, b, e| {
                    let mesh = if b.len() == e.serial_size && e.serial_offset != 0 {
                        read_static_mesh_prefix500(p, b, e)?
                    } else {
                        read_static_mesh(p, b, e)?
                    };
                    let materials = read_static_mesh_materials(p, b, e)?;
                    Ok::<_, p2_assets::Error>((mesh, materials))
                })
                .ok_or_else(|| format!("bad USX export {}#{index}", loader.package(owner).name))?;
            let positions: Vec<[f32; 3]> = mesh
                .positions
                .iter()
                .map(|p| {
                    let local = Vector::from(*p) - actor.pre_pivot;
                    let scaled = Vector::new(
                        local.x * actor.scale.x,
                        local.y * actor.scale.y,
                        local.z * actor.scale.z,
                    );
                    scaled.into()
                })
                .collect();
            for (slot, section) in mesh.sections.iter().enumerate() {
                let skin = (!legacy)
                    .then(|| obj.get("Skins", 0))
                    .flatten()
                    .and_then(|(p, v)| match v {
                        p2_script::StoredValue::Array(a) => match a.get(slot) {
                            Some(p2_script::StoredValue::Object(r)) if *r != 0 => {
                                Some((loader.id_of(p)?, *r))
                            }
                            _ => None,
                        },
                        _ => None,
                    })
                    .or_else(|| {
                        obj.get("Skins", slot as u32).and_then(|(p, v)| match v {
                            p2_script::StoredValue::Object(r) if *r != 0 => {
                                Some((loader.id_of(p)?, *r))
                            }
                            _ => None,
                        })
                    });
                let damage_skin = (variant == 1 && slot == 0)
                    .then(|| obj.object("DamageSkin"))
                    .flatten()
                    .and_then(|(p, r)| Some((loader.id_of(p)?, r)));
                let mut mat = damage_skin.or(skin)
                    .map(|(o, r)| atlas.lookup(&loader, o, r))
                    .unwrap_or(Material { id: 0 });
                if mat.id == 0 {
                    mat = atlas.lookup(&loader, owner, materials.get(slot).copied().unwrap_or(0));
                }
                if mat.id == u32::MAX {
                    continue;
                }
                let first = verts.len() / 20;
                let mut radius = 0f32;
                for face in 0..section.num_primitives as usize {
                    let start =
                        section.first_index as usize + if section.is_strip { face } else { 3 * face };
                    let Some(tri) = mesh.indices.get(start..start + 3) else {
                        break;
                    };
                    let indices = [0, 1, 2].map(|j| tri[j] as usize);
                    if indices.iter().any(|&j| j >= positions.len()) {
                        continue;
                    }
                    for j in indices {
                        let [x, y, z] = positions[j];
                        let [u, v] = mesh
                            .uvs
                            .first()
                            .and_then(|v| v.get(j))
                            .copied()
                            .unwrap_or([0.; 2]);
                        radius = radius.max((x * x + y * y + z * z).sqrt());
                        for f in [x, y, z, u, v] {
                            if !f.is_finite() {
                                return Err("invalid vertex".into());
                            }
                            word(&mut verts, f.to_bits());
                        }
                    }
                }
                let n = verts.len() / 20 - first;
                if n == 0 {
                    continue;
                }

                let first = if let Some(&shared) = meshes.get(&verts[first * 20..]) {
                    verts.truncate(first * 20);
                    shared
                } else {
                    meshes.insert(verts[first * 20..].to_vec(), first);
                    first
                };
                let base = materials
                    .get(slot)
                    .and_then(|&r| mesh_src.package.object_name(r))
                    .unwrap_or("")
                    .to_ascii_lowercase();
                // Do not tint a solid frame just because the composite mesh is named glass.
                let glass = (cls.contains("window") || cls.contains("glass")) && mesh.sections.len()==1;
                #[cfg(not(target_os="vita"))]
                if std::env::var_os("MAT68").is_some(){
                    let part=mesh_src.package.object_name(index as i32+1).unwrap_or_default();
                    let rgba=&atlas.pixels[mat.id as usize*TEXTURE_BYTES..(mat.id as usize+1)*TEXTURE_BYTES];
                    let lo=rgba.chunks_exact(4).map(|p|p[3]).min();
                    let hi=rgba.chunks_exact(4).map(|p|p[3]).max();
                    println!("PART69 {name} {part} slot={slot} base={base} mat={} alpha={lo:?}..{hi:?} useAlpha={} glass={glass} pos={:?}",mat.id,atlas.masked[mat.id as usize],actor.location);
                }
                let r = actor.rotation;
                // Some 5100 materials contain RGB only. A window actor in the
                // same package supplies the usage of that same material on a
                // moving door. Resolve after traversing all exports, preserving
                // explicit alpha and the separate sections of the frame.
                if mat.id!=0 && !atlas.masked[mat.id as usize]{
                    if glass{panes69[mat.id as usize]=true}
                    else if mesh.sections.len()>1 && (cls.contains("mover")||cls.contains("door")){
                        doors69.push((headers.len(),mat.id as usize,id,slot));
                    }
                }
                let layer = if atlas.masked[mat.id as usize] {
                    2
                } else {
                    glass as u32
                };
                for x in [
                    id,
                    // A DoorMover is a script actor, never the default closed
                    // geometry if a day filter or a restored save removed it.
                    (dynamic || cls=="doormover") as u32,
                    actor.location.x.to_bits(),
                    actor.location.y.to_bits(),
                    actor.location.z.to_bits(),
                    r.pitch as u32,
                    r.yaw as u32,
                    r.roll as u32,
                    first as u32,
                    n as u32,
                    mat.id,
                    layer,
                    radius.to_bits(),
                ] {
                    word(&mut headers, x);
                }
            }
        }
    }
    for (offset,material,_id,_slot) in doors69{
        let layer=u32::from(panes69[material]);
        headers[offset+44..offset+48].copy_from_slice(&layer.to_le_bytes());
        #[cfg(not(target_os="vita"))]
        if std::env::var_os("MAT68").is_some(){
            println!("DOOR69 actor={_id} slot={_slot} mat={material} translucent={layer}");
        }
    }
    if let Some((owner,index))=board63 {
        let (mesh,materials)=loader.package(owner).mesh_window500(index, |p,b,e|{
            let mesh=if b.len()==e.serial_size && e.serial_offset!=0 {read_static_mesh_prefix500(p,b,e)?}else{read_static_mesh(p,b,e)?};
            Ok::<_,p2_assets::Error>((mesh,read_static_mesh_materials(p,b,e)?))
        }).ok_or("bad plank asset")?;
        for (slot,sec) in mesh.sections.iter().enumerate(){
            let mat=atlas.lookup(&loader,owner,materials.get(slot).copied().unwrap_or(0));
            let first=verts.len()/20;let mut radius=0f32;
            for k in 0..sec.num_primitives as usize{
                let b=sec.first_index as usize+if sec.is_strip{k}else{3*k};
                let Some(tri)=mesh.indices.get(b..b+3)else{break};
                if tri.iter().any(|&v|v as usize>=mesh.positions.len()){continue}
                for &v in tri{
                    let j=v as usize;let [x,y,z]=mesh.positions[j];
                    let [u,v]=mesh.uvs.first().and_then(|a|a.get(j)).copied().unwrap_or_default();
                    radius=radius.max((x*x+y*y+z*z).sqrt());
                    for f in [x,y,z,u,v]{word(&mut verts,f.to_bits());}
                }
            }
            let n=verts.len()/20-first;
            if n==0{continue}
            for x in [0x63424f41,1,0,0,0,0,0,0,first as u32,n as u32,mat.id,0,radius.to_bits()]{word(&mut headers,x)}
            report_line!("BOARD63 mesh=zo_nailedplank slot={slot} vertices={n} texture={}",mat.id);
        }
    }
    let mut data = Vec::new();
    let counts = [
        headers.len() / 52,
        verts.len() / 20,
        atlas.pixels.len() / TEXTURE_BYTES,
    ];
    if counts[0] > MAX_SECTIONS020 || counts[1] > 150000 || counts[2] > MAX_TEXTURES {
        return Err(format!("World bounds exceeded: {level} {counts:?}").into());
    }

    for n in counts {
        word(&mut data, n as u32);
    }
    data.extend(headers);
    data.extend(verts);
    let mut used = [false; MAX_TEXTURES];
    for s in data[12..12 + counts[0] * 52].chunks_exact(52) {
        used[u32::from_le_bytes(s[40..44].try_into().unwrap()) as usize] = true;
    }
    for (i, p) in atlas.pixels.chunks_exact(4).enumerate() {
        if used[i / 4096] && atlas.masked[i / 4096] {
            data.extend(
                (((p[3] as u16 >> 4) << 12)
                    | ((p[0] as u16 >> 4) << 8)
                    | ((p[1] as u16 >> 4) << 4)
                    | (p[2] as u16 >> 4))
                    .to_le_bytes(),
            );
            continue;
        }
        data.extend(
            (((p[0] as u16 >> 3) << 11) | ((p[1] as u16 >> 2) << 5) | (p[2] as u16 >> 3))
                .to_le_bytes(),
        );
    }
    Ok(data)
}
// An export reader keeps the native file offset for pointers in mip records.
// Parse properties against an ephemeral package table. Never retain a byte
// window in the VM or hold a mutable package reference across nested loads.
fn texture500(loader: &Loader, id: PackageId, index: usize) -> Option<Texture> {
    let p = loader.package(id);
    if !p.motion30() {
        return read_texture(&mut Objects::new(loader), source(loader, id), index).ok();
    }
    p.with_export30(index, |pkg, bytes, e| {
        p2_assets::read_texture_window64(&mut Objects::new(loader),Source{package:pkg,data:bytes},bytes,e)
    })
}

// The callback must consume the block synchronously. Nothing is retained between maps.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn world500_read(
    root: *const c_char,
    pl: i32,
    map: *const c_char,
    consume: extern "C" fn(*const u8, usize) -> i32,
) -> i32 {
    if root.is_null() || map.is_null() {
        return 0;
    }
    let (Ok(root), Ok(level)) = (
        unsafe { CStr::from_ptr(root) }.to_str(),
        unsafe { CStr::from_ptr(map) }.to_str(),
    ) else {
        return 0;
    };
    let data = match convert(Path::new(root), pl != 0, level) {
        Ok(data) => data,
        Err(error) => {
            report_line!("WARNING original dynamic world {level}: {error}");
            return 0;
        }
    };
    consume(data.as_ptr(), data.len())
}
