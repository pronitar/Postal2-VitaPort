//! Offline QA commands. Flight belongs to the current controller, including across saves.
use super::{ObjectId, RunResult, Session};
use p2_vm::{NameId, Value};

pub(super) const ITEMS: &[(i32, &str, i32)] = &[
    (10, "Inventory.DonutInv", 1),
    (11, "Inventory.PizzaInv", 1),
    (12, "Inventory.CatnipInv", 1),
    (13, "Inventory.MoneyInv", 20),
    (20, "Inventory.ShovelWeapon", 0),
    (21, "Inventory.BatonWeapon", 0),
    (22, "Inventory.ScissorsWeapon", 0),
    (23, "Inventory.PistolWeapon", 0),
    (24, "Inventory.ShotGunWeapon", 0),
    (25, "Inventory.MachineGunWeapon", 0),
    (26, "Inventory.RifleWeapon", 0),
    (27, "Inventory.ShockerWeapon", 0),
    (28, "Inventory.GasCanWeapon", 0),
    (29, "Inventory.MatchesWeapon", 0),
    (30, "Inventory.GrenadeWeapon", 0),
    (31, "Inventory.MolotovWeapon", 0),
    (32, "Inventory.CowHeadWeapon", 0),
    (33, "Inventory.LauncherWeapon", 0),
    (34, "Inventory.NapalmWeapon", 0),
    (35, "Inventory.PlagueWeapon", 0),
    (36, "Inventory.FistsWeapon", 0),
    (37, "Inventory.MrDKNadeWeapon", 0),
    (38, "Inventory.BoxLauncherWeapon", 0),
    (39, "EDStuff.BaliWeapon", 0),
    (40, "EDStuff.ShearsWeapon", 0),
    (41, "EDStuff.AxeWeapon", 0),
    (42, "EDStuff.DynamiteWeapon", 0),
    (43, "EDStuff.GrenadeLauncherWeapon", 0),
    (44, "EDStuff.GSelectWeapon", 0),
    (45, "EDStuff.MP5Weapon", 0),
    (46, "EDStuff.BetaShotgunWeapon", 0),
    (47, "AWInventory.SledgeWeapon", 0),
    (48, "AWInventory.MacheteWeapon", 0),
    (49, "AWInventory.ScytheWeapon", 0),
    (50, "AWPStuff.ChainsawWeapon", 0),
    (51, "AWPStuff.BaseballBatWeapon", 0),
    (52, "AWPStuff.DustersWeapon", 0),
    (53, "AWPStuff.AWPGrenadeLauncherWeapon", 0),
    (54, "AWPStuff.FlameWeapon", 0),
    (55, "AWPStuff.SawnOffWeapon", 0),
    (56, "AWPStuff.CatLauncherWeapon", 0),
    (57, "AWPStuff.NukeWeapon", 0),
    (58, "AWPStuff.PitchforkWeapon", 0),
    (59, "P2R.ProtestSignWeapon", 0),
    (60, "PLInventory.RevolverWeapon", 0),
    (61, "PLInventory.WeedWeapon", 0),
    (62, "PLInventory.LeverActionShotgunWeapon", 0),
    (63, "PLInventory.PL_DildoWeapon", 0),
    (64, "PLInventory.FGrenadeWeapon", 0),
    (65, "PLInventory.BeanBagWeapon", 0),
    (66, "PLInventory.PLSwordWeapon", 0),
    (67, "PLInventory.HammerWeapon", 0),
];

fn live(s: &Session) -> bool {
    let st = &s.vm.store;
    !st.is_deleted(s.player)
        && !st.is_deleted(s.pawn)
        && st.object_of(s.player, p2_vm::Prop::Pawn) == Some(s.pawn)
        && st.int_of(s.pawn, p2_vm::Prop::Health) > 0
}

pub(super) fn flying(s: &Session) -> bool {
    s.vm.store.name(s.vm.state_name(s.player)) == "PlayerFlying"
}

