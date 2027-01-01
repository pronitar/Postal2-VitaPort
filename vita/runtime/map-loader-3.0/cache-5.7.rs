// Owned inventory is discovered from the current pawn. Keep decoded UKX data,
// never copies of package files. Two visible entries stay pinned; inactive
// entries are bounded by both decoded size and count.
use std::sync::atomic::{AtomicUsize,Ordering};
const SPARE_LIMIT56:usize=56;
const SPARE_BYTES56:usize=19*1024*1024;
static DECODE56:AtomicUsize=AtomicUsize::new(0);
static SPARES56:Mutex<Vec<Batch55>>=Mutex::new(Vec::new());
static OWNED56:Mutex<Vec<ObjectId>>=Mutex::new(Vec::new());
pub(super) fn loads56()->usize{DECODE56.load(Ordering::Relaxed)}

fn describe56(vm:&GameVm,actor:ObjectId)->Option<(ObjectId,u32,&'static str)>{
    let st=&vm.store;
    if st.is_deleted(actor){return None}
    let mesh=st.object_of(actor,p2_vm::Prop::Mesh)?;
    let path=&st.object(mesh).path;
    let variant=if path.eq_ignore_ascii_case("MP_Weapons.MP_LS_Launcher"){
        ["BoxLauncherWeapon","AWPGrenadeLauncherWeapon","CatLauncherWeapon","NukeWeapon"]
            .into_iter().find(|class|st.is_a(actor,*class)).unwrap_or("")
    }else if path.eq_ignore_ascii_case("ED_Weapons.ED_Dusters_NEW") && st.is_a(actor,"FistsWeapon") && !st.is_a(actor,"DustersWeapon"){
        "FistsWeapon"
    }else{""};
    Some((mesh,key(path),variant))
}

