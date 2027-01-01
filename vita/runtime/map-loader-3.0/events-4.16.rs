use super::*;

// Only the five placed shop cartons. Never remove inventory, dropped items,
// mod-spawned pickups, or milk in another map. AW day zero is Saturday.
pub(super) fn shop_day(s:&mut Session)->RunResult<()> {
    if s.map!="suburbs-1" || s.campaign==3{return Ok(())}
    let (_,state)=info_state28(&s.vm)?;
    let day=s.vm.store.int_of(state,"CurrentDay");
    if matches!(s.campaign,0|2) && day==0{return Ok(())}
    let st=&s.vm.store;
    let cartons:Vec<_>=s.vm.actors().filter(|&a|{
        if st.is_deleted(a)||!st.is_a(a,"MilkPickup"){return false}
        let Some((package,name))=st.object(a).path.rsplit_once('.') else{return false};
        package.eq_ignore_ascii_case("suburbs-1") &&
            matches!(name,"MilkPickup0"|"MilkPickup1"|"MilkPickup2"|"MilkPickup3"|"MilkPickup4")
    }).collect();
    for a in cartons {
        report_line!("Store campaign={} day={day} removing {}",s.campaign,s.vm.store.object(a).path);
        s.vm.destroy(a)?;
    }
    Ok(())
}

// Postal2Game.MapScreen.crossout2.BeginState -> Day.GetErrandCompletedComment.
// Use the original name before DynamicLoadObject. The Vita sound bank resolves
// it directly, even when the game package does not contain a loaded USound.
pub(super) fn completed_line48(vm:&GameVm, screen:ObjectId)->Option<String>{
    let s=&vm.store;
    if s.int_of(screen,"Mode")!=2 || s.flag_of(screen,"bGoFast") {return None}
    let day=s.object_of(screen,p2_vm::Prop::Day)?;
    let index=usize::try_from(s.int_of(screen,"CrossOutErrand")).ok()?;
    let errand=s.objects_of(day,"Errands").nth(index)??;
    match s.get(errand,"DudeCompletedComment")? {
        Value::Name(n) if n!=p2_vm::NameId::NONE => Some(s.name(n).to_owned()),
        Value::Str(path) if !path.is_empty() && !path.eq_ignore_ascii_case("None") => Some(path.to_string()),
        _=>None,
    }
}

// CrossOut3 asks GameInfo whether the player is ready for home. The native
// screen renders the marks itself, so the script's reveal-history cache can
// still report a completed errand as unrevealed. Use the live GameInfo.
pub(super) fn home_line0111(vm: &mut GameVm, screen: ObjectId) -> Option<String> {
    let s = &vm.store;
    if s.int_of(screen, "Mode") != 2 || s.flag_of(screen, "bGoFast") {
        return None;
    }
    let (info, _) = info_state28(vm).ok()?;
    let day = s.object_of(screen, p2_vm::Prop::Day)?;
    let info_class = s.object(info).class?;
    let ready = vm.find_object_function(info, "IsPlayerReadyForHome").ok()??;
    if vm.call(&ready, Some(info), info_class, []).ok()? != Some(Value::Bool(true)) {
        return None;
    }
    if let Some(Value::Str(path)) = vm.store.get(day, "EndOfDayComment")
        && !path.is_empty() && audio::bank_duration(&path).is_some()
    {
        return Some(path.to_string());
    }
    let sounds: Vec<_> = vm.store.objects_of(screen, "DudeGoHomeSounds").flatten().collect();
    let Ok(Some(Value::Int(index))) = vm.call_native(
        "Rand", Some(screen), &mut [Value::Int(sounds.len() as i32)]
    ) else { return None };
    let sound = *sounds.get(usize::try_from(index).ok()?)?;
    Some(vm.store.object(sound).path.to_string())
}

// RWSBlock contains two ProtestorInfo emitters for the same recording and
// six walkers. Keep their retail controller path, spacing and attack script.
#[derive(Default)]
pub(super) struct Rws415 {
    indexed: bool,
    scene: Option<ObjectId>,
    emitters: Vec<ObjectId>,
    walkers: Vec<ObjectId>,
}
impl Rws415 {
    pub(super) fn update(&mut self, vm:&mut GameVm, pawn:ObjectId, player:ObjectId)
        -> (Option<ObjectId>, Option<(f32,f32)>) {
        if !self.indexed {
            self.indexed=true;
            for a in vm.actors() {
                let s=&vm.store;
                if s.is_deleted(a){continue}
                if s.is_a(a,"ProtestorInfo"){self.emitters.push(a)}
                else if s.is_a(a,"RWSProtestors") &&
                    matches!(s.name(s.name_of(a,p2_vm::Prop::Tag)),"rwswalkers"|"rwswalkers2"){self.walkers.push(a)}
                else if s.is_a(a,p2_vm::Kind::SceneManager) && s.name(s.name_of(a,p2_vm::Prop::Tag)).eq_ignore_ascii_case("PaycheckErrand_ProtestorsAttack"){
                    self.scene=Some(a);
                }
            }
        }
        let s=&vm.store;
        let scene=self.scene.filter(|&a|!s.is_deleted(a)&&s.flag_of(a,p2_vm::Prop::bIsRunning));
        let camera=scene.map(|_|s.object_of(player,p2_vm::Prop::ViewTarget).unwrap_or(pawn));
        let listener=camera.unwrap_or(pawn);
        let mut nearest=None;
        let mut distance=f32::INFINITY;
        for &a in &self.emitters {
            if s.is_deleted(a){continue}
            let Some(sound)=s.object_of(a,p2_vm::Prop::AmbientSound) else {continue};
            if !s.object(sound).path.eq_ignore_ascii_case(audio::CHANT415){continue}
            let d=s.location(a)-s.location(listener);
            let r=d.size();
            let limit=f32::from(s.byte_of(a,p2_vm::Prop::SoundRadius))*25.;
            if r>=distance||r>=limit||limit<=0.{continue}
            distance=r;
            let yaw=(s.rotation(listener).yaw as i16) as f32 * (TAU/65536.);
            let [x,y,_]:[f32;3]=d.into();
            let pan=((y*yaw.cos()-x*yaw.sin())/r.max(100.)).clamp(-1.,1.)*0.65;
            let gain=f32::from(s.byte_of(a,p2_vm::Prop::SoundVolume))/255.*(1.-r/limit).powi(2);
            if gain>0.005 {nearest=Some((gain,pan))}
        }
        let mut marching=false;
        for &a in &self.walkers {
            let s=&vm.store;
            if s.is_deleted(a)||s.int_of(a,p2_vm::Prop::Health)<=0 {continue}
            let Some(c)=s.object_of(a,p2_vm::Prop::Controller) else {continue};
            if s.is_deleted(c)||s.object_of(c,"Attacker").is_some()||s.object_of(c,p2_vm::Prop::Enemy).is_some(){continue}
            if !matches!(s.name(vm.state_name(c)),"ProtestToTarget"|"Protesting"|"StasisState"){continue}
            marching=true;
            // Do not leave a sleeping pawn blocking the rest of the circuit
            // when only half the group fits the frustum. No off-map AI work.
            if distance<1550. && !s.flag_of(a,p2_vm::Prop::bSliderStasis) {let _=vm.mark_rendered(a);}
        }
        (camera,nearest.filter(|_|marching))
    }
}