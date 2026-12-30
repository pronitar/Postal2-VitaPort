use p2_assets::*;
use p2_math::Vector;
use p2_package::{Loader, PackageId};
use p2_script::{Objects, Source};
use std::{collections::HashMap,path::Path,sync::{OnceLock,Mutex}};

const TEXTURE_SIDE: u32 = 64;
const TEXTURE_BYTES: usize = TEXTURE_SIDE as usize * TEXTURE_SIDE as usize * 4;
const MAX_TEXTURES: usize = 320;

#[derive(Clone, Copy)]
struct Material {
    id: u32,
}
struct Atlas {
    pixels: Vec<u8>,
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
                    let texture =
                        texture500(loader,id,usize::try_from(r-1).ok()?)?;
                    let palette = texture.palette.and_then(|p| {
                        let (owner, index) = loader.loaded_export(id, p)?;
                        
                        loader.package(owner).with_export30(index,read_palette)
                    });
                    let (w, h, pixels) = texture_rgba(&texture, palette.as_deref())?;
                    if w == 0 || h == 0 || self.pixels.len() >= MAX_TEXTURES * TEXTURE_BYTES {
                        return None;
                    }
                    let slot = (self.pixels.len() / TEXTURE_BYTES) as u32;
                    for y in 0..TEXTURE_SIDE {
                        for x in 0..TEXTURE_SIDE {
                            let mut rgb = [0u64; 3];
                            let mut count = 0;
                            let top = y * h / TEXTURE_SIDE;
                            let left = x * w / TEXTURE_SIDE;
                            let bottom = ((y + 1) * h / TEXTURE_SIDE).max(top + 1);
                            let right = ((x + 1) * w / TEXTURE_SIDE).max(left + 1);
                            for row in top..bottom {
                                for col in left..right {
                                    let pixel = pixels[(row * w + col) as usize];
                                    for i in 0..3 {
                                        rgb[i] += pixel[i] as u64;
                                    }
                                    count += 1;
                                }
                            }
                            self.pixels.extend(rgb.map(|v| (v / count) as u8));
                            self.pixels.push(255);
                        }
                    }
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
    poses: Vec<Vec<[f32; 3]>>,
    uv: Vec<[f32; 2]>,
    parts: Vec<(u32, Vec<u16>)>,
}
fn words(out: &mut Vec<u8>, values: &[u32]) {
    for v in values {
        out.extend(v.to_le_bytes());
    }
}
impl Model {
    fn write(&self, out: &mut Vec<u8>, hash: u32) {
        let n = self.uv.len();
        words(
            out,
            &[
                hash,
                n as u32,
                self.poses.len() as u32,
                self.parts.len() as u32,
            ],
        );
        for pose in &self.poses {
            assert_eq!(pose.len(), n);
            for p in pose.iter().flatten() {
                assert!(p.is_finite());
                out.extend(((p * 32.).round() as i16).to_le_bytes());
            }
        }
        for uv in self.uv.iter().flatten() {
            out.extend(((uv * 1024.).round() as i16).to_le_bytes());
        }
        for (tex, indices) in &self.parts {
            assert!(indices.iter().all(|i| (*i as usize) < n));
            words(out, &[*tex, indices.len() as u32]);
            for i in indices {
                out.extend(i.to_le_bytes());
            }
        }
    }
}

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
// UE2 weapons can attach a second actor to an otherwise invisible proxy.
// Resolve it in the parent bone frame for each sample, including the swing.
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
    skins:&mut Atlas,  extra: &mut Vec<(u32,Model)>,
) -> Option<Model> {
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
    let find = |names: &[&str]| {
        names.iter().find_map(|name| {
            anim.sequences
                .iter()
                .position(|seq| ap.name(seq.name).eq_ignore_ascii_case(name))
        })
    };
    let idle = find(&["Idle", "Idle_auto", "Idle_Semi", "Idle1", "Rest", "Standby"]).unwrap_or(0);
    let parents: Vec<_> = m.bones.iter().map(|b| b.parent).collect();
    let rest: Vec<_> = m
        .bones
        .iter()
        .map(|b| (b.orientation, b.position))
        .collect();
    let bind = pose::bone_frames(&parents, &rest, |_| 1., &[]);
    let map: Vec<_> = m
        .bones
        .iter()
        .map(|b| {
            anim.bones
                .iter()
                .position(|ab| ap.name(ab.name).eq_ignore_ascii_case(p.name(b.name)))
        })
        .collect();
    let inv: Vec<_> = bind.iter().map(|b| b.inverse()).collect::<Option<_>>()?;
    let world = frame(&m);
    let mut result = Model {
        poses: vec![],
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
    let fire = find(&[
        "Shoot1",
        "shoot1_auto",
        "shoot1_semi",
        "pl_fuckyou",
        "Shoot1Prep",
        "Fire",
        "Shoot",
    ])
    .unwrap_or(idle);
    let reload = find(&["Reload", "reload_auto", "reload_semi", "Shoot2", "Load"]).unwrap_or(idle);
    let mut samples=vec![
        (idle, 0.),
        (fire, 0.12),
        (fire, 0.35),
        (fire, 0.65),
        (reload, 0.25),
        (reload, 0.52),
        (reload, 0.8),
    ];
    let mut variants=Vec::new();
    for (id,seq) in anim.sequences.iter().enumerate(){
        let label=ap.name(seq.name);
        let melee=anim.sequences.iter().any(|q|ap.name(q.name).eq_ignore_ascii_case("Shoot2"));
        let thrown=name.contains("Dynamite")||name.contains("Grenade");
        if (name.ends_with("MP_LS_Launcher") && matches!(label,"Shoot1Prep"|"Shoot2Prep"|"ShootDistanceMax"|"Shoot2DistanceMax")) || (name.contains("Dusters")&&(label.contains("_jab")||label.contains("_uppercut"))) || ((melee||name.ends_with("Matchbox")) && matches!(label,"Shoot1"|"Shoot2")) ||
            matches!(label,"Shoot1a"|"Shoot1b"|"Shoot1_In"|"Shoot1_Loop"|"Shoot1_Out") || label.starts_with("Shoot1Down") || matches!(label,"Shoot1Left"|"Shoot1Right"|"prepthrow"|"PrepSwing"|"PullBackSwing"|"Shoot1End") || ((thrown||melee) && matches!(label,"Shoot1Prep"|"ShootDistance"|"ShootDistanceMax")) {
            let hash=key(&format!("{name}#{label}"));
            variants.push((hash,samples.len(),label));
            for n in 0..7 {samples.push((id,n as f32/6.0*(seq.num_frames-1).max(0) as f32/seq.num_frames.max(1) as f32));}
        }
    }
    for (seq,t) in samples {
        let at = anim.pose_at(seq, anim.sequences[seq].track_time * t);
        let local: Vec<_> = map
            .iter()
            .zip(&rest)
            .map(|(track, &default)| track.and_then(|t| at.get(t)).unwrap_or(default))
            .collect();
        let bones = pose::bone_frames(&parents, &local, |_| 1., &[]);
        let mats: Vec<_> = bones
            .iter()
            .zip(&inv)
            .map(|(b, inv)| world.then(&b.then(inv)))
            .collect();
        let mut pts = vec![];
        for (j, &pt) in m.positions.iter().enumerate() {
            let mut xyz = [0.; 3];
            for w in m.influences_of(j) {
                let v = mats.get(w.bone as usize)?.transform_point(pt);
                for k in 0..3 {
                    xyz[k] += w.weight * v[k];
                }
            }
            pts.push(xyz);
        }
        result
            .poses
            .push(m.wedges.iter().map(|w| pts[w.point as usize]).collect());
        if let Some(a)=&attachment{
            let mut tr=world.then(&bones[a.bone]).then(&a.socket);
            for axis in &mut tr.axes{
                let len=axis.iter().map(|v|v*v).sum::<f32>().sqrt();
                if len>0.00001{*axis=axis.map(|v|v/len)}
            }
            result.poses.last_mut().unwrap().extend(a.points.iter().map(|&v|tr.transform_point(v)));
        }
    }
    // Keep distinct PC skins even when several weapon classes share a mesh.
    // The launcher with homing grenades shares charging sequences as well.
    let mut add_variant=|class:&str,parts:Vec<(u32,Vec<u16>)>,clips:bool|{
        let path=format!("{name}@{class}");
        let mut push=|hash,start|extra.push((hash,Model{poses:result.poses[start..start+7].to_vec(),uv:result.uv.clone(),parts:parts.clone()}));
        push(key(&path),0);
        if clips{for &(_,start,label) in &variants{push(key(&format!("{path}#{label}")),start)}}
    };
    if name=="MP_Weapons.MP_LS_Launcher" {
        for (class,body,gauge) in [
            ("AWPGrenadeLauncherWeapon","AW7Tex.Weapons.GrenadeLauncher",""),
            ("BoxLauncherWeapon","AW7Tex.AMN.BLauncher","AW7Tex.AMN.bluebox"),
            ("CatLauncherWeapon","xPatchTex.Weapons.launcher_cat","xPatchTex.Weapons.fuel_gauge_CAT"),
            ("NukeWeapon","AW7Tex.Nuke.nuclear_launcher","xPatchTex.Weapons.NukeLauncherFuelUnit"),
        ]{
            let mut parts=result.parts.clone();
            parts[1].0=material415(l,skins,body);
            if !gauge.is_empty(){
                let id=material415(l,skins,gauge);
                parts[2].0=id;parts[3].0=id;
            }
            add_variant(class,parts,gauge.is_empty());
        }
    }
    if name=="ED_Weapons.ED_Dusters_NEW" {
        add_variant("FistsWeapon",result.parts[1..].to_vec(),true);
    }
    for (hash,start,_) in variants {
        extra.push((hash,Model{poses:result.poses[start..start+7].to_vec(),uv:result.uv.clone(),parts:result.parts.clone()}));
    }
    result.poses.truncate(7);
    Some(result)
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
struct Batch500 { meshes:HashMap<u32,Vec<u8>>,pixels:Vec<u16> }
static CURRENT:Mutex<Option<Batch500>>=Mutex::new(None);
static FOOT:Mutex<Option<Batch500>>=Mutex::new(None);
fn batch500(root:&Path,path:&str,index:usize)->Option<Batch500>{
    let pkg=path.split('.').next()?;
    let paths=["*.u","../Animations/*.ukx","../Textures/*.utx","../StaticMeshes/*.usx",
        "../Paradise Lost/Animations/*.ukx","../Paradise Lost/Textures/*.utx","../Paradise Lost/StaticMeshes/*.usx"].map(String::from);
    let mut loader=Loader::new(&root.join("System"),&paths).ok()?;
    loader.graphics500=true;
    loader.retain_scripts422(&["Core","Engine","Fire"]);
    loader.load("Core").ok()?;
    loader.load("Engine").ok()?;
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
    let mut atlas=Atlas{pixels:[147,142,128,255].repeat(TEXTURE_BYTES/4),cache:HashMap::new()};
    let mut skins=Atlas{pixels:vec![0;TEXTURE_BYTES],cache:HashMap::new()};
    let mut models=Vec::new();
    let main=animated(&loader,id,index,&mut atlas,path,&mut skins,&mut models)?;
    models.push((key(path),main));
    let base=atlas.pixels.len()/TEXTURE_BYTES;
    atlas.pixels.extend_from_slice(&skins.pixels[TEXTURE_BYTES..]);
    let textures=atlas.pixels.len()/TEXTURE_BYTES;
    if textures>32{return None}
    let mut meshes=HashMap::new();
    for (hash,mut model) in models{
        let n=model.uv.len();
        if n==0||n>10000||model.parts.len()>32||model.parts.is_empty()||model.poses.len()!=7||
            model.poses.iter().any(|p|p.len()!=n||p.iter().flatten().any(|v|!v.is_finite())){return None}
        let mut total=0;
        for (mat,indices) in &mut model.parts{
            if *mat>=0x10001{*mat=base as u32+*mat-0x10001}
            if *mat as usize>=textures||indices.is_empty()||indices.len()%3!=0||indices.iter().any(|&v|v as usize>=n){return None}
            total+=indices.len();
        }
        if total>21000{return None}
        let mut bytes=Vec::new();
        model.write(&mut bytes,hash);
        if bytes.len()>350000{return None}
        meshes.insert(hash,bytes);
    }
    let pixels=atlas.pixels.chunks_exact(4).map(|p|((p[0] as u16>>3)<<11)|((p[1] as u16>>2)<<5)|(p[2] as u16>>3)).collect();
    Some(Batch500{meshes,pixels})
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn view_fetch500(root:*const std::ffi::c_char,k:u32,foot:i32,dst:*mut u8,cap:u32,tex:*mut u16)->u32{
    if root.is_null()||dst.is_null()||tex.is_null(){return 0}
    let Ok(root)=unsafe{std::ffi::CStr::from_ptr(root)}.to_str() else{return 0};
    let Ok(mut cache)=(if foot!=0{&FOOT}else{&CURRENT}).lock() else{return 0};
    if !cache.as_ref().is_some_and(|b|b.meshes.contains_key(&k)){
        let Some((path,index))=DICT.get().and_then(|d|d.lock().ok()?.get(&k).cloned()) else{return 0};
        *cache=None;
        *cache=batch500(Path::new(root),&path,index);
    }
    let Some(batch)=cache.as_ref() else{return 0};
    let Some(data)=batch.meshes.get(&k) else{return 0};
    if data.len()>cap as usize{return 0}
    unsafe{
        std::ptr::copy_nonoverlapping(data.as_ptr(),dst,data.len());
        std::ptr::copy_nonoverlapping(batch.pixels.as_ptr(),tex,batch.pixels.len());
    }
    data.len() as u32
}
