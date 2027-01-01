//! One owner for immutable package data. No level, save, game-state or NPC
//! instantiation until the campaign and slot are final. The 8.3 worker owns a private loader until join.
use super::{Loader,Path,RunResult,Instant,GameVm,Value,TravelUrl};
use std::sync::{Mutex,OnceLock};

static RIGS:OnceLock<usize>=OnceLock::new();
static READY:Mutex<Option<Batch>>=Mutex::new(None);
static CLIPS414:OnceLock<()>=OnceLock::new();

pub fn clips414(game:&Path)->RunResult<()>{
    if CLIPS414.get().is_none(){
        super::input25::load(game)?;
        let _=CLIPS414.set(());
    }
    Ok(())
}

const MOTION:[&str;4]=["Characters","Animals","AWAnimals","AWCharacters"];
const WARM_MAX:u64=32*1024*1024;
#[cfg(target_os="vita")]
unsafe extern "C" {
    fn preload_room49(bytes:u32)->i32;
    fn memory_log49(label:*const std::ffi::c_char);
    fn scene_hint49(name:*const std::ffi::c_char,confirmed:i32);
    fn clip_budget49()->u32;
    fn scene_cancel49();
}
pub fn memory(label:&std::ffi::CStr){
    #[cfg(target_os="vita")]
    unsafe{memory_log49(label.as_ptr())}
    #[cfg(not(target_os="vita"))]
    let _=label;
}
pub(super) fn room(n:u32)->bool{
    #[cfg(target_os="vita")]
    {unsafe{preload_room49(n)!=0}}
    #[cfg(not(target_os="vita"))]
    {std::env::var("P2_ROOM49").ok().and_then(|s|s.parse::<u32>().ok()).is_none_or(|v|n<=v)}
}

pub fn rigs(game:&Path)->RunResult<usize>{
    if let Some(&n)=RIGS.get(){return Ok(n)}
    let n=p2_vm::install_rigs500(&super::retail422::packages(game,false)).ok_or("Invalid UKX skeletons")?;
    let _=RIGS.set(n);
    Ok(n)
}
pub fn index(dir:&Path,pl:bool)->RunResult<Loader>{
    let mut paths=["*.u","../Maps/*.fuk","../Textures/*.utx","../KarmaData/*.ka"].map(String::from).to_vec();
    if pl {paths.extend(["../../System/*.u","../../Maps/*.fuk","../../Textures/*.utx","../../KarmaData/*.ka"].map(String::from));}
    paths.push(if pl{"../../Animations/*.ukx"}else{"../Animations/*.ukx"}.to_owned());
    let mut loader=Loader::new(&dir.join("System"),&paths)?;
    loader.retain_scripts422(&script_list422(&loader,pl)?);
    Ok(loader)
}
pub fn classic51(loader:&Loader)->bool {
    loader.find("AWGame").is_none() && loader.find("AWCharacters").is_none()
}
pub fn motion51(loader: &Loader) -> impl Iterator<Item = &'static str> + use<> {
    body_motion51(loader).iter().copied().chain(
        ["heads", "MoreHeads", "AW_Heads"]
            .map(|name| loader.find(name).map(|_| name)).into_iter().flatten(),
    )
}

