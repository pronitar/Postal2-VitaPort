//! Handheld projection of StatsScreen, AWStatsScreen, AWPStatsScreen and PLStatsScreen.
//! Only values are retained. The screen owns gamest after SendPlayerTo clears TheGameState.
use super::{GameVm, ObjectId, Value};
use std::sync::Mutex;

const BASE:&str="PeopleKilled CopsKilled PeopleRoasted ElephantsKilled DogsKilled CatsKilled PistolHeadShot ShotgunHeadShot RifleHeadShot CatsUsed MoneySpent PeeTotal LimbsHacked HeadsLopped HeadsBattedOff BaliStabs ChainsawKills DoorsKicked TimesArrested DressedAsCop DogsTrained CopsLuredByDonuts";
const AW:&str="PeopleKilled ZombiesKilledOverall BryanSurvived FanaticsKilled ArmyKilled LostSledgeInCow KillElephantsScythe RifleHeadShot ShotgunHeadShot CatsUsed CatsKilled PeeTotal LimbsHacked HeadsLopped HeadsBattedOff BaliStabs ChainsawKills ZombiesResurrected";
const AWP:&str="PeopleKilled ZombiesKilledOverall ZombiesResurrected CopsKilled PeopleRoasted ElephantsKilled DogsKilled CatsKilled FanaticsKilled ArmyKilled ShotgunHeadShot RifleHeadShot CatsUsed LostSledgeInCow LimbsHacked HeadsLopped HeadsBattedOff BaliStabs ChainsawKills MoneySpent PeeTotal DoorsKicked TimesArrested DressedAsCop DogsTrained CopsLuredByDonuts";
const PL:&str="PeopleKilled ZombiesKilledOverall CockAsianKills PUKills FarciiKills RobotKills BanditKills SurvivalistKills CopsKilled PeopleRoasted AnimalKills ExecutionKills ShotgunHeadShot RifleHeadShot CatsUsed MoneySpentOnVendors SnowmenPeedOn LimbsHacked HeadsLopped ChainsawKills DoorsKicked NutShots BirdsFlipped TimesArrested DressedAsCop DogsTrained MonkeysLost";

#[repr(C)]
pub struct StatRow { pub label:[u8;256],pub value:[u8;384],pub style:i32 }
const _:()=assert!(size_of::<StatRow>()==644);
static ROWS:Mutex<Vec<[StatRow;2]>>=Mutex::new(Vec::new());

