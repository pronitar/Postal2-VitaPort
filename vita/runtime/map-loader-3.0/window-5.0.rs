use p2_assets::*;
use p2_math::Vector;
use p2_package::{Loader, PackageId};
use p2_script::{Layouts, Objects, Source};
use std::{collections::HashMap, io::Write, path::Path};

const TEXTURE_SIDE: u32 = 128;
const TEXTURE_BYTES: usize = TEXTURE_SIDE as usize * TEXTURE_SIDE as usize * 4;
const MAX_TEXTURES: usize = 1024;
const CELL_SIZE: f32 = 512.0;

#[derive(Clone, Copy)]
struct Material {
    id: u32,
    width: f32,
    height: f32,
}

include!("packet-5.7.rs");
include!("level-5.14.rs");
include!("terrain-5.17.rs");
include!("alpha-5.7.rs");
include!("surface-5.7.rs");
struct Atlas {
    light515:usize,
    pixel_bytes515:usize,
    lit65:std::collections::HashSet<usize>,
    surface57:HashMap<usize,(bool,bool)>,
    menu_mask52:bool,
    scene54:bool,
    textures: HashMap<usize, (PackageId, usize, bool)>,
    pixels: Vec<Vec<u8>>,
    compact: bool,
    cache: HashMap<(PackageId, i32), Material>,
    unique: HashMap<(PackageId, i32), Material>,
}

fn source(loader: &Loader, id: PackageId) -> Source<'_> {
    let loaded = loader.package(id);
    Source {
        package: &loaded.package,
        data: &loaded.data,
    }
}

impl Atlas {
    fn lookup<'a>(&mut self, objects:&mut Objects<'a,Loader>, loader: &'a Loader, id: PackageId, reference: i32) -> Material {
        if let Some(&cached) = self.cache.get(&(id, reference)) {
            return cached;
        }
        let material = self.decode(objects,loader, id, reference).or_else(||self.special57(loader,id,reference)).unwrap_or(Material {
            id: 0,
            width: 256.,
            height: 256.,
        });
        self.cache.insert((id, reference), material);
        material
    }

    fn decode<'a>(
        &mut self, objects:&mut Objects<'a,Loader>,
        loader: &'a Loader,
        mut id: PackageId,
        mut reference: i32,
    ) -> Option<Material> {
        let mut state = RenderState::default();
        for _ in 0..12 {
            let src = source(loader, id);
            let base=base_texture(objects,src,reference,&mut state).ok()?;
            // FinalBlend/Shader may make an otherwise opaque source invisible.
            // Test before consulting the underlying texture cache.
            if state.blending==Some(Blending::Invisible){
                return Some(Material{id:u32::MAX,width:1.,height:1.})
            }
            if self.scene54 && state.opacity.is_some() && reference!=0 {
                // In UE2 Opacity may point to a different export than Diffuse.
                // Keep both references in their original package namespace.
                if let Some(m)=self.special57(loader,id,reference){return Some(m)}
            }
            match base {
                BaseTexture::Import(r) => {
                    let (next, index) = loader.loaded_export(id, r)?;
                    id = next;
                    reference = index as i32 + 1;
                }
                BaseTexture::Texture(r) => {
                    let self_lit65=state.unlit||state.glow.is_some()||state.env_map.is_some()||state.blending==Some(Blending::Alpha);
                    #[cfg(not(target_os="vita"))]
                    if src.package.object_name(r).is_some_and(|s|s.to_ascii_lowercase().contains("ceilinglight")){println!("FIXTURE65 unlit={self_lit65} {:?}",state.blending);}
                    // A shared UTX export can be used both as opaque Diffuse and
                    // as a masked/alpha input through a FinalBlend or Shader.
                    // Exports are strictly positive. Keep the two uses separate.
                    let alpha68=self.scene54 && (matches!(state.blending,Some(Blending::Masked|Blending::Alpha))||state.alpha_ref.is_some());
                    let usage68=if alpha68{-r}else{r};
                    if let Some(&m) = self.unique.get(&(id, usage68)) {
                        if self_lit65{self.lit65.insert(m.id as usize);}
                        return Some(m);
                    }
                    let texture =
                        {
                        let index=usize::try_from(r-1).ok()?;
                        let p=loader.package(id);
                        p.with_export30(index,|_pkg,bytes,e|{
                            p2_assets::read_texture_window64(objects,source(loader,id),bytes,e)
                        })?
                    };
                    let palette = texture.palette.and_then(|p| {
                        let (owner, index) = loader.loaded_export(id, p)?;
                        let src500=(loader, owner);
                        src500.0.package(src500.1).with_export30(index,read_palette)
                    });
                    let slot = self.pixels.len() as u32;
                    let masked=texture.masked || alpha68 || state.blending==Some(Blending::Masked);
                    let cutout=self.scene54 && masked;
                    if texture.mips.first().is_some_and(|x|x.data.is_empty()){self.light515+=1;}
                    self.pixel_bytes515+=texture.mips.iter().map(|m|m.data.len()).sum::<usize>();
                    let (w,h,mut tile)=tile512(&texture,palette.as_deref(),cutout,self.menu_mask52 && masked)?;
                    #[cfg(not(target_os="vita"))]
                    if std::env::var_os("MAT68").is_some(){
                        let lo=tile.chunks_exact(4).map(|p|p[3]).min().unwrap_or(0);
                        let hi=tile.chunks_exact(4).map(|p|p[3]).max().unwrap_or(0);
                        println!("MAT68 {}.{} blend={:?} ref={:?} alpha={lo}..{hi} cut={cutout} slot={slot}",loader.package(id).name,src.package.object_name(r).unwrap_or_default(),state.blending,state.alpha_ref);
                    }
                    if self.compact {
                        if cutout{pack_cutout54(&mut tile);}else{pack_tile53d(&mut tile);}
                    }
                    self.pixels.push(tile);
                    let out = Material {
                        id: slot,
                        width: w as f32,
                        height: h as f32,
                    };
                    if self_lit65{self.lit65.insert(slot as usize);}
                    self.unique.insert((id, usage68), out);
                    self.textures.insert(
                        slot as usize,
                        (
                            id,
                            (r - 1) as usize,
                            masked,
                        ),
                    );
                    return Some(out);
                }
                _ => return None,
            }
        }
        None
    }
}

#[repr(C)]
#[derive(Clone, Copy)]
pub(super) struct Triangle {
    xyz: [[f32; 3]; 3],
    uv: [[f32; 2]; 3],
    material: u32,
}

fn batch_key(triangle: &Triangle) -> (u32, i32, i32) {
    let cell = |axis| {
        let sum = triangle.xyz.iter().map(|point| point[axis]).sum::<f32>();
        (sum / (3.0 * CELL_SIZE)).floor() as i32
    };
    (triangle.material & 0xffff, cell(0), cell(1))
}