fn body_motion51(loader:&Loader)->&'static [&'static str] {
    // The global rig cache contains bones only. LinkSkelAnim also needs
    // the UKX export directory before it can resolve the native sequences.
    // Append to keep existing package order. Clip data stays demand-read.
    // AWPerson.ExtraAnims includes AW7Characters.holdbag. The skeleton
    // cache does not make holding_walk or holding_idle discoverable.
    // Append the optional package without renumbering existing motion sets.
    const MINI: &str = "Gary_Characters";
    const AW7: &str = "AW7Characters";
    const BASE: [&str; 3] = [MOTION[0], MOTION[1], MINI];
    const FULL: [&str; 6] = [MOTION[0], MOTION[1], MOTION[2], MOTION[3], MINI, AW7];
    const NO_MINI: [&str; 5] = [MOTION[0], MOTION[1], MOTION[2], MOTION[3], AW7];
    let mini=loader.find(MINI).is_some();
    if classic51(loader) {return if mini {&BASE} else {&MOTION[..2]}}
    match (mini,loader.find(AW7).is_some()) {
        (true,true)=>&FULL, (true,false)=>&FULL[..5],
        (false,true)=>&NO_MINI, (false,false)=>&MOTION,
    }
}
fn script_list422(loader:&Loader,pl:bool)->RunResult<Vec<&'static str>>{
    if !pl && classic51(loader) {
        // English 1337 System/Default.ini, active EditPackages (IpDrv and UWeb disabled).
        return Ok(vec!["Core","Engine","Fire","Editor","UWindow","UnrealEd","UDebugMenu",
            "FPSGame","BaseFX","Postal2Game","MoreGame","FX","Inventory","AIPack",
            "BasePeople","People","GameTypes","Shell"]);
    }
    let mut script_names:Vec<_>=include_str!("packages-4.16.csv").lines()
        .filter_map(|line|line.split('"').nth(1)?.strip_prefix("System/")?.strip_suffix(".u")).collect();
    if script_names.len()!=41 {return Err("Bad built-in package index".into());}
    if pl {script_names.extend(["PLBase","PLFX","PLInventory","PLPawns","PLGame","PLShell"]);}
    Ok(script_names)
}
pub fn scripts(loader:&Loader,pl:bool)->RunResult<Vec<String>>{
    let script_names=script_list422(loader,pl)?;
    let scripts:Vec<_>=loader.package_names().filter(|name|loader.find(name).is_some_and(|p|p.extension().is_some_and(|e|e.eq_ignore_ascii_case("u"))) && script_names.iter().any(|key|key.eq_ignore_ascii_case(name)))
        .map(str::to_owned).collect();
    if scripts.len()!=script_names.len(){return Err("Incomplete System packages. Check System and Paradise Lost/System or game/System and game/PL/System.".into());}
    Ok(scripts)
}
struct Batch{
    extra:u8,
    loader:Loader,root:std::path::PathBuf,order:Vec<String>,cursor:usize,
    bytes:u64,work_us:u64,peak_us:u64,started:Instant,
}
impl Batch{
    fn new(game:&Path)->RunResult<Self>{
        let loader=index(&super::retail422::packages(game,false),false)?;
        let mut order=motion51(&loader).map(str::to_owned).collect::<Vec<_>>();
        order.extend(scripts(&loader,false)?);
        Ok(Self{extra:0,loader,root:game.to_owned(),order,cursor:0,bytes:0,work_us:0,peak_us:0,started:Instant::now()})
    }
    fn extra414(&mut self)->RunResult<bool>{
        if self.extra>=1||!room(4*1024*1024){return Ok(false)}
        if self.extra==0{
            clips414(&self.root)?;
            report_line!("PRE414 shared clips ready");
            self.extra=1;
            return Ok(true)
        }
        Ok(false)
    }
    fn next(&mut self)->RunResult<bool>{
        let Some(name)=self.order.get(self.cursor) else{return self.extra414()};
        // The UKX reader loads compact object directories only. U files are
        // ordinary package payloads. Leave space for tables and parser scratch.
        let need=if self.cursor<motion51(&self.loader).count(){2*1024*1024}else{
            std::fs::metadata(self.loader.find(name).ok_or("missing preload file")?)?.len()
        };
        if self.bytes.saturating_add(need)>WARM_MAX || !room((need*2+2*1024*1024) as u32){return Ok(false)}
        let id=self.loader.load(name)?;
        self.bytes+=self.loader.package(id).data.resident_len() as u64;
        self.cursor+=1;
        Ok(true)
    }
}
pub fn step(game:&Path)->bool{
    let t=Instant::now();
    let mut b=READY.lock().unwrap();
    let initial=b.is_none();
    if initial{
        memory(c"warning");
        if !room(8*1024*1024){report_line!("PRE49 bypass low memory");return false}
        match Batch::new(game){
            Ok(m)=>*b=Some(m),
            Err(e)=>{report_line!("PRE49 cold fallback: {e}");return false}
        }
    }
    let item=b.as_mut().unwrap();
    let result=if initial{rigs(game).map(|_|true)}else{item.next()};
    let usecs=t.elapsed().as_micros() as u64;
    item.work_us+=usecs;
    item.peak_us=item.peak_us.max(usecs);
    match result{
        Ok(true)=>true,
        Ok(false)=>{
            report_line!("PRE49 ready packages={}/{} bytes={} work_us={} largest_us={} wall_ms={}",item.cursor,item.order.len(),item.bytes,item.work_us,item.peak_us,item.started.elapsed().as_millis());
            memory(c"warning_done");
            false
        }
        Err(e)=>{report_line!("PRE49 discard partial batch: {e}");*b=None;false}
    }
}
#[cfg(target_os="vita")]
#[unsafe(no_mangle)]
pub extern "C" fn warm_step49()->i32{step(super::vita_console::game341()) as i32}
pub fn consume(game:&Path,dir:&Path,pl:bool)->RunResult<Loader>{
    let batch=READY.lock().unwrap().take();
    if let Some(b)=batch {
        if !pl && b.root==game{
            report_line!("PRE49 transferred={} bytes={}",b.cursor,b.bytes);
            return Ok(b.loader)
        }
        // PL overrides base packages. Drop the entire tentative index
        // before opening the expansion, never keep two sets resident.
        report_line!("PRE49 released base index before campaign switch");
        drop(b);
    }
    index(dir,pl)
}
pub fn decline_base(){
    let batch=READY.lock().unwrap().take();
    if batch.is_some(){report_line!("PRE49 release base before PL restore");}
    drop(batch)
}
pub fn hint(name:&str,confirmed:bool){
    #[cfg(target_os="vita")]
    if let Ok(c)=std::ffi::CString::new(name){unsafe{scene_hint49(c.as_ptr(),confirmed as i32)}}
    #[cfg(not(target_os="vita"))]
    let _=(name,confirmed);
}

