use super::{GameVm, ObjectId, RunResult, Value};

pub struct Entry {
    pub key: String,
    pub name: String,
    pub description: String,
    pub hidden: bool,
    pub ignored: bool,
    pub locked: String,
    pub unlocked: String,
    pub stat: String,
    pub goal: f32,
}

fn array(vm: &GameVm, object: ObjectId, field: &str) -> RunResult<Vec<Value>> {
    match vm.store.get(object, field) {
        Some(Value::Array(rows)) if rows.len() <= 512 => Ok(rows),
        _ => Err(format!("Missing or oversized AchievementManager.{field}").into()),
    }
}

fn name(vm: &GameVm, v: &Value) -> RunResult<String> {
    let Value::Name(n) = v else { return Err("Missing achievement/stat APIName".into()) };
    let key = vm.store.name(*n);
    if key.is_empty() || key.eq_ignore_ascii_case("none") || key.len() > 128 ||
        !key.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_') {
        return Err(format!("Invalid achievement/stat key {key:?}").into());
    }
    Ok(key.to_owned())
}

// Steam 5100 PL inherits a base-game stat inserted before two expansion stats.
// Repair only the two confirmed stale indices, checking both forward and reverse links.
fn repair(vm: &GameVm, rows: &mut [Value], stats: &[Value]) {
    for row in rows {
        let Value::Struct(a) = row else {continue};
        if a.len() != 13 {continue}
        let (old, wrong, expected) = match name(vm, &a[0]).as_deref() {
            Ok("PLCash4Cats") => (22, "PLNutshots", "PLCatsSold"),
            Ok("PLVendingMachines") => (23, "PLCatsSold", "PLVendingSpent"),
            _ => continue,
        };
        if matches!(a[1], Value::Int(i) if i == old as i32)
            && let Some(Value::Struct(from)) = stats.get(old)
            && let Some(Value::Struct(to)) = stats.get(old+1)
            && from.len()==17 && to.len()==17
            && name(vm,&from[1]).is_ok_and(|s|s==wrong)
            && name(vm,&to[1]).is_ok_and(|s|s==expected)
            && matches!((&to[16],&a[0]),(Value::Name(n),Value::Name(k)) if n==k) {
            a[1] = Value::Int((old+1) as i32);
        }
    }
}

pub(super) fn entries(vm: &GameVm, manager: ObjectId) -> RunResult<Vec<Entry>> {
    let mut rows = array(vm, manager, "Achievements")?;
    let stats = array(vm, manager, "Stats")?;
    let titles = array(vm, manager, "AchievementsDisplayName")?;
    let descriptions = array(vm, manager, "AchievementsDescription")?;
    repair(vm, &mut rows, &stats);
    let mut keys = std::collections::BTreeSet::new();
    let mut out = Vec::new();
    for (i,row) in rows.iter().enumerate() {
        let Value::Struct(a) = row else {return Err("Invalid SteamAchievement".into())};
        let [key,Value::Int(progress),Value::Int(integer),Value::Float(float),_,_,
             Value::Bool(hidden),_,Value::Bool(ignored),_,_,locked,unlocked] = a.as_slice()
             else {return Err("Unsupported SteamAchievement layout".into())};
        let key = name(vm,key)?;
        if !keys.insert(key.to_ascii_lowercase()) {return Err("Duplicate achievement key".into())}
        let text = |values:&[Value]| match values.get(i) {
            Some(Value::Str(s)) => s.to_string(),
            _ => String::new(),
        };
        let icon = |value:&Value| match value {
            Value::Object(Some(o)) => vm.store.object(*o).path.clone(),
            _ => String::new(),
        };
        let stat = if *progress>0 {
            let Some(Value::Struct(s)) = stats.get(*progress as usize) else {return Err("Bad stat index".into())};
            name(vm,s.get(1).ok_or("Missing stat key")?)?
        } else {String::new()};
        out.push(Entry {key, name:text(&titles), description:text(&descriptions), hidden:*hidden, ignored:*ignored,
            locked:icon(locked), unlocked:icon(unlocked), stat, goal:if *float>0.0 {*float} else {*integer as f32}});
    }
    if out.is_empty() {return Err("Empty achievement catalogue".into())}
    Ok(out)
}

#[cfg(not(awards_export))]
mod live {
    use super::*;
    use super::super::info_state28;

    // The handheld's normal new game enters the first map directly. On PC
    // PostTravel treats that exact transition as a command-line test instead.
    // Called only on a fresh game with no DEV map/day overrides, never on a save.
    pub(crate) fn new_game(vm:&mut GameVm) {
        let Ok((info,state))=info_state28(vm) else {return};
        let mut reasons=vm.diagnostics.log.iter().filter_map(|s|s.split_once("PLAYER CHEATED. Reason: ").map(|(_,r)|r));
        if reasons.next()!=Some("Testing maps via command line") || reasons.next().is_some()
            || !vm.store.flag_of(info,"bTesting") || vm.store.flag_of(info,"bWorkshopGame")
            || vm.store.int_of(state,"CheatCodesUsed")!=1 || !vm.store.flag_of(state,"bActuallyCheated")
            || !vm.store.flag_of(state,"bCheated") {return}
        vm.store.set(state,"CheatCodesUsed",Value::Int(0));
        vm.store.set(state,"bActuallyCheated",Value::Bool(false));
        vm.store.set(state,"bCheated",Value::Bool(false));
    }

