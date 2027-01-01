use std::path::{Path,PathBuf};
use super::{CAMPAIGNS27,RunResult,map_name};
#[path="directory-5.9.rs"]mod directory;
pub(super) fn path(root:&Path,campaign:usize,n:i32)->PathBuf{
 root.join(if campaign==3{"Paradise Lost/PLSave"}else{"Save"}).join(format!("Save{n}.usa"))
}
fn info(file:&Path)->RunResult<(usize,String)>{
 let mut d=directory::Directory59::open(file)?;
 let p=&d.pkg;
 if (p.summary.version,p.summary.licensee)!=(118,2){return Err("unexpected UE2 version".into())}
 let i=p.exports.iter().position(|e|p.object_name(e.class_index)==Some("Level")&&p.name(e.object_name)=="MyLevel").ok_or("no saved level")?;
 let data=d.data(i)?;
 let p=&d.pkg;
 let level=p2_assets::read_level(p,&data,&p.exports[i])?;
 let campaign=if level.url.options.iter().any(|o|o.as_bytes().get(..5).is_some_and(|s|s.eq_ignore_ascii_case(b"game="))) {
    if level.url.options.iter().any(|o|o.eq_ignore_ascii_case("Game=PLGame.TWPGameInfo")){3}else{CAMPAIGNS27.iter().position(|(_,class)|level.url.options.iter().any(|o|o.eq_ignore_ascii_case(&format!("Game={class}")))).ok_or("different campaign")?}
 }else{
    let mut found=None;
    for e in &p.exports {
        let Some(name)=p.object_name(e.class_index) else{continue};
        let game=if name.eq_ignore_ascii_case("TWPGameInfo"){Some(3)}
         else{CAMPAIGNS27.iter().position(|(_,class)|class.rsplit('.').next().is_some_and(|s|name.eq_ignore_ascii_case(s)))};
        if let Some(game)=game{
            if found.is_some_and(|prior|prior!=game){return Err("ambiguous game mode".into())}
            found=Some(game);
        }
    }
    found.ok_or("missing saved game class")?
 };
 let map=map_name(&level.url.map).ok_or("invalid map name")?;
 Ok((campaign,map))
}
pub(super) fn inspect(root:&Path,campaign:usize,n:i32,backup:bool)->RunResult<(PathBuf,String)>{
 if !(0..=21).contains(&n)||campaign>=4{return Err("invalid PC slot".into())}
 let mut file=path(root,campaign,n);
 if backup{file.set_extension("bak");}
 let (kind,map)=info(&file)?;
 if kind!=campaign{return Err("wrong campaign".into())}
 Ok((file,map))
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pc_slot510(root:*const std::ffi::c_char,campaign:i32,n:i32,out:*mut u8)->i32{
 if root.is_null()||out.is_null()||!(0..=21).contains(&n)||!(0..4).contains(&campaign){return 0}
 let Ok(root)=(unsafe{std::ffi::CStr::from_ptr(root)}).to_str() else{return 0};
 let file=path(Path::new(root),campaign as usize,n);
 let bak=file.with_extension("bak");
 if !file.is_file()&&!bak.is_file(){return 0}
 if let Ok((kind,name))=info(&file).or_else(|_|info(&bak)){
  unsafe{std::ptr::copy_nonoverlapping(name.as_ptr(),out,name.len());*out.add(name.len())=0;}
  return kind as i32+1
 }
 -1
}

// The PC menu gets the original localized title, day and time from SlotInfoMgr.
// Save files remain directly loadable even if a different PC didn't copy the ini.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pc_labels511(root:*const std::ffi::c_char,pl:i32,out:*mut u8,days:*mut u8,dates:*mut u8){
 if root.is_null()||out.is_null()||days.is_null()||dates.is_null(){return}
 let dates=unsafe{std::slice::from_raw_parts_mut(dates,22*40)};dates.fill(0);
 let Ok(root)=(unsafe{std::ffi::CStr::from_ptr(root)}).to_str() else{return};
 let bytes=unsafe{std::slice::from_raw_parts_mut(out,22*224)};
 bytes.fill(0);
 let day=unsafe{std::slice::from_raw_parts_mut(days,22)};day.fill(0);
 let file=Path::new(root).join(if pl!=0{"Paradise Lost/System/SavedGameInfo.ini"}else{"System/SavedGameInfo.ini"});
 if !std::fs::metadata(&file).is_ok_and(|f|f.len()<=256*1024){return}
 let Ok(data)=std::fs::read(file) else{return};
 let ini=p2_package::Ini::from_bytes(&data);
 for (n,item) in ini.get_all("FPSGame.SlotInfoMgr","Slots").take(22).enumerate(){
    let Some((_,tail))=item.split_once("Name=\"") else{continue};
    let Some((title,_))=tail.split_once("\"") else{continue};
    if title.is_empty()||title.len()>223||title.chars().any(|c|c.is_control()){continue}
    bytes[224*n..224*n+title.len()].copy_from_slice(title.as_bytes());
    if let Some(v)=item.split_once(",Time=\"").and_then(|(_,v)|v.split('"').next())
        && v.len()<40 && !v.chars().any(|c|c.is_control()) {
        dates[40*n..40*n+v.len()].copy_from_slice(v.as_bytes());
    }
    if let Some(v)=item.split_once(",Day=").and_then(|(_,v)|v.split(',').next()).and_then(|v|v.parse::<u8>().ok()).filter(|v|*v<7){day[n]=v+1;}
 }
}


