// Sample display defaults on actual objects; pickup messages come from UE's event, not inventory deltas.
use super::{ObjectId, Session};
use p2_vm::Value;
#[repr(C)]
#[derive(Debug)]
pub(super) struct Status {
    armor:i32, wanted:f32, clock:f32, hint:i32,
    vest:[u8;48], item:[u8;48], weapon:[u8;48], ammo:[u8;32], class:[u8;48],
    pickup:[u8;48], message:[u8;256], first:[u8;256], second:[u8;256],offset:f32,amount:[u8;32],
    heart_x:f32, heart_y:f32, heart_catnip:i32,
}
fn field<const N:usize>(s:&str)->[u8;N]{
    let mut buf=[0;N];
    let len=s.floor_char_boundary(s.len().min(N-1));
    buf[..len].copy_from_slice(&s.as_bytes()[..len]);buf
}
fn string(v:Option<Value>)->[u8;256]{
    match v {Some(Value::Str(t))=>field(&t), _=>[0;256]}
}
pub(super) fn take_transition45(s:&mut Session)->Option<([u8;1024],f32)>{
    let (receiver,text,life)=s.vm.transition_hint45.take()?;
    (receiver==s.player).then(|| (field(&text),life))
}
pub(super) fn mode63(s:&Session)->[u8;96]{
    let st=&s.vm.store;
    if let Some(w)=st.object_of(s.pawn,p2_vm::Prop::Weapon) && !st.is_deleted(w) && st.flag_of(w,"bDisplayFireMode"){
        let mode=st.byte_of(w,"FireMode") as usize;
        if let Some(Value::Array(strings))=st.get(w,"FireModeStrings")
            && let Some(Value::Str(t))=strings.get(mode){return field(t);}
    }
    [0;96]
}
// ActivateItem gives a touching UseTrigger precedence over the selected item.
// The PC consumes that action even if the trigger is temporarily inactive.
pub(super) fn touching_use020(s: &Session, active_only: bool) -> Option<ObjectId> {
    let st = &s.vm.store;
    let pawn = st.object_of(s.player, p2_vm::Prop::Pawn)
        .filter(|&id| !st.is_deleted(id) && st.int_of(id, p2_vm::Prop::Health) > 0)?;
    if s.vm.paused() {
        return None;
    }
    st.objects_of(pawn, p2_vm::Prop::Touching).flatten().find(|&trigger| {
        !st.is_deleted(trigger) && st.is_a(trigger, "UseTrigger")
            && (!active_only || st.flag_of(trigger, "bInitiallyActive"))
    })
}

fn use_hint020(s: &mut Session) -> Option<([u8; 256], [u8; 256])> {
    let trigger = touching_use020(s, true)?;
    let st = &s.vm.store;
    let Value::Str(message) = st.get(trigger, "Message")? else { return None };
    if message.trim().is_empty() {
        return None;
    }
    let section = st.name(st.object(trigger).name);
    if s.use_labels020.as_ref().is_none_or(|(map, _)| map != &s.map) {
        let package_root = super::retail422::packages(&s.root, s.campaign == 3);
        let labels = super::pc510::ini65(&package_root, &format!("{}.int", s.map));
        s.use_labels020 = Some((s.map.clone(), labels));
    }
    let localized = s.use_labels020.as_ref()
        .and_then(|(_, labels)| labels.get(section, "Message"))
        .map(|line| line.trim().trim_matches('"').trim())
        .filter(|line| !line.is_empty() && !line.chars().any(char::is_control))
        .map_or([0; 256], field);
    Some((field(&message), localized))
}