// Called after input25::apply. VM physics integrates velocity and resolves collisions.
pub(super) fn motion(
    s: &mut Session,
    buttons: u32,
    yaw: f32,
    pitch: f32,
    dt: f32,
) -> RunResult<()> {
    if !flying(s) || !live(s) || s.vm.store.byte_of(s.pawn, p2_vm::Prop::Physics) != 4 {
        return Ok(());
    }
    if !yaw.is_finite() || !pitch.is_finite() || !dt.is_finite() || dt <= 0. {
        return Err("Invalid flight input".into());
    }
    let key = |bit| if buttons & bit != 0u32 { 1.0f32 } else { 0.0 };
    let (a, b) = (key(2) - key(4), key(16) - key(8));
    let (y, x) = yaw.sin_cos();
    let (z, q) = pitch.sin_cos();
    let v = [
        x * q * a - y * b,
        y * q * a + x * b,
        z * a + key(32) - key(512),
    ];
    let scale = 360.0 / v.iter().map(|n| n * n).sum::<f32>().sqrt().max(1.0);
    s.vm.store.set(
        s.pawn,
        "Velocity",
        Value::Vector(v.map(|n| n * scale).into()),
    );
    Ok(())
}

fn find(s: &Session, class: &str) -> RunResult<Option<ObjectId>> {
    let st = &s.vm.store;
    let mut next = st.object_of(s.pawn, p2_vm::Prop::Inventory);
    for _ in 0..256 {
        let Some(id) = next else { return Ok(None) };
        if !st.is_deleted(id) && st.name(st.object(id).class_name).eq_ignore_ascii_case(class) {
            return Ok(Some(id));
        }
        next = st.object_of(id, p2_vm::Prop::Inventory);
    }
    Err("Inventory chain limit".into())
}

fn give(s: &mut Session, path: &str, amount: i32) -> RunResult<String> {
    let (_,class)=path.split_once('.').ok_or("Missing inventory package")?;
    let existing = find(s, class)?;
    let id = if let Some(id) = existing {
        id
    } else {
        s.vm.event(
            s.pawn,
            "CreateInventory",
            [Value::Str(path.to_owned().into())],
        )?;
        find(s, class)?.ok_or_else(|| format!("Cannot grant {class}"))?
    };
    if amount == 0 {
        // MaxAmmo comes from the actual shared inventory object. A zero
        // capacity is the normal value for the unlimited melee classes.
        if let Some(ammo)=s.vm.store.object_of(id,"AmmoType") {
            let max=s.vm.store.int_of(ammo,"MaxAmmo");
            let count=s.vm.store.int_of(ammo,"AmmoAmount");
            if max>0 && count<max {
                s.vm.event(ammo,"AddAmmo",[Value::Int(max.saturating_sub(count))])?;
                let after=s.vm.store.int_of(ammo,"AmmoAmount");
                if after<max {return Err(format!("{class}: ammo {count}->{after}, max={max}").into());}
                return Ok(format!("{class} {count}->{after}"));
            }
        }
        return Ok(format!(
            "{class} {}",
            if existing.is_some() { "owned" } else { "added" }
        ));
    }
    let now = s.vm.store.int_of(id, "Amount");
    let before = if existing.is_some() { now } else { 0 };
    let add = before.saturating_add(amount).saturating_sub(now);
    if add > 0 {
        s.vm.event(id, "AddAmount", [Value::Int(add)])?;
    }
    let after = s.vm.store.int_of(id, "Amount");
    if after == before && existing.is_some() && now>0 {return Ok(format!("{class} at limit {after}"));}
    if after <= before {
        return Err(format!("{class} unchanged at {after}").into());
    }
    Ok(format!("{class} {before}->{after}"))
}