    pub(crate) fn mark_dev(vm:&mut GameVm) {
        let Ok((_,state))=info_state28(vm) else {return};
        if vm.store.flag_of(state,"bCheated") {return}
        let _=vm.event(state,"PlayerCheated",[Value::Str("DEV command".into())]);
        if !vm.store.flag_of(state,"bCheated") {
            vm.store.set(state,"bCheated",Value::Bool(true));
            vm.store.set(state,"bActuallyCheated",Value::Bool(true));
        }
    }

    fn manager(vm:&GameVm,player:ObjectId)->Option<ObjectId> {
        let lvl=vm.store.object_of(player,p2_vm::Prop::Level)?;
        vm.store.object_of(lvl,"AchievementManager").filter(|&m|!vm.store.is_deleted(m))
    }

    pub(crate) fn catalog(vm:&GameVm,player:ObjectId)->RunResult<Vec<Entry>> {
        entries(vm,manager(vm,player).ok_or("Missing achievement manager")?)
    }

    pub(crate) struct Attachment {
        pub arrays_before: [Option<usize>; 4],
        pub arrays_after: [usize; 4],
        pub unlocked: usize,
    }

    // Globalconfig arrays are absent from some PC packages. Rebuild both
    // working and config copies using the manager's actual array order.
    // The slot's GameState keeps its own playthrough counters.
    pub(crate) fn attach(vm: &mut GameVm, player: ObjectId) -> RunResult<Attachment> {
        super::super::modes::reattach(vm, player)?;
        if manager(vm, player).is_none() {
            let class = if vm.loader().loaded_id("PLGame").is_some() {
                vm.find_class("PLGame", "PLAchievementManager")?
            } else {
                vm.find_class("GameTypes", "P2AchievementManager")?
            };
            vm.spawn(class, None, [None, None])?;
        }
        let obj = manager(vm, player).ok_or("Manager registration failed")?;
        let fields = ["Achievements", "AchievementValues", "Stats", "StatValues"];
        let arrays_before = fields.map(|field| match vm.store.get(obj, field) {
            Some(Value::Array(values)) => Some(values.len()),
            _ => None,
        });
        let mut rows = array(vm, obj, "Achievements")?;
        let mut stats = array(vm, obj, "Stats")?;
        if rows.is_empty() || stats.is_empty() {
            return Err(format!("Empty active achievement arrays: {arrays_before:?}").into());
        }

        repair(vm, &mut rows, &stats);
        let mut unlocked = 0;
        for row in &mut rows {
            let Value::Struct(a) = row else { return Err("Bad achievement row".into()) };
            let [api_name, _, _, _, _, _, _, state, Value::Bool(ignored), _, _, _, _] = a.as_mut_slice()
                else { return Err("Bad achievement layout".into()) };
            let key = name(vm, api_name)?;
            let active = !*ignored && vm.awards.unlocked(&key);
            *state = Value::Bool(active);
            unlocked += usize::from(active);
        }
        for row in stats.iter_mut().skip(1) {
            let Value::Struct(s) = row else { return Err("Bad stat row".into()) };
            if s.len() != 17 {
                return Err("Bad stat layout".into());
            }
            let key = name(vm, &s[1])?;
            s[13] = Value::Int(vm.awards.stat_int(&key));
            s[14] = Value::Float(vm.awards.stat_float(&key));
        }

        let arrays_after = [rows.len(), rows.len(), stats.len(), stats.len()];
        let values = [rows.clone(), rows, stats.clone(), stats];
        for (field, values) in fields.into_iter().zip(values) {
            if !vm.store.set(obj, field, Value::Array(values)) {
                return Err(format!("Cannot restore AchievementManager.{field}").into());
            }
        }
        vm.store.next_stamp();
        Ok(Attachment { arrays_before, arrays_after, unlocked })
    }

    // LevelInfo.IsSteamBuild stays false. Scripts perform all eligibility,
    // thresholds, progress notifications and transitions in their offline path.
    pub(crate) fn sync(vm:&mut GameVm,player:ObjectId) {
        if vm.awards.run_modes != 0 {return}
        let Some(obj)=manager(vm,player) else {return};
        if vm.store.object(obj).written()!=vm.store.stamp() {return}
        vm.store.next_stamp();
        if let Ok(rows)=array(vm,obj,"Stats") {
            for row in rows.iter().skip(1) {
                let Value::Struct(s)=row else {continue};
                if s.len()!=17 || matches!(s[15],Value::Bool(true)) {continue}
                let Value::Name(n)=s[1] else {continue};
                let key=vm.store.name(n);
                match (&s[0],&s[13],&s[14]) {
                    (Value::Byte(1),Value::Int(v),_) if *v!=vm.awards.stat_int(key) => vm.awards.set_stat_int(key,*v),
                    (Value::Byte(2),_,Value::Float(v)) if *v!=vm.awards.stat_float(key) => vm.awards.set_stat_float(key,*v),
                    _=>{}
                }
            }
        }
        if let Ok(rows)=array(vm,obj,"Achievements") {
            for row in &rows {
                if let Value::Struct(a)=row && a.len()==13 && matches!(a[7],Value::Bool(true))
                    && matches!(a[8],Value::Bool(false)) && let Value::Name(n)=a[0] {
                    let key=vm.store.name(n);
                    if !vm.awards.unlocked(key) {vm.awards.unlock(key);}
                }
            }
        }
    }
}

#[cfg(not(awards_export))]
pub(crate) use live::{attach,catalog,mark_dev,new_game,sync};