#[derive(Debug,Default)]
pub struct SceneStats {
    pub faces: usize,
    pub solid: usize,
    pub meshes: usize,
    pub textures: usize,
    pub fallback: usize,
    pub groups: usize,
    pub high: usize,
    pub low: usize,
    pub bytes: usize,
    pub skipped: usize,
    pub culled: usize,
    pub invalid_faces: usize,
    pub fixed_uvs: usize,
    pub unsupported_layers: usize,
    pub masks: usize,
    pub packages: [usize; 4],
    pub mapped: u64,
}
type Result500<T> = Result<T, Box<dyn std::error::Error>>;
pub fn write_scene500(root: &Path, pl: bool, map: &str, out: &mut dyn Write) -> Result500<()> {
    stream_scene500(root, pl, map, true, out).map(|_| ())
}
/// Vita mode culls distant instances over the face cap and budgets 256px textures.
/// Full mode does not enforce Vita renderer limits.
pub fn stream_scene500(
    root: &Path,
    pl: bool,
    map: &str,
    vita: bool,
    out: &mut dyn Write,
) -> Result500<SceneStats> {
    build500(root,pl,map,vita,out,false,None,None)
}
/// Movie levels can be complete with zero static mesh actors. Keep them separate
/// from playable scenes and never mask a missing actor or texture as a movie.
pub fn stream_level500(
    root: &Path,
    pl: bool,
    map: &str,
    vita: bool,
    out: &mut dyn Write,
) -> Result500<SceneStats> {
    build500(root,pl,map,vita,out,true,None,None)
}
include!("lighting-5.7.rs");
include!("baked-5.17.rs");
fn build500(
    root: &Path,
    pl: bool,
    map: &str,
    vita: bool,
    out: &mut dyn Write, allow_movies:bool, front:Option<i32>, mesh_out:Option<&mut Faces56>,
) -> Result500<SceneStats> {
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
    loader.graphics500=true;
    let level = map
        .strip_suffix(".fuk")
        .or_else(|| map.strip_suffix(".FUK"))
        .unwrap_or(map);
    let map = loader.load(level)?;
    if !loader
        .package(map)
        .path
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("fuk"))
    {
        return Err("not a FUK level".into());
    }
    if front==Some(2) && !loader.package(map).path.starts_with(root.join("Paradise Lost")) {return Err("PL map absent".into())}
    if front.is_some(){
        if front==Some(0) && loader.find("RWSProductTex").is_some() && root.join("Textures/AWHUD.utx").is_file() {
            let _=loader.load("RWSProductTex");
        }
        if front==Some(0) && loader.find("xPatchTex").is_some(){loader.load("xPatchTex")?;}
        loader.load_imported(&["StaticMesh","Texture","Shader","FinalBlend","Combiner","TexPanner","TexScaler","TexRotator"])?;
        loader.load("Core")?;
        loader.load("Engine")?;
    }else{loader.load_imports(map)?;}
    report_line!("SHARE58 map={level} shared={} reserved={}",loader.shared_bytes58(),Loader::reserved58());
    let mut packages = [0; 4];
    let mut mapped = 0u64;
    for id in loader
        .package_names()
        .filter_map(|name| loader.loaded_id(name))
    {
        let pkg = loader.package(id);
        mapped += pkg.data.len() as u64;
        for (i, ext) in ["fuk", "utx", "usx", "u"].into_iter().enumerate() {
            if pkg
                .path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case(ext))
            {
                packages[i] += 1;
            }
        }
    }
    let src = source(&loader, map);
    let pkg = src.package;
    let mut objects = Objects::new(&loader);
    let mut layouts = Layouts::new(&loader);
    let spawn_index = pkg
        .exports
        .iter()
        .position(|e| p2_script::class_name(pkg, e) == "PlayerStart")
        .or_else(|| {
            pkg.exports
                .iter()
                .position(|e| p2_script::class_name(pkg, e) == "Teleporter")
        })
        .unwrap_or(0);
    let spawn: [f32; 3] = read_actor_location(&mut objects, src, spawn_index)
        .map(|p| p.into())
        .unwrap_or([0.; 3]);
    let model = pkg
        .exports
        .iter()
        .filter(|e| p2_script::class_name(pkg, e) == "Model")
        .filter_map(|e| read_model(pkg, src.data, e).ok())
        .max_by_key(|m| m.nodes.len())
        .ok_or("missing model")?;
    if front.is_none(){map_lighting57(&loader,map,level,&model);}
    let mut atlas = Atlas {
        light515:0,pixel_bytes515:0,
        lit65:Default::default(),
        surface57:HashMap::new(),
        menu_mask52:front==Some(2),
        scene54:front.is_none(),
        textures: HashMap::new(),
        pixels: vec![[147, 142, 128, 255].repeat(TEXTURE_BYTES / 4)],
        compact:false,
        cache: HashMap::new(),
        unique: HashMap::new(),
    };
    let mut triangles=Faces56::default();
    let mut lighting75=std::collections::HashMap::<(u32,[i32;3]),(f32,u32)>::new();
    report_line!("PAGES56 source bytes={mapped} page_size={PAGE53D}");
    let mut unsupported_layers = 0;
    let mut hidden59=0usize;
    let mut baked517=0usize;
    for poly in model.polygons() {
        // PF_AntiPortal is also present on real occluding BSP (roof,
        // outside walls). The serialized render section and its lightmap
        // distinguish these faces from helper-only occlusion geometry.
        if poly.poly_flags & poly_flags::ANTI_PORTAL!=0 {
            let renderable76=front.is_none() && poly.material!=0 &&
                model.nodes.get(poly.node).is_some_and(|node|{
                    node.section.and_then(|s|model.sections.get(s)).is_some_and(|section|
                        section.poly_flags & (poly_flags::INVISIBLE | poly_flags::FAKE_BACKDROP | poly_flags::PORTAL)==0)
                    && node.light_map.and_then(|s|model.light_maps.get(s)).is_some()
                });
            if !renderable76{hidden59+=1;continue}
        }
        if poly.poly_flags
            & (poly_flags::INVISIBLE | poly_flags::FAKE_BACKDROP | poly_flags::PORTAL)
            != 0
        {
            continue;
        }
        let mat = atlas.lookup(&mut objects,&loader, map, poly.material);
        if mat.id==u32::MAX{hidden59+=1;continue}
        // The BSP node owns a single lightmap. Its arbitrary triangle fan
        // is not a set of independent surfaces. Accumulate *before* grouping.
        let first75=triangles.len();
        let mut sum75=[0f32;3];let mut area75=0f32;
        let baked75=front.is_none()||front==Some(1);
        for indices in fan_triangles(poly.positions.len()) {
            let mut linear75=None;
            if baked75 && let Some(tint)=bake517(&model,&poly,indices,&mut linear75){
                if front==Some(1) && let Some(y)=linear75{
                    // A wall that receives no light must not be lifted to 1/7.
                    for j in indices {
                        let key=(mat.id&65535,poly.positions[j].map(|x|(x*128.).round() as i32));
                        let v=lighting75.entry(key).or_default();
                        v.0+=y;v.1+=1;
                    }
                    if first75<12{report_line!("ROOM75 BSP {first75} linear={y:.4}");}
                }
                baked517+=1;
                let [a,b,c]=indices.map(|i|Vector::from(poly.positions[i]));
                let w=(b-a).cross(c-a).size();
                if w>0. && w.is_finite(){
                    area75+=w;
                    for k in 0..3{sum75[k]+=w*((tint>>(16+3*k))&7) as f32;}
                }
            }
            push_face53d(&mut triangles,Triangle {
                xyz: indices.map(|i| poly.positions[i]),
                uv: indices.map(|i| [poly.uvs[i][0] / mat.width, poly.uvs[i][1] / mat.height]),
                material: mat.id,
            })?;
        }
        if area75>0.{
            let rgb=sum75.map(|v|(v/area75).round().clamp(1.,7.) as u32);
            let tint=(0x8000 | rgb[0] | (rgb[1]<<3) | (rgb[2]<<6))<<16;
            for j in first75..triangles.len(){triangles.at(j).material|=tint;}
        }
    }
    if front.is_none(){report_line!("BAKED517 map={} BSP={}/{}",level,baked517,triangles.len());}

    let mut terrain_zones517=[false;256];
    if front.is_none(){
        for (number,zone) in model.zones.iter().enumerate().take(256){
            if zone.actor<=0||zone.actor as usize>pkg.exports.len(){continue}
            if let Ok(o)=objects.read(src,zone.actor as usize-1){
                terrain_zones517[number]=o.bool("bTerrainZone");
            }
        }
    }
    let mut mask517=Terrain517::new(&model,&terrain_zones517);
    drop(model);
    let mut landscapes500=Vec::new();
    for (i,e) in pkg.exports.iter().enumerate(){
        if p2_script::class_name(pkg,e)=="TerrainInfo" {
            landscapes500.push(read_terrain(pkg,src.data,e,layouts.class_layout(src,i)?.as_ref())?);
        }
    }
    let max_faces500=landscapes500.iter().fold(triangles.len(),|n,t|
        n.saturating_add(t.width.saturating_sub(1).saturating_mul(t.height.saturating_sub(1)).saturating_mul(2)));
    let reduce500=front==Some(2) || vita && max_faces500>600000 && triangles.len()+landscapes500.iter().map(|t|
        (0..t.height.saturating_sub(1)).map(|y|(0..t.width.saturating_sub(1)).filter(|&x|t.quad_visible(x,y)).count()*2).sum::<usize>()
    ).sum::<usize>()>600000;
    // Keep detail as a bounded optional RGB565 plane. A full-size scene can
    // always use its regular 128/64 tile, with the original UVs and vertex count.
    let mut ground85=HashMap::<usize,Vec<u8>>::new();
    const EXTRA85:usize=20;
    for mut terrain in landscapes500 {
        let (owner, idx) = loader
            .loaded_export(map, terrain.heightmap)
            .ok_or("missing heightmap")?;
        let heightmap = texture500(&loader,owner,idx).ok_or("height export read failed")?;
        terrain.vertices =
            terrain.vertices_from_heights(&texture_heights(&heightmap).ok_or("terrain")?.2);

        if terrain.width < 2 || terrain.height < 2 {
            continue;
        }
        if terrain.vertex_colors.len() != terrain.vertices.len() {
            terrain.vertex_colors = vec![[128, 128, 128, 255]; terrain.vertices.len()];
        }
        let mut layers = Vec::new();
        for l in &terrain.layers {
            if l.texture == 0 {
                continue;
            }
            let m = atlas.lookup(&mut objects,&loader, map, l.texture);
            if m.id==u32::MAX{hidden59+=1;continue}
            let Some((o, j)) = loader.loaded_export(map, l.alpha_map) else {
                if layers.is_empty() {
                    layers.push((
                        m.id as usize,
                        terrain.layer_uvs(l),
                        vec![255; terrain.vertices.len()],
                    ));
                }
                continue;
            };
            let tex = texture500(&loader,o,j).ok_or("texture export read failed")?;
            let pal = tex.palette.and_then(|p| {
                let (owner, index) = loader.loaded_export(o, p)?;
                let src500=(&loader, owner);
                src500.0.package(src500.1).with_export30(index,read_palette)
            });
            let Some((w, h, alpha)) = texture_alpha(&tex, pal.as_deref()) else {
                unsupported_layers += 1;
                continue;
            };
            let (aw, ah) = (w as usize, h as usize);
            let alpha = if (aw, ah) == (terrain.width, terrain.height) {
                alpha
            } else {
                if aw == 0 || ah == 0 || aw.checked_mul(ah) != Some(alpha.len()) {
                    unsupported_layers += 1;
                    continue;
                }
                // Sample at texel centres, independently of the heightmap resolution.
                let mut scaled = Vec::with_capacity(terrain.vertices.len());
                for y in 0..terrain.height {
                    let sy = (2 * y + 1) * ah / (2 * terrain.height);
                    for x in 0..terrain.width {
                        let sx = (2 * x + 1) * aw / (2 * terrain.width);
                        scaled.push(alpha[sy * aw + sx]);
                    }
                }
                scaled
            };
            layers.push((m.id as usize, terrain.layer_uvs(l), alpha));
        }
        if layers.is_empty() {
            unsupported_layers += 1;
            for indices in display_indices500(&terrain,reduce500) {
                let xyz = indices.map(|j| terrain.vertices[j]);
                mask517.push(&mut triangles,Triangle {
                    xyz,
                    uv: xyz.map(|v| [v[0] / 256., v[1] / 256.]),
                    material: 0,
                })?;
            }
            continue;
        }
        let mut tiles = HashMap::new();
        let w = terrain.width;
        let visible85=display_indices500(&terrain,reduce500);
        let mut closest85=std::collections::HashSet::new();
        if front.is_none() && vita && !reduce500 && ground85.len()<EXTRA85 {
            // Rank distinct patches, not faces. Prefer walkable ground at eye
            // level, not the top of a steep cliff immediately behind spawn.
            let mut candidates=HashMap::<(usize,usize,usize),f32>::new();
            for indices in &visible85 {
                let gx = indices.iter().map(|j| j % w).min().unwrap();
                let gy = indices.iter().map(|j| j / w).min().unwrap();
                let mid=terrain.vertices[(gy/16*16+8).min(terrain.height-1)*w+(gx/16*16+8).min(w-1)];
                let side=if (mid[0]-spawn[0]).hypot(mid[1]-spawn[1])<4000. {8}else{16};
                let pt=terrain.vertices[indices[0]];
                let d=(pt[0]-spawn[0]).powi(2)+(pt[1]-spawn[1]).powi(2)+4.*(pt[2]-spawn[2]).powi(2);
                candidates.entry((gx/side*side,gy/side*side,side)).and_modify(|v|*v=v.min(d)).or_insert(d);
            }
            let mut order=Vec::from_iter(candidates);
            order.sort_unstable_by(|a,b|a.1.total_cmp(&b.1).then_with(||a.0.cmp(&b.0)));
            closest85.extend(order.into_iter().take(EXTRA85-ground85.len()).map(|x|x.0));
        }
        for indices in visible85 {
            let gx = indices.iter().map(|j| j % w).min().unwrap();
            let gy = indices.iter().map(|j| j / w).min().unwrap();
            let mid = terrain.vertices
                [(gy / 16 * 16 + 8).min(terrain.height - 1) * w + (gx / 16 * 16 + 8).min(w - 1)];
            let side = if reduce500 { 32 } else if (mid[0] - spawn[0]).hypot(mid[1] - spawn[1]) < 4000. {
                8
            } else {
                16
            };
            let (ox, oy) = (gx / side * side, gy / side * side);
            let slot = *tiles.entry((ox, oy, side)).or_insert_with(|| {
                let id = atlas.pixels.len() as u32;
                let bake85=|scale:usize| {
                let mut tile=Vec::with_capacity(if scale==2 {131072}else{TEXTURE_BYTES});
                for py in 0..128*scale {
                    for px in 0..128*scale {
                        let coord = |p: usize, o: usize, limit: usize| {
                            (o as f32 + ((p as f32 + 0.5) / scale as f32 - 1.) * side as f32 / 126.)
                                .clamp(0., limit as f32 - 1.0001)
                        };
                        let x = coord(px, ox, w);
                        let y = coord(py, oy, terrain.height);
                        let idx = y as usize * w + x as usize;
                        let (u, v) = (x.fract(), y.fract());
                        let mix = |f: &dyn Fn(usize) -> f32| {
                            (f(idx) * (1. - u) + f(idx + 1) * u) * (1. - v)
                                + (f(idx + w) * (1. - u) + f(idx + w + 1) * u) * v
                        };
                        let mut rgb = [0f32; 3];
                        for (n, (mat, uv, a)) in layers.iter().enumerate() {
                            let alpha = if n == 0 {
                                1.
                            } else {
                                mix(&|k| a[k] as f32) / 255.
                            };
                            if alpha <= 0. {
                                continue;
                            }
                            let t = |c: usize| {
                                (mix(&|k| uv[k][c]).rem_euclid(1.) * 128.) as usize % 128
                            };
                            let start = 4 * (t(1) * 128 + t(0));
                            for c in 0..3 {
                                rgb[c] += (atlas.pixels[*mat][start + c] as f32 - rgb[c]) * alpha;
                            }
                        }
                        let rgb:[u8;3]=std::array::from_fn(|c| {
                            let light = mix(&|k| terrain.vertex_colors[k][c] as f32);
                            (rgb[c] * (light / 127.5).clamp(0.35, 1.35)) as u8
                        });
                        if scale==2 {
                            let [r,g,b]=rgb.map(u16::from);
                            tile.extend_from_slice(&(((r>>3)<<11)|((g>>2)<<5)|(b>>3)).to_le_bytes());
                        }else{
                            tile.extend_from_slice(&rgb);
                            tile.push(255);
                        }
                    }
                }
                tile
                };
                if closest85.contains(&(ox,oy,side)) {
                    ground85.insert(id as usize,bake85(2));
                }
                let mut tile=bake85(1);
                if front.is_none(){pack_tile53d(&mut tile);}
                atlas.pixels.push(tile);
                id
            });
            let local = |v: usize, o: usize| (1. + (v - o) as f32 * 126. / side as f32) / 128.;
            let mut indices=indices; if terrain.inverted{indices.swap(1,2);}
            mask517.push(&mut triangles,Triangle {
                xyz: indices.map(|j| terrain.vertices[j]),
                uv: indices.map(|j| [local(j % w, ox), local(j / w, oy)]),
                material: slot | 0x4000_0000,
            })?;
        }
    }
    report_line!("ZONES517 level={level} nodes={} clipped={} hidden={}",mask517.nodes.len(),mask517.cut,mask517.removed);
    drop(mask517);
    if front.is_none(){
        for (i,tile) in atlas.pixels.iter_mut().enumerate() {
            if atlas.textures.get(&i).is_some_and(|t|t.2)||atlas.surface57.get(&i).is_some_and(|p|p.0){pack_cutout54(tile);}else{pack_tile53d(tile);}
        }
        atlas.compact=true;
        report_line!("PACK53d terrain faces={} tiles={}",triangles.len(),atlas.pixels.len());
    }
    let valid = |t: &Triangle| {
        t.xyz
            .iter()
            .flatten()
            .all(|v| v.is_finite() && v.abs() < 1e6)
    };
    let initial = triangles.len();
    triangles.retain(valid);
    let collision_count = triangles.len();
    if vita && collision_count > 600000 {
        return Err(format!("Vita BSP and terrain exceed 600000 faces: {collision_count}").into());
    }
    if front.is_none(){fluids69(&loader,map,&mut objects,&mut atlas,&mut triangles)?;}
    let mut invalid_faces = initial - collision_count;
    let mut instances = Vec::new();
    let mut origins52 = Vec::new();
    let mut drawn = 0;
    // Short, per-scene LRU. Never share actor skins or transforms.
    let mut models518=std::collections::VecDeque::<(PackageId,usize,DisplayMesh518)>::new();
    let mut sizes518=0usize;
    let (mut hits518,mut input518,mut total518)=(0usize,0usize,0usize);
    let mut attempted = 0;
    for (i, e) in pkg.exports.iter().enumerate() {
        if !matches!(p2_script::class_name(pkg, e),"StaticMeshActor"|"UrineBucket") {
            continue;
        }
        attempted += 1;
        let Ok(Some(actor)) = read_mesh_actor(&mut objects, src, i) else {
            continue;
        };
        let Some((owner, index)) = loader.loaded_export(
            loader.id_of(actor.mesh_package).ok_or("unknown owner")?,
            actor.static_mesh,
        ) else {
            continue;
        };
        let mesh=if let Some(j)=models518.iter().position(|(id,k,_)|*id==owner&&*k==index) {
            hits518+=1;
            let (_,_,mesh)=models518.remove(j).unwrap();
            sizes518-=mesh.bytes518();
            mesh
        }else{
            let (mesh,used,total)=loader.package(owner).display_window518(index,read_display518)?;
            input518+=used;
            total518+=total;
            mesh
        };
        let materials=&mesh.materials;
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
                (actor.location + actor.rotation.rotate(scaled)).into()
            })
            .collect();
        let before = triangles.len();
        let obj = objects.read(src, i)?;
        // StaticMeshInstance contains baked lighting for this particular
        // placement. The USX is shared between placements, the colors are not.
        let mut light65=0u32;let mut corners75=None;
        if (front.is_none()||front==Some(1)) && actor.instance>0 && !obj.bool("bUnlit")
            && let Some(data)=loader.package(map).with_export30((actor.instance-1)as usize,p2_assets::read_static_mesh_instance)
            && !data.colors.is_empty() && data.colors.len()==positions.len()
            && data.lights.iter().any(|q|q.applied) {
            let mut sum=[0u64;3];
            for v in &data.colors{for k in 0..3{sum[k]+=v[k] as u64;}}
            if sum.iter().any(|&v|v>0){
                let rgb=sum.map(|c|((c as f32/(127.5*data.colors.len()as f32)).clamp(0.,1.).sqrt()*7.).round().max(1.)as u32);
                light65=(0x8000 | rgb[0] | (rgb[1]<<3) | (rgb[2]<<6))<<16;
                if front==Some(1){corners75=Some(data.colors);}
                #[cfg(not(target_os="vita"))]
                if actor.mesh_package.object_name(actor.static_mesh)==Some("zo_struct_beamandpipe"){println!("LIGHT65 {} {:?}",i,rgb);}
            }
        }
        for (slot, section) in mesh.sections.iter().enumerate() {
            let skin = true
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
            #[cfg(not(target_os="vita"))]
            if let Some((o,r))=skin && loader.package(o).package.object_name(r).is_some_and(|s|s.to_ascii_lowercase().contains("billboard")||s.eq_ignore_ascii_case("Carmageddon")){
                println!("POSTER63 obj={:?} slot={slot} material={:?}",pkg.object_name(i as i32+1),loader.package(o).package.object_name(r));
            }
            let mut mat = skin
                .map(|(o, r)| atlas.lookup(&mut objects,&loader, o, r))
                .unwrap_or(Material {
                    id: 0,
                    width: 0.,
                    height: 0.,
                });
            if mat.id == 0 {
                mat = atlas.lookup(&mut objects,&loader, owner, materials.get(slot).copied().unwrap_or(0));
            }
            if mat.id==u32::MAX{hidden59+=1;continue}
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
                if let Some(colors)=&corners75
                    && !atlas.lit65.contains(&(mat.id as usize)) && !atlas.surface57.contains_key(&(mat.id as usize)){
                    for j in indices{
                        let key=(mat.id&65535,positions[j].map(|x|(x*128.).round() as i32));
                        let c=colors[j];let y=(c[0] as f32*0.2126+c[1] as f32*0.7152+c[2] as f32*0.0722)/127.5;
                        let v=lighting75.entry(key).or_default();
                        v.0+=y.clamp(0.,1.).sqrt();v.1+=1;
                    }
                }
                push_face53d(&mut triangles,Triangle {
                    xyz: indices.map(|j| positions[j]),
                    uv: indices.map(|j| {
                        mesh.uv0.get(j)
                            .copied()
                            .unwrap_or([0.; 2])
                    }),
                    material: mat.id | if atlas.lit65.contains(&(mat.id as usize))||atlas.surface57.contains_key(&(mat.id as usize)) {0}else{light65},
                })?;
            }
        }
        let n=mesh.bytes518();
        if n<=128*1024 {
            while sizes518+n>384*1024 || models518.len()>=48 {
                if let Some((_,_,m))=models518.pop_front(){sizes518-=m.bytes518()}else{break}
            }
            if models518.try_reserve(1).is_ok(){
                models518.push_back((owner,index,mesh));
                sizes518+=n;
            }
        }
        if triangles.len() > before {
            drawn += 1;
            let d = actor.location - Vector::from(spawn);
            if front==Some(0){origins52.push(actor.location);}
            instances.push((d.x * d.x + d.y * d.y + d.z * d.z, before..triangles.len()));
        }
    }
    drop(models518);
    report_line!("MESH518 map={level} reused={hits518} read_bytes={input518} export_bytes={total518}");
    if let Some(theme)=front {
        if initial!=collision_count || drawn==0 || drawn!=attempted || triangles.len()>200000 || triangles.iter().any(|t|!valid(t)){return Err("invalid front mesh".into())}
        let menu:Vec<_>=triangles.iter().copied().collect();
        startup52(root,theme,&loader,map,&menu,&atlas,&instances,&origins52,&lighting75,out)?;
        return Ok(SceneStats{meshes:drawn,faces:triangles.len(),mapped,packages,textures:atlas.textures.len(),fallback:triangles.iter().filter(|t|t.material==0).count(),..Default::default()})
    }
    // Keep the entire world. Drop distant visual instances as units, never individual faces.
    report_line!("VIS59 map={level} hidden_surfaces_or_sections={hidden59}");
    let mut culled = 0;
    if vita && triangles.len() > 600000 {
        instances.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut keep = vec![true; triangles.len()];
        let mut count = triangles.len();
        for (_, range) in instances {
            if count <= 600000 {
                break;
            }
            count -= range.len();
            keep[range].fill(false);
            culled += 1;
        }
        let mut flags = keep.into_iter();
        triangles.retain(|_| flags.next().unwrap());
        drawn -= culled;
    }
    let before_clean = triangles.len();
    triangles.retain(valid);
    invalid_faces += before_clean - triangles.len();
    let mut fixed = 0;
    for t in triangles.iter_mut() {
        if t.uv
            .iter()
            .flatten()
            .any(|u| !u.is_finite() || u.abs() > 1e6)
        {
            t.uv = t.xyz.map(|p| [p[0] / 256., (p[1] + p[2]) / 256.]);
            fixed += 1;
        }
    }
    // Select detail by visible surface area and proximity, use no space for unused terrain source layers.
    drop(objects);
    drop(layouts);
    report_line!("PACK53d before sort faces={} tiles={} packed={}",triangles.len(),atlas.pixels.len(),atlas.pixels.iter().map(|t|t.capacity()).sum::<usize>());
    let mut scores = vec![0.0f32; atlas.pixels.len()];
    let mut used = vec![false; scores.len()];
    for t in triangles.iter() {
        let i = (t.material & 0xffff) as usize;
        used[i] = true;
        let [a, b, c] = t.xyz.map(Vector::from);
        let edge = |p: Vector| (p.x * p.x + p.y * p.y + p.z * p.z).sqrt();
        let area = edge(b - a) * edge(c - a);
        let distance = edge(a - Vector::from(spawn));
        scores[i] += area / (400. + distance);
    }
    let mut ids: Vec<usize> = (0..scores.len()).filter(|i| used[*i]).collect();
    ids.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]));
    let texture_count = ids.len();
    let mut remap = vec![0u32; scores.len()];
    for (n, &old) in ids.iter().enumerate() {
        remap[old] = n as u32;
    }
    let missing = triangles.iter().filter(|t| (t.material&0xffff) == 0).count();
    for t in triangles.iter_mut() {
        t.material = (t.material & 0xffff0000) | remap[(t.material&0xffff) as usize];
    }

    let nfaces = triangles.len();
    let media=allow_movies && attempted==0 && matches!(level.to_ascii_lowercase().as_str(),
        "pl-intro"|"moviestartup"|"movieintro"|"movieoutro"|"moviepigeons"|"startuplogo"|"awstartuplogo");
    if collision_count == 0 || (drawn == 0 && !media) || !ids.iter().any(|id| atlas.textures.contains_key(id)) {
        return Err(format!(
            "incomplete scene: solid={collision_count} meshes={drawn} source textures={}",
            ids.iter()
                .filter(|id| atlas.textures.contains_key(id))
                .count()
        )
        .into());
    }
    report_line!("PAGES600 map={level} external={} total={}",triangles.pages.iter().filter(|p|matches!(p,Page600::External{..})).count(),triangles.pages.len());
    let sort77=std::time::Instant::now();
    triangles.sort56(collision_count)?;
    report_line!("SORT77 map={level} n={nfaces} us={}",sort77.elapsed().as_micros());
    limit_groups517(&mut triangles,collision_count);
    let groups=triangles.groups56();
    report_line!("PAGES56 map={level} pages={} groups={groups} index_bytes={}",triangles.pages.len(),4*nfaces);
    if vita && (nfaces > 600000 || texture_count > MAX_TEXTURES || groups > 16384) {
        return Err(format!(
            "PVS6 renderer limits exceeded: faces={nfaces} textures={texture_count} groups={groups}"
        )
        .into());
    }
    let mut output = std::io::BufWriter::with_capacity(65536, out);
    let required515 = if vita {
        (nfaces * 60 + texture_count * 32768)
            .saturating_sub(46 * 1024 * 1024)
            .div_ceil(24576)
    } else {
        0
    };
    if required515 > texture_count {
        return Err("Vita geometry exceeds 46 MiB even at 64px".into());
    }
    let lite515=vita && atlas.light515>0;
    // Keep cutouts, alpha surfaces and terrain at their normal resolution.
    // Downshift small, low-score opaque materials after ranking the whole map.
    let use64=|rank:usize,old:usize|{
        if rank>=texture_count-required515{return true}
        lite515 && rank>=texture_count*3/5 &&
         atlas.textures.get(&old).is_some_and(|item|!item.2) &&
         !atlas.surface57.get(&old).is_some_and(|item|item.0||item.1)
    };
    let low=ids.iter().enumerate().filter(|(rank,old)|use64(*rank,**old)).count();
    report_line!("UTX515 map={level} compact={} unique_pixel_bytes={} low={low} total={texture_count}",atlas.light515,atlas.pixel_bytes515);
    output.write_all(if low == 0 { b"PVS6" } else { b"PVS7" })?;
    output.write_all(&(nfaces as u32).to_le_bytes())?;
    for x in spawn {
        output.write_all(&x.to_le_bytes())?;
    }
    for n in [collision_count, texture_count] {
        output.write_all(&(n as u32).to_le_bytes())?;
    }
    if let Some(target)=mesh_out {
        for t in triangles.iter_mut() {interleave53d(t);}
        *target=triangles;
    }else{
    for t in triangles.iter() {
        for j in 0..3 {
            for x in t.xyz[j].iter().chain(t.uv[j].iter()) {
                output.write_all(&x.to_le_bytes())?;
            }
        }
        output.write_all(&t.material.to_le_bytes())?;
    }
    }
    let mut free = if vita {
        (42usize * 1024 * 1024).saturating_sub(nfaces * 60).min(16*1024*1024).saturating_sub(texture_count*32768)
    } else {
        usize::MAX
    };
    // Exclude the old 256px upgrade allowance from this new budget.
    // The pair of budgets can never raise a game scene above 42 MiB.
    let mut spare85=if vita && front.is_none(){
        (42usize*1024*1024).saturating_sub(nfaces*60+texture_count*32768+free)
            .min(EXTRA85*98304)
    }else{0};
    let mut promoted85=0;
    let mut high = 0;
    let mut masks = 0;
    let mut rgb = Vec::with_capacity(131072);
    for (rank, old) in ids.into_iter().enumerate() {
        rgb.clear();
        let mut flags54=0u32;
        if let Some(&(alpha,env))=atlas.surface57.get(&old){
            flags54=(alpha as u32)|((env as u32)<<3);
        }
        if let Some(&(o, j, masked)) = atlas.textures.get(&old) {
            masks += masked as usize;
            if masked {
                let name=loader.package(o).package.object_name(j as i32+1).unwrap_or_default();
                flags54=kind54(name);
            }
            if !lite515 && free >= 98304 {
                let tex = texture500(&loader,o,j).ok_or("texture export read failed")?;
                let pal = tex.palette.and_then(|p| {
                    let (pid, index) = loader.loaded_export(o, p)?;
                    let src500=(&loader, pid);
                    src500.0.package(src500.1).with_export30(index,read_palette)
                });
                if let Some((w, h, pix)) =
                    texture_rgba(&tex, pal.as_deref()).filter(|(w, h, _)| *w >= 256 && *h >= 128)
                {
                    if masked{
                        write4444_54(&sample54(&pix,w as usize,h as usize,256),256,&mut rgb);
                    }else{
                    for y in 0..256 {
                        for x in 0..256 {
                            let mut sum = [0u32; 3];
                            let mut n = 0;
                            for yy in y * h / 256..((y + 1) * h / 256).max(y * h / 256 + 1) {
                                for xx in x * w / 256..((x + 1) * w / 256).max(x * w / 256 + 1) {
                                    let p = pix[(yy * w + xx) as usize];
                                    for c in 0..3 {
                                        sum[c] += p[c] as u32;
                                    }
                                    n += 1;
                                }
                            }
                            let p = sum.map(|v| (v / n) as u16);
                            rgb.extend(
                                (((p[0] >> 3) << 11) | ((p[1] >> 2) << 5) | (p[2] >> 3))
                                    .to_le_bytes(),
                            );
                        }
                    }
                    }
                    free -= 98304;
                    high += 1;
                }
            }
        }
        if let Some(selected)=ground85.remove(&old) && spare85>=98304 && rgb.is_empty() && !use64(rank,old) {
            debug_assert_eq!(selected.len(),131072);
            rgb=selected;
            spare85-=98304;
            promoted85+=1;
            high+=1;
        }
        let packed=std::mem::take(&mut atlas.pixels[old]);
        if packed.len()!=40960{return Err("invalid RGB565 tile".into())}
        if use64(rank,old) {rgb.extend_from_slice(&packed[32768..]);}
        else if rgb.is_empty(){rgb.extend_from_slice(&packed[..32768]);}
        drop(packed);
        output.write_all(
            &((flags54<<16)|match rgb.len() {
                8192 => 64u32,
                32768 => 128,
                131072 => 256,
                _ => unreachable!(),
            })
            .to_le_bytes(),
        )?;
        output.write_all(&rgb)?;
    }
    output.flush()?;
    report_line!("DETAIL85 map={level} ground256={promoted85} added_bytes={}",promoted85*98304);
    report_line!("ALPHA54 map={level} cutouts={masks} total={texture_count}");
    Ok(SceneStats {
        faces: nfaces,
        solid: collision_count,
        meshes: drawn,
        textures: texture_count,
        fallback: missing,
        groups,
        high,
        low,
        bytes: 28 + nfaces * 64 + texture_count * 32772 + high * 98304 - low * 24576,
        skipped: attempted - drawn - culled,
        culled,
        invalid_faces,
        fixed_uvs: fixed,
        unsupported_layers,
        masks,
        packages,
        mapped,
    })
}

