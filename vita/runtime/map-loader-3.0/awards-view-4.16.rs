//! Runtime projection of the two user-supplied catalogs into the Vita menu.
//! No VM pointer or package handle is retained by the frontend.
use std::{sync::Mutex, path::Path, collections::VecDeque, time::Instant, ffi::{CStr,c_char}};
use p2_vm::awards211::{Event, Profile};
use super::{RunResult, awards_client::{self, ATLAS_WIDTH, ATLAS_HEIGHT, Catalog, Row}};

#[repr(C)]
pub struct Award {
    title: [u8;192], description:[u8;512],
    unlocked:i32,hidden:i32,current:i32,target:i32,key:[u8;96],
}
const _: () = assert!(size_of::<Award>()==816);
fn field<const N:usize>(s:&str)->[u8;N] {
    let mut dst=[0;N];
    let mut n=s.len().min(N-1);
    while !s.is_char_boundary(n){n-=1}
    dst[..n].copy_from_slice(&s.as_bytes()[..n]);dst
}
struct Entry {
    key:String, stat:String, goal:i32, hidden:bool, icons:[i32;2],
    titles:[String;2], descriptions:[String;2],
    unlocked:bool,current:i32,target:i32,
}
impl Entry {
    fn refresh(&mut self,profile:&Profile){
        self.unlocked=profile.unlocked(&self.key);
        let (reported,total)=profile.progress(&self.key).unwrap_or_default();
        self.target=if self.goal>0{self.goal}else{total};
        self.current=if self.unlocked{self.target}else{
            let tracked=if self.stat.is_empty(){0}else{
                profile.stat_int(&self.stat).max(profile.stat_float(&self.stat).floor() as i32)
            };
            reported.max(tracked).clamp(0,self.target)
        };
    }
    fn export(&self,english:i32)->Award{
        let lang=(english!=0) as usize;
        let concealed=self.hidden&&!self.unlocked;
        Award{title:field(if concealed{""}else{&self.titles[lang]}),
              description:field(if concealed{""}else{&self.descriptions[lang]}),
              unlocked:self.unlocked as i32,hidden:self.hidden as i32,
              current:if concealed{0}else{self.current},target:if concealed{0}else{self.target},
              key:field(if concealed{""}else{&self.key})}
    }
}
#[derive(Default)]
struct View {
    heston79b:bool,
    rows:[Vec<Entry>;2],
    catalogs:[bool;2],
    events:VecDeque<(usize,usize)>,
    tiles:Vec<Box<[u8]>>,
}
static VIEW:Mutex<Option<View>>=Mutex::new(None);
impl From<Row> for Entry {
    fn from(row:Row)->Self {
        let data=row.data;
        let [title,description]=row.localized;
        Self{
            key:data.key,stat:data.stat,goal:data.goal.ceil() as i32,hidden:data.hidden,icons:row.slots,
            titles:[title.unwrap_or_else(||data.name.clone()),data.name],
            descriptions:[description.unwrap_or_else(||data.description.clone()),data.description],
            current:0,target:0,unlocked:false,
        }
    }
}

fn refresh(v:&mut View,p:&Profile){
    v.heston79b=p.unlocked("HestonworldEnding");
    for item in v.rows.iter_mut().flatten(){item.refresh(p);}
}
#[cfg(target_os="vita")]
#[unsafe(no_mangle)]
pub extern "C" fn awards_reset41()->i32 {
    let game=super::vita_console::game341();
    let mut profile=Profile::default();
    if let Err(e)=profile.open(game).and_then(|_|profile.reset41()){
        report_line!("Achievement reset failed: {e}");return 0;
    }
    if let Ok(mut guard)=VIEW.lock() && let Some(view)=guard.as_mut(){
        for (rows,loaded) in view.rows.iter_mut().zip(view.catalogs){
            if !loaded{rows.clear();}
        }
        view.events.clear();refresh(view,&profile);
    }
    1
}
pub(super) fn init(game:&Path){
    let started=Instant::now();
    let mut profile=Profile::default();
    if let Err(error)=profile.open(game){
        report_line!("Achievements profile unavailable: {error}");
    }
    let mut view=match awards_client::read(game){
        Ok(Catalog{rows,tiles})=>View{
            catalogs:std::array::from_fn(|set|!rows[set].is_empty()),
            rows:rows.map(|set|set.into_iter().map(Entry::from).collect()),
            tiles,..View::default()
        },
        Err(error)=>{
            report_line!("AWARDS013 package catalog: {error}, profile only");
            let mut view=View::default();
            for key in profile.earned_keys53c(){
                view.rows[0].push(Entry{key:key.into(),stat:String::new(),goal:0,hidden:false,
                    icons:[-1,-1],titles:[key.into(),key.into()],
                    descriptions:["Открыто в профиле".into(),"Unlocked in profile".into()],
                    unlocked:true,current:0,target:0});
            }
            view
        }
    };
    refresh(&mut view,&profile);
    report_line!("AWARDS013 base={} PL={} icons={} us={}",view.rows[0].len(),view.rows[1].len(),
        view.tiles.len(),started.elapsed().as_micros());
    let mut slot=VIEW.lock().unwrap_or_else(|e|e.into_inner());
    *slot=Some(view);
}

