// 4.21. Unreal class defaults reference package-level emitter exports by signed object index.
// No offsets, object numbers, texture identifiers or effect-specific tuning are baked in.
use p2_package::{Package,Reader,TagValue as V,Loader,Property};
#[repr(C)]
#[derive(Debug)]
pub struct Emitter421 {
 pub owner:[u8;48],pub texture:[u8;96],
 pub slot:u32,pub style:u32,pub direction:u32,pub max_particles:u32,
 pub cols:u32,pub rows:u32,pub flags:u32,pub key_count:u32,
 pub rate:f32,pub initial_rate:f32,pub fade_in:f32,pub fade_out:f32,
 pub life:[f32;2],pub size:[f32;6],pub velocity:[f32;6],pub location:[f32;6],
 pub offset:[f32;3],pub accel:[f32;3],pub spin:[f32;6],pub keys:[[f32;2];8],
 pub color_count:u32,pub color:[[f32;5];8],
 pub beam:[f32;2],pub low:[f32;6],pub high:[f32;6],pub points:u32,pub system:u32,
}
const _:()=assert!(std::mem::size_of::<Emitter421>()==612);

fn string<const N:usize>(s:&str)->Option<[u8;N]>{
 if s.is_empty()||s.len()>=N||!s.is_ascii()||s.contains('\0'){return None}
 let mut out=[0;N];out[..s.len()].copy_from_slice(s.as_bytes());Some(out)
}
fn lookup<'a>(p:&Package,fields:&'a[Property],key:&str)->Option<&'a V>{
 fields.iter().find(|f| f.array_index==0&&p.name(f.name).eq_ignore_ascii_case(key)).map(|f|&f.value)
}
fn number(v:Option<&V>)->Option<f32>{
 match v{Some(V::Float(x)) if x.is_finite()&&x.abs()<=1e6=>Some(*x),None=>Some(0.),_=>None}
}
fn pair(p:&Package,r:&mut Reader<'_>,names:[&str;2])->Option<[f32;2]>{
 let fields=p.read_properties(r).ok()?;
 Some([number(lookup(p,&fields,names[0]))?,number(lookup(p,&fields,names[1]))?])
}
fn range(p:&Package,v:Option<&V>,default:f32)->Option<[f32;2]>{
 let Some(v)=v else{return Some([default;2])};
 let V::Struct{data,..}=v else{return None};
 let mut r=Reader::new(data);
 let values=pair(p,&mut r,["Min","Max"])?;
 r.at_end().then_some(values)
}
fn axes(p:&Package,v:Option<&V>,default:f32)->Option<[f32;6]>{
 let Some(v)=v else{return Some([default;6])};
 let V::Struct{data,..}=v else{return None};
 let fields=p.read_properties(&mut Reader::new(data)).ok()?;
 let mut out=[0.;6];
 for (i,key) in ["X","Y","Z"].iter().enumerate(){
 out[2*i..2*i+2].copy_from_slice(&range(p,lookup(p,&fields,key),0.)?);
 }
 Some(out)
}
fn vector(v:Option<&V>)->Option<[f32;3]>{
 let Some(v)=v else{return Some([0.;3])};
 let V::Struct{data,..}=v else{return None};
 let mut r=Reader::new(data);
 let vals=[r.f32().ok()?,r.f32().ok()?,r.f32().ok()?];
 (r.at_end()&&vals.iter().all(|x|x.is_finite()&&x.abs()<=1e6)).then_some(vals)
}
fn emitter(p:&Package,file:&[u8],owner:&str,slot:u32,index:i32)->Option<Emitter421>{
 let e=p.exports.get(usize::try_from(index.checked_sub(1)?).ok()?)?;
 if !p.object_name(e.class_index)?.ends_with("Emitter"){return None}
 let obj=p.read_object(file,e).ok()?;
 let get=|key:&str|lookup(p,&obj.properties,key);
 let V::Object(tex)=get("Texture")? else{return None};
 if *tex>=0{return None}
 let path=p2_package::import_path(p,tex.unsigned_abs() as usize-1);
 let mut flags=0;
 for (bit,key) in ["FadeIn","FadeOut","UseRandomSubdivision","BlendBetweenSubdivisions","SpinParticles","UseSizeScale","UniformSize","RespawnDeadParticles"].iter().enumerate(){
 if match get(key){Some(V::Bool(v))=>*v,None=>bit==7,_=>return None}{flags|=1<<bit}
 }
 let int=|key:&str,default:u32,max:u32|match get(key){
 Some(V::Byte(v)) if (*v as u32)<=max=>Some(*v as u32),
 Some(V::Int(v)) if (*v as u32)<=max=>Some(*v as u32),None=>Some(default),_=>None};
 // These flags are used by the ambient sprite renderer only.
 if matches!(get("DisableFogging"), Some(V::Bool(true))) { flags |= 1 << 8; }
 let mut keys=[[0.;2];8];let mut key_count=0;
 if let Some(V::Other{kind:p2_package::tag::ARRAY,data})=get("SizeScale"){
 let mut r=Reader::new(data);let n=r.count().ok()?;
 if n>keys.len(){return None}
 for key in &mut keys[..n]{*key=pair(p,&mut r,["RelativeTime","RelativeSize"])?;}
 if !r.at_end(){return None}
 key_count=n as u32;
 }
 // FColor is stored as BGRA by this package version.
 let mut color=[[0.;5];8];let mut color_count=0;
 if matches!(get("UseColorScale"),Some(V::Bool(true)))
 && let Some(V::Other{kind:p2_package::tag::ARRAY,data})=get("ColorScale"){
    let mut r=Reader::new(data);let n=r.count().ok()?;
    for j in 0..n.min(8){
        let fields=p.read_properties(&mut r).ok()?;
        let t=number(lookup(p,&fields,"RelativeTime"))?;
        let rgba=match lookup(p,&fields,"Color"){
            Some(V::Struct{data,..}) if data.len()==4=>[data[2],data[1],data[0],data[3]],
            None=>[0;4],_=>return None,
        };
        color[j]=[t,rgba[0] as f32/255.,rgba[1] as f32/255.,rgba[2] as f32/255.,rgba[3] as f32/255.];
        color_count+=1;
    }
 }
 // Missing property defaults follow upstream p2-particles/props/emitter.rs.
 Some(Emitter421{owner:string(owner)?,texture:string(&path)?,slot,style:int("DrawStyle",3,6)?,
 direction:int("UseDirectionAs",0,255)?,max_particles:int("MaxParticles",10,65535)?,
 cols:int("TextureUSubdivisions",1,256)?.max(1),rows:int("TextureVSubdivisions",1,256)?.max(1),
 flags,key_count,rate:number(get("ParticlesPerSecond"))?,initial_rate:number(get("InitialParticlesPerSecond"))?,
 fade_in:number(get("FadeInEndTime"))?,fade_out:number(get("FadeOutStartTime"))?,
 life:range(p,get("LifetimeRange"),4.)?,size:axes(p,get("StartSizeRange"),100.)?,
 velocity:axes(p,get("StartVelocityRange"),0.)?,location:axes(p,get("StartLocationRange"),0.)?,
 offset:vector(get("StartLocationOffset"))?,accel:vector(get("Acceleration"))?,spin:axes(p,get("SpinsPerSecondRange"),0.)?,keys,color_count,color,
 beam:range(p,get("BeamDistanceRange"),0.)?,
 low:axes(p,get("LowFrequencyNoiseRange"),0.)?,high:axes(p,get("HighFrequencyNoiseRange"),0.)?,
 points:int("LowFrequencyPoints",0,256)?,system:int("CoordinateSystem",0,8)?})
}
pub fn read(p:&Package,file:&[u8],out:&mut Vec<Emitter421>){
 for (i,base) in p.exports.iter().enumerate(){
 if base.class_index!=0{continue}
 let owner=p.name(base.object_name);
 let lower=owner.to_ascii_lowercase();
 if !["puddle","pourfeeder","trail","fire","splash","ripple","gas","urine","puke","napalm","flame","burn","stream","shocker","bubble"].iter().any(|k|lower.contains(k)){continue}
 let Ok(Some(p2_script::ScriptObject::Class(class)))=p2_script::read_export(p,file,i) else{continue};
 let Ok(mut r)=p.export_reader(file,base) else{continue};
 if r.seek(class.defaults_offset).is_err(){continue}
 let Ok(props)=p.read_properties(&mut r) else{continue};
 let Some(V::Other{kind:p2_package::tag::ARRAY,data})=lookup(p,&props,"Emitters") else{continue};
 let mut a=Reader::new(data);let Ok(n)=a.count() else{continue};
 if n>128||n>a.remaining(){continue}
 for slot in 0..n{
 if out.len()>=512{return}
 let Ok(idx)=a.compact() else{break};
 if let Some(x)=emitter(p,file,owner,slot as u32,idx){out.push(x)}
 }
 }
}
pub fn collect(loader:&Loader)->Vec<Emitter421>{
 let mut out=Vec::new();
 for name in ["FX","Postal2Game","PLFX","AWEffects"]{
 if let Some(id)=loader.loaded_id(name){
 let pkg=loader.package(id);
 read(&pkg.package,&pkg.data,&mut out);
 }
 }
 out
}
pub fn install(loader:&Loader){
 let defs=collect(loader);
 report_line!("FX421 original scripted emitters={}",defs.len());
 for x in &defs{
 let name=std::str::from_utf8(&x.owner).unwrap_or("").trim_end_matches('\0');
 if cfg!(not(target_os="vita"))&&(name.starts_with("Shocker") || name.eq_ignore_ascii_case("FireTorsoEmitter") || name.to_ascii_lowercase().ends_with("puddle") || name.contains("Ripple") || name.contains("Bubble")){
    report_line!("DEF57 {name}.{} {} life={:?} size={:?} points={} beam={:?} max={} rgb={:?}",x.slot,std::str::from_utf8(&x.texture).unwrap_or("").trim_end_matches(char::from(0)),x.life,&x.size[..2],x.points,x.beam,x.max_particles,x.color[0]);
 }
 if name.eq_ignore_ascii_case("GasPuddle")||name.eq_ignore_ascii_case("FirePuddle"){
 report_line!("FX421 {} {} {}x{} style={} count={}",name,std::str::from_utf8(&x.texture).unwrap_or("").trim_end_matches('\0'),x.cols,x.rows,x.style,x.max_particles);
 }
 }
 #[cfg(target_os="vita")]
 unsafe{
 unsafe extern "C"{fn scene_emitters421(ptr:*const Emitter421,count:u32);}
 // C copies the array synchronously, including the empty update after a restart.
 scene_emitters421(defs.as_ptr(),defs.len() as u32);
 static MATERIALS:std::sync::Once=std::sync::Once::new();
 MATERIALS.call_once(||{
    unsafe extern "C"{
        fn scene_materials_finish422()->u32;
        fn scene_fire_texture421(data:*const u8,w:u32,h:u32)->i32;
        fn scene_fluids_texture421(data:*const u8,w:u32,h:u32)->i32;
        fn scene_hurt_texture421(data:*const u8,w:u32,h:u32)->i32;
    }
    let mut direct=0u32;
    crate::materials421::materials(loader,|name,w,h,pixels|{
        let ptr=pixels.as_ptr().cast::<u8>();
        let (bit,ok)=match name{
            "fire421"=>(1,scene_fire_texture421(ptr,w,h)),
            "fluids421"=>(2,scene_fluids_texture421(ptr,w,h)),
            "hurt421"=>(4,scene_hurt_texture421(ptr,w,h)),
            _=>return,
        };
        if ok!=0{direct|=bit;}
        report_line!("FX422 UTX {} {}x{} uploaded={}",name,w,h,ok);
    });
    let ready=scene_materials_finish422();
    report_line!("FX422 masks fire=1 fluids=2 hurt=4 UTX={} BIN={} missing={}",direct,ready&!direct,7&!ready);
 });
 }
}


