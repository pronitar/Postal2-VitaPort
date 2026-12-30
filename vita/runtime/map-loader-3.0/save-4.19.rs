use super::*;
use std::io::{self, Read, Write, BufWriter};
use std::fs::File;

// The PC death script uses a virtual "latest save" selector, not a map.
pub(super) fn continue_url46(text:&str,current:&str)->bool{
    let url=TravelUrl::parse(text);
    (url.map.is_empty() || url.map.eq_ignore_ascii_case(current))
        && url.portal.is_empty() && url.options.len()==1
        && url.options[0].eq_ignore_ascii_case("load=21")
}

const CHUNK:usize=16*1024;
const LIMIT:usize=12*1024*1024;

struct CheckedFile {
    file: File,
    compare: bool,
    len: usize,
    buf: Vec<u8>,
    cache: Option<Vec<u8>>,
}
impl Write for CheckedFile {
    fn write(&mut self, data:&[u8])->io::Result<usize>{
        if data.len()>LIMIT-self.len {return Err(io::Error::other("Save exceeds 12 MiB"))}
        if self.compare {
            for part in data.chunks(self.buf.len()) {
                let b=&mut self.buf[..part.len()];
                self.file.read_exact(b)?;
                if part!=b{return Err(io::Error::other("Save verification mismatch"))}
            }
        } else {
            self.file.write_all(data)?;
            if self.len+data.len()>CACHE413 {
                self.cache=None;
            }else if let Some(bytes)=self.cache.as_mut(){
                bytes.extend_from_slice(data);
            }
        }
        self.len+=data.len();
        Ok(data.len())
    }
    fn flush(&mut self)->io::Result<()>{self.file.flush()}
}

// Cache the exact submitted bytes if headroom permits. A larger snapshot
// still streams normally and uses the original two-pass comparison.
const CACHE413:usize=6*1024*1024;
const BLOCK413:usize=64*1024;
fn cache413()->Option<Vec<u8>> {
    #[cfg(target_os="vita")]
    {
        unsafe extern "C" {fn preload_room49(bytes:u32)->i32;}
        if unsafe{preload_room49((CACHE413+2*BLOCK413) as u32)}==0{return None}
    }
    #[cfg(not(target_os="vita"))]
    if std::env::var("P2_ROOM49").ok().and_then(|v|v.parse::<usize>().ok())
        .is_some_and(|n|n<CACHE413+2*BLOCK413){return None}
    let mut bytes=Vec::new();
    bytes.try_reserve_exact(CACHE413).ok()?;
    Some(bytes)
}
pub(super) fn verified_temp(save:&p2_vm::SaveGame,path:&Path)->RunResult<(usize,bool,u128,u128)>{
    let start=Instant::now();
    let cache=cache413();
    let block=if cache.is_some(){BLOCK413}else{CHUNK};
    let mut out=CheckedFile{file:File::create(path)?,compare:false,len:0,buf:Vec::new(),cache};
    save.encode_to41(BufWriter::with_capacity(block,&mut out))?;
    out.flush()?;
    #[cfg(not(target_os="vita"))]
    out.file.sync_all()?;
    let total=out.len;
    let cache=out.cache.take();
    drop(out);
    let write_us=start.elapsed().as_micros();
    let check=Instant::now();
    verify413(save,path,total,cache.as_deref())?;
    Ok((total,cache.is_some(),write_us,check.elapsed().as_micros()))
}
fn verify413(save:&p2_vm::SaveGame,path:&Path,total:usize,cache:Option<&[u8]>)->RunResult<()>{
    let block=if cache.is_some(){BLOCK413}else{CHUNK};
    let mut input=CheckedFile{file:File::open(path)?,compare:true,len:0,buf:vec![0;block],cache:None};
    if let Some(bytes)=cache {
        input.write_all(bytes)?;
    }else{
        save.encode_to41(BufWriter::with_capacity(CHUNK,&mut input))?;
    }
    if input.len!=total || input.file.read(&mut [0])?!=0{return Err("Save length mismatch".into())}
    Ok(())
}