fn decode56(s:&mut Session,bank:usize,mesh:ObjectId,hash:u32,variant:&str)->Option<Batch55>{
    decode63(s,bank,mesh,hash,variant,&mut None)
}
fn decode63(s:&mut Session,bank:usize,mesh:ObjectId,hash:u32,variant:&str,pool:&mut Option<Loader>)->Option<Batch55>{
    let (path,index)=DICT.get()?.lock().ok()?.get(&hash)?.clone();
    if !s.vm.store.object(mesh).path.eq_ignore_ascii_case(&path){return None}
    let root=super::retail422::packages(&s.root,false);
    let mut batch=batch500(&root,&path,index,&mut s.vm,bank,mesh,variant,pool)?;
    batch.bytes=s.vm.view_bytes56(mesh)?+batch.pixels.capacity()*2+size_of_val(&batch.sizes018)
        +batch.rig.model.uv.len()*20+batch.rig.inv.len()*48
        +batch.rig.vertex_wedges020.capacity()*size_of::<u16>()
        +batch.rig.model.parts.iter().map(|(_,i)|i.capacity()*2).sum::<usize>();
    Some(batch)
}
fn matches56(b:&Batch55,id:ObjectId,hash:u32,variant:&str)->bool{
    b.mesh==id && b.key==hash && b.variant==variant
}
fn trim56(s:&mut Session,spares:&mut Vec<Batch55>,pinned:&[ObjectId]){
    while spares.len()>SPARE_LIMIT56 || spares.iter().map(|b|b.bytes).sum::<usize>()>SPARE_BYTES56 {
        let old=spares.remove(0);
        if !pinned.contains(&old.mesh) && !spares.iter().any(|b|b.mesh==old.mesh){
            s.vm.release_view56(old.mesh);
        }
    }
}
fn park56(s:&mut Session,bank:usize,slot:&mut Option<Batch55>,mesh:ObjectId,hash:u32,variant:&str)->Option<()>{
    if slot.as_ref().is_some_and(|b|matches56(b,mesh,hash,variant)) && s.vm.view_mesh55(bank,mesh).is_some(){return Some(())}
    let mut cache=SPARES56.lock().ok()?;
    let mut entry=if let Some(i)=cache.iter().position(|b|matches56(b,mesh,hash,variant))
        && s.vm.view_mesh55(bank,mesh).is_some(){cache.remove(i)}
        else{decode56(s,bank,mesh,hash,variant)?};
    entry.visible=false;entry.dirty=true;entry.last=None;
    // Carry a single set of transform workspaces per visible bank. Parked
    // weapons keep their skinning inputs and UVs, not the last rendered frame.
    if let Some(active)=slot.as_mut(){
        entry.points=std::mem::take(&mut active.points);
        entry.wedges=std::mem::take(&mut active.wedges);
        entry.vertices=std::mem::take(&mut active.vertices);
        entry.vertices.clear();
        entry.vertices.reserve(entry.rig.vertex_wedges020.len());
    }
    if let Some(old)=slot.replace(entry){cache.push(old);}
    let mut pins=vec![mesh];
    if let Some(other)=BANKS55[1-bank].lock().ok()?.as_ref(){pins.push(other.mesh);}
    trim56(s,&mut cache,&pins);
    Some(())
}
fn return57(s:&mut Session,b:Batch55){
    s.vm.release_view56(b.mesh);
    {
        let path=prepared_key70(&s.vm.store.object(b.mesh).path,&b.variant);
        let data=Prepared57{rig:b.rig,pixels:b.pixels,sizes018:b.sizes018,total:b.total,source:b.source};
        let mut cache=PREFETCH57.lock().unwrap();
        if !cache.iter().any(|(p,_)|p==&path) && cache.iter().map(|(_,x)|cost57(x)).sum::<usize>()+cost57(&data)<=14*1024*1024{
            cache.push((path,data));
        }
    }
}
pub(super) fn release56(s:&mut Session){
    for lock in &BANKS55{
        if let Some(b)=lock.lock().unwrap().take(){return57(s,b);}
    }
    for b in SPARES56.lock().unwrap().drain(..){return57(s,b);}
    OWNED56.lock().unwrap().clear();
}
fn owned56(s:&mut Session,actor:ObjectId,bank:usize){
    let Some((mesh,hash,variant))=describe56(&s.vm,actor) else{return};
    let mut pins=Vec::new();
    for lock in &BANKS55{
        if let Some(b)=lock.lock().unwrap().as_ref(){
            if matches56(b,mesh,hash,variant){return}
            pins.push(b.mesh);
        }
    }
    let mut cache=SPARES56.lock().unwrap();
    if cache.iter().any(|b|matches56(b,mesh,hash,variant)){return}
    // Discovery must never open a package. A cold item is decoded on equip.
    let id70=prepared_key70(&s.vm.store.object(mesh).path,variant);
    if !PREFETCH57.lock().is_ok_and(|ready| ready.iter().any(|(path,_)|path.eq_ignore_ascii_case(&id70))){return}
    if let Some(b)=decode56(s,bank,mesh,hash,variant){
        cache.push(b);
        trim56(s,&mut cache,&pins);
    }
}
pub(super) fn warm56(s:&mut Session){
    let n=loads56();
    let mut item=s.vm.store.object_of(s.pawn,p2_vm::Prop::Inventory);
    OWNED56.lock().unwrap().clear();
    let mut seen=Vec::new();
    let foot=s.vm.store.object_of(s.pawn,"MyFoot");
    for _ in 0..256 {
        let Some(id)=item else{break};
        if seen.contains(&id){break}
        seen.push(id);
        item=s.vm.store.object_of(id,p2_vm::Prop::Inventory);
        if Some(id)!=foot && s.vm.store.is_a(id,p2_vm::Kind::Weapon) && SPARES56.lock().unwrap().len()<SPARE_LIMIT56{owned56(s,id,0);}

    }
    *OWNED56.lock().unwrap()=seen;
    for (bank,actor) in [s.vm.store.object_of(s.pawn,p2_vm::Prop::Weapon),foot].into_iter().enumerate(){
        if let Some(actor)=actor && let Some((mesh,hash,variant))=describe56(&s.vm,actor){
            let mut active=BANKS55[bank].lock().unwrap();
            let _=park56(s,bank,&mut active,mesh,hash,variant);
        }
    }
    let spares=SPARES56.lock().unwrap();
    report_line!("WARM56 map={} reads={} spare={} bytes={} foot={}",s.map,loads56()-n,spares.len(),
        spares.iter().map(|b|b.bytes).sum::<usize>(),BANKS55[1].lock().unwrap().is_some());
}