// Read each light and weather emitter from the user's map once. Stream the
// individual texture exports. No map names, stock images or data patches.
#[derive(Clone, Copy)]
pub(super) struct AmbientSource {
    pub actor: crate::ObjectId,
    pub child_slot: Option<usize>,
}

impl AmbientSource {
    pub(super) fn active(self, store: &p2_vm::ObjectStore) -> bool {
        !store.is_deleted(self.actor) && !store.flag_of(self.actor, p2_vm::Prop::bHidden)
            && !store.flag_of(self.actor, "bDisabled")
            && self.child_slot.is_none_or(|slot|
                store.objects_of(self.actor, "Emitters").nth(slot).flatten().is_some_and(|child|
                    !store.is_deleted(child) && !store.flag_of(child, p2_vm::Prop::Disabled)))
    }
}

// Skip one-shots. The map's continuous flame and smoke use separate layers.
fn ambient_sprite(p: &Package, file: &[u8], owner: &str, slot: u32, index: i32,
                  local: bool) -> Option<Emitter421> {
    let export = p.exports.get(usize::try_from(index.checked_sub(1)?).ok()?)?;
    if p.object_name(export.class_index) != Some("SpriteEmitter") { return None }
    let child = p.read_object(file, export).ok()?;
    let property = |key| lookup(p, &child.properties, key);
    if matches!(property("RespawnDeadParticles"), Some(V::Bool(false)))
        || (!local && matches!(property("Disabled"), Some(V::Bool(true)))) {
        return None;
    }
    let layer = emitter(p, file, owner, slot, index)?;
    // Map layers with manual-only spawning are driven by their scripts.
    if local && matches!(property("AutomaticInitialSpawning"), Some(V::Bool(false)))
        && layer.rate <= 0. && layer.initial_rate <= 0. { return None; }
    (layer.max_particles != 0 && (!local || matches!(layer.style, 1 | 3 | 6))).then_some(layer)
}