// Tick only while the world is running. A slot requested on the same
// tick takes precedence without suppressing the pending travel autosave.
#[derive(Default)]
pub(super) struct Scheduled42 { left:u32 }
impl Scheduled42 {
    pub(super) fn schedule(&mut self, regular:bool){self.left=if regular {120}else{0};}
    pub(super) fn tick(&mut self, enabled:bool, manual:bool, ready:impl FnOnce()->bool)->bool {
        if !enabled { self.left=0; }
        if self.left==0 || manual {return false;}
        self.left-=1;
        if self.left!=0{return false;}
        if ready(){return true;}
        self.left=30;
        false
    }
}
pub(super) fn rotate42(path:&Path,temp:&Path,previous:&Path,recovered:bool)->RunResult<()> {
    // When recovering a .bak there may be a truncated primary. Do not
    // replace a readable backup with an obviously incomplete previous slot.
    if path.exists(){
        let len=path.metadata()?.len();
        if previous.exists() && (recovered || len<32 || len>LIMIT as u64) {
            std::fs::remove_file(path)?;
        } else {
            if previous.exists(){std::fs::remove_file(previous)?;}
            std::fs::rename(path,previous)?;
        }
    }
    if let Err(e)=std::fs::rename(temp,path){
        if !path.exists() && previous.exists(){let _=std::fs::rename(previous,path);}
        return Err(e.into());
    }
    Ok(())
}

// Steam 5100 P2GameInfoSingle.IsSaveAllowed, InNightmareMode and SaveGame.
// UI slot 4 is also writable manually. Only a scheduled save is free.
pub(super) fn allowed(s:&mut Session)->RunResult<bool>{
    let (info,_)=info_state28(&s.vm)?;
    let f=s.vm.find_object_function(info,"IsSaveAllowed")?.ok_or("Missing IsSaveAllowed")?;
    let class=s.vm.store.object(info).class.ok_or("Missing GameInfo class")?;
    Ok(s.vm.call(&f,Some(info),class,[Value::Object(Some(s.player)),Value::Bool(false)])?==Some(Value::Bool(true)))
}
pub(super) fn request(s:&mut Session,slot:i32,auto:bool)->RunResult<()>{
    if !allowed(s)?{return Err("Save restricted by GameInfo".into())}
    save27(s,if auto{121}else{slot})
}

pub(super) fn recoverable_scene419(from:&str,to:&str,warp:bool)->bool {
    !warp && from.eq_ignore_ascii_case("rwsblock") && to.eq_ignore_ascii_case("suburbs-1")
}

#[derive(Default)]
pub(super) struct SceneCheckpoint419 {status:i32,steps:u8}
impl SceneCheckpoint419 {
    pub(super) fn status(&self)->i32 {self.status}
    pub(super) fn save(&mut self,s:&mut Session)->RunResult<bool> {
        if self.status>0{return Ok(false)}
        let result=prepare_scene_checkpoint419(s,&mut self.steps).and_then(|_|request(s,4,true));
        self.status=if result.is_ok(){1}else{-1};
        result.map(|_|true)
    }
}
fn prepare_scene_checkpoint419(s:&mut Session,steps:&mut u8)->RunResult<()> {
    // At most thirty no-input start-up steps across all attempts. Stop on
    // the first frame where the ordinary GameInfo allows the checkpoint.
    const MAX_RECOVERY419:u8=30;
    let initial_health=s.vm.store.int_of(s.pawn,p2_vm::Prop::Health);
    loop {
        let st=&s.vm.store;
        let state=st.name(s.vm.state_name(s.player));
        if s.vm.paused()||s.finale.is_some()||s.reload46.is_some()||s.deferred_travel419.is_some()||
            st.object_of(s.player,"CurrentScreen").is_some()||st.object_of(s.player,p2_vm::Prop::Pawn)!=Some(s.pawn)||
            st.is_deleted(s.pawn)||st.is_deleted(s.player)||initial_health<=0||
            st.int_of(s.pawn,p2_vm::Prop::Health)!=initial_health||!matches!(state,"PlayerWalking"|"PlayerPrepSave"){
            return Err("Autosave unavailable while the player is not ready".into());
        }
        let view=s.camera()?;
        if view.external{return Err("Autosave unavailable during a camera sequence".into());}
        if player_can_use_cheats29(s)&&allowed(s)?{
            report_line!("RECOVERY419 GameInfo allowed autosave after {} no-input steps",*steps);
            return Ok(());
        }
        if *steps>=MAX_RECOVERY419{return Err("Save restricted by GameInfo".into());}
        *steps+=1;
        if let Some(url)=s.step(view,0,view.yaw,view.pitch)?{
            s.deferred_travel419=Some(url);
            return Err("Autosave cancelled because another transition is pending".into());
        }
    }
}
// Script references may have re-opened a sleeping .fuk after travel. Free
// those buffers before preparing the next map. Retain the current map, all
// package IDs and all live objects. Never unload the source on rejection.
pub(super) fn trim_maps(s:&mut Session){
    let loader=s.vm.loader();
    let stale:Vec<_>=loader.package_names()
        .filter(|n|!n.eq_ignore_ascii_case(&s.map))
        .filter_map(|n|loader.loaded_id(n))
        .filter(|&id|{let p=loader.package(id);p.path.extension().is_some_and(|x|x.eq_ignore_ascii_case("fuk")) && p.data.resident_len()>0})
        .collect();
    if stale.is_empty(){return}
    let mut next=loader.clone();
    for id in stale { report_line!("Travel evict stale map {}",next.package(id).name);next.sleep_map(id); }
    s.vm.set_loader(ResidentLoader(Arc::new(next)));
}