#[derive(Default)]
pub struct Gates(Vec<([f32;3],String)>);
impl Gates{
    pub fn from_vm(vm:&GameVm,current:&str)->Self{
        let mut gates=Vec::new();
        for a in vm.actors(){
            let Some(Value::Str(url))=vm.store.get(a,"URL") else{continue};
            if url.is_empty()||url.len()>256{continue}
            let Some(dest)=super::map_name(&TravelUrl::parse(&url).map) else{continue};
            if current.eq_ignore_ascii_case(&dest)||dest.len()>48||vm.loader().find(&dest).is_none(){continue}
            let xyz:[f32;3]=vm.store.location(a).into();
            if xyz.iter().all(|n|n.is_finite()){gates.push((xyz,dest))}
            if gates.len()==64{break}
        }
        report_line!("PRE49 {} travel candidates={}",current,gates.len());
        Self(gates)
    }
    pub fn nearest(&self,eye:[f32;3])->Option<&str>{
        let mut best=1350.0f32.powi(2);
        let mut next=None;
        for (xyz,name) in &self.0{
            let d=(xyz[0]-eye[0]).powi(2)+(xyz[1]-eye[1]).powi(2)+(xyz[2]-eye[2]).powi(2);
            if d<best{best=d;next=Some(name.as_str())}
        }
        next
    }
}
#[cfg(target_os="vita")]
pub fn maintenance(vm:&mut GameVm,gates:&Gates,eye:[f32;3],spare:bool){
    let budget=unsafe{clip_budget49()} as usize;
    let freed=vm.trim_clips49(budget);
    if freed!=0{
        let (_,clips,bytes)=vm.animation_memory33();
        report_line!("CACHE410 clip_budget={} dropped={} retained={} track_bytes={}",budget,freed,clips,bytes)
    }
    if !room(1024*1024){unsafe{scene_cancel49()};return}
    if spare && let Some(n)=gates.nearest(eye){hint(n,false)}
}