// GPU-only landscape mesh. The collision system always sees the full original
// TerrainInfo. Full 4x4 blocks keep all 16 boundary vertices and one centre.
// Boundary and partially hidden blocks keep every source triangle and hole.
fn display_indices500(t: &Terrain, reduce: bool) -> Vec<[usize;3]> {
    if !reduce { return t.triangles(); }
    let (w,h)=(t.width,t.height);
    let mut out=Vec::with_capacity(w*h);
    for y in (0..h.saturating_sub(1)).step_by(4) {
        for x in (0..w.saturating_sub(1)).step_by(4) {
            let full=x+4<w && y+4<h && (y..y+4).all(|j|(x..x+4).all(|i|t.quad_visible(i,j)));
            if !full {
                for j in y..(y+4).min(h-1){
                    for i in x..(x+4).min(w-1){out.extend(t.quad_triangles(i,j));}
                }
                continue
            }
            let at=y*w+x;
            let centre=at+2*w+2;
            for k in 0..4{
                // Winding follows Terrain::quad_triangles (v00,v01,v11).
                out.push([centre,at+k*w,at+(k+1)*w]);
                out.push([centre,at+4*w+k,at+4*w+k+1]);
                out.push([centre,at+(k+1)*w+4,at+k*w+4]);
                out.push([centre,at+k+1,at+k]);
            }
        }
    }
    out
}
#[cfg(test)]
mod terrain500_qa {
    use super::*;
    #[test]
    fn edges_winding_and_holes(){
        let mut t=Terrain{width:7,height:6,heightmap:0,scale:Vector::new(1.,1.,1.),location:Vector::new(0.,0.,0.),vertices:Vec::new(),vertex_colors:Vec::new(),quad_visibility:Vec::new(),edge_turn:Vec::new(),layers:Vec::new(),sector_size:0,inverted:false,deco_layers:Vec::new()};
        let reduced=display_indices500(&t,true);
        assert_eq!(reduced.len(),16+2*(30-16));
        let mut area=0i32;
        for face in reduced{
            let [[ax,ay],[bx,by],[cx,cy]]=face.map(|v|[(v%7) as i32,(v/7) as i32]);
            let double=(bx-ax)*(cy-ay)-(cx-ax)*(by-ay);
            assert!(double<0);
            area-=double;
        }
        assert_eq!(area,60);
        t.quad_visibility=vec![-1,-1];
        t.quad_visibility[0]&=!(1<<8);
        let mut expected=t.triangles();expected.sort();
        let mut partial=display_indices500(&t,true);partial.sort();
        assert_eq!(partial,expected);
    }
}