pub(super) fn pickup56(s:&mut Session){
    // Inventory is a linked list. 1337 appends; other scripts can insert
    // or remove anywhere. No new allocation on the common unchanged path.
    let mut previous=OWNED56.lock().unwrap();
    let mut item=s.vm.store.object_of(s.pawn,p2_vm::Prop::Inventory);
    let mut changed=false;
    for &old in previous.iter(){
        if item!=Some(old){changed=true;break}
        item=s.vm.store.object_of(old,p2_vm::Prop::Inventory);
    }
    if !changed && item.is_none(){return}
    let mut now=Vec::with_capacity(previous.len()+2);
    item=s.vm.store.object_of(s.pawn,p2_vm::Prop::Inventory);
    for _ in 0..256{
        let Some(id)=item else{break};
        if now.contains(&id){break}
        item=s.vm.store.object_of(id,p2_vm::Prop::Inventory);
        now.push(id);
        if !previous.contains(&id) && s.vm.store.is_a(id,p2_vm::Kind::Weapon){owned56(s,id,0);}
    }
    if now.len()>previous.len()+3 {report_line!("PICKUP517 old={} now={} cold=deferred",previous.len(),now.len());}
    *previous=now;
}

// Only for the explicit bulk developer grant, never on a normal pickup.
pub(super) fn grant63(s:&mut Session){
    let start=std::time::Instant::now();
    pickup56(s);
    let list=OWNED56.lock().unwrap().clone();
    let mut pool=None;
    let mut candidates=Vec::new();
    for &w in &list{
        if !s.vm.store.is_a(w,p2_vm::Kind::Weapon){continue}
        let Some((id,h,v))=describe56(&s.vm,w)else{continue};
        if BANKS55.iter().any(|b|b.lock().unwrap().as_ref().is_some_and(|b|matches56(b,id,h,v))){continue}
        if SPARES56.lock().unwrap().iter().any(|b|matches56(b,id,h,v)){continue}
        if !candidates.contains(&(id,h,v)){candidates.push((id,h,v));}
    }
    let held=candidates.len();
    let root=super::retail422::packages(&s.root,false);
    let mut cache=SPARES56.lock().unwrap();
    let mut bytes=cache.iter().map(|b|b.bytes).sum::<usize>();
    let mut ready=0;
    for (id,h,v) in candidates {
        if bytes+128*1024>SPARE_BYTES56 || cache.len()>=SPARE_LIMIT56{break}
        #[cfg(target_os="vita")]
        {
            unsafe extern "C"{fn dev_room63()->i32;}
            if unsafe{dev_room63()}==0{break}
        }
        if pool.is_none(){pool=open57(&root);}
        let Some(batch)=decode63(s,0,id,h,v,&mut pool)else{continue};
        if bytes+batch.bytes>SPARE_BYTES56{
            if !cache.iter().any(|b|b.mesh==id) && !BANKS55.iter().any(|b|b.lock().unwrap().as_ref().is_some_and(|b|b.mesh==id)){s.vm.release_view56(id);}
            break
        }
        bytes+=batch.bytes;cache.push(batch);ready+=1;
    }
    report_line!("DEV63 new={ready}/{held} cached={} bytes={bytes} ms={}",cache.len(),start.elapsed().as_millis());
}