pub(super) fn ini65(root:&Path,file:&str)->p2_package::Ini{
    if !file.bytes().all(|c|c.is_ascii_alphanumeric()||b"_- .".contains(&c))||file.contains(".."){return Default::default()}
    let sys=root.join("System");
    let path=sys.join(file);
    let p=if path.is_file(){path}else{
        let Some(p)=std::fs::read_dir(sys).ok().and_then(|it|it.flatten().find(|f|f.file_name().to_string_lossy().eq_ignore_ascii_case(file))) else{return Default::default()};
        p.path()
    };
    if !p.metadata().is_ok_and(|m|m.len()<=4<<20){return Default::default()}
    p2_package::Ini::from_bytes(&std::fs::read(p).unwrap_or_default())
}
fn put65(out:&mut [u8],s:&str){
    if s.is_empty()||s.len()>=out.len()||s.chars().any(|c|c.is_control()){return}
    out.fill(0);out[..s.len()].copy_from_slice(s.as_bytes());
}
fn caption65(root:&Path,pl:bool,map:&str,day:u8,name:&str,shell:&p2_package::Ini,game:&p2_package::Ini)->String{
    let mut fields=name.trim_start_matches('*').split(" - ").map(str::to_owned).collect::<Vec<_>>();
    if fields.len()<3{return name.into()}
    if let Some(days)=shell.get("MenuStart","Days"){
        let d=days.trim_matches(['(',')']).split(',').nth(day.saturating_sub(1) as usize).unwrap_or("").trim().trim_matches('"');
        if day>0&&!d.is_empty(){fields[0]=d.into();}
    }
    let file=format!("{map}.int");
    let mut ini=ini65(&if pl{root.join("Paradise Lost")}else{root.to_owned()},&file);
    if pl && ini.get("LevelInfo0","Title").is_none(){ini=ini65(root,&file)}
    if let Some(t)=ini.get("LevelInfo0","Title").or_else(||ini.get("LevelSummary","Title")).filter(|t|!t.is_empty()){fields[1]=t.to_owned();}
    let en=["Liebermode","Too Easy","Very Easy","Easy","Remedial","Average","Aggressive","Hard","Very Hard","Manic","Hestonworld","Insane-o","They Hate Me","POSTAL","Impossible","Ludicrous"];
    let diff=&fields[2];
    let base=diff.split(" [").next().unwrap_or("");
    if let Some(i)=en.iter().position(|v|v.eq_ignore_ascii_case(base)){
        if let Some(t)=game.get("P2GameInfoSingle",&format!("DifficultyNames[{i}]")){fields[2]=format!("{}{}",t,&diff[base.len()..]);}
    }
    if fields.get(3).is_some_and(|s|s.eq_ignore_ascii_case("A Week in Paradise")) && shell.get("MenuLoad","MenuTitleText").is_some_and(|s|s.contains('З')){fields[3]="Неделя в Раю".into()}
    format!("{}{}",if name.starts_with('*'){"*"}else{""},fields.join(" - "))
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn pc_menu65(path:*const std::ffi::c_char,pl:i32,labels:*mut u8,times:*mut i32,words:*mut u8,maps:*const u8){
    if maps.is_null()||path.is_null()||labels.is_null()||times.is_null()||words.is_null(){return}
    let Ok(s)=(unsafe{std::ffi::CStr::from_ptr(path)}).to_str()else{return};
    let root=Path::new(s);
    let labels=unsafe{std::slice::from_raw_parts_mut(labels,22*224)};
    let times=unsafe{std::slice::from_raw_parts_mut(times,22)};times.fill(0);
    let words=unsafe{std::slice::from_raw_parts_mut(words,10*256)};words.fill(0);
    let shell=ini65(root,"Shell.int");let game=ini65(root,"Postal2Game.int");
    for (i,(section,key)) in [("MenuSave","MenuTitleText"),("MenuLoad","MenuTitleText"),("MenuLoadSave","strSlotEmpty"),("MenuLoadSave","astrLabels[19]"),("MenuLoadSave","astrLabels[20]"),("MenuLoadSave","astrLabels[21]"),("MenuSave","strSlotHelp"),("MenuLoad","strSlotHelp"),("MenuLoadSave","strCheatSlotHelp")].into_iter().enumerate(){
        let text=shell.get(section,key).unwrap_or("").trim_start_matches("\\n");
        put65(&mut words[256*i..256*i+256],if i>=6{text.split_once(". ").map_or(text,|v|&text[..v.0.len()+1])}else{text});
    }
    put65(&mut words[9*256..],game.get("P2HUD","AutoSavingMessage").unwrap_or(""));
    let profiles=ini65(&if pl!=0{root.join("Paradise Lost")}else{root.to_owned()},"SavedGameInfo.ini");
    for (i,line) in profiles.get_all("FPSGame.SlotInfoMgr","Slots").take(22).enumerate(){
        let get=|k:&str|line.split_once(k).and_then(|(_,v)|v.split([',',')']).next()).unwrap_or("0").trim();
        times[i]=get("lTime=").parse().unwrap_or(0);
        let day=get("Day=").parse::<u8>().unwrap_or(0).saturating_add(1);
        let slot=&mut labels[i*224..(i+1)*224];
        let name=std::str::from_utf8(slot.split(|&v|v==0).next().unwrap_or(&[])).unwrap_or("");
        if name.is_empty(){continue}
        let data=unsafe{std::slice::from_raw_parts(maps.add(i*49),49)};
        if let Ok(map)=std::str::from_utf8(data.split(|&v|v==0).next().unwrap_or(&[])) && !map.is_empty(){
            let t=caption65(root,pl!=0,&map,day,name,&shell,&game);
            put65(slot,&t);
        }
    }
}
