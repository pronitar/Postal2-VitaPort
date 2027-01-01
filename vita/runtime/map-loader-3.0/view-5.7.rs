use p2_assets::*;
use super::{GameVm,Camera,Session,ObjectId};
use p2_package::{Loader, PackageId};
use p2_script::{Objects, Source};
use std::{collections::HashMap,path::Path,sync::{OnceLock,Mutex}};

const VIEW_BASE018: usize = 128;
const VIEW_TEXTURES018: usize = 32;
const VIEW_PIXELS018: usize = VIEW_TEXTURES018 * VIEW_BASE018 * VIEW_BASE018;
const MAX_TEXTURES: usize = 320;
type ViewTexture018 = Option<(PackageId, usize)>;

#[derive(Clone, Copy)]
struct Material {
    id: u32,
}
struct Atlas {
    textures: Vec<ViewTexture018>,
    cache: HashMap<(PackageId, i32), Material>,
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
        for _ in 0..12 {
            let src = source(loader, id);
            match base_texture(&mut objects, src, reference, &mut RenderState::default()).ok()? {
                BaseTexture::Import(r) => {
                    let (next, index) = loader.loaded_export(id, r)?;
                    id = next;
                    reference = index as i32 + 1;
                }
                BaseTexture::Texture(r) => {
                    let reference = Some((id, usize::try_from(r.checked_sub(1)?).ok()?));
                    if let Some(slot) = self.textures.iter().position(|&old| old == reference) {
                        return Some(Material { id: slot as u32 });
                    }
                    if self.textures.len() >= MAX_TEXTURES { return None; }
                    self.textures.try_reserve(1).ok()?;
                    let slot = self.textures.len() as u32;
                    self.textures.push(reference);
                    return Some(Material { id: slot });
                }
                _ => return None,
            }
        }
        None
    }
}

fn key(path: &str) -> u32 {
    path.bytes().fold(2166136261u32, |h, b| {
        (h ^ u32::from(b.to_ascii_lowercase())).wrapping_mul(16777619)
    })
}
#[derive(Clone)]
struct Model {
    uv: Vec<[f32; 2]>,
    parts: Vec<(u32, Vec<u16>)>,
}
// Assign compact vertex IDs in first-use order without changing any triangle
// or material order. Valid source wedges fit in u16 and the output has at most
// one vertex per original index, including meshes with unused wedges.
fn compact_view020(parts: &mut [(u32, Vec<u16>)], wedge_count: usize) -> Option<Vec<u16>> {
    let mut compact = Vec::new();
    let mut remap = vec![None; wedge_count];
    for (_, indices) in parts {
        for index in indices {
            let mapped = remap.get_mut(usize::from(*index))?;
            if let Some(id) = *mapped {
                *index = id;
            } else {
                let id = u16::try_from(compact.len()).ok()?;
                compact.push(*index);
                *mapped = Some(id);
                *index = id;
            }
        }
    }
    Some(compact)
}

#[test]
fn compact_view_preserves_materials_and_triangle_order() {
    let original = vec![(3, vec![8, 3, 5, 5, 3, 2]), (0, vec![8, 2, 1])];
    let mut parts = original.clone();
    let compact = compact_view020(&mut parts, 12).unwrap();
    assert_eq!(compact, [8, 3, 5, 2, 1]);
    for (_, indices) in &mut parts {
        for index in indices {
            *index = compact[usize::from(*index)];
        }
    }
    assert_eq!(parts, original);
    assert!(compact_view020(&mut parts, 8).is_none());
}