#[cfg(target_os="vita")]
mod warm83 {
    use super::*;
    use std::{path::PathBuf,thread::JoinHandle,sync::atomic::{AtomicBool,Ordering}};
    pub(super) struct Warm {
        pub root:PathBuf, pub loader:Loader, pub notify:usize, pub count:usize, pub bytes:u64,
    }
    static STOP:AtomicBool=AtomicBool::new(false);
    static JOB:Mutex<Option<JoinHandle<(Result<Option<Warm>,String>,u128)>>> = Mutex::new(None);
    pub(super) static DONE:Mutex<Option<Warm>>=Mutex::new(None);
    fn stopped()->bool{STOP.load(Ordering::Acquire)}
    fn prepare(game:&Path)->RunResult<Option<Warm>>{
        if stopped(){return Ok(None)}
        rigs(game)?;
        if stopped(){return Ok(None)}
        clips414(game)?;
        if stopped(){return Ok(None)}
        let mut loader=index(&super::super::retail422::packages(game,false),false)?;
        let mut bytes=0u64;
        for name in motion51(&loader){
            if stopped(){return Ok(None)}
            let id=loader.load(name)?;
            bytes+=loader.package(id).data.resident_len() as u64;
        }
        // Exactly the same import closure as the serial path, before the .u files.
        let notify=loader.load_imported(&["AnimNotify_Script"])?;
        let mut count=0;
        for name in scripts(&loader,false)? {
            if stopped(){break}
            let size=std::fs::metadata(loader.find(&name).ok_or("missing preload file")?)?.len();
            if bytes.saturating_add(size)>WARM_MAX {break}
            let id=loader.load(&name)?;
            bytes+=loader.package(id).data.resident_len() as u64;
            count+=1;
        }
        Ok(Some(Warm{root:game.to_owned(),loader,notify,bytes,count}))
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn menu_warm83(){
        let mut job=JOB.lock().unwrap();
        if job.is_some() || !room(100<<20){return}
        let game=super::super::vita_console::game341().to_owned();
        STOP.store(false,Ordering::Release);
        *job=std::thread::Builder::new().name("P2MenuWarm".into()).stack_size(1024*1024)
            .spawn(move||{
                let start=Instant::now();
                let result=prepare(&game).map_err(|e|e.to_string());
                (result,start.elapsed().as_micros())
            }).ok();
    }
    #[unsafe(no_mangle)]
    pub extern "C" fn cancel_menu_warm91(){
        STOP.store(true,Ordering::Release);
    }
    pub fn finish83(keep:bool){
        STOP.store(true,Ordering::Release);
        let start=Instant::now();
        if let Some(job)=JOB.lock().unwrap().take(){
            match job.join(){
                Ok((Ok(Some(w)),us))=>{
                    report_line!("MENU83 prepared={} bytes={} work_us={} join_us={} keep={}",w.count,w.bytes,us,start.elapsed().as_micros(),keep);
                    if keep{*DONE.lock().unwrap()=Some(w)}
                }
                Ok((Ok(None),us))=>report_line!("MENU83 stopped work_us={} join_us={}",us,start.elapsed().as_micros()),
                Ok((Err(e),_))=>report_line!("MENU83 fallback {e}"),
                Err(_)=>report_line!("MENU83 worker unavailable"),
            }
        }
    }
}
#[cfg(target_os="vita")]
pub use warm83::finish83;
pub fn consume83(game:&Path,dir:&Path,pl:bool)->RunResult<(Loader,Option<usize>)>{
    #[cfg(target_os="vita")]
    if let Some(w)=warm83::DONE.lock().unwrap().take(){
        if !pl && w.root==game && dir==super::retail422::packages(game,false){
            return Ok((w.loader,Some(w.notify)))
        }
    }
    Ok((consume(game,dir,pl)?,None))
}