pub(super) fn apply(s: &mut Session, code: i32) -> RunResult<String> {
    if !live(s)
        || !matches!(
            s.vm.store.name(s.vm.state_name(s.player)),
            "PlayerWalking" | "PlayerFlying"
        )
    {
        return Err("QA command unavailable in current player state".into());
    }
    match code {
        7=>all_items600(s),
        1 | 2 => {
            let enable = code == 1;
            if !enable && !flying(s) {
                return Ok("Flight already off".into());
            }
            let name = if enable {
                "PlayerFlying"
            } else {
                "PlayerWalking"
            };
            let physics = if enable { 4 } else { 2 }; // PHYS_Flying / PHYS_Falling
            let state = s.vm.intern(name);
            if s.vm.state_name(s.player) != state {
                s.vm.goto_state(s.player, state, NameId::NONE)?;
            }
            s.vm.call_native("SetPhysics", Some(s.pawn), &mut [Value::Int(physics)])?;
            let solid = code == 2;
            s.vm.store.set(s.pawn, "bCollideWorld", Value::Bool(solid));
            s.vm.call_native("SetCollision", Some(s.pawn), &mut [Value::Bool(solid),Value::Bool(solid),Value::Bool(solid)])?;
            for field in ["Velocity", "Acceleration"] {
                s.vm.store.set(s.pawn, field, Value::Vector([0.; 3].into()));
            }
            if s.vm.state_name(s.player) != state
                || s.vm.store.byte_of(s.pawn, p2_vm::Prop::Physics) != physics as u8
            {
                return Err(format!("VM rejected {name}").into());
            }
            Ok(name.into())
        }
        73 => {
            let gs=s.vm.level().and_then(|level|s.vm.store.object_of(level,p2_vm::Prop::Game))
                .and_then(|game|s.vm.store.object_of(game,"TheGameState")).ok_or("Game state unavailable")?;
            // PC 5100 ResetCops uses ResetCopRadioTime. DEV must not award WantedLevel.
            // The original radio reset alone leaves individual cops in combat.
            // Restrict the extra DEV intervention to police pursuing this player.
            let cops:Vec<_>=s.vm.actors().filter(|&c|s.vm.store.is_a(c,"PoliceController")
                && !s.vm.store.is_deleted(c)
                && s.vm.store.object_of(c,p2_vm::Prop::Pawn).is_some_and(|p|s.vm.store.int_of(p,p2_vm::Prop::Health)>0)
                && ["Attacker","Enemy","PlayerAttackedMe"].iter().any(|&field|s.vm.store.object_of(c,field)==Some(s.pawn))
            ).collect();
            for &cop in &cops {
                let active=["Attacker","Enemy"].iter().any(|&field|s.vm.store.object_of(cop,field)==Some(s.pawn));
                // PoliceController.FullClearAttacker(true) also calls SetAttacker(None).
                s.vm.event(cop,"FullClearAttacker",[Value::Bool(active)])?;
                if !active {continue}
                for field in ["Enemy","InterestPawn","Focus","Target"] {
                    if s.vm.store.object_of(cop,field)==Some(s.pawn) {s.vm.store.set(cop,field,Value::Object(None));}
                }
                s.vm.store.set(cop,"bHateAttacker",Value::Bool(false));
                let thinking=s.vm.intern("Thinking");
                s.vm.goto_state(cop,thinking,NameId::NONE)?;
            }
            s.vm.store.set(gs,"bWantedLevelMaxed",Value::Bool(false));
            s.vm.event(gs,"ResetCopRadioTime",[])?;
            if s.vm.store.float_of(gs,"CopRadioTime") != 0.0 {return Err("Wanted level unchanged".into())}
            Ok(format!("Wanted level cleared, {} cops released",cops.len()))
        }
        74 | 75 => {
            // DEV extension. Session-only, never write bHidden or NPC state into a save.
            s.vm.dev_unseen410=code==74;
            Ok(format!("Invisible to NPCs {}",s.vm.dev_unseen410))
        }
        71 | 72 => {
            s.vm.store.set(s.player,"bGodMode",Value::Bool(code==71));
            Ok(format!("God mode {}",code==71))
        }
        3 => {
            let hp = s.vm.store.int_of(s.pawn, p2_vm::Prop::Health);
            let max = s.vm.store.float_of(s.pawn, "HealthMax") as i32;
            if max <= 0 {
                return Err("HealthMax unavailable".into());
            }
            if hp < max {
                s.vm.event(
                    s.pawn,
                    "AddHealth",
                    [Value::Int(max - hp), Value::Bool(false)],
                )?;
            }
            let after = s.vm.store.int_of(s.pawn, p2_vm::Prop::Health);
            if after < max {
                return Err(format!("Health {hp}->{after} below {max}").into());
            }
            Ok(format!("Health {hp}->{after}"))
        }
        _ => {
            let mut messages = Vec::new();
            let mut failed=Vec::new();
            for &(id,class,amount) in ITEMS {
                if class.starts_with("PLInventory.") && s.campaign!=3 {continue;}
                if code == id || code == 6 || (code == 4 && id < 20) || (code == 5 && id >= 20) {
                    match give(s,class,amount) {
                        Ok(msg)=>messages.push(msg),
                        Err(err)=>failed.push(format!("{class}: {err}")),
                    }
                }
            }
            if !failed.is_empty(){return Err(format!("Granted {}. Failed: {}",messages.len(),failed.join(", ")).into());}
            if messages.is_empty() {
                return Err(format!("Unknown QA command {code}").into());
            }
            Ok(messages.join(", "))
        }
    }
}