// The destination is the Vita texture's tightly packed, writable RGBA8 data.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn awards_atlas013(rgba:*mut u8,bytes:usize)->i32{
    if rgba.is_null() || bytes!=ATLAS_WIDTH*ATLAS_HEIGHT*4{return 0}
    let Ok(mut slot)=VIEW.lock() else{return 0};
    let Some(view)=slot.as_mut() else{return 0};
    if view.tiles.is_empty(){return 0}
    let destination=unsafe{std::slice::from_raw_parts_mut(rgba,bytes)};
    Catalog::copy_atlas(&view.tiles,destination);
    view.tiles.clear();
    1
}
pub(super) fn link(p:&mut Profile,game:&Path){
    if let Err(e)=p.open(game){report_line!("Achievements profile unavailable: {e}");}
    if let Ok(mut guard)=VIEW.lock() && let Some(view)=guard.as_mut(){
        view.events.clear();refresh(view,p);
    }
}
pub(super) fn pump(p:&mut Profile,campaign:usize,last:&mut Instant,end:bool){
    let mut changed=false;
    let mut immediate=false;
    let set=(campaign==3) as usize;
    while let Some(event)=p.pop_event(){
        changed=true;
        let key=match event{
            Event::Unlock(name)=>{immediate=true;report_line!("Achievement granted {name}");name},
            Event::Progress(name,_,_)=>name,
        };
        if let Ok(mut view)=VIEW.lock() && let Some(v)=view.as_mut()
            && let Some(i)=v.rows[set].iter().position(|row|row.key.eq_ignore_ascii_case(&key)){
            v.events.retain(|&item|item!=(set,i));
            if p.unlocked(&key)||!v.rows[set][i].hidden{v.events.push_back((set,i));}
        }
    }
    let due=p.dirty()&&(immediate||end||last.elapsed().as_secs()>=5);
    if changed||due{
        if let Ok(mut view)=VIEW.lock() && let Some(v)=view.as_mut(){refresh(v,p);}
        if due{
            if let Err(e)=p.flush(){report_line!("Achievements save failed: {e}");}
            *last=Instant::now();
        }
    }
}
fn set(c:i32)->Option<usize>{(0..=3).contains(&c).then_some((c==3) as usize)}
#[unsafe(no_mangle)]
pub extern "C" fn awards_count211(c:i32)->i32{
    let Some(k)=set(c) else{return -1};
    VIEW.lock().ok().and_then(|v|v.as_ref().map(|b|b.rows[k].len() as i32)).unwrap_or(-1)
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn awards_get211(c:i32,i:i32,en:i32,out:*mut Award)->i32{
    let Some(k)=set(c) else{return -1};
    if out.is_null(){return -1}
    let Ok(v)=VIEW.lock() else{return -1};
    let Some(book)=v.as_ref() else{return -1};
    let Some(e)=book.rows[k].get(i as usize) else{return 0};
    unsafe{out.write(e.export(en))};1
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn awards_pop211(en:i32,out:*mut Award)->i32{
    if out.is_null(){return -1}
    let Ok(mut v)=VIEW.lock() else{return -1};
    let Some(book)=v.as_mut() else{return 0};
    let Some((k,i))=book.events.pop_front() else{return 0};
    unsafe{out.write(book.rows[k][i].export(en))};1
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn awards_slot211(key:*const c_char)->i32{
    if key.is_null(){return -1}
    let Ok(key)=unsafe{CStr::from_ptr(key)}.to_str() else{return -1};
    let Ok(v)=VIEW.lock() else{return -1};
    let Some(book)=v.as_ref() else{return -1};
    book.rows.iter().flatten().find(|row|row.key==key && (!row.hidden||row.unlocked))
      .map(|r|r.icons[r.unlocked as usize]).unwrap_or(-1)
}

// When the client catalog was unavailable, try the active manager's defaults.
pub(super) fn from_vm500(vm:&super::GameVm,player:super::ObjectId)->RunResult<()>{
    let set=vm.loader().loaded_id("PLGame").is_some() as usize;
    let mut slot=VIEW.lock().unwrap_or_else(|e|e.into_inner());
    let view=slot.get_or_insert_with(Default::default);
    if view.catalogs[set]{return Ok(())}
    let catalog=super::awards_catalog::catalog(vm,player)?;
    let mut list=Vec::new();
    for row in catalog.into_iter().filter(|r|!r.ignored) {
        if row.key.len()>=96 || !row.goal.is_finite() || !(0.0..=i32::MAX as f32).contains(&row.goal)
            || list.len()>=210 {return Err("Invalid U achievement record".into())}
        let mut item=Entry::from(Row{data:row,localized:[None,None],slots:[-1;2]});
        item.refresh(&vm.awards);
        list.push(item);
    }
    if list.is_empty(){return Err("Missing U achievement records".into())}
    view.rows[set]=list;
    view.catalogs[set]=true;
    report_line!("AWARDS500 campaign={} entries={}",set,view.rows[set].len());
    Ok(())
}

#[cfg(target_os="vita")]
#[unsafe(no_mangle)]
pub extern "C" fn holidays_unlocked79b()->i32{
    VIEW.lock().ok().and_then(|v|v.as_ref().map(|b|b.heston79b as i32)).unwrap_or(0)
}