// UE2 weapons can attach a second actor to an otherwise invisible proxy.
// Resolve it in the parent bone frame for each frame, including the swing.
struct Attachment415 { socket:pose::Frame, bone: usize, points: Vec<[f32;3]> }
fn material415(l:&Loader, skins:&mut Atlas, path:&str)->u32 {
    let Some((id,i))=l.loaded_export_by_path(path) else{return 0};
    let slot=skins.lookup(l,id,i as i32+1).id;
    if slot==0{return 0}
    0x10000+slot
}
fn attach415(l:&Loader, skins:&mut Atlas, name:&str, m:&SkeletalMesh, p:&p2_package::Package, out:&mut Model)->Option<Attachment415>{
    let (bone,path,scale)=match name {
        "P2R_Anims_D.MP_LS_ShovelSign"=>("shuvel","Timb_mesh.Items.picket_timb",0.7),
        "AW7_Weapons.LS_Pitchfork_New"=>("ShovelAttach","MRT_Holidays.Halloween.pitchfork_bolton",1.),
        "MrD_PL_Anims.MP_LS_FlashGrenade"=>("Flash","MrD_PL_Mesh.Weapons.Flash_Nade_NoPin",1.1),
        "MrD_PL_Anims.MP_LS_Dildo"=>("Wre","MrD_PL_Mesh.Weapons.GimpsDildoWeapon",0.7),
        "P2R_Anims_D.Weapons.MP_KGrenade"=>("k","P2R_Anims_D.Weapons.Krotchy",0.155),
        _=>return None,
    };
    let (bone,socket)=m.attach_aliases.iter().find(|a|p.name(a.alias).eq_ignore_ascii_case(bone)).map(|a|{
        let [origin,x,y,z]=a.coords;
        (p.name(a.bone),pose::Frame{origin,axes:[x,y,z]})
    }).unwrap_or((bone,pose::Frame::IDENTITY));
    let bone=m.bones.iter().position(|b|p.name(b.name).eq_ignore_ascii_case(bone))?;
    let (id,i)=l.loaded_export_by_path(path)?;
    let src=source(l,id);let pkg=src.package;let e=&pkg.exports[i];
    let base=out.uv.len() as u16;
    let mut add=|r:i32,idx:Vec<u16>| {
        if idx.is_empty(){return}
        let mat=if name.ends_with("ShovelSign") && out.parts.len()==1 {material415(l,skins,"Timb.picket.protest19")}else{
            let slot=skins.lookup(l,id,r).id;
            if slot==0{return}
            0x10000+slot
        };
        out.parts.push((mat,idx.into_iter().map(|j|j.checked_add(base).unwrap()).collect()));
    };
    let points=if p2_script::class_name(pkg,e)=="SkeletalMesh" {
        let a=l.package(id).with_export30(i,read_skeletal_mesh)?;
        let transform=frame(&a);
        for sec in &a.sections{
            let start=3*sec.first_face as usize;
            add(a.materials[sec.material as usize],a.indices[start..start+3*sec.num_faces as usize].to_vec());
        }
        out.uv.extend(a.wedges.iter().map(|w|w.uv));
        a.wedges.iter().map(|w|transform.transform_point(a.positions[w.point as usize]).map(|v|v*scale)).collect::<Vec<_>>()
    }else{
        let a=l.package(id).mesh_window500(i,read_static_mesh_prefix500)?;
        let materials=l.package(id).mesh_window500(i,read_static_mesh_materials)?;
        for (j,sec) in a.sections.iter().enumerate(){
            let mut idx=Vec::new();
            for f in 0..sec.num_primitives as usize {
                let start=sec.first_index as usize+if sec.is_strip{f}else{3*f};
                let mut tri=[0,1,2].map(|k|a.indices[start+k]);
                if sec.is_strip&&f%2==1{tri.swap(0,1)}
                if tri[0]!=tri[1]&&tri[1]!=tri[2]&&tri[0]!=tri[2]{idx.extend(tri)}
            }
            add(materials[j],idx);
        }
        out.uv.extend(a.uvs.into_iter().next().unwrap());
        a.positions.into_iter().map(|v|v.map(|c|c*scale)).collect()
    };
    Some(Attachment415{socket,bone,points})
}
fn animated(
    l: &Loader,
    id: PackageId,
    index: usize,
    atlas: &mut Atlas,
    name: &str,
    skins:&mut Atlas, variant:&str,
) -> Option<(Rig55,p2_vm::ViewSource57)> {
    let s = source(l, id);
    let p = s.package;
    let m=l.package(id).with_export30(index,read_skeletal_mesh)?;
    let (aid, ai) = l.loaded_export(id, m.default_animation).or_else(|| {
        l.loaded_export_by_path(if name.contains("Fem_") {
            "Characters.animFem"
        } else {
            "Characters.animAvg"
        })
    })?;
    let a = source(l, aid);
    let ap = a.package;
    let anim=l.package(aid).with_export30(ai,read_mesh_animation)?;
    let parents: Vec<_> = m.bones.iter().map(|b| b.parent).collect();
    let rest: Vec<_> = m
        .bones
        .iter()
        .map(|b| (b.orientation, b.position))
        .collect();
    let bind = pose::bone_frames(&parents, &rest, |_| 1., &[]);
    let inv: Vec<_> = bind.iter().map(|b| b.inverse()).collect::<Option<_>>()?;
    let mut result = Model {
        uv: m.wedges.iter().map(|w| w.uv).collect(),
        parts: vec![],
    };
    for sec in &m.sections {
        let start = 3 * sec.first_face as usize;
        let mat = atlas
            .lookup(l, id, *m.materials.get(sec.material as usize).unwrap_or(&0))
            .id;
        if sec.material==1 && matches!(name,"P2R_Anims_D.MP_LS_ShovelSign"|"AW7_Weapons.LS_Pitchfork_New"|"MrD_PL_Anims.MP_LS_FlashGrenade"|"MrD_PL_Anims.MP_LS_Dildo"|"P2R_Anims_D.Weapons.MP_KGrenade") {continue}
        if name=="PLBucket.pl_bucket" && sec.material==2 {continue}
        let mat=match (name,sec.material){
            ("ED_Weapons.Hidden_Shotgun",0)=>material415(l,skins,"xPatchTex.Weapons.BetaShotgun_dudeArms"),
            ("ED_Weapons.Hidden_Shotgun",1)=>material415(l,skins,"ED_WeaponSkins.shotgun"),
            ("MP_Weapons.MP_LS_Launcher",2)=>material415(l,skins,"xPatchTex.Weapons.fuel_gauge_empty_unit"),
            ("MP_Weapons.MP_LS_Launcher",3)=>material415(l,skins,"xPatchTex.Weapons.fuel_gauge_full_unit"),
            ("ED_Weapons.ED_Dusters_NEW",0)=>material415(l,skins,"AW7EDTex.Weapons.Dustersfinal"),
            _=>mat,
        };
        result.parts.push((
            mat,
            m.indices
                .get(start..start + 3 * sec.num_faces as usize)?
                .to_vec(),
        ));
    }
    let attachment=attach415(l,skins,name,&m,p,&mut result);
    if name=="MP_Weapons.MP_LS_Launcher" {
        for (class,body,gauge) in [
            ("AWPGrenadeLauncherWeapon","AW7Tex.Weapons.GrenadeLauncher",""),
            ("BoxLauncherWeapon","AW7Tex.AMN.BLauncher","AW7Tex.AMN.bluebox"),
            ("CatLauncherWeapon","xPatchTex.Weapons.launcher_cat","xPatchTex.Weapons.fuel_gauge_CAT"),
            ("NukeWeapon","AW7Tex.Nuke.nuclear_launcher","xPatchTex.Weapons.NukeLauncherFuelUnit"),
        ]{
            if class!=variant || result.parts.len()<4 {continue} let parts=&mut result.parts;
            parts[1].0=material415(l,skins,body);
            if !gauge.is_empty(){
                let id=material415(l,skins,gauge);
                parts[2].0=id;parts[3].0=id;
            }

        }
    }
    if name=="ED_Weapons.ED_Dusters_NEW" && variant=="FistsWeapon" && result.parts.len()>1 {
        result.parts.remove(0);
    }
    Some((Rig55{inv,attachment,model:result,vertex_wedges020:Vec::new()},p2_vm::ViewSource57::from_archive(m,p,anim,ap)))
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

// The clip pass already visits each weapon and its per-sequence keys.
type Dictionary=HashMap<u32,(String,usize)>;
static DICT:OnceLock<Mutex<Dictionary>>=OnceLock::new();
pub(crate) fn register500(path:&str,index:usize,keys:&[u32]){
    let mut dict=DICT.get_or_init(||Mutex::new(Dictionary::new())).lock().unwrap();
    for &k in keys{dict.insert(k,(path.to_owned(),index));}
}
struct Prepared57 {
    rig: Rig55,
    source: p2_vm::ViewSource57,
    pixels: Vec<u16>,
    sizes018: [[u16; 2]; VIEW_TEXTURES018],
    total: usize,
}

fn color565018([r, g, b, _]: [u8; 4]) -> u16 {
    ((u16::from(r) >> 3) << 11) | ((u16::from(g) >> 2) << 5) | (u16::from(b) >> 3)
}

fn view_tile018(loader: &Loader, item: ViewTexture018, available: usize, output: &mut Vec<u16>) -> Option<[u16; 2]> {
    let base = VIEW_BASE018 as u32;
    if let Some((id, index)) = item && let Some(texture) = texture500(loader, id, index) {
        let valid = |mip: &Mip| {
            let [w, h] = [mip.width, mip.height];
            !mip.data.is_empty() && (1..=1024).contains(&w) && (1..=1024).contains(&h)
                && texture.format.mip_bytes(w, h) <= mip.data.len()
        };
        if let Some(first) = texture.mips.iter().position(valid) {
            let original = &texture.mips[first];
            let longest = original.width.max(original.height);
            let mut size = [base; 2];
            for edge in [512, 256] {
                if longest < if edge == 512 { 1024 } else { 256 } { continue; }
                let fit = [original.width, original.height].map(|side| {
                    (side * edge / longest).max(8).next_power_of_two()
                });
                let count = (fit[0] * fit[1]) as usize;
                if count <= available && output.try_reserve_exact(count).is_ok() {
                    size = fit;
                    break;
                }
            }
            let start = if size == [base; 2] { first } else {
                texture.mips.iter().rposition(|mip| valid(mip) && mip.width >= size[0] && mip.height >= size[1])
                    .unwrap_or(first)
            };
            let palette = texture.palette.and_then(|p| {
                let (owner, index) = loader.loaded_export(id, p)?;
                loader.package(owner).with_export30(index, read_palette)
            });
            if let Some((w, h, pixels)) = (start..texture.mips.len()).filter(|&level| valid(&texture.mips[level]))
                .find_map(|level| mip_rgba(&texture, level, palette.as_deref()))
            {
                let [width, height] = size;
                output.try_reserve_exact((width * height) as usize).ok()?;
                for y in 0..height {
                    let top = y * h / height;
                    let bottom = ((y + 1) * h / height).max(top + 1);
                    for x in 0..width {
                        let left = x * w / width;
                        let right = ((x + 1) * w / width).max(left + 1);
                        let mut rgb = [0u32; 3];
                        for row in top..bottom {
                            for col in left..right {
                                let pixel = pixels[(row * w + col) as usize];
                                for c in 0..3 { rgb[c] += u32::from(pixel[c]); }
                            }
                        }
                        let count = (bottom - top) * (right - left);
                        let [r, g, b] = rgb.map(|sum| (sum / count) as u8);
                        output.push(color565018([r, g, b, 255]));
                    }
                }
                return Some(size.map(|side| side as u16));
            }
        }
    }
    let fallback = VIEW_BASE018 * VIEW_BASE018;
    output.try_reserve_exact(fallback).ok()?;
    output.resize(output.len() + fallback, color565018([147, 142, 128, 255]));
    Some([base as u16; 2])
}
static PREFETCH57: Mutex<Vec<(String,Prepared57)>>=Mutex::new(Vec::new());
fn prepare57(loader:&mut Loader,path:&str,index:usize,variant:&str)->Option<Prepared57>{
    let pkg=path.split('.').next()?;
    let id=loader.load(pkg).ok()?;
    loader.load_imports(id).ok()?;
    let extra_packages:&[&str]=match path{
        "P2R_Anims_D.MP_LS_ShovelSign"=>&["Timb_mesh","Timb"],
        "AW7_Weapons.LS_Pitchfork_New"=>&["MRT_Holidays"],
        "MrD_PL_Anims.MP_LS_FlashGrenade"|"MrD_PL_Anims.MP_LS_Dildo"=>&["MrD_PL_Mesh"],
        "MP_Weapons.MP_LS_Launcher"=>&["AW7Tex","xPatchTex"],
        "ED_Weapons.ED_Dusters_NEW"=>&["AW7EDTex"],
        "ED_Weapons.Hidden_Shotgun"=>&["xPatchTex","ED_WeaponSkins"],
        "PLBucket.pl_bucket"=>&["PL_BucketTex"],
        _=>&[]
    };
    for extra in extra_packages{if let Ok(owner)=loader.load(extra){let _=loader.load_imports(owner);}}
    if loader.loaded_id("Characters").is_none(){loader.load("Characters").ok()?;}
    let mut atlas=Atlas{textures:vec![None],cache:HashMap::new()};
    let mut skins=Atlas{textures:vec![None],cache:HashMap::new()};
    let (mut rig,source)=animated(loader,id,index,&mut atlas,path,&mut skins,variant)?;
    let model=&mut rig.model;
    let n=model.uv.len();
    if n==0 || n>10000 || model.parts.len()>VIEW_TEXTURES018 || model.parts.is_empty(){return None}
    let mut total=0;
    let mut used=Vec::new();
    for (mat,indices) in &mut model.parts {
        let item = if *mat >= 0x10001 { *skins.textures.get((*mat - 0x10000) as usize)? }
            else { *atlas.textures.get(*mat as usize)? };
        if indices.is_empty() || indices.len()%3!=0 || indices.iter().any(|&v|v as usize>=n){return None}
        let i = used.iter().position(|&old| old == item).unwrap_or_else(|| {
            let next=used.len();
            used.push(item);
            next
        });
        *mat=i as u32;
        total+=indices.len();
    }
    if total>21000{return None}
    rig.vertex_wedges020 = compact_view020(&mut model.parts, n)?;
    let mut sizes018=[[0u16; 2]; VIEW_TEXTURES018];
    let mut pixels=Vec::new();
    for (i,&item) in used.iter().enumerate() {
        // Guarantee that every later slot can keep the previous 128-square fallback.
        let reserved=(used.len()-i-1)*VIEW_BASE018*VIEW_BASE018;
        let available=VIEW_PIXELS018.checked_sub(pixels.len()+reserved)?;
        sizes018[i]=view_tile018(loader,item,available,&mut pixels)?;
    }
    Some(Prepared57{rig,source,pixels,sizes018,total})
}
fn open57(root:&Path)->Option<Loader>{
    let paths=["*.u","../Animations/*.ukx","../Textures/*.utx","../StaticMeshes/*.usx",
        "../Paradise Lost/Animations/*.ukx","../Paradise Lost/Textures/*.utx","../Paradise Lost/StaticMeshes/*.usx"].map(String::from);
    let mut loader=Loader::new(&root.join("System"),&paths).ok()?;
    loader.graphics500=true;
    loader.retain_scripts422(&["Core","Engine","Fire"]);
    loader.load("Core").ok()?;
    loader.load("Engine").ok()?;
    Some(loader)
}
fn cost57(b:&Prepared57)->usize{
    b.source.cost57()+b.pixels.capacity()*2+size_of_val(&b.sizes018)+b.rig.model.uv.len()*20+b.rig.inv.len()*48+
    b.rig.vertex_wedges020.capacity()*size_of::<u16>()+
    b.rig.model.parts.iter().map(|(_,i)|i.capacity()*2).sum::<usize>()
}
// Only predecode assets present in this installation. The VM has no object IDs yet.
fn prepared_key70(path:&str,variant:&str)->String{
    if variant.is_empty(){path.to_owned()}else{format!("{path}#{variant}")}
}
// UKX selected by inventory/script state, not necessarily the equipped actor's
// original mesh. Keep the same material and animation decoding as cold equip.
const SWITCH87:[&str;5]=["ED_Weapons.Hidden_Shotgun",
    "MP_Weapons.MP_LS_MachinegunCat","MP_Weapons.MP_LS_Nothing",
    // The petition switches to this UKX via script, not via a map pickup.
    "MP_Weapons.MP_LS_Clipboard","ED_Weapons.ED_ButterflyKnife_NEW"];
// Only indexed assets, still subject to the heap and tail checks below.
const SWITCH_BYTES87:usize=3328*1024;
fn switch87(name:&str)->bool{
    SWITCH87.iter().any(|key|key.eq_ignore_ascii_case(name))
}
fn travel_tool518(path:&str)->bool{
    let path=path.split_once('#').map_or(path,|p|p.0);
    // Match canonical mesh names from the installed UKX index, never actor IDs.
    let name=path.rsplit('.').next().unwrap_or(path);
    ["MP_LS_Pistol","MP_LS_Shotgun","MP_LS_Tazer","FP_Dude_Foot",
     "MP_LS_Matchbox","MP_Urethra","MP_LS_GasCan","MP_LS_Shovel",
     "ED_MP5_NEW","MP_LS_MachineGun"]
       .iter().any(|v|name.eq_ignore_ascii_case(v))
}
pub(super) fn preload57(root:&Path){
    let Some(dict)=DICT.get() else{return};
    let mut list:Vec<_>=dict.lock().unwrap().values().cloned().collect();
    list.sort();list.dedup();
    list.sort_by_key(|(name,_)|{
        let p=name.to_ascii_lowercase();
        if travel_tool518(name)||p.contains("fuckyou"){0}
        else if p.ends_with(".mp_ls_rifle")||p.ends_with(".mp_ls_machinegun"){1}
        else if p.starts_with("mp_weapons.")||p.starts_with("fp_weapons."){2}else{3}
    });
    let mut cache=PREFETCH57.lock().unwrap();
    let Some(mut loader)=open57(root) else{return};
    let hot87=cache.iter().filter(|(p,_)|switch87(p)).map(|(_,b)|cost57(b)).sum::<usize>().min(SWITCH_BYTES87);
    let mut bytes=cache.iter().map(|(_,b)|cost57(b)).sum::<usize>();
    let n=cache.len();
    let max=7*1024*1024+hot87;
    for (name,index) in &list{
        // Avoid decoding the remaining library when there is no useful headroom.
        if bytes+96*1024>=max {break}
        if cache.iter().any(|(path,_)|path==name){continue}
        if let Some(b)=prepare57(&mut loader,name,*index,""){
            let cost=cost57(&b);
            if bytes+cost<=max{
                #[cfg(not(target_os="vita"))]println!("CACHE513 ready {name} {cost}");
                cache.push((name.clone(),b));bytes+=cost}
        }
    }
    // Worker reads only the main thread's atomic headroom flag. Never call mallinfo here.
    let began87=std::time::Instant::now();
    for target in SWITCH87 {
        if bytes>=7*1024*1024+SWITCH_BYTES87 || !super::pre49::room(0){ break; }
        if cache.iter().any(|(path,_)|path.eq_ignore_ascii_case(target)){continue}
        let Some((name,index))=list.iter().find(|(path,_)|path.eq_ignore_ascii_case(target)) else{continue};
        if let Some(b)=prepare57(&mut loader,name,*index,""){
            let cost=cost57(&b);
            if bytes+cost<=7*1024*1024+SWITCH_BYTES87 && super::pre49::room(0) {
                cache.push((name.clone(),b));bytes+=cost;
            }
        }
    }
    let warm87=SWITCH87.map(|name|cache.iter().any(|(path,_)|path.eq_ignore_ascii_case(name)));
    report_line!("VIEWS87 warm={warm87:?} extra_us={}",began87.elapsed().as_micros());
    report_line!("PREFETCH57 prepared={} indexed={} bytes={} added={}",cache.len(),list.len(),bytes,cache.len()-n);
}
fn batch500(root:&Path,path:&str,index:usize,vm:&mut GameVm,bank:usize,mesh:ObjectId,variant:&str,preparer:&mut Option<Loader>)->Option<Batch55>{
    let ready={
        let id70=prepared_key70(path,variant);
        let mut cache=PREFETCH57.lock().ok()?;
        cache.iter().position(|(p,_)|p.eq_ignore_ascii_case(&id70)).map(|i|cache.swap_remove(i).1)
    };
    let Prepared57{rig,source,pixels,sizes018,total}=if let Some(b)=ready{b}else{
        DECODE56.fetch_add(1,Ordering::Relaxed);
        report_line!("VIEW57 uncached={path} variant={variant}");
        if let Some(pool)=preparer.as_mut(){
            prepare57(pool,path,index,variant)?
        }else{prepare57(&mut open57(root)?,path,index,variant)?}
    };
    if bank==1 && total>1024{return None}
    vm.attach_view57(mesh,&source);
    Some(Batch55{matrices80:Vec::new(),mesh,source,total,bytes:0,rig,pixels,sizes018,dirty:true,vertices:Vec::new(),
         key:key(path),variant:variant.to_owned(),visible:false,fov:0.,last:None,points:Vec::new(),wedges:Vec::new()})
}
include!("skin-5.7.rs");
use p2_math::Vector;
fn frame(m: &SkeletalMesh) -> pose::Frame {
    pose::mesh_to_world(
        Vector::from([0.; 3]),
        [0; 3].into(),
        [1.; 3].into(),
        [0.; 3].into(),
        m.scale,
        m.origin,
        m.rot_origin,
    )
}

pub(super) fn trim_transition59(s:&mut Session){
 // release56 returns both the pinned and spare UKX assets to the prefetch
 // pool. Dropping spares first lost the matchbox and urethra on intro exit.
 if s.map.eq_ignore_ascii_case("intro"){return}
 // The active and owned views will be transferred by release56().
 // Keep a small pool for high frequency pickups, including the first pistol.
 let mut cache=PREFETCH57.lock().unwrap();
 let before=cache.len();
 let mut bytes=0;
 let mut switches87=0;
 let headroom87=super::pre49::room(SWITCH_BYTES87 as u32);
 cache.retain(|(p,item)| {
     if headroom87 && switch87(p){
         let size=cost57(item);
         if switches87+size>SWITCH_BYTES87{return false}
         switches87+=size;
         return true;
     }
     if !travel_tool518(p){return false}
     let cost=cost57(item);
     if bytes+cost>2560*1024{return false}
     bytes+=cost;true
 });
 bytes+=switches87;
 report_line!("VIEWS518 kept={} freed={} bytes={} pistol={}",cache.len(),before-cache.len(),bytes,
     cache.iter().any(|(p,_)|p.eq_ignore_ascii_case("MP_Weapons.MP_LS_Pistol")));
}
pub(super) fn pressure518(){
    let mut cache=PREFETCH57.lock().unwrap();
    report_line!("VIEWS518 evict after failed staging count={}",cache.len());
    cache.clear();
}
#[cfg(not(target_os="vita"))]
pub(super) fn verify_pistol518(s:&mut Session){
    let mut item=s.vm.store.object_of(s.pawn,p2_vm::Prop::Inventory);
    for _ in 0..256 {
        let Some(id)=item else{break};
        item=s.vm.store.object_of(id,p2_vm::Prop::Inventory);
        let Some((mesh,hash,variant))=describe56(&s.vm,id) else {continue};
        if !s.vm.store.object(mesh).path.eq_ignore_ascii_case("MP_Weapons.MP_LS_Pistol"){continue}
        let before=loads56();
        let mut slot=BANKS55[0].lock().unwrap();
        park56(s,0,&mut slot,mesh,hash,variant).expect("pistol view");
        assert_eq!(before,loads56(),"first pistol cold load");
        assert!(slot.as_ref().is_some_and(|x|x.mesh==mesh && x.total>0 && !x.pixels.is_empty()));
        report_line!("PISTOL518 map={} first_equip_uncached=0 vertices={}",s.map,slot.as_ref().unwrap().total);
        return;
    }
    panic!("expected pistol inventory");
}

pub(super) struct Prefetch513;
#[cfg(target_os="vita")]
unsafe extern "C"{fn weapons_start513();fn weapons_join513();}
#[cfg(target_os="vita")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn view_prepare513(root:*const std::ffi::c_char){
    if !root.is_null() && let Ok(p)=unsafe{std::ffi::CStr::from_ptr(root)}.to_str(){
        preload57(Path::new(p));
    }
}
impl Prefetch513{
    pub(super) fn start(_game:&Path)->Self{
        #[cfg(target_os="vita")]
        unsafe{weapons_start513();}
        #[cfg(not(target_os="vita"))]
        if std::env::var_os("QA_PREFETCH513").is_some(){
            preload57(&super::retail422::packages(_game,false));
        }
        Self
    }
}
impl Drop for Prefetch513{
    fn drop(&mut self){
        #[cfg(target_os="vita")]
        unsafe{weapons_join513();}
    }
}

#[cfg(target_os="vita")]
pub(super) fn join513(){unsafe{weapons_join513();}}