impl Status{
    pub fn capture(s:&mut Session)->Self{
        let use_hint = use_hint020(s);
        let mut pickup=[0;48];let mut message=[0;256];
        if let Some((receiver,id))=s.vm.hud_pickup42.take()
            && receiver==s.player && s.post_load_frames==0
            && let Some(cls)=s.vm.class_of_object(id).ok().flatten(){
                let st=&s.vm.store;
                pickup=field(st.name(st.class(cls).name));
                message=string(st.default_value(cls,"PickupMessage"));
        }
        if let Some(text)=s.vm.notice63.take() {
            let st=&s.vm.store;
            let key=st.object_of(s.pawn,p2_vm::Prop::Inventory).and_then(|first|{
                let mut id=first;
                for _ in 0..256{
                    for (prop,key) in [("TooMuchAmmoHint","p2weapon.full"),("TooManyOfTheseHint","p2weapon.owned")]{
                        if let Some(Value::Str(t))=st.get(id,prop) && &*t==text{return Some(key)}
                    }
                    id=st.object_of(id,p2_vm::Prop::Inventory)?;
                }
                None
            }).unwrap_or("PickupMessagePlus");
            pickup=field(key);message=field(&text);
        }
        let st=&s.vm.store;
        let level=s.vm.level();
        let gs=level.and_then(|l|st.object_of(l,p2_vm::Prop::Game)).and_then(|g|st.object_of(g,"TheGameState"));
        let ratio=|id:ObjectId,n,d|{let max=st.float_of(id,d);if max>0. {st.float_of(id,n)/max}else{0.}};
        let texture=|icon:Option<ObjectId>|icon.map_or([0;48],|id|field(st.name(st.object(id).name)));
        // P2HUD.Tick computes these before rendering, including random beats.
        let pulse=st.object_of(s.player,"myHUD").filter(|&hud| !st.is_deleted(hud))
            .map(|hud|(st.float_of(hud,"HeartPumpSizeX"),st.float_of(hud,"HeartPumpSizeY")))
            .filter(|&(x,y)|x.is_finite() && y.is_finite() && x>0. && y>0.)
            .unwrap_or_else(||{
                // Custom HUDs can omit P2HUD's pump fields.
                let t=st.float_of(s.player,"HeartTime");
                let scale=st.float_of(s.player,"HeartScale");
                let scale=if scale>0. && scale.is_finite(){scale}else{0.5};
                ((2.-t.sin())*scale,(2.-(t-std::f32::consts::FRAC_PI_4).sin())*scale*0.25)
            });
        let mut out=Self{
            armor:(100.*ratio(s.pawn,"Armor","ArmorMax")) as i32,
            wanted:gs.map_or(0.,|id|ratio(id,"CopRadioTime","CopRadioMax").clamp(0.,1.)),
            clock:level.map_or(0.,|l|st.float_of(l,p2_vm::Prop::TimeSeconds)),
            vest:texture(st.object_of(s.player,"HudArmorIcon")),
            item:texture(st.object_of(s.pawn,p2_vm::Prop::SelectedItem).and_then(|id|st.object_of(id,"Icon"))),
            ammo:[0;32],weapon:[0;48],class:[0;48],hint:0,first:[0;256],second:[0;256],pickup,message,offset:0.,amount:[0;32],
            heart_x:pulse.0,
            heart_y:pulse.1,
            heart_catnip:(st.float_of(s.player,"CatnipUseTime")>0.) as i32,
        };
        if let Some(item)=st.object_of(s.pawn,p2_vm::Prop::SelectedItem) {
            out.offset=st.float_of(item,"IconOffsetY");
            let amount=st.float_of(item,"Amount");
            if amount>1. && st.flag_of(item,"bDisplayAmount"){
                out.amount=if st.flag_of(item,"bDisplayAsFloat"){field(&amount.to_string())}else{field(&(amount as i32).to_string())};
            }
        }
        if let Some(w)=st.object_of(s.pawn,p2_vm::Prop::Weapon){
            out.class=field(st.name(st.object(w).class_name));
            let ammo=st.object_of(w,"AmmoType");
            out.weapon=texture(st.object_of(w,"OverrideHUDIcon").or_else(||ammo.and_then(|a|st.object_of(a,p2_vm::Prop::Texture))));
            if let Some(a)=ammo && st.flag_of(a,"bShowAmmoOnHud"){
                let n=st.int_of(a,"AmmoAmount");
                out.ammo=if st.flag_of(a,"bShowAmmoAsPercent"){
                    field(&format!("{}%",(100.*ratio(a,"AmmoAmount","MaxAmmo")) as i32))
                }else if !st.flag_of(w,"bHideReloadCount") && st.object(w).class.is_some_and(|c|
                    matches!(st.default_value(c,"ReloadCount"),Some(Value::Int(n)) if n!=0)){
                    field(&format!("{}/{n}",st.int_of(w,"ReloadCount")))
                }else if st.flag_of(a,"bShowMaxAmmoOnHud"){
                    field(&format!("{n}/{}",st.int_of(a,"MaxAmmo")))
                }else{field(&n.to_string())};
            }
            if st.flag_of(s.player,"bShowWeaponHints"){
                if st.flag_of(w,"bArrestableWeapon")&&st.object_of(s.player,"LastWeaponSeen").is_none(){
                    out.hint=3;out.first=string(st.get(w,"StandStillHint"));
                }else{
                    out.hint=1;out.first=string(st.get(w,"DropWeaponHint1"));
                    out.second=string(st.get(w,"DropWeaponHint2"));
                }
            }
        }
        // GunRadarPlugInv.GetHints (5100). CopRadarPlugInv and RocketCamInv
        // inherit it. RadarTargetInv is a consumable, not a toggle.
        if out.hint==0 && let Some(item)=st.object_of(s.pawn,p2_vm::Prop::SelectedItem)
            && !st.is_deleted(item) && st.is_a(item,"GunRadarPlugInv")
            && level.and_then(|l|st.object_of(l,p2_vm::Prop::Game))
                .is_some_and(|game|st.flag_of(game,"bInventoryHints"))
            && !st.name(s.vm.state_name(s.player)).eq_ignore_ascii_case("PlayerWatchRocket")
        {
            let camera=st.is_a(item,"RocketCamInv");
            let active=st.flag_of(item,"bActive");
            // Preserve the camera controller's delayed switch. Radar plug-ins
            // use their own bActive even while the radar display is closed.
            let on=if camera{st.flag_of(s.player,"bUseRocketCameras")}else{active};
            let labels=super::text67::current();
            let hint=|key:&str| {
                if st.int_of(s.player,"SubtitleLangIndex")!=0
                    && let Some(value)=labels.by_class(&s.vm,item,key){return field(value)}
                string(st.get(item,key))
            };
            out.hint=5;
            // PlugIn calls TurnOffHints after Sleep(0.3). After that,
            // Hint3/4 have InfiniteHintTime, including after deactivation.
            if st.flag_of(item,"bAllowHints") && (!camera || (!on && !active)){
                out.first=hint("Hint1");out.second=hint("Hint2");
            }else{
                out.first=hint(if on{"Hint3"}else{"Hint4"});
            }
        }
        // The native HUD has no Unreal HUD receiver. Keep this condition in
        // sync with OwnedInv.GetHints and CashierGetHints (5100). The cashier
        // requests a particular class, not necessarily money. Police warnings win.
        if out.hint==0 && let Some(item)=st.object_of(s.pawn,p2_vm::Prop::SelectedItem)
            && st.flag_of(item,"bUseCashierHints") && st.flag_of(item,"bAllowHints") && !st.flag_of(item,"bPaidFor")
            && let Some(other)=st.object_of(s.player,"InterestPawn")
            && !st.is_deleted(other)
            && let Some(controller)=st.object_of(other,p2_vm::Prop::Controller)
            && let Some(want)=st.object_of(controller,"InterestInventoryClass")
            && st.object(want).name==st.object(item).class_name
        {
            out.hint=4;
            out.first=string(st.get(item,"Hint1"));
            // Single-line hints reuse the unused second line for the translation key.
            out.second=field(st.name(st.object(item).class_name));
        }
        if let Some((message, localized)) = use_hint && !matches!(out.hint, 1 | 3) {
            out.hint = 6;
            out.first = message;
            out.second = localized;
        }
        out
    }
    #[cfg(target_os="vita")]
    pub fn present(s:&mut Session){
        unsafe extern "C"{fn scene_status42(data:*const Status);}
        unsafe extern "C"{fn scene_hint45(text:*const u8, life:f32);}
        unsafe{scene_status42(&Self::capture(s))}
        unsafe extern "C" {fn scene_mode63(text:*const u8,key:*const u8);fn scene_sub63(who:*const u8,what:*const u8,life:f32,priority:i32,nc:u32,tc:u32);
            fn scene_subtitle_frame96(clock:f32, visible:u32);}
        let st=&s.vm.store;
        let pc = s.player;
        let hud_hidden = st.object_of(pc, "myHUD").is_some_and(|hud| st.flag_of(hud, "bHideHUD"));
        let visible = st.flag_of(pc, "bEnableSubtitles") && st.object_of(pc, "CurrentScreen").is_none()
            && (!hud_hidden || st.object_of(pc, p2_vm::Prop::ViewTarget) != st.object_of(pc, p2_vm::Prop::Pawn));
        let clock = s.vm.level().map_or(0.0, |level| st.float_of(level, p2_vm::Prop::TimeSecondsAlways));
        unsafe { scene_subtitle_frame96(clock, u32::from(visible)); }
        let mode=mode63(s);
        let mut key=[0;48];
        if mode[0]!=0 && let Some(w)=st.object_of(s.pawn,p2_vm::Prop::Weapon){
            key=field(&format!("{}.mode{}",st.name(st.object(w).class_name),st.byte_of(w,"FireMode")));
        }
        unsafe{scene_mode63(mode.as_ptr(),key.as_ptr());}
        for (speaker,text,life,mut priority,nc,tc,actor) in std::mem::take(&mut s.vm.sub63){
            let state=if let Some(a)=actor && !s.vm.store.is_deleted(a)
                && let Ok(Some(f))=s.vm.find_object_function(s.player,"CheckSpeakerState")
                && let Some(cl)=s.vm.store.object(s.player).class
                && let Ok(Some(Value::Int(code)))=s.vm.call(&f,Some(s.player),cl,[Value::Object(Some(a))]){code}else{0};
            if state == 4 && priority != 0 { continue; }
            if state==3 && priority!=0{priority=3}
            let tc=if tc!=0{tc}else{s.vm.retail63.defaults[match state{1=>2,2=>3,5=>4,_=>1}]};
            if s.vm.scene76.is_some(){report_line!("SUB96 chars={} priority={priority} life={life:.3}",text.chars().count());}
            unsafe{scene_sub63(field::<112>(&speaker).as_ptr(),field::<1024>(&text).as_ptr(),life,priority,nc,tc);}
        }
        if let Some((text,life))=take_transition45(s){
            // The HUD copies this NUL-terminated buffer immediately.
            unsafe{scene_hint45(text.as_ptr(),life)}
        }
    }
}