// An export reader keeps the native file offset for pointers in mip records.
// Parse properties against an ephemeral package table. Never retain a byte
// window in the VM or hold a mutable package reference across nested loads.
fn texture500(loader:&Loader,id:PackageId,index:usize)->Option<Texture>{
    let p=loader.package(id);
    if !p.motion30(){
        return read_texture(&mut Objects::new(loader),source(loader,id),index).ok()
    }
    p.with_export30(index,|pkg,bytes,e|{
        p2_assets::read_texture_window64(&mut Objects::new(loader),Source{package:pkg,data:bytes},bytes,e)
    })
}

pub fn menu52(root:&Path, theme:i32)->Result500<Vec<u8>> {
    if !(0..=2).contains(&theme){return Err("invalid menu theme".into())}
    crate::cache514::cached(root,&format!("menu-{theme}"),if theme==0{"matinee-complete74b-fog75"}else if theme==1{"matinee-aw75-vertex-fog"}else{"matinee-fog75"},26<<20,||menu_raw514(root,theme))
}
fn menu_raw514(root:&Path, theme:i32)->Result500<Vec<u8>> {
    let mut out=Vec::new();
    let level=if theme==1{"AWstartup"}else{"Startup"};
    let result=build500(root,theme==2,level,true,&mut out,false,Some(theme),None);
    #[cfg(not(target_os="vita"))]
    eprintln!("startup {theme} {result:?} bytes={}",out.len());
    result?;
    Ok(out)
}