#[derive(Default)]
pub(super) struct Retry{
    url:Option<String>,
    held:bool,
    automatic:Option<Instant>,
}
impl Retry{
    pub(super) fn pending(&self)->bool{self.url.is_some()}
    pub(super) fn reject(&mut self,url:String,buttons:u32){
        if self.url.is_none(){self.automatic=Some(Instant::now());}
        self.url=Some(url);
        self.held=buttons&32!=0;
    }
    pub(super) fn manual_save(&self,s:&mut Session,slot:i32)->RunResult<()> {
        let Some(text)=&self.url else{return request(s,slot,false)};
        if info_state28(&s.vm).is_ok(){return request(s,slot,false)}
        let url=TravelUrl::parse(text);
        // Only a regular transition on foot can temporarily borrow the
        // travelling GameState to make a source-map checkpoint.
        if !url.options.iter().any(|option|option.eq_ignore_ascii_case("peer")) ||
            s.vm.store.name(s.vm.state_name(s.player))!="PlayerWalking" ||
            s.vm.store.object_of(s.player,"CurrentScreen").is_some(){
            return Err("Travel pending; retry before saving".into());
        }
        let st=&s.vm.store;
        let info=st.object_of(s.vm.level().ok_or("Missing source level")?,"Game").ok_or("Missing source GameInfo")?;
        let state=s.travel_state().ok_or("Travel pending; no carried state to save")?;
        if st.flag_of(state,"bChangeDayPostTravel")||st.is_deleted(state){
            return Err("Travel pending; complete the day change before saving".into());
        }
        let mut link=s.pawn;
        for _ in 0..256 {
            let item=st.object_of(link,p2_vm::Prop::Inventory).ok_or("Travelling game state missing from inventory")?;
            if item==state{
                let next=st.object_of(state,p2_vm::Prop::Inventory);
                if !s.vm.store.set(info,"TheGameState",Value::Object(Some(state))){
                    return Err("Cannot attach game state for checkpoint".into());
                }
                if !s.vm.store.set(link,"Inventory",Value::Object(next)){
                    s.vm.store.set(info,"TheGameState",Value::Object(None));
                    return Err("Cannot detach duplicate inventory link for checkpoint".into());
                }
                let result=request(s,slot,false);
                let inventory_restored=s.vm.store.set(link,"Inventory",Value::Object(Some(state)));
                let state_restored=s.vm.store.set(info,"TheGameState",Value::Object(None));
                if !inventory_restored||!state_restored{return Err("Cannot restore pending travel state".into());}
                return result;
            }
            link=item;
        }
        Err("Travelling game state inventory chain exceeds limit".into())
    }
    pub(super) fn poll(&mut self,buttons:u32)->Option<String>{
        let pressed=buttons&32!=0;
        let retry=(pressed && !self.held)||self.automatic.is_some_and(|t|t.elapsed().as_millis()>=1500);
        self.held=pressed;
        if retry{self.automatic=None;return self.url.clone()}
        None
    }
}