#[cfg(not(target_os="vita"))]
pub(super) fn check(s:&mut Session)->super::RunResult<()>{
    let mut view=s.camera()?;for _ in 0..15{s.step(view,0,view.yaw,view.pitch)?;view=s.camera()?;}
    let txt=|a:&[u8]|String::from_utf8_lossy(a).trim_end_matches(char::from(0)).to_string();
    let mut trace=std::env::var_os("P2_HUD_TRACE42").map(std::fs::File::create).transpose()?;
    assert_eq!(std::mem::size_of::<Status>(),1104);
    for class in ["DonutPickup","KevlarPickup","BodyArmorPickup","PistolPickup","PistolAmmoPickup"] {
        let c=s.vm.find_class("Inventory",class)?;
        let a=s.vm.spawn(c,None,[None,None])?.ok_or("HUD pickup spawn")?;
        s.vm.store.set(a,"Location",Value::Vector(s.vm.store.location(s.pawn)));
        let state=s.vm.intern("Pickup");let label=s.vm.intern("Begin");s.vm.goto_state(a,state,label)?;
        s.vm.store.set(a,"bOKToGrab",Value::Bool(true));
        s.vm.event(a,"Touch",[Value::Object(Some(s.pawn))])?;
        let o=Status::capture(s);
        println!("HUD42 {class} armor={} vest={} pickup={} message={} time={} weapon={} ammo={} item={}",o.armor,txt(&o.vest),txt(&o.pickup),txt(&o.message),o.clock,txt(&o.weapon),txt(&o.ammo),txt(&o.item));
        assert_eq!(txt(&o.pickup).to_ascii_lowercase(),class.to_ascii_lowercase());
        assert!(!txt(&o.message).is_empty());
        if let Some(f)=trace.as_mut(){
            use std::io::Write;
            for x in [o.armor.to_le_bytes(),o.wanted.to_le_bytes(),o.clock.to_le_bytes(),o.hint.to_le_bytes()]{f.write_all(&x)?;}
            for a in [&o.vest[..],&o.item,&o.weapon,&o.ammo,&o.class,&o.pickup,&o.message,&o.first,&o.second,&o.offset.to_le_bytes(),&o.amount]{f.write_all(a)?;}
        }
        if class=="KevlarPickup"{assert_eq!(o.armor,100)}
        if class=="BodyArmorPickup"{assert_eq!(o.armor,200)}
        assert_eq!(Status::capture(s).pickup,[0;48]);
    }
    let gs=s.vm.level().and_then(|l|s.vm.store.object_of(l,p2_vm::Prop::Game)).and_then(|g|s.vm.store.object_of(g,"TheGameState")).unwrap();
    let max=s.vm.store.float_of(gs,"CopRadioMax");assert!(max>0.);
    for n in [0.,0.5,1.]{s.vm.store.set(gs,"CopRadioTime",Value::Float(n*max));assert_eq!(Status::capture(s).wanted,n);}
    let w=s.vm.actors().find(|&id|s.vm.store.is_a(id,"PistolWeapon")&&s.vm.store.object_of(id,p2_vm::Prop::Owner)==Some(s.pawn)).unwrap();
    s.vm.store.set(s.pawn,"Weapon",Value::Object(Some(w)));
    let o=Status::capture(s);println!("HUD42 pistol texture={} ammo={} radio_max={}",txt(&o.weapon),txt(&o.ammo),max);
    assert!(!txt(&o.weapon).is_empty()&&!txt(&o.ammo).is_empty());
    Ok(())
}