// Read the retail Matinee chain, including the zero-time setup actions.
// No export numbers are shared between the three startup maps.
fn startup52(root:&Path,theme:i32,l:&Loader,map:PackageId,tris:&[Triangle],atlas:&Atlas,
    _groups:&[(f32,std::ops::Range<usize>)],_origins:&[Vector],lighting75:&std::collections::HashMap<(u32,[i32;3]),(f32,u32)>,out:&mut dyn Write)->Result500<()>{
 use p2_package::{ObjectData,Reader,TagValue as T};
 let src=source(l,map);
 let p=src.package;
 let export=|r:i32|->Result500<usize>{
    if r<1 || r as usize>p.exports.len(){return Err(format!("invalid scene reference {r}").into())}
    Ok(r as usize-1)
 };
 let obj=|r|->Result500<ObjectData>{Ok(p.read_object(src.data,&p.exports[export(r)?])?)};
 let refs=|a:&ObjectData,key:&str|->Result500<Vec<i32>>{
    let Some(T::Other{kind:9,data})=a.property(p,key) else{return Ok(vec![])};
    let mut r=Reader::new(data);let n=r.count()?;
    if n>128{return Err("scene array too large".into())}
    let mut v=vec![];for _ in 0..n{v.push(r.compact()?)} Ok(v)
 };
 let num=|a:&ObjectData,k:&str,d:f32|match a.property(p,k){Some(T::Float(x)) if x.is_finite()=>*x,_=>d};
 let name=|a:&ObjectData,k:&str|match a.property(p,k){Some(T::Name(i))=>p.name(*i).to_ascii_lowercase(),_=>String::new()};
 let link=|a:&ObjectData,k:&str|match a.property(p,k){Some(T::Object(i))=>*i,_=>0};
 let zero=Vector::new(0.,0.,0.);
 let ctrl=|a:&ObjectData,k:&str|match a.property(p,k){
    Some(T::Struct{data,..}) if data.len()==12=>{
       let v=|i:usize|f32::from_le_bytes(data[i..i+4].try_into().unwrap());
       Vector::new(v(0),v(4),v(8))
    },_=>zero
 };
 let mut managers=HashMap::new();
 let mut targets=HashMap::new();
 for (i,e) in p.exports.iter().enumerate(){
    if p.object_name(e.class_index)==Some("LookTarget"){
       targets.insert(name(&obj(i as i32+1)?,"Tag"),read_actor_location(&mut Objects::new(l),src,i)?);
    }
 }
 for (i,e) in p.exports.iter().enumerate(){
    if p.object_name(e.class_index)==Some("SceneManager"){
       let m=obj(i as i32+1)?;managers.insert(name(&m,"Tag"),m);
    }
 }
 let mut tag="startfirsttime".to_string();
 let mut time=0f32;let mut repeat=None;
 let mut tracks=Vec::new();let mut fx=Vec::new();let mut images=vec![];
 let mut look=None;let mut objects=Objects::new(l);
 for _ in 0..10{
    let scene=managers.get(&tag).ok_or_else(||format!("scene {tag} missing"))?;
    let looping=matches!(scene.property(p,"bLooping"),Some(T::Bool(true)));
    if looping {repeat=Some(time)}
    let mut prev=None;
    for id in refs(scene,"Actions")?{
       let a=obj(id)?;
       let point=export(link(&a,"IntPoint"))?;
       let loc=read_actor_location(&mut objects,src,point)?;
       let dt=num(&a,"Duration",0.);
       if !(0.0..=180.).contains(&dt)||!loc.size().is_finite(){return Err("invalid camera point".into())}
       let mut delay=0.;let mut ease=0.;
       for sid in refs(&a,"SubActions")?{
          let sub=obj(sid)?;
          let start=time+num(&sub,"Delay",0.);
          let length=num(&sub,"Duration",0.);
          match p.object_name(p.exports[export(sid)?].class_index).unwrap_or_default(){
            "SubActionOrientation"=>{
                if let Some(T::Struct{data,..})=sub.property(p,"CamOrientation"){
                    let fields=p.read_properties(&mut Reader::new(data))?;
                    let mut target=None;let mut orient=0;
                    for v in fields {
                        match v.value{
                            T::Byte(t) if p.name(v.name).eq_ignore_ascii_case("CamOrientation")=>orient=t,
                            T::Name(i) if p.name(v.name).eq_ignore_ascii_case("LookAtTag")=>target=targets.get(&p.name(i).to_ascii_lowercase()).copied(),
                            T::Object(n) if n>0 && p.object_name(p.exports[export(n)?].class_index)==Some("LookTarget")=>{
                                target=Some(read_actor_location(&mut objects,src,export(n)?)?);
                            },
                            T::Float(t) if p.name(v.name).eq_ignore_ascii_case("EaseInTime")=>ease=t,
                            _=>()
                        }
                    }
                    look=if orient==1 {target}else{None};delay=start-time;
                }
            },
            "SubActionTitle"=>{
                let cam=obj(link(&sub,"CameraEffect"))?;
                let size=num(&cam,"OverlaySizeFactor",1.);
                if size<0.01 || length<=0. {continue}
                let reference=link(&cam,"OverlayMaterial");
                let image=l.loaded_export(map,reference).ok_or("missing logo import")?;
                let i=images.iter().position(|v|*v==image).unwrap_or_else(||{images.push(image);images.len()-1});
                fx.push([start,length,2.+i as f32,size,num(&sub,"FadeInTimePercent",0.2),num(&sub,"FadeOutTimePercent",0.2)]);
            },
            "SubActionFade" if length>0.=>{
                let mode=if matches!(sub.property(p,"bFadeOut"),Some(T::Bool(false))){0.}else{1.};
                fx.push([start,length,mode,0.,0.,0.]);
            },_=>()
          }
       }
       let target=match look{Some(t)=>t,None=>loc+read_actor_rotation(&mut objects,src,point)?.vector()*512.};
       let (from,t0,handle)=prev.unwrap_or((loc,target,zero));
       if dt>0. {
           let (c1,c2)=if matches!(a.property(p,"PathStyle"),Some(T::Byte(1))){
                (from+handle,loc+ctrl(&a,"EndControlPoint"))
           }else{(from.lerp(loc,1./3.),from.lerp(loc,2./3.))};
           tracks.push(([from,c1,c2,loc,t0,target],[dt,delay,ease]));
           time+=dt;
       }
       prev=Some((loc,target,ctrl(&a,"StartControlPoint")));
    }
    if looping{break}
    tag=name(scene,"NextSceneTag");
 }
 let start=repeat.ok_or("no repeating Matinee")?;
 if !(start>0. && time>start) || tracks.len()>64 || fx.len()>64 || images.len()!=2{return Err("invalid startup timeline".into())}
 let logo=match theme{1=>("AW_ProductName","ProductLogo"),2=>("PL_Product","PL_title"),_=>("p2Misc","postal2underlined")};
 let named=|package:&str,name:&str|->Result500<(PackageId,usize)>{
    let id=l.loaded_id(package).ok_or_else(||format!("no package {package}"))?;
    let p=&l.package(id).package;
    let i=p.exports.iter().position(|e|p.name(e.object_name).eq_ignore_ascii_case(name)&&p2_script::class_name(p,e)=="Texture").ok_or_else(||format!("no texture {name}"))?;
    Ok((id,i))
 };
 images.push(if theme==1{
    named(logo.0,"ProductMenu").or_else(|_|named(logo.0,logo.1))?
 }else if theme==0{
    named("RWSProductTex","Postal2Complete_durp").or_else(|_|named(logo.0,logo.1))?
 }else{named(logo.0,logo.1)?});
 if theme==0{images.push(named("p2Misc","flames")?);}
 if theme==2{images.push(named("PL-Startup","MenuSky_Back")?);}
 // Retail Startup has one warm additive sprite system. Keep its texture,
 // ranges, position and endpoint curves with the Matinee scene.
 let mut smoke518=None;
 if theme==0 {
  'emitters: for (i,e) in p.exports.iter().enumerate(){
   if p.object_name(e.class_index)!=Some("Emitter"){continue}
   let pos=read_actor_location(&mut objects,src,i)?;
   for index in refs(&obj(i as i32+1)?,"Emitters")? {
    let sprite=obj(index)?;
    if !matches!(sprite.property(p,"DrawStyle"),Some(T::Byte(6))){continue}
    let Some(tex)=l.loaded_export(map,link(&sprite,"Texture")) else{continue};
    let scalar=|k,axis:&str,field:&str|->Option<f32>{
     let T::Struct{data,..}=sprite.property(p,k)? else{return None};
     let mut fields=p.read_properties(&mut Reader::new(data)).ok()?;
     if !axis.is_empty(){
      let T::Struct{data,..}=&fields.iter().find(|f|p.name(f.name)==axis)?.value else{return None};
      fields=p.read_properties(&mut Reader::new(data)).ok()?;
     }
     match fields.iter().find(|f|p.name(f.name)==field)?.value{T::Float(f) if f.is_finite()=>Some(f),_=>None}
    };
    let curve=|k|->Option<([f32;3],[f32;3])>{
     let T::Other{kind:9,data}=sprite.property(p,k)? else{return None};
     let mut rd=Reader::new(data);
     let n=rd.count().ok()?;
     if !(2..=32).contains(&n){return None}
     let mut points=[[0.;3];2];
     for j in 0..n{
      let fields=p.read_properties(&mut rd).ok()?;
      if j!=0 && j+1<n{continue}
      let v=&fields.iter().find(|f|match &f.value{
        T::Struct{data,..}=>data.len()==4,T::Float(_)=>p.name(f.name)!="RelativeTime",_=>false
      })?.value;
      points[usize::from(j!=0)]=match v{
        T::Struct{data,..}=>[data[2] as f32/255.,data[1] as f32/255.,data[0] as f32/255.],
        T::Float(n) if n.is_finite()=>[*n;3],_=>return None,
      };
     }
     Some((points[0],points[1]))
    };
    let int=|k|match sprite.property(p,k){Some(T::Int(x))=>*x as f32,_=>1.};
    let (a,b)=curve("ColorScale").unwrap_or(([1.;3],[1.;3]));
    let (s,t)=curve("SizeScale").unwrap_or(([1.;3],[1.;3]));
    let fade=num(&sprite,"FadeOutStartTime",0.);
    let params=[
     pos.x,pos.y,pos.z,int("MaxParticles"),int("TextureVSubdivisions"),
     num(&sprite,"FadeInEndTime",0.),fade,scalar("LifetimeRange","","Max").unwrap_or(fade+1.),
     scalar("SphereRadiusRange","","Max").unwrap_or(0.),
     scalar("StartSizeRange","X","Min").unwrap_or(1.),scalar("StartSizeRange","X","Max").unwrap_or(1.),
     scalar("SpinsPerSecondRange","X","Max").unwrap_or(0.),scalar("StartSpinRange","X","Max").unwrap_or(0.),
     scalar("StartVelocityRange","Z","Min").unwrap_or(0.),scalar("StartVelocityRange","Z","Max").unwrap_or(0.),
     scalar("StartVelocityRadialRange","","Min").unwrap_or(0.),scalar("StartVelocityRadialRange","","Max").unwrap_or(0.),
     a[0],a[1],a[2],b[0],b[1],b[2],s[0],t[0],
     if matches!(sprite.property(p,"BlendBetweenSubdivisions"),Some(T::Bool(true))){1.}else{0.}];
    if !params.iter().all(|n|n.is_finite())||!(1.0..=48.).contains(&params[3])||!(1.0..=16.).contains(&params[4]){continue}
    report_line!("SPRITE518 texture={:?} params={params:?}",p.object_name(link(&sprite,"Texture")));
    images.push(tex);smoke518=Some(params);break 'emitters;
   }
  }
 }

 let mut lamps=Vec::new();let mut fires:Vec<[f32;12]>=Vec::new();
 if theme==1{
    let mut fire=None;
    for (i,e) in p.exports.iter().enumerate(){
        match p.object_name(e.class_index){
         Some("Light"|"Spotlight")=>{
            let light=objects.read(src,i)?;
            if light.bool("bSpecialLit")||light.bool("bDeleteMe")||light.byte("LightType")==0{continue}
            let radius=light.float("LightRadius").max(light.byte("LightRadius") as f32)*25.;
            let brightness=light.float("LightBrightness").max(light.byte("LightBrightness") as f32)/255.;
            let h=light.byte("LightHue") as f32*6./256.;
            let sat=1.-light.byte("LightSaturation") as f32/255.;
            let col=[0.,4.,2.].map(|s|{let v=(h+s)%6.;1.-sat*(2.-(v-3.).abs()).clamp(0.,1.)});
            if radius>0. && brightness>0. && lamps.len()<64{
                lamps.push((Vector::from(light.vector("Location")),radius,brightness,col));
            }
         },
         Some("Emitter")=>{
            let pos=read_actor_location(&mut objects,src,i)?;
            for id in refs(&obj(i as i32+1)?,"Emitters")?{
                let sprite=obj(id)?;
                let reference=link(&sprite,"Texture");
                if p.object_name(reference)!=Some("firegroup_intro")||fires.len()>=16{continue}
                let Some(texture)=l.loaded_export(map,reference)else{continue};
                fire=Some(texture);
                let integer=|k|match sprite.property(p,k){Some(T::Int(x))=>*x as f32,_=>1.};
                let range=|key,axis:&str,field:&str|->Option<f32>{
                   let T::Struct{data,..}=sprite.property(p,key)? else{return None};
                   let vec=p.read_properties(&mut Reader::new(data)).ok()?;
                   let T::Struct{data,..}=&vec.iter().find(|f|p.name(f.name)==axis)?.value else{return None};
                   let pair=p.read_properties(&mut Reader::new(data)).ok()?;
                   if let T::Float(value)=pair.iter().find(|f|p.name(f.name)==field)?.value{Some(value)}else{None}
                };
                fires.push([pos.x,pos.y,pos.z,integer("MaxParticles"),integer("TextureVSubdivisions"),
                  num(&sprite,"FadeInEndTime",0.),num(&sprite,"FadeOutStartTime",0.),
                  range("StartLocationRange","X","Max").unwrap_or(0.),
                  range("StartLocationRange","Y","Max").unwrap_or(0.),
                  range("StartSizeRange","X","Min").unwrap_or(1.),
                  range("StartSizeRange","X","Max").unwrap_or(1.),
                  range("StartVelocityRange","Z","Max").unwrap_or(0.)]);
            }
         },_=>()
        }
    }
    if let Some(texture)=fire{images.push(texture);}
    report_line!("FIRE513 actors={} params={:?}",fires.len(),fires.first());
 }
 if theme==2{
    for e in &p.exports{
        if p.object_name(e.class_index)!=Some("CameraOverlay"){continue}
        let cam=p.read_object(src.data,e)?;
        let Some((id,i))=l.loaded_export(map,link(&cam,"OverlayMaterial")) else{continue};
        let mat=source(l,id);
        let shader=mat.package.read_object(mat.data,&mat.package.exports[i])?;
        if let Some(T::Object(tex))=shader.property(mat.package,"Diffuse")
            && let Some(diffuse)=l.loaded_export(id,*tex) {
            images.push(diffuse);break
        }
    }
 }
 let (shade,tint)=if theme==1{shading513(tris,&lamps)}else{(vec![3;tris.len()],[1.;3])};
 // Interpolate at shared corners instead of painting a shadow per triangle.
 // Material is part of the key, so e.g. window frames never dim the glass.
 let key75=|t:&Triangle,i:usize|(t.material&0xffff,t.xyz[i].map(|x|(x*128.).round() as i32));
 let mut values75=std::collections::HashMap::<(u32,[i32;3]),(f32,f32)>::new();
 if theme==1{
    for (n,t) in tris.iter().enumerate(){
        let [a,b,c]=t.xyz.map(Vector::from);
        let w=(b-a).cross(c-a).size().sqrt().clamp(0.01,32.);
        let y=[0.16,0.48,0.76,1.][shade[n] as usize];
        for i in 0..3{
            let value=values75.entry(key75(t,i)).or_default();
            value.0+=w*y;value.1+=w;
        }
    }
 }
 if theme==1{report_line!("ROOM75 aw original_vertices={} total_vertices={}",lighting75.len(),values75.len());}
 let mut batches=std::collections::BTreeMap::new();
 for (i,t) in tris.iter().enumerate(){
    let slot=t.material&0xffff;
    if slot!=0{batches.entry((slot,if theme==1{3}else{shade[i]})).or_insert_with(Vec::new).push(t);}
 }


 let vertices=batches.values().map(|b|b.len()*3).sum::<usize>();
 if vertices==0 || vertices>600000 || batches.len()>256{return Err("startup geometry bounds".into())}
 let word=|out:&mut dyn Write,n:u32|out.write_all(&n.to_le_bytes());
 for n in [0x512ace,tracks.len() as u32,fx.len() as u32,images.len() as u32,batches.len() as u32,vertices as u32,start.to_bits(),time.to_bits()]{word(out,n)?;}
 out.write_all(&labels512(root)?)?;
 out.write_all(&russian513(root))?;
 // All three original startup maps have one playable ZoneInfo. Ignore
 // SkyZoneInfo, which has its own camera. No name-based colour overrides.
 let mut menu_fog75=[0u32;3];
 for (i,e) in p.exports.iter().enumerate(){
    if p.object_name(e.class_index)!=Some("ZoneInfo"){continue}
    let z=obj(i as i32+1)?;
    if !matches!(z.property(p,"bDistanceFog"),Some(T::Bool(true))){continue}
    let start=num(&z,"DistanceFogStart",3000.);
    let end=num(&z,"DistanceFogEnd",8000.);
    let rgb=match z.property(p,"DistanceFogColor"){
       Some(T::Struct{data,..}) if data.len()==4=>u32::from_le_bytes([data[2],data[1],data[0],0]),
       _=>0x808080,
    };
    if end>start && end>0. {
        menu_fog75=[start.to_bits(),end.to_bits(),rgb];
        report_line!("FOG75 startup theme={theme} zone={} range={start}..{end} abgr={rgb:06x}",i+1);
        break
    }
 }
 for field in menu_fog75{word(out,field)?;}
 for (points,timing) in tracks{
    for v in points{for x in [v.x,v.y,v.z]{word(out,x.to_bits())?;}}
    for x in timing{word(out,x.to_bits())?;}
 }
 for effect in fx{for x in effect{word(out,x.to_bits())?;}}
 for (slot,(id,i)) in images.into_iter().enumerate(){
    let (w,h,pixels)=crate::ui500::pixels(l,id,i)?;
    if w==0 || h==0 || w>2048 || h>2048{return Err("logo size".into())}
    word(out,w)?;word(out,h)?;
    // Filter subpixel noise before reducing the diffuse map for the handheld.
    let mut pixels=pixels;
    if theme==1 && slot==3 {
        // The imported fire sprites contain emission on black. Convert for the
        // SRC_ALPHA blend pass so the translucent edges are not darkened twice.
        for px in &mut pixels{
            let alpha=u32::from(px[3]).max(64);
            for c in &mut px[..3]{*c=((u32::from(*c)*255+alpha/2)/alpha).min(255) as u8;}
        }
    }
    if theme==0&&slot==3{
        // Separable 1-2-1 with wrapped edges. Work in place without
        // allocating a second copy of this image on the handheld.
        for (outer,inner,span,stride) in [(h,w,w,1),(w,h,1,w)]{
            for j in 0..outer{
                let at=|i:u32|(j*span+i*stride) as usize;
                let first=pixels[at(0)];
                let mut last=pixels[at(inner-1)];
                for i in 0..inner{
                    let cur=pixels[at(i)];
                    let next=if i+1==inner{first}else{pixels[at(i+1)]};
                    for k in 0..3{pixels[at(i)][k]=((last[k] as u32+2*cur[k] as u32+next[k] as u32+2)/4) as u8;}
                    last=cur;
                }
            }
        }
        for c in &mut pixels{
            let [r,g,b,_]=c.map(u32::from);
            let y=(54*r+183*g+19*b+128)>>8;
            for x in &mut c[..3]{*x=((3*(*x as u32)+2*y+3)/6) as u8;}
        }
    }
    out.write_all(pixels.as_flattened())?;
 }
 if let Some(params)=smoke518{for f in params{word(out,f.to_bits())?;}}
 word(out,fires.len() as u32)?;
 for fire in fires{for v in fire{word(out,v.to_bits())?;}}
 for ((material,shade),faces) in batches{
    let skin518=atlas.textures.get(&(material as usize)).and_then(|&(pkg,ix,_)|{
        let p=&l.package(pkg).package; p.exports.get(ix).map(|e|p.name(e.object_name))
    }).unwrap_or("");
    #[cfg(not(target_os="vita"))]
    if theme==0{eprintln!("CLASSIC518 {skin518} tris={}",faces.len());}
    let backdrop=theme==0&&skin518.eq_ignore_ascii_case("flames");
    word(out,(faces.len() as u32*3)|if backdrop{1<<31}else{0})?;
    if backdrop{
        // No second copy of this texture. The reader binds the shared image.
    }else if theme==1{
        let mut pixels=atlas.pixels[material as usize].clone();
        let exposure=[0.16,0.48,0.76,1.][shade as usize];
        for pix in pixels.chunks_exact_mut(4){
            for k in 0..3{pix[k]=(pix[k] as f32*exposure*tint[k]) as u8;}
        }
        out.write_all(&pixels)?;
    }else{out.write_all(&atlas.pixels[material as usize])?;}
    for t in &faces{for i in 0..3{
        for v in t.xyz[i].into_iter().chain(t.uv[i]){word(out,v.to_bits())?;}
    }}
    if theme==1{
        let mut light=Vec::with_capacity(faces.len()*3);
        for t in faces{for i in 0..3{
            let key=key75(t,i);
            let (total,weight)=lighting75.get(&key).map(|&(s,n)|(s,n as f32)).unwrap_or(values75[&key]);
            light.push(((1.-total/weight).clamp(0.,1.)*255.).round() as u8);
        }}
        out.write_all(&light)?;
    }
 }
 Ok(())
}