fn field<const N:usize>(s:&str)->[u8;N]{
    let mut out=[0;N];
    let mut n=(N-1).min(s.len());
    while !s.is_char_boundary(n){n-=1}
    out[..n].copy_from_slice(&s.as_bytes()[..n]);
    out
}
pub fn init(){
    ROWS.lock().unwrap().clear();
}
fn script(vm:&mut GameVm,id:ObjectId,name:&str,args:&[Value])->Option<Value>{
    let class=vm.store.object(id).class?;
    let function=vm.find_function(class,name).ok()??;
    vm.call(&function,Some(id),class,args.iter().cloned()).ok()?
}
fn string(v:Option<Value>)->String{
    match v{Some(Value::Str(s))=>s.to_string(),_=>String::new()}
}
fn prop(vm:&GameVm,id:ObjectId,key:&str)->String{string(vm.store.get(id,key))}
fn project(vm:&mut GameVm,player:ObjectId,finale:bool,rows:&mut Vec<[StatRow;2]>)->Option<()>{
    let info=vm.store.object_of(vm.level()?,"Game")?;
    let screen=vm.store.object_of(player,"MyStatsScreen")?;
    let state=vm.store.object_of(screen,"gamest").or_else(||vm.store.object_of(info,"TheGameState"))?;
    let text=super::text67::current();
    let rank_ru=|vm:&GameVm,state:ObjectId,en:&str|->String{
        if en.is_empty(){String::new()}else{text.rank(vm,state,en).unwrap_or(en).into()}
    };
    let spec=match vm.store.name(vm.store.object(screen).class_name){
        "AWStatsScreen"=>AW,"AWPStatsScreen"=>AWP,"PLStatsScreen"=>PL,_=>BASE,
    };
    let classic=matches!(script(vm,info,"InClassicMode",&[]),Some(Value::Bool(true)));
    let mut push=|vm:&GameVm,key:&str,en:&str,ru:&str,style:i32,suffix:&str,ru_suffix:&str|{
        let name=prop(vm,screen,key);
        let name=if name.is_empty(){key}else{name.as_str()};
        let translated=text.stat(vm,screen,key).unwrap_or(name);
        rows.push([
            StatRow{label:field(&format!("{translated}{ru_suffix}")),value:field(ru),style},
            StatRow{label:field(&format!("{name}{suffix}")),value:field(en),style}
        ]);
    };
    for key in spec.split_ascii_whitespace(){
        if classic && spec!=PL && matches!(key,"HeadsBattedOff"|"BaliStabs"|"ChainsawKills"){continue}
        let property=if key=="HeadsBattedOff"{"BaseballHeads"}else{key};
        let n=vm.store.int_of(state,property);
        if matches!(key,"BryanSurvived"|"KillElephantsScythe"){
            let flag=if n!=0{"YesStr"}else{"NoStr"};
            let v=prop(vm,screen,flag);
            push(vm,key,&v,text.stat(vm,screen,flag).unwrap_or(&v),0,"","");
        }else{
            let v=match key{
                "PeeTotal"=>format!("{:.1}",n as f64*0.1),
                _ if vm.store.get(state,property).is_none()=>"--".into(),
                _=>n.to_string()
            };
            push(vm,key,&v,&v,0,"","");
        }
    }
    let game=prop(vm,info,"GameName");
    let game=if classic && spec!=PL{format!("{} {}",game,prop(vm,screen,"classicmode"))}else{game};
    let mut campaign=text.by_class(vm,info,"GameName").unwrap_or(&game).to_owned();
    if classic && spec!=PL && let Some(suffix)=text.by_class(vm,info,"ClassicSaveText"){
        if !campaign.ends_with(suffix){campaign.push(' ');campaign.push_str(suffix);}
    }
    push(vm,"GameMode",&game,&campaign,0,"","");
    let diff=vm.store.int_of(state,"GameDifficulty");
    let name=string(script(vm,info,"GetDiffName",&[Value::Int(diff)]));
    let name=if name.is_empty(){diff.to_string()}else{name};
    push(vm,"Difficulty",&name,&text.difficulty(vm,info,diff,&name),0,"","");
    let day=prop(vm,screen,"dayname");
    if spec!=PL && !day.is_empty(){
        let names=["Понедельник","Вторник","Среда","Четверг","Пятница","Суббота","Воскресенье"];
        let n=vm.store.int_of(state,"StartDay") as usize;
        let ru=text.by_class(vm,info,"DayNames").and_then(|s|s.trim_matches(['(',')']).split(',').nth(n))
            .map(|s|s.trim().trim_matches('"')).filter(|s|!s.is_empty())
            .or_else(||names.get(n).copied()).unwrap_or(&day);
        push(vm,"StartDay",&day,ru,0,"","");
    }
    if !finale{return Some(())}
    let cheats=vm.store.int_of(state,"CheatCodesUsed");
    if spec==BASE && cheats>0{
        let n=cheats.to_string();
        push(vm,"CheatsUsed",&n,&n,1,"","");
    }
    if !matches!(script(vm,state,"DidPlayerCheat",&[]),Some(Value::Bool(true))){
        let speed=if spec==AW{String::new()}else{string(script(vm,state,"GetPlayerRankingSpeedRun",&[]))};
        let segment=string(script(vm,state,"GetSingleSegmentString",&[]));
        let clock=["HoursPlayed","MinutesPlayed","SecondsPlayed"].map(|k|string(script(vm,state,k,&[]))).join(":");
        let value=format!("{clock} {segment}");
        let ru=format!("{clock} {}",rank_ru(vm,state,&segment));
        let style=if vm.store.flag_of(info,"bStrictTime"){3}else if !speed.is_empty(){2}else{0};
        push(vm,"TimeElapsed",value.trim(),ru.trim(),style,&format!(" {speed}"),&format!(" {}",rank_ru(vm,state,&speed)));
    }
    let mods=string(script(vm,state,"GetModList",&[]));
    if !mods.is_empty(){push(vm,"ModsUsed",&mods,&mods,4,"","")}
    let mut rank=prop(vm,screen,"PlayerRank");
    if rank.is_empty(){rank=string(script(vm,state,"GetPlayerRanking",&[]))}
    push(vm,"Ranking",&rank,&rank_ru(vm,state,&rank),5,"","");
    if matches!(script(vm,info,"FinallyOver",&[]),Some(Value::Bool(true))){
        push(vm,"CheatsNow","","",6,"","");
    }
    Some(())
}
pub fn capture(vm:&mut GameVm,player:ObjectId,finale:bool){
    let mut rows=Vec::with_capacity(36);
    if project(vm,player,finale,&mut rows).is_none(){report_line!("Statistics: no active screen or state")}
    report_line!("Statistics: {} rows, final={finale}",rows.len());
    *ROWS.lock().unwrap()=rows;
}
pub fn set_access(access:i32){
    if access<=0 || access&1==0 {ROWS.lock().unwrap().retain(|pair|pair[0].style!=6)}
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn stats_row212(index:i32,english:i32,out:*mut StatRow)->i32{
    let rows=ROWS.lock().unwrap();
    if !out.is_null(){
        if let Some(row)=rows.get(index as usize){
            unsafe{std::ptr::copy_nonoverlapping(&row[usize::from(english!=0)],out,1);}
        }else{return 0}
    }
    rows.len() as i32
}