#[repr(C)]
pub(super) struct Pick65 {
    pub id:u32,pub group:i32,pub offset:i32,pub amount:i32,pub max:i32,pub active:i32,
    pub icon:[u8;48],pub class:[u8;48],pub title:[u8;112],
}
pub(super) fn choices65(s:&Session,mode:i32)->Vec<Pick65>{
    let st=&s.vm.store;
    let mut list=Vec::new();
    let labels=super::text67::current();
    let mut next=st.object_of(s.pawn,p2_vm::Prop::Inventory);
    for _ in 0..512{
        let Some(id)=next else{break};
        next=st.object_of(id,p2_vm::Prop::Inventory);
        if next==Some(id){next=None}
        if st.is_deleted(id){continue}
        let c=st.name(st.object(id).class_name);
        let item=st.is_a(id,p2_vm::Kind::P2PowerupInv);
        if mode==2 && !item || mode==1 && (!st.is_a(id,p2_vm::Kind::Weapon)||["UrethraWeapon","CellPhoneWeapon","FootWeapon"].iter().any(|k|st.is_a(id,*k))){continue}
        let group=st.byte_of(id,"InventoryGroup") as i32;
        let offset=st.byte_of(id,"GroupOffset") as i32;
        let ammo=st.object_of(id,"AmmoType");
        let icon=if item{st.object_of(id,"Icon")}else{st.object_of(id,"OverrideHUDIcon").or_else(||ammo.and_then(|a|st.object_of(a,p2_vm::Prop::Texture))).or_else(||st.object_of(id,"Icon"))};
        let title=if let Some(local)=labels.title(&s.vm,id,item){field(local)}else{
            let name=if item{"PowerupName"}else{"ItemName"};
            match st.get(id,name){Some(Value::Str(t)) if !t.is_empty()=>field(&t),_=>field(c)}
        };
        let (amount,max)=if item{(st.float_of(id,"Amount") as i32,0)}else if let Some(a)=ammo{(st.int_of(a,"AmmoAmount"),st.int_of(a,"MaxAmmo"))}else{(-1,0)};
        let active=st.object_of(s.pawn,if item{"SelectedItem"}else{"Weapon"})==Some(id);
        list.push(Pick65{id:id.index65(),group:if item{if (100..104).contains(&group){group-100}else{3}}else{group},offset,amount,max,active:active as i32,
            icon:icon.map_or([0;48],|i|field(st.name(st.object(i).name))),class:field(c),title});
        if list.len()==96{break}
    }
    list.sort_by_key(|r|(r.group,r.offset));
    list
}
pub(super) fn choose65(s:&mut Session,mode:i32,index:u32)->super::RunResult<bool>{
    if !(1..=2).contains(&mode)||!choices65(s,mode).iter().any(|row|row.id==index){return Ok(false)}
    let id=ObjectId::from_index(index);
    if mode==2{
        s.vm.store.set(s.pawn,"SelectedItem",Value::Object(Some(id)));
        s.vm.event(s.player,"InvChanged",[])?;
        return Ok(true)
    }
    let old=s.vm.store.object_of(s.pawn,p2_vm::Prop::Weapon);
    if old==Some(id){return Ok(true)}
    if let Some(f)=s.vm.find_object_function(id,"HasAmmo")?
        && let Some(cl)=s.vm.store.object(id).class
        && matches!(s.vm.call(&f,Some(id),cl,[])?,Some(Value::Bool(false))){return Ok(false)}
    if s.vm.store.is_a(id,"HandsWeapon") && let Some(w)=old && s.vm.store.flag_of(w,"bCannotBeDropped"){return Ok(false)}
    s.vm.store.set(s.pawn,"PendingWeapon",Value::Object(Some(id)));
    if let Some(w)=old{
        s.vm.event(w,"PutDown",[])?;
        // A restored mesh can have no animation channel. Weapon.DownWeapon
        // normally calls ChangedWeapon from AnimEnd. With no channel there
        // is nothing to advance. Let the original state complete the handoff.
        let st=&s.vm.store;
        if !st.is_deleted(w) && st.object_of(w,p2_vm::Prop::Owner)==Some(s.pawn)
            && st.object_of(s.pawn,p2_vm::Prop::Weapon)==Some(w) && st.object_of(s.pawn,"PendingWeapon")==Some(id)
            && st.name(s.vm.state_name(w)).eq_ignore_ascii_case("DownWeapon")
            && s.vm.anim_channel(w,0).is_none(){
            s.vm.event(w,"AnimEnd",[Value::Int(0)])?;
        }
    }else{s.vm.event(s.pawn,"ChangedWeapon",[])?;}
    Ok(true)
}
#[cfg(target_os="vita")]
pub(super) fn selector65(s:&mut Session,walking:bool)->super::RunResult<()>{
    unsafe extern "C"{fn query65(pick:*mut u32)->i32;fn offer65(p:*const Pick65,n:u32);}
    let mut ix=0;
    let mode=unsafe{query65(&mut ix)};
    if mode==0{return Ok(())}
    if !walking{unsafe{offer65(std::ptr::null(),0)};return Ok(())}
    if mode<0{let _=choose65(s,-mode,ix)?;return Ok(())}
    let list=choices65(s,mode);
    unsafe{offer65(list.as_ptr(),list.len() as u32)}
    Ok(())
}