fn labels512(root:&Path)->Result500<[u8;320]>{
 use p2_package::{Package,Reader,TagValue};
 let b=std::fs::read(root.join("System/Shell.u"))?;
 let p=Package::parse(&b)?;
 let keys=["NewGameText","LoadGameText","LaunchPLText","OptionsText","ExitGameText"];
 let mut data=[0u8;320];
 for (i,e) in p.exports.iter().enumerate(){
    if e.class_index!=0 || !matches!(p.name(e.object_name),"MenuMain"|"ShellMenuCW"){continue}
    let Some(p2_script::ScriptObject::Class(c))=p2_script::read_export(&p,&b,i)? else{continue};
    let mut r=Reader::new(&b);r.seek(c.defaults_offset)?;
    for prop in p.read_properties(&mut r)?{
        if let TagValue::Str(v)=prop.value && v.len()<64 && let Some(n)=keys.iter().position(|k|k.eq_ignore_ascii_case(p.name(prop.name))){
            data[64*n..64*n+v.len()].copy_from_slice(v.as_bytes());
        }
    }
 }
 Ok(data)
}

// Decode aligned stripes from mip zero. The game uses its original dimensions
// for UVs. DXT block rows must not be split even when a box spans two stripes.
fn tile512(texture:&Texture,pal:Option<&[[u8;4]]>,cut:bool,mask:bool)->Option<(u32,u32,Vec<u8>)>{
    let logical=texture.mips.first()?;
    let mip=texture.mips.iter().find(|m|!m.data.is_empty())?;
    if !(1..=8192).contains(&logical.width)||!(1..=8192).contains(&logical.height){return None}
    let (w,h)=(mip.width,mip.height);
    if w==0 || h==0 || w>8192 || h>8192 {return None}
    let fmt=texture.format;
    if fmt.mip_bytes(w,h)>mip.data.len(){return None}
    let table=pal.map(|p|std::array::from_fn(|i|if i==0 && texture.masked{[0;4]}else{p.get(i).copied().unwrap_or_default()}));
    let mut tile=Vec::with_capacity(TEXTURE_BYTES);
    let mut stripe=Vec::new();
    let (mut base,mut end)=(0,0);
    for y in 0..TEXTURE_SIDE {
        let top=y*h/TEXTURE_SIDE;
        let bottom=((y+1)*h/TEXTURE_SIDE).max(top+1);
        if bottom>end {
            base=top&!3;
            end=((bottom+3)&!3).max(base+16).min(h);
            let data=mip.data.get(fmt.mip_bytes(w,base)..fmt.mip_bytes(w,end))?;
            stripe=p2_assets::rgba_pixels(fmt,w,end-base,data,table.as_ref())?.2;
        }
        for x in 0..TEXTURE_SIDE{
            let left=x*w/TEXTURE_SIDE;
            let right=((x+1)*w/TEXTURE_SIDE).max(left+1);
            let n=(bottom-top)*(right-left);
            let (mut rgb,mut alpha)=([0u32;3],0u32);
            for row in top-base..bottom-base {
                for px in &stripe[(row*w+left) as usize..(row*w+right) as usize]{
                    let a=px[3] as u32;
                    alpha+=a;
                    for k in 0..3{rgb[k]+=px[k] as u32 * if cut{a}else{1};}
                }
            }
            if cut {
                tile.extend(rgb.map(|v| ((v+alpha/2)/alpha.max(1)) as u8));
                tile.push(((alpha+n/2)/n) as u8);
            } else {
                tile.extend(rgb.map(|v| (v/n) as u8));
                tile.push(if mask{(alpha/n) as u8}else{255});
            }
        }
    }
    // BSP polygons use texel coordinates from the full-size material.
    Some((logical.width,logical.height,tile))
}

