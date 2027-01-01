const BASE_MAPS29: &[(&str,u8)] = &[
    ("", 7),
    ("Brewery", 0),
    ("Bridge", 7),
    ("Church", 7),
    ("Compound", 7),
    ("CowPasture", 0),
    ("DogPound", 7),
    ("EastMall", 7),
    ("ElephantPreserve", 0),
    ("Estates", 7),
    ("forest", 7),
    ("Greenbelt1", 7),
    ("Greenbelt2", 7),
    ("Highlands", 7),
    ("HomeAtNight", 0),
    ("Hospital", 7),
    ("Industry", 7),
    ("Industry2", 7),
    ("Junkyard", 7),
    ("library1", 7),
    ("library2", 7),
    ("LowerParadise", 7),
    ("LowerParadise2", 0),
    ("LowerParadise3", 0),
    ("MilitaryBase", 0),
    ("MilitaryBase2", 0),
    ("MilitaryBase3", 7),
    ("MilitaryBase4", 7),
    ("Napalm", 7),
    ("parade", 7),
    ("parcelcenter", 7),
    ("police", 7),
    ("rwsblock", 7),
    ("slaughterhouse", 7),
    ("suburbs-1", 7),
    ("suburbs-2", 7),
    ("suburbs-3", 7),
    ("suburbs-4", 7),
    ("ToraBora", 7),
    ("underhub", 7),
    ("VincesHouse", 0),
    ("WestMall", 7),
];
const PL_MAPS29: &[(&str,u8)] = &[
    ("", 8),
    ("Brewery", 0),
    ("Hospital", 8),
    ("MilitaryBase4", 8),
    ("PL-BanditHideout", 8),
    ("PL-Brewery", 8),
    ("PL-Church", 8),
    ("PL-ColemanCave", 8),
    ("PL-Compound", 0),
    ("PL-Credits", 0),
    ("PL-EastMall", 8),
    ("PL-EndOfMonday", 0),
    ("PL-EndOfThursday", 0),
    ("PL-Estates", 8),
    ("PL-FinalBoss", 8),
    ("PL-forest", 8),
    ("PL-Greenbelt1", 8),
    ("PL-Greenbelt2", 8),
    ("PL-Hell_ent", 0),
    ("PL-Hell_Part1", 8),
    ("PL-Hell_Part2", 8),
    ("PL-Highlands", 8),
    ("PL-Industry", 8),
    ("PL-Industry2", 8),
    ("PL-Intro", 0),
    ("PL-Junkyard", 8),
    ("PL-JunkyardArena", 0),
    ("PL-JunkyardArena-Apoc", 8),
    ("PL-Meadow", 0),
    ("PL-Outro", 0),
    ("PL-Outro-AC", 0),
    ("PL-RoboFact", 8),
    ("PL-rwsblock", 8),
    ("PL-Saloon", 8),
    ("PL-suburbs-1", 8),
    ("PL-suburbs-2", 8),
    ("PL-suburbs-3", 8),
    ("PL-suburbs-4", 8),
    ("PL-ToraBora", 8),
    ("PL-underhub", 8),
    ("PL-WestMall", 8),
    ("PL-WinterWonderLand", 8),
    ("police", 8),
];

fn dev_start29(campaign:usize,index:i32)->RunResult<&'static str>{
    let &(start,_) = CAMPAIGNS27.get(campaign).ok_or("Unknown campaign")?;
    if index==0 {return Ok(start);}
    let maps = if campaign==3 {PL_MAPS29} else {BASE_MAPS29};
    let &(name,mask)=maps.get(index as usize).ok_or("Invalid DEV map index")?;
    if mask & (1<<campaign)==0 {return Err("Map unavailable in this campaign".into());}
    if TravelUrl::parse(start).map.eq_ignore_ascii_case(name) {return Ok(start);}
    Ok(name)
}

fn dev_travel29(s:&mut Session,index:i32,available:impl FnOnce(&str)->bool,loading:impl FnOnce(&str))->RunResult<TravelResult>{
    if index==0 {return Ok(TravelResult::Rejected("Select a destination".into()));}
    let dest=match dev_start29(s.campaign,index){
        Ok(name)=>name,
        Err(e)=>return Ok(TravelResult::Rejected(e.to_string())),
    };
    if TravelUrl::parse(dest).map.eq_ignore_ascii_case(&s.map){
        return Ok(TravelResult::Rejected("Already on this map".into()));
    }
    s.travel(&format!("{dest}?peer?DevTravel29"),available,loading)
}

fn dev_url29(campaign:usize,index:i32,day:i32)->RunResult<TravelUrl>{
    let selected=dev_start29(campaign,index)?;
    // The prologue sets up the first day. Explicit DEV stages skip the prologue,
    // preserving the requested map. Normal peer travel never uses this shortcut.
    let dest=match (campaign,index,day) {
        (3,0,0)=>"PL-Intro",
        (3,0,6)=>"PL-Hell_ent",
        (3,0,7)=>"PL-suburbs-3#ApocPad",
        _=>selected,
    };
    let class=CAMPAIGNS27[campaign].1;
    if !(0..=[5,2,7,7][campaign]).contains(&day){return Err("Invalid DEV day".into());}
    let mut url=TravelUrl::parse(&format!("{dest}?Game={class}"));
    if day>0 {url.options.push(format!("SetDay={day}"));}
    Ok(url)
}

fn dev_prepare29(s:&mut Session,url:&TravelUrl)->RunResult<TravelUrl>{
    let (info,_)=info_state28(&s.vm)?;
    let mut clean=url.clone();
    clean.options.retain(|o|o!="DevTravel29");
    s.vm.store.set(info,"bForceNoLoadingScreen",Value::Bool(true));
    s.vm.event(info,"SendPlayerTo",[
        Value::Object(Some(s.player)),Value::Str(clean.text().into()),Value::Bool(false)
    ])?;
    let departure020=s.camera()?;
    let sent=TravelUrl::parse(&s.take_travel(departure020).ok_or("DEV: no travel from SendPlayerTo")?);
    if !sent.map.eq_ignore_ascii_case(&clean.map){
        return Err("DEV: destination unexpectedly changed".into());
    }
    Ok(sent)
}