#[cfg(target_os="vita")]
pub(crate) fn atmosphere75(s:&crate::Session)->Vec<AmbientSource>{
 use std::collections::BTreeMap;
 use p2_script::{Source,Objects};
 use p2_package::TagValue as T;
 #[repr(C)]
 struct Glow { pos:[f32;3], half_base:[f32;2], min_factor:f32, max_factor:f32, reach_sq:f32, rgb:[f32;3], slot:u32 }
 const _:()=assert!(std::mem::size_of::<Glow>()==48);
 unsafe extern "C"{
    fn atm_reset75();
    fn atm_sheet75(slot:u32,data:*const u8,w:u32,h:u32,corona:i32)->i32;
    fn atm_lamps75(data:*const Glow,n:u32);
    fn atm_weather75(data:*const Emitter421,slot:u32,rain:i32);
 }
 unsafe{atm_reset75()}
 let vm=&s.vm;
 let l=vm.loader();
 let Some(mid)=vm.active_package75().or_else(||l.loaded_id(&s.map)) else{report_line!("ATM75 missing level {}",s.map);return Vec::new()};
 let level=l.package(mid);
 report_line!("ATM75 active map={} package={}",s.map,level.name);
 let mut corona_slots = 0u32;
 let p=&level.package;
 let mut shapes=BTreeMap::<String,u32>::new();
 let mut lamps=Vec::new();let mut weather=Vec::new();let mut live=Vec::new();
 let mut actors=std::collections::HashMap::new();
 let mut identified=false;
 let mut surface=|key:String|->Option<u32>{
    let id=shapes.len()as u32;
    if id>=24&&!shapes.contains_key(&key){return None}
    Some(*shapes.entry(key).or_insert(id))
 };
 for e in &p.exports{
    let cls=p.object_name(e.class_index).unwrap_or_default();
    let rain=cls=="RainEffect";let air=rain||cls=="SnowEffect";
    let local=matches!(cls,"Emitter"|"P2Emitter"|"SteamEmitter"|"SmokeEmitterMap");
    if !air && !local && !matches!(cls,"Light"|"Spotlight"|"TriggerLight"|"MovableLight"){continue}
    let Ok(obj)=p.read_object(&level.data,e) else{continue};
    let get=|key:&str|lookup(p,&obj.properties,key);
    let flag=|name:&str|matches!(get(name),Some(T::Bool(true)));
    let fl=|name:&str,d:f32|match get(name){Some(T::Float(v)) if v.is_finite()=>*v,Some(T::Byte(b))=>*b as f32,_=>d};
    let first=|name:&str|->Option<i32>{
        let T::Other{kind:p2_package::tag::ARRAY,data}=get(name)? else{return None};
        let mut r=Reader::new(data);
        if r.count().ok()?==0{return None}
        r.compact().ok()
    };
    if flag("bDeleteMe"){continue}
    if air||local{
        if weather.len()>=96||flag("AutoDestroy"){continue}
        if air && (flag("bDisabled") || flag("bHidden")) { continue }
        let Some(T::Other{kind:p2_package::tag::ARRAY,data})=get("Emitters") else{continue};
        let mut r=Reader::new(data);
        let count=r.count().unwrap_or(0).min(if air{1}else{16});
        // Detect a spray system from its linked particle materials. Never turn
        // standalone impact, steam or muzzle sprites into looping water.
        let mut children76=Vec::with_capacity(count);
        for _ in 0..count{let Ok(id)=r.compact() else{break};children76.push(id);}
        let mut spray76=false;
        let mut wave76=false;
        if local{
            for &id in &children76{
                if id<=0 {continue}
                let Some(ex)=p.exports.get(id as usize-1) else{continue};
                if p.object_name(ex.class_index)!=Some("SpriteEmitter"){continue}
                let Ok(ob)=p.read_object(&level.data,ex) else{continue};
                if let Some(T::Object(tex))=lookup(p,&ob.properties,"Texture") && let Some(n)=p.object_name(*tex){
                    let k=n.to_ascii_lowercase();
                    spray76|=k.contains("waterblob")||k.contains("waterspray");
                    wave76|=k.contains("ripple");
                }
            }
        }
        let fountain76=spray76&&wave76;
        for (j,&index) in children76.iter().enumerate(){

            if index<=0||weather.len()>=96||local&&weather.len()>=92{continue}
            let Some(def) = ambient_sprite(p, &level.data, cls, j as u32, index, local)
                else { continue };
            let key=std::str::from_utf8(&def.texture).unwrap_or("").trim_end_matches('\0');
            let name=p.name(e.object_name);
            if !identified{
                for a in vm.actors(){
                    if vm.store.is_a(a,p2_vm::Kind::Emitter)&&!vm.store.is_deleted(a){
                        if let Some(short)=vm.store.object(a).path.rsplit('.').next(){actors.insert(short,a);}
                    }
                }
                identified=true;
            }
            let Some(&id)=actors.get(name) else{report_line!("ATM75 inactive {name}");continue};
            let Some(slot)=surface(key.to_owned()) else{continue};
            report_line!("ATM75 {name} {key} n={} life={:?} z={:?} size={:?} slot={slot} local={local}",def.max_particles,def.life,&def.velocity[4..],def.size);
            if fountain76{
                report_line!("WATER76 {name} layer={j} dir={} style={} offset={:?} count={} max={} rate={}",def.direction,def.style,def.offset,def.color_count,def.max_particles,def.rate);
            }
            weather.push((def, slot, if fountain76 {3} else if local {2} else {i32::from(rain)}));
            live.push(AmbientSource { actor: id, child_slot: local.then_some(j) });
        }
        continue
    }
    if !flag("bCorona")||lamps.len()>=1024{continue}
    let Some(r)=first("Skins").filter(|&x|x<0) else{continue};
    let Some(pos)=vector(get("Location")) else{continue};
    let Some(slot)=surface(p2_package::import_path(p,r.unsigned_abs() as usize-1)) else{continue};
    let draw_scale=fl("DrawScale",0.125)*512.;
    let Some(axis)=get("DrawScale3D").map_or(Some([1.;3]), |value| vector(Some(value))) else { continue };
    let half_base=[axis[0]*draw_scale,axis[1]*draw_scale];
    let min_factor=(fl("MinCoronaSize",0.)/10.).max(0.01);
    let max_factor=(fl("MaxCoronaSize",1000.)/10.).max(min_factor);
    let radius=fl("LightRadius",64.).max(0.);
    let reach_sq=if radius==0.{f32::INFINITY}else{(25.*(radius.trunc()+1.)).powi(2)};
    if !half_base.iter().all(|n|n.is_finite()&&*n>0.){continue}
    let rgb=crate::light_chroma016::light_chroma(fl("LightHue",0.) as u8,fl("LightSaturation",255.) as u8);
    corona_slots |= 1 << slot;
    lamps.push(Glow{pos,half_base,min_factor,max_factor,reach_sq,rgb,slot});
 }
 if shapes.is_empty(){return live}
 let mut gfx=l.clone();gfx.graphics500=true;
 let mut loaded=0;
 for (path,slot) in shapes{
    let ok=(||->Option<bool>{
        let (package,key)=path.split_once('.')?;
        let lid=gfx.load(package).ok()?;
        let src=gfx.package(lid);
        let i=src.package.export_by_path(key)?;
        let tex=if src.motion30(){src.with_export30(i,|pkg,bytes,e|{
            p2_assets::read_texture_window64(&mut Objects::new(&gfx),Source{package:pkg,data:bytes},bytes,e)
        })?}else{p2_assets::read_texture(&mut Objects::new(&gfx),Source{package:&src.package,data:&src.data},i).ok()?};
        let mip=tex.mips.iter().find(|a|!a.data.is_empty())?;
        if !(1..=1024).contains(&mip.width)||!(1..=1024).contains(&mip.height){return None}
        let pal=match tex.palette{
            Some(n) if n!=0=>{let (pid,idx)=gfx.loaded_export(lid,n)?;Some(gfx.package(pid).with_export30(idx,p2_assets::read_palette)?)},
            _=>None,
        };
        let (w,h,pix)=p2_assets::texture_rgba(&tex,pal.as_deref())?;
        if w!=mip.width||h!=mip.height||pix.len()!=w as usize*h as usize{return None}
        let corona = i32::from(corona_slots & (1 << slot) != 0);
        Some(unsafe{atm_sheet75(slot,pix.as_ptr().cast(),w,h,corona)!=0})
    })().unwrap_or(false);
    report_line!("ATM75 sheet={slot} path={path} ok={ok}");
    loaded+=usize::from(ok);
 }
 unsafe{
    atm_lamps75(lamps.as_ptr(),lamps.len()as u32);
    for (def,slot,rain) in &weather{atm_weather75(def,*slot,*rain);}
 }
 report_line!("ATM75 level={} coronas={} emitters={} sheets={loaded}",s.map,lamps.len(),live.len());
 live
}