fn russian513(root:&Path)->[u8;320]{
 let mut data=[0u8;320];
 let Ok(raw)=std::fs::read(root.join("System/Shell.int")) else{return data};
 let text=if raw.starts_with(&[255,254]){
    String::from_utf16_lossy(&raw[2..].chunks_exact(2).map(|p|u16::from_le_bytes([p[0],p[1]])).collect::<Vec<_>>())
 }else{String::from_utf8_lossy(&raw).into_owned()};
 let mut active=false;
 for line in text.lines().map(str::trim){
    if line.starts_with('['){active=matches!(line,"[MenuMain]"|"[ShellMenuCW]");continue}
    if !active{continue}
    let Some((k,v))=line.split_once('=') else{continue};
    let v=v.trim().trim_matches('"');
    if let Some(i)=["NewGameText","LoadGameText","LaunchPLText","OptionsText","ExitGameText"].iter().position(|key|k.trim().eq_ignore_ascii_case(key))
        && v.len()<64 && v.chars().any(|c|('А'..='я').contains(&c)) {
        data[i*64..i*64+64].fill(0);
        data[i*64..i*64+v.len()].copy_from_slice(v.as_bytes());
    }
 }
 data
}

// Static startup scene. Trace to the strongest local light once at load.
// Use a small set of lighting levels per material to stay within the GXM budget.
struct Node513 { lo:[f32;3],hi:[f32;3],first:usize,last:usize,left:usize,right:usize }
fn tree513(tris:&[Triangle],ids:&mut[usize],first:usize,nodes:&mut Vec<Node513>)->usize{
    let (mut lo,mut hi)=([f32::INFINITY;3],[f32::NEG_INFINITY;3]);
    for &i in ids.iter(){for v in tris[i].xyz{for k in 0..3{lo[k]=lo[k].min(v[k]);hi[k]=hi[k].max(v[k]);}}}
    let id=nodes.len();
    nodes.push(Node513{lo,hi,first,last:first+ids.len(),left:0,right:0});
    if ids.len()>8{
        let k=(0..3).max_by(|&a,&b|(hi[a]-lo[a]).total_cmp(&(hi[b]-lo[b]))).unwrap();
        let mid=ids.len()/2;
        let key=|i:usize|tris[i].xyz.iter().map(|p|p[k]).sum::<f32>();
        ids.select_nth_unstable_by(mid,|&a,&b|key(a).total_cmp(&key(b)));
        let (a,b)=ids.split_at_mut(mid);
        nodes[id].left=tree513(tris,a,first,nodes);
        nodes[id].right=tree513(tris,b,first+mid,nodes);
    }
    id
}
fn blocked513(tris:&[Triangle],ids:&[usize],nodes:&[Node513],i:usize,skip:usize,eye:Vector,ray:Vector,inv:[f32;3])->bool{
    let n=&nodes[i];
    let (mut a,mut b)=(1.0f32,ray.size()-1.);
    let dir=ray/ray.size().max(0.01);
    let pos=[eye.x,eye.y,eye.z];
    for k in 0..3{
        let x=(n.lo[k]-pos[k])*inv[k];let y=(n.hi[k]-pos[k])*inv[k];
        a=a.max(x.min(y));b=b.min(x.max(y));if a>b{return false}
    }
    if n.left!=0{return blocked513(tris,ids,nodes,n.left,skip,eye,ray,inv)||blocked513(tris,ids,nodes,n.right,skip,eye,ray,inv)}
    for &j in &ids[n.first..n.last]{
        if skip==j{continue}
        let [v,q,r]=tris[j].xyz.map(Vector::from);
        let e=q-v;let f=r-v;
        let h=dir.cross(f);let det=e.dot(h);
        if det.abs()<0.0001{continue}
        let s=eye-v;let u=s.dot(h)/det;
        if !(0.0..=1.0).contains(&u){continue}
        let m=s.cross(e);let w=dir.dot(m)/det;
        if w<0. || w+u>1.{continue}
        let t=f.dot(m)/det;
        if t>1. && t<ray.size()-1.{return true}
    }
    false
}
fn shading513(tris:&[Triangle],lights:&[(Vector,f32,f32,[f32;3])])->(Vec<u8>,[f32;3]){
    let mut ids:Vec<usize>=(0..tris.len()).collect();
    let mut nodes=Vec::new();tree513(tris,&mut ids,0,&mut nodes);
    let mut shade=Vec::with_capacity(tris.len());
    let mut shadowed=0;
    let mut tint=[0.;3];let mut power=0.;
    for &(_,_,w,col) in lights{power+=w;for k in 0..3{tint[k]+=col[k]*w;}}
    tint=if power<=0.{[1.;3]}else{tint.map(|x|x/power)};
    let mut baked75=0;
    for (i,t) in tris.iter().enumerate(){
        let [a,b,c]=t.xyz.map(Vector::from);
        let lm=t.material>>16;
        if lm&0x8000!=0 {
            let y=3*(lm&7)+6*((lm>>3)&7)+((lm>>6)&7);
            shade.push(((y*3+35)/70).min(3) as u8);
            baked75+=1;
            continue;
        }
        if power<=0.{shade.push(3);continue}
        let center=(a+b+c)*(1./3.);
        let normal=(b-a).cross(c-a);
        let mut strongest=0.;let mut target=center;
        for &(lamp,radius,intensity,_) in lights{
            let ray=lamp-center;let d=ray.size();
            if d>=radius||d<1.{continue}
            let incidence=normal.dot(ray).abs()/(normal.size()*d).max(0.001);
            let weight=intensity*incidence*(1.-d/radius);
            if weight>strongest{strongest=weight;target=lamp}
        }
        let ray=target-center;
        let dir=ray/ray.size().max(0.001);
        let inv=[dir.x,dir.y,dir.z].map(|x|if x.abs()<1e-8{1e8}else{1./x});
        let shadow=strongest>0.04 && blocked513(tris,&ids,&nodes,0,i,center,ray,inv);
        if shadow{shadowed+=1;}
        shade.push(if shadow{0}else{(strongest*6.).round().clamp(0.,3.) as u8});
    }
    let joined75=join_light75(tris,&mut shade);
    report_line!("ROOM75 aw faces={} baked={} removed_seams={}",tris.len(),baked75,joined75);
    report_line!("LIGHT513 emitters={} shadow_faces={} tint={tint:?}",lights.len(),shadowed);
    (shade,tint)
}

