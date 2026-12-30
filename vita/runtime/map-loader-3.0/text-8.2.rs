// Game text is loaded once per active package root, before the first playable frame.
// Selection and the statistics screen never read the memory card.
use super::{GameVm,ObjectId,Value};
use p2_package::Ini;
use std::{path::{Path,PathBuf},sync::{Arc,Mutex}};

#[derive(Default)]
pub(super) struct Labels {
    files:Vec<Ini>,
    russian:bool,
}
static ACTIVE:Mutex<Option<(PathBuf,Arc<Labels>)>>=Mutex::new(None);
pub(super) fn current()->Arc<Labels>{
    ACTIVE.lock().unwrap().as_ref().map(|(_,x)|Arc::clone(x)).unwrap_or_default()
}
pub(super) fn init(base:&Path,dir:&Path){
    if ACTIVE.lock().unwrap().as_ref().is_some_and(|(loaded,_)|loaded==dir){return}
    let mut labels=Labels::default();
    let mut add=|root:&Path,file:&str|{
        let ini=super::pc510::ini65(root,file);
        labels.files.push(ini);
    };
    if dir!=base{
        for f in ["PLGame.int","PLInventory.int","PLPawns.int"]{add(dir,f);}
    }
    for f in ["Postal2Game.int","GameTypes.int","Inventory.int","AWInventory.int","AWPStuff.int",
              "EDStuff.int","P2R.int","Postal2Holidays.int","PostalArcade.int"]{
        // PL ships its own System directory. Prefer that copy, using the base
        // directory only for packages omitted by the expansion.
        let root=if dir==base||dir.join("System").join(f).is_file(){dir}else{base};
        add(root,f);
    }
    labels.russian=[("StatsScreen","PeopleKilled"),("PistolWeapon","ItemName"),("MapInv","PowerupName")]
        .iter().any(|(section,key)|labels.get(section,key).is_some_and(|s|s.chars().any(|c|matches!(c,'А'..='я'|'ё'|'Ё'))));
    report_line!("TEXT67 packages={} ru={}",labels.files.len(),labels.russian);
    *ACTIVE.lock().unwrap()=Some((dir.into(),Arc::new(labels)));
}
fn clean(value:&str)->Option<&str>{
    let s=value.trim().trim_matches('"').trim();
    (!s.is_empty()&&s.len()<1024&&!s.contains('\u{fffd}')&&!s.chars().any(char::is_control)).then_some(s)
}
impl Labels{
    pub(super) fn get(&self,sec:&str,key:&str)->Option<&str>{
        self.files.iter().find_map(|f|f.get(sec,key).and_then(clean))
    }
    pub(super) fn by_class(&self,vm:&GameVm,id:ObjectId,key:&str)->Option<&str>{
        let st=&vm.store;
        let mut class=st.object(id).class;
        for _ in 0..64{
            let Some(c)=class else{break};
            let def=st.class(c);
            if let Some(s)=self.get(st.name(def.name),key){return Some(s)}
            class=def.super_class;
        }
        None
    }
    pub(super) fn title(&self,vm:&GameVm,id:ObjectId,item:bool)->Option<&str>{
        let st=&vm.store;
        let c=st.name(st.object(id).class_name);
        let key=if item{"PowerupName"}else{"ItemName"};
        if let Some(s)=self.get(c,key).or_else(||if item{self.get(c,"ItemName")}else{None}){return Some(s)}
        if item&&c=="LeprechaunGaryInv"{return Some(if self.russian{"Лепрекон"}else{"Leprechaun"})}
        if item&&c=="VaseInv"&&!self.russian{return Some("Vase")}
        // A handful of stock DEV-only inventory classes have no title entry.
        if self.russian{
            match c{
                "VaseInv"=>return Some("Ваза"),"FlavinInv"=>return Some("Мешок с сюрпризом"),
                "MedKitInv"=>return Some("Аптечка"),"KevlarInv"|"BodyArmorInv"=>return Some("Бронежилет"),
                _=>{}
            }
        }
        self.by_class(vm,id,key)
    }
    pub(super) fn stat(&self,vm:&GameVm,screen:ObjectId,key:&str)->Option<&str>{
        self.by_class(vm,screen,key).or_else(||self.get("StatsScreen",key))
            .or_else(||self.get("AWStatsScreen",key))
    }
    pub(super) fn rank(&self,vm:&GameVm,state:ObjectId,en:&str)->Option<&str>{
        let st=&vm.store;
        let mut class=st.object(state).class;
        for _ in 0..64{
            let c=class?;
            let def=st.class(c);
            for ini in &self.files{
                for (key,value) in ini.section(st.name(def.name)){
                    if key.ends_with("Ranking")
                        && matches!(st.get(state,key.as_str()),Some(Value::Str(t)) if &*t==en)
                        && let Some(local)=clean(value){return Some(local)}
                }
            }
            class=def.super_class;
        }
        None
    }
    pub(super) fn difficulty(&self,vm:&GameVm,info:ObjectId,diff:i32,name:&str)->String{
        // GetDiffName can remap index 10 to several different game modes.
        let base=name.trim_end_matches(" [E]");
        let flag=&name[base.len()..];
        if let Some(Value::Str(custom))=vm.store.get(info,"CustomDifficultyName")
            && !custom.is_empty() && base.starts_with(&*custom)
            && let Some(local)=self.by_class(vm,info,"CustomDifficultyName"){
            return format!("{local}{}{}", &base[custom.len()..],flag)
        }
        let mut index=diff;
        if let Some(Value::Array(names))=vm.store.get(info,"DifficultyNames")
            && let Some(i)=names.iter().position(|v|matches!(v,Value::Str(s) if &**s==base)){index=i as i32}
        self.by_class(vm,info,&format!("DifficultyNames[{index}]")).map_or_else(||name.into(),|s|format!("{s}{flag}"))
    }
}