// Real inventory actors, not pickups, hidden effect actors, ammo classes,
// abstract bases or the auto-consume variants of food. The separate weapon
// command handles guns and their ammunition. Never complete an errand here.
fn all_items600(s:&mut Session)->RunResult<String>{
    const P2:&str="AlternatorInv BodyArmorInv CatInv CatnipInv CitationInv CopClothesInv CopRadarPlugInv CrackColaInv CrackInv DogTreatInv DonutInv DudeClothesInv FastFoodInv FlavinInv GaryBookInv GiftInv GimpClothesInv GunRadarPlugInv KevlarInv KrotchyInv LibraryBookInv MapInv MedKitInv MilkInv MoneyInv NewspaperInv ParcelInv PaycheckInv PillsInv PizzaInv RadarInv RocketCamInv SteakInv TreeInv VaseInv VRReduxInv";
    const PL:&str="WaterBottleInv ToiletPaperInv TicketInv StiltsInv PokerChipInv MotherboardInv LawmanClothesInv DualWieldInv CureInv C4Inv BlastingCapInv ACPartInv";
    let mut created=0;
    let mut owned=0;
    let mut consumed=0;
    let mut failed=Vec::new();
    for (group,names) in [("Inventory",P2),("AWInventory","AWNukeInv GaryHeadInv"),("Postal2Holidays","LeprechaunGaryInv"),("PLInventory",PL)] {
        if group=="PLInventory" && s.campaign!=3 {continue}
        for name in names.split_whitespace(){
            if find(s,name)?.is_some(){owned+=1;continue}
            let path=format!("{group}.{name}");
            let auto=matches!(name,"BodyArmorInv"|"KevlarInv"|"MedKitInv");
            let before=if auto{s.vm.object_ids().count()}else{0};
            let result=s.vm.event(s.pawn,"CreateInventory",[Value::Str(path.clone().into())]);
            if let Some(id)=find(s,name)?{
                created+=1;
                if name=="MoneyInv"{
                    let amount=s.vm.store.int_of(id,"Amount");
                    if amount<100{s.vm.event(id,"AddAmount",[Value::Int(100-amount)])?;}
                }
            }else if auto && result.is_ok() && s.vm.object_ids().skip(before).any(|id|{
                let st=&s.vm.store;
                st.name(st.object(id).class_name).eq_ignore_ascii_case(name) && st.is_deleted(id)
            }){
                consumed+=1;
            }else{
                report_line!("ITEMS600 unavailable={} reason={:?}",path,result);
                failed.push(path);
            }
        }
    }
    let status=format!("ITEMS600 created={} owned={} consumed={consumed} failed={} {:?}",created,owned,failed.len(),failed);
    if !failed.is_empty(){return Err(status.into())}
    Ok(status)
}