// Resolve the actual MaterialSwitch.Materials references, including Mike's
// named textures. Each switch has the same tile index as its live wall card.
pub(super) fn office64(root:&Path,atlas:&mut [u16],title:&mut [u32])->Result500<usize>{
    use p2_script::StoredValue;
    if atlas.len()!=1024*768 || title.len()!=256*128{return Err("bad office atlas".into())}
    let mut l=Loader::new(root,&["System/*.u".to_owned(),"Textures/*.utx".to_owned()])?;
    l.load("Core")?;
    l.load("Engine")?;
    let id=l.load("JW_textures")?;
    let src=source(&l,id);
    let mut objects=Objects::new(&l);
    let mut count=0;
    for (i,e) in src.package.exports.iter().enumerate(){
        let name=src.package.name(e.object_name);
        let Some(stem)=name.strip_suffix("_MatSwitch") else{continue};
        let index=if stem.eq_ignore_ascii_case("Mike"){22}else if let Some(n)=stem.strip_prefix("FP_").and_then(|s|s.parse::<usize>().ok()).filter(|n|(1..=22).contains(n)){n-1}else{continue};
        let obj=objects.read(src,i)?;
        let Some((owner,StoredValue::Array(a)))=obj.get("Materials",0) else{continue};
        for (page,entry) in a.iter().take(2).enumerate(){
            let StoredValue::Object(r)=entry else{continue};
            let Some((p,j))=l.id_of(owner).and_then(|p|l.loaded_export(p,*r)) else{continue};
            let Some(tex)=texture500(&l,p,j) else{continue};
            let pal=tex.palette.and_then(|r|{let (q,k)=l.loaded_export(p,r)?;l.package(q).with_export30(k,read_palette)});
            if index==22{
                // The two 4:1 Mike materials use the DXT5 alpha channel for
                // the lettering. Keep the actual aspect of the first PC mip.
                let Some((w,h,pix))=texture_rgba(&tex,pal.as_deref()) else{continue};
                let (w,h)=(w as usize,h as usize);
                if w==0 || h==0 || w>4096 || h>4096 || pix.len()!=w*h {continue}
                for y in 0..64{for x in 0..256{
                    title[page*16384+256*y+x]=u32::from_le_bytes(pix[(y*h/64)*w+x*w/256]);
                }}
                count+=1;
                continue;
            }
            let Some((_,_,rgba))=tile512(&tex,pal.as_deref(),false,false) else{continue};
            let t=index+24*page;
            for (row,line) in rgba.chunks_exact(128*4).enumerate(){
                let at=(128*(t/8)+row)*1024+(t%8)*128;
                for (d,c) in atlas[at..at+128].iter_mut().zip(line.chunks_exact(4)){
                    *d=((c[0] as u16>>3)<<11)|((c[1] as u16>>2)<<5)|(c[2] as u16>>3);
                }
            }
            count+=1;
        }
    }
    report_line!("RWS64 retail photo textures={count}/46");
    Ok(count)
}
#[cfg(target_os="vita")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn office_materials64(path:*const std::ffi::c_char,dst:*mut u16,sign:*mut u32)->i32{
    if path.is_null() || dst.is_null() || sign.is_null(){return 0}
    let Ok(s)=(unsafe{std::ffi::CStr::from_ptr(path)}).to_str() else{return 0};
    let a=unsafe{std::slice::from_raw_parts_mut(dst,1024*768)};
    a.fill(0);
    let title=unsafe{std::slice::from_raw_parts_mut(sign,256*128)};
    title.fill(0);
    office64(Path::new(s),a,title).unwrap_or_else(|e|{report_line!("RWS64 {e}");0}) as i32
}

// Reuse one game package directory per screen. Only copy decoded pixels to
// mapped GPU memory. The loader, palettes and window bytes die before draw.
#[repr(C)]
pub struct Image65 {
    pub path:[u8;96],pub width:u32,pub height:u32,pub stride:u32,pub rgba:*mut u8,
}
pub(super) fn artwork65(root:&Path,items:&mut[Image65])->Result500<usize>{
    let mut l=Loader::new(root,&["System/*.u".into(),"Textures/*.utx".into(),"Paradise Lost/Textures/*.utx".into(),"Paradise Lost/System/*.u".into()])?;
    l.graphics500=true;
    l.load("Core")?;l.load("Engine")?;
    let mut n=0;
    for dst in items{
        let name=std::str::from_utf8(dst.path.split(|&v|v==0).next().unwrap_or(&[])).unwrap_or("");
        let Some((package,leaf))=name.split_once('.')else{continue};
        if !package.bytes().all(|c|c.is_ascii_alphanumeric()||c==b'_'){continue}
        let (w,h,pitch)=(dst.width as usize,dst.height as usize,dst.stride as usize);
        if w==0||h==0||w>1024||h>1024||pitch<w*4||pitch>8192||dst.rgba.is_null(){continue}
        let Ok(id)=l.load(package) else{continue};
        let pkg=&l.package(id).package;
        let key=leaf.rsplit('.').next().unwrap_or("");
        let Some(idx)=l.loaded_export_by_path_of_class(name,"Texture").map(|(_,i)|i).or_else(||{
            let mut candidates=pkg.exports.iter().enumerate().filter(|(_,e)|pkg.name(e.object_name).eq_ignore_ascii_case(key)&&p2_script::class_name(pkg,e)=="Texture");
            let (idx,_)=candidates.next()?;
            candidates.next().is_none().then_some(idx)
        })else{report_line!("UI65 missing {name}");continue};
        let Some(tex)=texture500(&l,id,idx)else{continue};
        let pal=tex.palette.and_then(|r|{let (q,k)=l.loaded_export(id,r)?;l.package(q).with_export30(k,read_palette)});
        let Some((sw,sh,pix))=texture_rgba(&tex,pal.as_deref())else{continue};
        let (sw,sh)=(sw as usize,sh as usize);
        if sw==0||sh==0||sw>4096||sh>4096||pix.len()!=sw*sh{continue}
        let out=unsafe{std::slice::from_raw_parts_mut(dst.rgba,pitch*h)};
        for y in 0..h{
            let row=&mut out[pitch*y..pitch*y+w*4];
            let line=(y*sh/h)*sw;
            for x in 0..w{row[4*x..4*x+4].copy_from_slice(&pix[line+x*sw/w]);}
        }
        dst.width=sw as u32;dst.height=sh as u32;
        report_line!("UI65 {name} {sw}x{sh} -> {w}x{h}");
        n+=1;
    }
    Ok(n)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn retail_art65(path:*const std::ffi::c_char,p:*mut Image65,len:u32)->i32{
    if path.is_null()||p.is_null()||len>40{return 0}
    let Ok(root)=(unsafe{std::ffi::CStr::from_ptr(path)}).to_str()else{return 0};
    let jobs=unsafe{std::slice::from_raw_parts_mut(p,len as usize)};
    artwork65(Path::new(root),jobs).unwrap_or(0) as i32
}

// DT_FluidSurface takes its visible material from Skins[0]. The grid is a
// visual sheet, kept outside BSP collision and all portal clipping.
fn fluids69<'a>(loader:&'a Loader,map:PackageId,objects:&mut Objects<'a,Loader>,atlas:&mut Atlas,out:&mut Faces56)->Result500<()>{
    let src=source(loader,map);
    let pkg=src.package;
    for (i,e) in pkg.exports.iter().enumerate(){
        if !p2_script::class_name(pkg,e).eq_ignore_ascii_case("FluidSurfaceInfo"){continue}
        let Ok(o)=objects.read(src,i) else{continue};
        if o.bool("bHidden"){continue}
        let (nx,ny,step)=(o.int("FluidXSize"),o.int("FluidYSize"),o.float("FluidGridSpacing"));
        let skin=o.get("Skins",0).and_then(|(p,v)|{
            use p2_script::StoredValue as V;
            let v=if let V::Array(a)=v{a.first()?}else{v};
            if let V::Object(r)=v && *r!=0 {Some((loader.id_of(p)?,*r))}else{None}
        });
        let Some((id,r))=skin else{report_line!("FLUID69 missing skin actor={i}");continue};
        let mat=atlas.lookup(objects,loader,id,r);
        let loc=Vector::from(o.vector("Location"));
        let rot=p2_math::Rotator::from(o.rotator("Rotation"));
        let scale=Vector::from(o.vector("DrawScale3D"))*o.float("DrawScale");
        let (ut,vt,uo,vo)=(o.float("UTiles"),o.float("VTiles"),o.float("UOffset"),o.float("VOffset"));
        let hex=o.byte("FluidGridType")==1;
        report_line!("FLUID69 actor={i} name={:?} dims={nx}x{ny} step={step} hex={hex} skin={:?} tile={} pos={loc:?} scale={scale:?} uv={ut},{vt},{uo},{vo}",pkg.object_name((i+1) as i32),loader.package(id).package.object_name(r),mat.id);
        if mat.id==0||mat.id==u32::MAX||!(2..=4096).contains(&nx)||!(2..=4096).contains(&ny)||!(step>0. && step<=4096.){continue}
        // Retain every edge offset on hexagonal grids. Only subdivide
        // coplanar runs for the 512-unit visibility buckets.
        let (w,h)=(nx-1,ny-1);
        let sx=((512./(step*scale.x.abs())) as i32).clamp(1,w);
        let sy=if hex{1}else{((512./(step*scale.y.abs())) as i32).clamp(1,h)};
        let rows=(h+sy-1)/sy;
        let cols=(w+sx-1)/sx;
        if rows*cols>8192||out.len()+2*(rows*cols) as usize>600000{report_line!("FLUID69 excessive grid {i}");continue}
        let point=|x:i32,y:i32|{
            let dx=if hex && y&1==1{0.5}else{0.};
            let lx=x as f32+dx;
            let off=Vector::new((lx-w as f32*0.5)*step*scale.x,(y as f32-h as f32*0.5)*step*scale.y*if hex{0.8660254}else{1.},0.);
            let pos:[f32;3]=(loc+rot.rotate(off)).into();
            (pos,[uo+ut*lx/w as f32,vo+vt*y as f32/h as f32])
        };
        let begin=out.len();
        for row in 0..rows{
            let y=row*sy;let end=(y+sy).min(h);
            for col in 0..cols{
                let x=col*sx;let right=(x+sx).min(w);
                let corners=[point(x,y),point(right,y),point(right,end),point(x,end)];
                for tri in [[0usize,1,2],[0,2,3]]{
                    push_face53d(out,Triangle{xyz:tri.map(|k|corners[k].0),uv:tri.map(|k|corners[k].1),material:mat.id})?;
                }
            }
        }
        report_line!("FLUID69 drawn={i} faces={}",out.len()-begin);
    }
    Ok(())
}

// The immediate renderer has a single tint per material draw. Share a shade
// only across an actual edge on the same plane of the same surface. Never
// diffuse through one common vertex, onto the other side, or across a corner.
fn join_light75(tris:&[Triangle],shade:&mut [u8])->usize{
    fn root(p:&mut [usize],mut i:usize)->usize{
        while p[i]!=i{p[i]=p[p[i]];i=p[i];}i
    }
    let mut edges=std::collections::HashMap::with_capacity(tris.len()*2);
    let mut groups:Vec<usize>=(0..tris.len()).collect();
    let mut normals=Vec::<Vector>::with_capacity(tris.len());
    let mut changed=0;
    for (i,t) in tris.iter().enumerate(){
        let [a,b,c]=t.xyz.map(Vector::from);
        let norm=(b-a).cross(c-a);
        normals.push(norm);
        if norm.size_squared()<0.001{continue}
        let points=t.xyz.map(|p|p.map(|v|(v*128.).round() as i32));
        for k in 0..3{
            let (mut x,mut y)=(points[k],points[(k+1)%3]);
            if x>y{std::mem::swap(&mut x,&mut y);}
            if x==y{continue}
            let j=*edges.entry((t.material&0xffff,x,y)).or_insert(i);
            if j==i{continue}
            let other=normals[j];
            let d=norm.dot(other);
            if d>0. && d*d>0.99996*norm.size_squared()*other.size_squared(){
                let a=root(&mut groups,i);let b=root(&mut groups,j);
                if a!=b{groups[a]=b;}
            }
        }
    }
    drop(edges);
    let mut sum=vec![[0f32;2];tris.len()];
    for (i,n) in normals.iter().enumerate(){
        let k=root(&mut groups,i);let w=n.size();
        sum[k][0]+=w*shade[i] as f32;sum[k][1]+=w;
    }
    for (i,x) in shade.iter_mut().enumerate(){
        let [v,w]=sum[root(&mut groups,i)];
        if w>0. && v.is_finite(){let a=(v/w).round().clamp(0.,3.) as u8;changed+=usize::from(*x!=a);*x=a;}
    }
    changed
}
