/* MONDAY33 */
use std::error::Error;
use std::f32::consts::{PI, TAU};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use p2_package::{Ini, Loader, PackageId};
use p2_vm::Value;
use p2_vm::{HostCommand, ObjectId, TravelUrl, Vm};

#[cfg(all(target_os = "vita", feature = "vita-console"))]
mod vita_console {
    use std::ffi::{CString, c_char};
    use std::fmt;

    unsafe extern "C" {
        fn runtime_console_open() -> i32;
        fn game_path341() -> *const c_char;
        pub fn runtime_checkpoint31(phase: *const c_char);
        pub fn runtime_console_line(line: *const c_char);
        fn runtime_console_wait();
    }

    pub fn open() -> bool {
        unsafe { runtime_console_open()!=0 }
    }
    pub fn game341() -> &'static std::path::Path {
        // Static storage selected exactly once before opening the log.
        let c=unsafe {std::ffi::CStr::from_ptr(game_path341())};
        std::path::Path::new(c.to_str().expect("ASCII installation path"))
    }

    pub fn line(arguments: fmt::Arguments<'_>) {
        let line = arguments.to_string();
        if let Ok(line) = CString::new(line) {
            unsafe { runtime_console_line(line.as_ptr()) };
        }
    }

    pub fn wait() {
        unsafe { runtime_console_wait() };
    }
}

// Use C literals so checkpoints do not need a Rust allocation.
macro_rules! boot31 { ($phase:literal) => {{}}; }
// Format only errors on the console. Keep type checking discarded diagnostics.
macro_rules! report_line {
    ($fmt:literal $($args:tt)*) => {{
        const SEV: u8 = $crate::error_severity010($fmt);
        if SEV == 2 { $crate::vita_console::line(format_args!($fmt $($args)*)); }
        else if SEV == 1 { $crate::vita_console::line(format_args!("FAULT {}", format_args!($fmt $($args)*))); }
    }};
}
const fn error_severity010(fmt:&str)->u8 {
    let b=fmt.as_bytes();
    if let [b'E',b'R',b'R',b'O',b'R',b':',..] | [b'P',b'A',b'N',b'I',b'C',b':',..]=b {return 2}
    let mut i=0;
    while i+5<=b.len() {
        if (b[i]==b'e' && b[i+1]==b'r' && b[i+2]==b'r' && b[i+3]==b'o' && b[i+4]==b'r') ||
           (i+6<=b.len() && b[i]==b'f' && b[i+1]==b'a' && b[i+2]==b'i' && b[i+3]==b'l' && b[i+4]==b'e' && b[i+5]==b'd') {return 1}
        i+=1;
    }
    0
}

#[cfg(target_os="vita")]
#[path="utx-reader-4.22.rs"] mod materials421;
#[path="light-chroma-0.1.6.rs"] mod light_chroma016;
#[path="emitter-reader-4.22.rs"] mod emitter421;
#[path="retail-paths-4.22.rs"] mod retail422;
#[path="preload-4.22.rs"] mod pre49;
#[cfg(target_os = "vita")]
#[path="vending-4.16.rs"] mod vending410;
#[path = "audio-5.0.rs"]
mod audio;
#[path="cache-5.14.rs"] mod cache514;
#[path="source-5.0.rs"] mod source500; #[path="window-5.0.rs"] mod window500;
#[path="models/window-5.0.rs"] mod models500;
#[path="world-5.0.rs"] mod world500; #[path="ui-5.0.rs"] mod ui500;
#[path = "input-4.16.rs"]
mod input25;
#[path="view-5.7.rs"] mod view500;
#[path="awards-view-4.16.rs"] mod awards_view;
#[path="awards-client-0.1.3.rs"] mod awards_client;
#[path="awards-catalog-2.12.rs"] mod awards_catalog;
#[path="modes-2.12.rs"] mod modes;
#[path="text-8.2.rs"] mod text67;
#[path="stats-2.12.rs"] mod stats212;
#[path="postgame-2.12.rs"] mod postgame;
#[path="jail-2.10.rs"] mod jail210;
#[path = "hospital-3.0.rs"] mod hospital219;


fn read_config(system: &Path, active: &str, default: &str) -> Result<Ini, Box<dyn Error>> {
    let active = system.join(active);
    let path = if active.is_file() {
        active
    } else {
        system.join(default)
    };
    report_line!("Config: {}", path.display());
    Ok(Ini::read(path)?)
}

fn load_heightmaps(loader: &mut Loader, map: PackageId) -> Result<(), Box<dyn Error>> {
    let references = {
        let package = loader.package(map);
        let source = p2_script::Source {
            package: &package.package,
            data: &package.data,
        };
        let mut layouts = p2_script::Layouts::new(&*loader);
        let mut references = Vec::new();
        for (index, export) in package.package.exports.iter().enumerate() {
            if p2_script::class_name(source.package, export) != "TerrainInfo" {
                continue;
            }
            let layout = layouts.class_layout(source, index)?;
            let mut reader=source.package.export_reader(source.data,export)?;
            let properties=p2_script::read_properties(source.package,&mut reader,layout.as_ref())?;
            let height=properties.values.iter().rev().find_map(|prop|{
                if prop.name.eq_ignore_ascii_case("TerrainMap") && let p2_script::StoredValue::Object(map)=&prop.value {Some(*map)}
                else{None}
            }).unwrap_or(0);
            if height!=0 && !references.contains(&height){references.push(height);}
        }
        references
    };
    for reference in references {
        if reference < 0 {
            let path = p2_package::import_path(
                &loader.package(map).package,
                reference.unsigned_abs() as usize - 1,
            );
            let name = path.split('.').next().ok_or("Missing terrain package")?;
            loader.register_terrain96(map, name);
            check_package_room(loader, name)?;
        }
        let resolved = loader
            .resolve(map, reference)?
            .ok_or("Missing terrain heightmap export")?;
        report_line!(
            "Terrain heightmap reference {reference}: {}",
            loader.package(resolved.package).name
        );
    }
    Ok(())
}

const TICK_SECONDS: f32 = 0.05;

// Clamp a single VM step, never replay a button press to catch up a hitch.
const FRAME_TARGET26: f32 = 1.0/60.0;
fn frame_step26(seconds: f32, resumed: bool) -> f32 {
    if resumed || !seconds.is_finite() { return FRAME_TARGET26; }
    seconds.clamp(1.0/240.0, 1.0/12.0)
}
const MOUSE_UNITS_PER_RADIAN: f32 = 250.0;
const PACKAGE_BUDGET: u64 = 96 * 1024 * 1024;
#[cfg(not(target_os="vita"))]
const START_MAP: &str = "suburbs-3";
const DEFAULT_GAME: &str = "GameTypes.GameSinglePlayer";

#[derive(Clone)]
struct ResidentLoader(Arc<Loader>);

impl std::ops::Deref for ResidentLoader {
    type Target = Loader;

    fn deref(&self) -> &Loader {
        &self.0
    }
}

impl p2_vm::LoaderRef for ResidentLoader {
    fn save_source78(&self)->Option<Arc<Loader>>{Some(self.0.clone())}
    fn with_package(&self, _: &str) -> Option<Result<Self, p2_package::ResolveError>> {
        // Vita buffers package bytes. Only the host's checked map loading path adds packages.
        None
    }
}

type GameVm = Vm<ResidentLoader>;
type RunResult<T> = Result<T, Box<dyn Error>>;

#[derive(Clone, Copy, Debug)]
struct Camera {
    roll:f32, external:bool,
    position: [f32; 3],
    yaw: f32,
    pitch: f32,
}

#[path="campaign-watch-4.16.rs"] mod campaign_watch;
#[path="wet-8.2.rs"] mod wet62;
#[derive(Default)]
struct CombatWarm70{after78:u32,index:usize,hits:usize,micros:u64,worst:u64}
impl CombatWarm70 {
    fn prepare80(&mut self,vm:&mut GameVm){
        if !pre49::room(24*1024*1024){return}
        let began=Instant::now();
        vm.warm_writer84();
        let mut rounds=0;
        while self.after78!=u32::MAX && rounds<256 && began.elapsed().as_millis()<35 {
            self.after78=vm.warm_save78(self.after78);rounds+=1;
        }
        // More of the existing ordered queue runs while the map is loading.
        // advance still enforces the 24 MiB guard and stops at the actual end.
        let stop=began+std::time::Duration::from_millis(365);
        while stop.saturating_duration_since(Instant::now()).as_micros()>2300 {
            let prev=self.index;self.advance(vm,stop);
            if prev==self.index{break}
        }
        report_line!("WARM80 save_batches={} combat={} resolved={} us={}",rounds,self.index,self.hits,began.elapsed().as_micros());
    }
    fn advance(&mut self,vm:&mut GameVm,deadline:Instant){
        const NAMES:&[&str]=&[
            "BaseFX.MachineGunDamage",
            "BaseFX.MacheteDamage",
            "BaseFX.SledgeDamage",
            "AWEffects.SwipeSmashDamage",
            "BaseFX.ScytheDamage",
            "BaseFX.BaliDamage",
            "BaseFX.SuperShotgunBodyDamage",
            "BaseFX.SuperRifleDamage",
            "BaseFX.BurnedDamage",
            "BaseFX.ExplodedDamage",
            "BaseFX.NapalmDamage",
            "BaseFX.SuperBulletDamage",
            "BaseFX.AnthDamage",
            "Postal2Game.BloodImpactMaker",
            "Postal2Game.BloodMachinegunSplatMaker",
            "BaseFX.DervishDamage",
            "BaseFX.FlashBangDamage",
            "BaseFX.BatonDamage",
            "BaseFX.ElectricalDamage",
            "Postal2Game.GunfireMarker",
            "Postal2Game.DesiredThingMarker",
            "Postal2Game.FunnyThingMarker",
            "Postal2Game.PawnShotMarker",
            "Postal2Game.DeadBodyMarker",
            "Postal2Game.MeleeHitNothingMarker",
            "MoreGame.AuthorityOrderMarker",
            "MoreGame.CatnipMarker",
            "FX.MachinegunBulletHitPack",
            "FX.SmokeHitPuffMachineGun",
            "FX.MachineGunBulletSplat",
            "FX.SparkHitMachineGun",
            "Postal2Game.BulletTracer",
            "Inventory.PistolAttachment",
            "Inventory.PistolMuzzleFlash",
            "Postal2Game.BulletHitMarker",
            "FX2.MuzzleFlash_Generic",
            "AIPack.BystanderController.ZombiePerimeterCheck",
            "AIPack.PoliceController.ZombiePerimeterCheck",
            "Postal2Game.PersonController.MarkerIsHere",
            "Postal2Game.LambController.FindRandomNode",
            "AIPack.BystanderController.GetReadyToReactToDanger",
            "UWindow.UWindowWindow.GetPlayerOwner",
            "GameTypes.DudePlayer.Fire",
            "Postal2Game.P2Player.Fire",
            "Postal2Game.P2Weapon.Fire",
            "Engine.Weapon.RepeatFire",
            "Postal2Game.P2Weapon.ServerFire",
            "Postal2Game.P2Weapon.DQShovel",
            "Inventory.MachineGunWeapon.NormalFire",
            "Postal2Game.NormalFire.BeginState",
            "Engine.NormalFire.BeginState",
            "Inventory.MachineGunWeapon.TraceFire",
            "Postal2Game.P2AmmoInv.UseAmmoForShot",
            "Core.Object.SubtractEqual_IntInt",
            "Postal2Game.P2Weapon.TraceFire",
            "Engine.Pawn.GetViewRotation",
            "Engine.PlayerController.GetViewRotation",
            "Postal2Game.P2DualWieldWeapon.GetFireStart",
            "Engine.Pawn.AdjustAim",
            "GameTypes.DudePlayer.AdjustAim",
            "Engine.PlayerController.AdjustAim",
            "Engine.Ammunition.WarnTarget",
            "Inventory.MachineGunBulletAmmoInv.ProcessTraceHit",
            "Inventory.MachineGunWeapon.TraceFire",
            "BasePeople.PersonPawn.TakeDamage",
            "BasePeople.PersonPawn.BloodHit",
            "BasePeople.PersonPawn.PlayHit",
            "BasePeople.PersonPawn.PlayDying",
            "BasePeople.PersonPawn.SetAnimAction",
            "Postal2Game.BloodMachineGunSplatMaker.PostBeginPlay",
            "Postal2Game.BloodImpactMaker.PostBeginPlay",
            "Postal2Game.BloodImpactMaker.PreBeginPlay",
            "Postal2Game.BloodImpactMachineGun.PostBeginPlay",
            "Postal2Game.BulletTracer.PreBeginPlay",
            "AIPack.BystanderController.BystanderDamageAttitudeTo",
            "Engine.Actor.GetSoundDuration",
            "Engine.Actor.MakeNoise",
            "Engine.Actor.Spawn",
            "Engine.Actor.Trace",
            "Engine.PlayerController.ConsoleCommand",
            "Core.Object.ClassIsChildOf",
            "Core.Object.GotoState",
            "Postal2Game.BulletTracer.PostBeginPlay",
            "Postal2Game.BulletTracer.SetDirection",
            "Postal2Game.P2Weapon.LocalFire",
            "Engine.PlayerController.ShakeView",
            "Inventory.DualCatableWeapon.PlayFiring",
            "Engine.Weapon.IncrementFlashCount",
            "Core.Object.AddAdd_Byte",
            "Postal2Game.P2WeaponAttachment.ThirdPersonEffects",
            "Engine.WeaponAttachment.ThirdPersonEffects",
            "BasePeople.AWPerson.PlayFiring",
            "FPSGame.FPSPawn.NoLegMotion",
            "Core.Object.EqualEqual_RotatorRotator",
            "Postal2Game.P2MoCapPawn.GetWeaponFiringStyle",
            "Postal2Game.P2Weapon.GetFiringStyle",
            "Postal2Game.P2MoCapPawn.PlayFiring",
            "Postal2Game.MuzzleFlashAttachment.Flash",
            "Postal2Game.MuzzleFlashAttachment.Visible",
            "Postal2Game.Visible.BeginState",
            "Inventory.MachineGunWeapon.PickLightValues",
            "Inventory.DualCatableWeapon.SetupMuzzleFlash",
            "Postal2Game.P2Weapon.IsFirstPersonView",
            "Inventory.DualCatableWeapon.SetupMuzzleFlashEmitter",
            "Postal2Game.P2Weapon.SetupMuzzleFlashEmitter",
            "Postal2Game.P2Weapon.PlayFireEffects",
            "Postal2Game.xMuzzleFlashEmitter",
            "Postal2Game.xMuzzleFlashEmitter.SetEmitterTexture",
            "Postal2Game.xMuzzleFlashEmitter.SetEmitterScale",
            "Postal2Game.xMuzzleFlashEmitter.SetEmitterSize",
            "Postal2Game.xMuzzleFlashEmitter.SetEmitterLifetime",
            "Postal2Game.xMuzzleFlashEmitter.SetEmitterSpin",
            "BaseFX.P2Emitter.SetDirection",
            "Postal2Game.Visible.Tick",
            "Postal2Game.P2Weapon.Notify_SpawnShell",
            "Postal2Game.NormalFire.AnimEnd",
            "Engine.NormalFire.AnimEnd",
            "Postal2Game.P2Weapon.Finish",
            "Postal2Game.P2Weapon.DoServerFireAgain",
            "Postal2Game.P2Weapon.DoServerAltFireAgain",
            "Postal2Game.NormalFire.EndState",
            "Postal2Game.P2MoCapPawn.StopPlayFiring",
            "Engine.NormalFire.EndState",
            "Postal2Game.NormalFire.CheckAnimating",
            "Postal2Game.Visible.EndState",
            "BasePeople.AWPerson.TakeDamage",
            "BasePeople.PersonPawn.TakeDamage",
            "Postal2Game.P2MoCapPawn.WasCrotchHit",
            "MultiBase.MpPawn.TakeDamage",
            "Postal2Game.P2MoCapPawn.TakeDamage",
            "Postal2Game.P2Pawn.TakeDamage",
            "FPSGame.FPSPawn.AcceptHit",
            "Postal2Game.P2Pawn.ModifyDamageByBodyLocation",
            "Postal2Game.P2Pawn.HandleSpecialShots",
            "Postal2Game.P2GameInfoSingle.PlayerGetsHeadShots",
            "MultiBase.MpPawn.IsMPHeadshot",
            "Engine.GameInfo.ReduceDamage",
            "Engine.Pawn.InGodMode",
            "Engine.Inventory.PrioritizeArmor",
            "Postal2Game.P2Pawn.PlayHit",
            "Postal2Game.P2Pawn.BloodHit",
            "Postal2Game.BloodMachineGunSplat.BeginPlay",
            "Postal2Game.P2MoCapPawn.PlayTakeHit",
            "Engine.Pawn.PlayTakeHit",
            "Engine.DamageType.GetPawnDamageSound",
            "Engine.Pawn.GetKillerController",
            "BasePeople.PersonPawn.PerformRandomDrops",
            "Postal2Game.P2Pawn.CheckForErrandCompleteOnDeath",
            "Postal2Game.GameState.PawnKilledByDude",
            "BaseFX.ChainSawDamage",
            "BaseFX.ChainSawBodyDamage",
            "BaseFX.ChainSawCuttingDamage",
            "Inventory.GimpClothesInv",
            "Engine.LevelInfo.GetAchievementManager",
            "GameTypes.P2AchievementManager.UpdateStatInt",
            "Engine.LevelInfo.EvaluateAchievement",
            "GameTypes.P2AchievementManager.EvaluateAchievement",
            "Engine.GameInfo.CheckScore",
            "Postal2Game.P2WeaponPickup.PostNetBeginPlay",
            "Engine.Inventory.DetachFromPawn",
            "Postal2Game.P2Weapon.ClientWeaponThrown",
            "Postal2Game.P2WeaponPickup.InitDroppedPickupFor",
            "Engine.Pickup.InitDroppedPickupFor",
            "Postal2Game.P2GameInfo.AllowBloodSpouts",
            "FX.FluidFeeder",
            "FX.BloodBodyFeeder",
            "FX.FluidFeeder.PostBeginPlay",
            "BaseFX.Fluid.PostBeginPlay",
            "FX.FluidFeeder.InitFlow",
            "FX.FluidFeeder.Starting",
            "FX.Starting.BeginState",
            "BaseFX.Fluid.PostNetBeginPlay",
            "BasePeople.AWHead.CanDoDying",
            "Postal2Game.Dying.DiedNormally",
            "Postal2Game.P2Player.SomeoneDied",
            "GameTypes.DudePlayer.ValidQuickKill",
            "BasePeople.AWPerson.MultiplayerDismemberment",
            "Postal2Game.P2AmmoInv.GetRandPitch",
            "Postal2Game.P2MoCapPawn.KImpact",
            "BaseFX.BulletHitPack",
            "BaseFX.BulletHitPack.PostNetBeginPlay",
            "BaseFX.BulletHitPack.GetRandPitch",
            "BasePeople.Dying.TakeDamage",
            "Postal2Game.Dying.TakeDamage",
            "Engine.Dying.PlayTakeHit",
            "Postal2Game.P2Pawn.AddVelocity",
            "Postal2Game.PersonController.NotifyTakeHit",
            "Postal2Game.LambController.NotifyTakeHit",
            "AIPack.BystanderController.damageAttitudeTo",
            "AIPack.BystanderController.BystanderDamageAttitudeTo",
            "Postal2Game.LambController.SameGang",
            "FPSGame.ScriptedController.ShortCircuit",
            "Postal2Game.P2WeaponPickup.Landed",
            "Engine.Pickup.Landed",
            "Postal2Game.P2WeaponPickup.HandleBounceEffects",
            "Postal2Game.P2GameInfo.NotifyPickupDropped",
            "Postal2Game.P2Pawn.DripBloodOnGround",
            "Postal2Game.PersonController.CheckForIntruder",
            "Postal2Game.PersonController.GetAngryWithInterest",
            "BasePeople.Dead.Timer",
            "Postal2Game.PersonController.GetAngryFromDamage",
            "Postal2Game.PersonController.SwitchToBestWeapon",
            "Postal2Game.PersonController.DecideToPickBestWeapon",
            "Engine.Controller.SwitchToBestWeapon",
            "Postal2Game.P2Weapon.RecommendWeapon",
            "Inventory.CellPhoneWeapon.RateSelf",
            "Engine.Controller.WeaponPreference",
            "Engine.Inventory.RecommendWeapon",
            "Postal2Game.P2Pawn.GetTwitch",
            "Postal2Game.LambController.PartnerReviveFromStasis",
            "Postal2Game.BloodExplosionSplatMaker",
            "BaseFX.BulletHitPack.MakeMoreEffects",
            "FX.SmokeHitPuff.PostBeginPlay",
            "FX.SmokeHitPuff.RandomizeStart",
            "FX.SmokeHitPuff.FitToNormal",
            "Core.Object.Divide_VectorFloat",
            "BaseFX.Splat",
            "BaseFX.Splat.PreBeginPlay",
            "BaseFX.Splat.PostBeginPlay",
            "Postal2Game.P2GameInfo.GetSplatDetail",
            "Postal2Game.TimedMarker",
            "Postal2Game.TimedMarker.NotifyControllersStatic",
            "AIPack.BystanderController.MarkerIsHere",
            "Postal2Game.BlipMarker",
            "Postal2Game.PawnBeatenMarker",
            "Postal2Game.PersonController.ConfusedByDanger",
            "Postal2Game.ConfusedByDanger.BeginState",
            "Postal2Game.P2Player.MarkerIsHere",
            "Engine.Pawn.Landed",
            "Engine.Pawn.TakeFallingDamage",
            "BasePeople.AWPerson.PlayLanded",
            "Postal2Game.ConfusedByDanger.SayWhat",
            "Postal2Game.ConfusedByDanger.CheckInterest",
            "AIPack.BystanderController.PersonDressedAsGimp",
            "GameTypes.DudePlayer.DudeIsGimp",
            "Postal2Game.PersonController.HandlePlayerSightReaction",
            "Engine.Actor.TweenAnim",
            "BasePeople.PersonPawn.Died",
            "Postal2Game.P2Pawn.Died",
            "BaseFX.OnFireDamage",
            "BaseFX.FlyingSledgeDamage",
            "Postal2Game.GameState.DidPlayerCheat",
            "Engine.GameInfo.PreventDeath",
            "Engine.GameInfo.Killed",
            "Engine.GameInfo.ScoreKill",
            "Engine.GameInfo.ScoreEvent",
            "Postal2Game.P2GameInfo.DiscardInventory",
            "BasePeople.PersonPawn.DropArmorDead",
            "Postal2Game.P2Weapon.ForceEndFire",
            "Engine.Weapon.Destroyed",
            "Engine.Inventory.Destroyed",
            "Postal2Game.P2Pawn.DeleteInventory",
            "Engine.Controller.NotifyDeleteInventory",
            "Postal2Game.P2Weapon.ClientInventoryDeleted",
            "Postal2Game.P2Pawn.TossThisInventory",
            "Postal2Game.P2WeaponPickup.PreBeginPlay",
            "Engine.WeaponPickup.PostBeginPlay",
            "Engine.WeaponPickup.SetWeaponStay",
            "Postal2Game.P2WeaponPickup.Spawned",
            "Postal2Game.Spawned.BeginState",
            "Engine.Actor.StopAnimating",
            "Postal2Game.P2WeaponPickup.PrepForGrabbing",
            "Postal2Game.P2WeaponPickup.Pickup",
            "Engine.Pickup.BeginState",
            "Postal2Game.P2Pawn.TossWeapon",
            "Inventory.DualCatableWeapon.DropFrom",
            "Inventory.DualCatableWeapon.RemoveCat",
            "Postal2Game.P2Weapon.DropFrom",
            "Inventory.DualCatableWeapon.Destroyed",
            "Postal2Game.P2DualWieldWeapon.Destroyed",
            "Inventory.NPCUrethraWeapon.ForceEndFire",
            "Engine.GameInfo.NotifyKilled",
            "Engine.Controller.NotifyKilled",
            "Engine.Actor.TriggerEvent",
            "BasePeople.AWPerson.PlayDying",
            "Postal2Game.P2MoCapPawn.AllowRagdoll",
            "Postal2Game.P2MoCapPawn.GetKarmaSkeleton",
            "Postal2Game.P2Player.GetNewRagdollSkel",
            "Engine.Actor.KWake",
            "Postal2Game.P2MoCapPawn.CapKarmaMomentum",
            "BaseFX.SmashDamage",
            "Core.Object.Subtract_PreInt",
            "Engine.Actor.KSetSkelVel",
            "Engine.Actor.KAddImpulse",
            "Engine.Pawn.SetTwistLook",
            "Postal2Game.P2MoCapPawn.TermSecondaryChannels",
            "BasePeople.PersonPawn.AttachBloodEffectsWhenDead",
            "BasePeople.AWPerson.Dying",
            "GameTypes.DudePlayer.DudeIsCop",
            "Postal2Game.LambController.Destroyed",
            "Postal2Game.PersonController.Destroying",
            "Postal2Game.LambController.Destroying",
            "Postal2Game.Destroying.BeginState",
            "FPSGame.ScriptedController.Destroyed",
            "Postal2Game.LambController.UsingScript",
            "Postal2Game.PersonController.CheckDeadBody",
            "Engine.Pawn.IsLocallyControlled",
            "Postal2Game.P2WeaponPickup.Tick",
            "Postal2Game.P2Weapon.HasAmmoFinished",
            "Engine.Controller.PickTarget",
            "FX.SparkHit.PostBeginPlay",
            "FX.SparkHit.FitToNormal",
            "Postal2Game.LambController.GotoNextState",
            "AIPack.InvestigateDeadThing.damageAttitudeTo",
            "Postal2Game.PersonController.InterestIsAnnoyingUs",
            "Postal2Game.GetAngryWithInterest.BeginState",
            "BasePeople.Head.yell",
            "Postal2Game.GetAngryWithInterest.InterestIsAnnoyingUs",
            "FX.Starting.Timer",
            "FX.FluidFeeder.Pouring",
            "FX.Pouring.BeginState",
            "FX.BloodBodyFeeder.Tick",
            "FX.FluidFeeder.FeederTrace",
            "FX.FluidFeeder.FeederHitActor",
            "FX.FluidFeeder.VectorsInFuzz",
            "FX.FluidFeeder.CheckForFluidHit",
            "FX.FluidFeeder.HandleStarter",
            "FX.FluidFeeder.HandlePuddle",
            "FX.FluidFeeder.NotMoving",
            "FX.FluidFeeder.HandleTrail",
            "FX.FluidTrail.PostBeginPlay",
            "Postal2Game.P2GameInfo.ModifyByFluidDetail",
            "FX.BloodTrail.FitToNormal",
            "Core.Object.Subtract_PreFloat",
            "FX.FluidTrail.SetProjectionNormal",
            "BaseFX.SuperSpriteEmitter.SetProjectionNormal",
            "FX.FluidTrail.CalcParticleNeed",
            "BaseFX.Fluid.SetFluidType",
            "BaseFX.Fluid.SetFluidColors",
            "FX.FluidTrail.ParticlesInactive",
            "FX.FluidTrail.UpdateLineEnd",
            "FX.FluidTrail.CheckToSpawnParticles",
            "BaseFX.SuperSpriteEmitter.SpawnParticleLength",
            "Postal2Game.PersonController.PlayerFirstTimeAttacker",
            "Postal2Game.PersonController.SaveAttackerData",
            "Postal2Game.PersonController.MakeMoreAlert",
            "Postal2Game.GetAngryWithInterest.AllowOldState",
            "Postal2Game.GetAngryWithInterest.EndState",
            "AIPack.BystanderController.RecognizeAttacker",
            "Postal2Game.PersonController.RecognizeAttacker",
            "Postal2Game.RecognizeAttacker.BeginState",
            "Postal2Game.P2Weapon.RateSelf",
            "Engine.Controller.CanSee",
            "Postal2Game.PersonController.AssessAttacker",
            "Postal2Game.AssessAttacker.BeginState",
            "Postal2Game.AssessAttacker.YellBeforeAttack",
            "AIPack.RWSController.ShootAtAttacker",
            "Postal2Game.PersonController.ShootAtAttacker",
            "Postal2Game.ShootAtAttacker.BeginState",
            "Postal2Game.ShootAtAttacker.CheckForValidSafePoint",
            "Postal2Game.ShootAtAttacker.CheckForDeadAttacker",
            "Postal2Game.ShootAtAttacker.CheckForObstacle",
            "Postal2Game.ShootAtAttacker.LookForSafePoints",
            "Postal2Game.ShootAtAttacker.EvaluateAttacker",
            "Postal2Game.ShootAtAttacker.CheckWeaponReady",
            "Engine.Weapon.IsIdle",
            "Postal2Game.ShootAtAttacker.EndState",
            "FPSGame.FPSPawn.FinishedWithRagdoll",
            "FX.DirtClodsMachineGun.PostBeginPlay",
            "FX.DirtClodsMachineGun.RandomizeStart",
            "FX.DirtClodsMachineGun.FitToNormal",
            "BaseFX.BulletDamage",
            "BaseFX.CuttingDamage",
            "AWEffects.SwipeDamage",
            "BaseFX.RifleDamage",
            "Engine.Actor.GetBoneCoords",
            "BaseFX.EffectMaker",
            "BaseFX.EffectMaker.PostNetBeginPlay",
            "BaseFX.EffectMaker.MakeMoreEffects",
            "Postal2Game.BloodImpactMachineGun",
            "Postal2Game.BloodImpactMachineGun.PostBeginPlay",
            "Postal2Game.BloodImpactMachineGun.SetDirection",
            "BaseFX.SplatMaker",
            "BaseFX.SplatMaker.PostNetBeginPlay",
            "BaseFX.SplatMaker.MakeMoreEffects",
            "Engine.Projector",
            "Postal2Game.BloodMachineGunSplat",
            "Engine.Projector.AttachProjector",
            "Engine.Projector.AbandonProjector",
            "Postal2Game.BloodDripSplatMaker",
            "Postal2Game.BloodDripSplat",
            "Postal2Game.BloodDripSplat.BeginPlay",
            "BaseFX.Fluid",
            "BasePeople.Head.Dead",
            "BasePeople.Dead.BeginState",
            "BasePeople.Head.PlayAnimDead",
            "Postal2Game.Dying.BeginState",
            "Postal2Game.P2Pawn.NoDeadBodyMarker",
            "Postal2Game.BlipMarker.PostBeginPlay",
            "Postal2Game.BlipMarker.Blipping",
            "Postal2Game.Blipping.BeginState",
            "Postal2Game.BlipMarker.NotifyAndCount",
            "Postal2Game.DeadBodyMarker.NotifyControllers",
            "Postal2Game.P2GameInfo.CanRemoveThisBody",
            "Postal2Game.P2GameInfo.AddDeadBody",
            "Postal2Game.BloodExplosionSplat",
            "Postal2Game.Dying.Touch",
            "Postal2Game.PersonController.WatchForViolence",
            "Postal2Game.WatchForViolence.BeginState",
            "Postal2Game.Pickup.Touch",
            "Postal2Game.Pickup.ValidTouch",
            "Postal2Game.WatchThreateningPawn.CheckObservePawnLooks",
            "Postal2Game.WatchForViolence.DecideNextState",
            "FPSGame.FPSController.SafeToGoIntoStasis",
            "Postal2Game.PickupHitPuff",
            "Postal2Game.GetAngryWithInterest.AnimEnd",
            "Postal2Game.PersonController.Say",
            "BasePeople.PersonPawn.Say",
            "Postal2Game.P2Pawn.Say",
            "Postal2Game.P2Dialog.Say",
            "BasePeople.Head.Talk",
            "Core.Object.Subtract_PreVector",
            "Postal2Game.PersonController.PrintDialogue",
            "AIPack.BystanderController.ActOnPawnLooks",
            "Postal2Game.LambController.WeaponTurnedToUs",
            "Postal2Game.PersonController.WatchThreateningPawn",
            "Postal2Game.WatchThreateningPawn.BeginState",
            "Postal2Game.P2Weapon.GetViolenceRatio",
            "Postal2Game.WatchForViolence.CheckInterest",
            "Postal2Game.WatchThreateningPawn.CheckForInLineOfFire",
            "BaseFX.Wemitter",
            "FX.SmokeHitPuff",
            // Additional input and response paths observed at the first live trigger.
            "Engine.InteractionMaster.Process_KeyEvent",
            "UWindow.UWindowWindow.HandleJoystick",
            "FPSGame.FPSConsole.IsConsoleAllowed",
            "AIPack.PoliceController.GetReadyToReactToDanger",
            "AIPack.PoliceController.DetermineLeader",
            "AIPack.PoliceController.SetAttacker",
            "Engine.PlayerController.ViewShake",
            // Warm existing combat exports only, after the common queue.
            "Postal2Game.P2Weapon.NormalFire.BeginState",
            "Engine.Weapon.NormalFire.BeginState",
            "Postal2Game.MuzzleFlashAttachment.Visible.Tick",
            "Postal2Game.P2Weapon.NormalFire.AnimEnd",
            "Engine.Weapon.NormalFire.AnimEnd",
            "Postal2Game.P2Weapon.NormalFire.EndState",
            "Engine.Weapon.NormalFire.EndState",
            "Postal2Game.P2Weapon.NormalFire.CheckAnimating",
            "Postal2Game.PersonController.RunToTargetFromAttacker.GetReadyToReactToDanger",
            "AIPack.BystanderController.FriendIsEnemyTarget",
            "Engine.PlayerController.CheckShake",
            "Engine.PlayerController.UpdateShakeRotComponent",
            "AIPack.CatController.MarkerIsHere",
            "AIPack.CatController.RunningScared.GetReadyToReactToDanger",
            "Postal2Game.PersonController.WatchForViolence.GetReadyToReactToDanger",
            "AIPack.PoliceController.PlayerHintDropWeapon",
            "AIPack.PoliceController.SetLastWeaponSeen",
            "AIPack.PoliceController.PlayerFirstTimeAttacker",
            "Postal2Game.GameState.AddCopAfterPlayer",
            "AIPack.PoliceController.RecognizeNearbyShooter",
            "AIPack.PoliceController.RecognizeNearbyShooter.BeginState",
            "AIPack.PoliceController.SwitchToBestWeapon",
            "AIPack.PoliceController.DecideToPickBestWeapon",
            "Inventory.HandsWeapon.Idle.EndState",
            "Engine.Actor.VisibleCollidingActors",
            "AIPack.PoliceController.GetAggressiveState",
            "AIPack.PoliceController.TellHimToFreeze",
            "AIPack.PoliceController.TellHimToFreeze.BeginState",
            "AIPack.PoliceController.OnTheOffensive.BeginState",
            "BasePeople.Police.ChangedWeapon",
            "Engine.Controller.ChangedWeapon",
            "BasePeople.Police.TurnOffPistol",
            "AIPack.PoliceController.ReportAsWanted",
            "Postal2Game.GameState.IncreaseCopRadioTime",
            "Postal2Game.PersonController.RecognizeAttacker.AskWhereAttackerIs",
            "AIPack.PoliceController.PrepRunToInvestigate",
            "AIPack.PoliceController.PrepRunToInvestigate.BeginState",
            "AIPack.PoliceController.OnTheOffensive.GetReadyToReactToDanger",
            "BasePeople.AWPerson.PlayFalling",
            "Postal2Game.PersonController.FleeFromDanger.CalcProblemDistance",
            "Postal2Game.PersonController.FleeFromDanger.CalcRunDirection",
            "Postal2Game.PersonController.FleeFromDanger.HeadToNextTarget",
            "AIPack.PoliceController.TellHimToFreeze.DecideNextStateBasedOnAttacker",
            "AIPack.PoliceController.LeaderSensesWeapon",
            "Postal2Game.P2Pawn.ViolentWeaponNotEquipped",
            "AIPack.PoliceController.OnTheOffensive.NeedToWalkCloser",
            "AIPack.PoliceController.OnTheOffensive.EndState",
            "AIPack.PoliceController.RunToArrestee",
            "AIPack.PoliceController.RunToAttacker",
            "Postal2Game.PersonController.RunToAttacker",
            "AIPack.PoliceController.RunToArrestee.BeginState",
            "Postal2Game.PersonController.RunToAttacker.BeginState",
            "AIPack.PoliceController.TimeToScream",
            "AIPack.BystanderController.RecognizeAttacker.PickOutAttacker",
            "Postal2Game.PersonController.RecognizeAttacker.VisuallyFindPawn",
            "BasePeople.AWPerson.PlayLandingAnimation",
            "Postal2Game.PersonController.ScreamingStill.MarkerIsHere",
            "AIPack.PriestController.GetReadyToReactToDanger",
            "Postal2Game.PersonController.FleeFromAttacker.GetReadyToReactToDanger",
            "Postal2Game.PersonController.WatchThreateningPawn.CheckObservePawnLooks",
            "Engine.Door.SpecialHandling",
            "FPSGame.SplitMover.BumpToggle.Bump",
            "FPSGame.SplitMover.PickMoverPathAndCheckLock",
            "Postal2Game.DoorMover.OperateLock",
            "Postal2Game.DoorMover.TryDoorThisSide",
            "FPSGame.SplitMover.UseFirstPath",
            "FPSGame.SplitMover.BumpPlayerStandOpenTimedPawn.CheckForPlayer",
            "Postal2Game.DoorMover.Bump",
            "FPSGame.SplitMover.Bump",
            "Postal2Game.PersonController.RunToTarget.WaitForMover",
            "Engine.Door.SuggestMovePreparation",
            "FPSGame.SplitMover.DoOpen",
            "Engine.Mover.InterpolateTo",
            "Engine.Actor.FinishInterpolation",
            "AIPack.QStartPoint.MonitorLine.CheckLineForGaps",
            "AIPack.QStartPoint.PersonExchangingWithCashier",
            "Postal2Game.PersonController.ExchangingAtCashRegister",
            "Postal2Game.PersonController.NoticePersonBeforeYouInLine",
            "AIPack.CashierController.CashierBusy",
            "AIPack.CashierController.ExchangingAtCashRegister",
            "AIPack.CashierController.WaitForCustomers.HandleNextPerson",
            "AIPack.CashierController.CheckForCustomerStandTouch",
            "Postal2Game.QPoint.ProjectPointOntoQLine",
            "Postal2Game.PersonController.CheckToMoveUpInLine",
            "AIPack.QStartPoint.ClearCutter",
            "AIPack.QStartPoint.CloseEnoughToLine",
            "AIPack.PriestController.AskForNextCustomer",
            "AIPack.CashierController.AskForNextCustomer.BeginState",
            "Postal2Game.P2MoCapPawn.PlayHelloGesture",
            "Postal2Game.LambController.PrintStateError",
            "Postal2Game.P2Player.BloodMode",
            "Postal2Game.PersonController.GetAngryWithInterest.AllowOldState",
            // 9.4: resolve late spawns, first hit and blast callbacks in slack time.
            "Engine.Actor.HurtRadiusEX",
            "BaseFX.Explosion.CheckHurtRadius",
            "BaseFX.Explosion.PostBeginPlay",
            "BaseFX.Explosion.PostNetBeginPlay",
            "BaseFX.Explosion.NotifyPawns",
            "BaseFX.Explosion.ShakeCamera",
            "BaseFX.Explosion.Exploding",
            "BasePeople.AWPerson.HandleExplosionDead",
            "BasePeople.AWPerson.Dying.BeginState",
            "Engine.Pawn.Dying.BeginState",
            "MultiBase.MpPawn.Dying.BeginState",
            "Postal2Game.P2Pawn.Dying.BeginState",
            "Postal2Game.P2MoCapPawn.Dying.BeginState",
            "Engine.Trigger.Touch",
            "FPSGame.Spawner.DoSpawn",
            "FPSGame.Spawner.Trigger",
            "FPSGame.Spawner.GetSpawnClass",
            "FPSGame.Spawner.SpecificInits",
            "GameTypes.ChameleonPlus.ExtraSetup",
            "Postal2Game.P2MoCapPawn.SetupAppearance",
            "Postal2Game.P2Pawn.BuildPatrolPath",
            "Postal2Game.Chameleon.TryPick",
            "BasePeople.PersonPawn.AddDefaultInventory",
            "BasePeople.SuicideBomber.Trigger",
            "BasePeople.SuicideBomber.Died",
            "BasePeople.SuicideBomber.PostBeginPlay",
            "BasePeople.SuicideBomberMarker.NotifyControllersStatic",
            "BasePeople.SuicideBomberMarker.NotifyControllers",
        ];
        if self.index>=NAMES.len() && self.after78==u32::MAX{return}
        if deadline.saturating_duration_since(Instant::now()).as_micros()<2100 || !pre49::room(24*1024*1024){return}
        if self.after78!=u32::MAX{self.after78=vm.warm_save78(self.after78);}
        if self.index>=NAMES.len(){return}
        let start=Instant::now();
        for _ in 0..6{
            let now=Instant::now();
            if now.saturating_duration_since(start).as_micros()>=700 || deadline.saturating_duration_since(now).as_micros()<1850{break}
            self.hits+=vm.prepare_combat70(NAMES[self.index]) as usize;
            self.index+=1;
            if self.index==NAMES.len(){break}
        }
        let us=start.elapsed().as_micros() as u64;
        self.micros+=us;self.worst=self.worst.max(us);
        if self.index==NAMES.len(){
            report_line!("COMBAT70 prepared={}/{} us={} worst_us={}",self.hits,self.index,self.micros,self.worst);
        }
    }
}
struct Session {
    use_labels020: Option<(String, p2_package::Ini)>,
    warm70:CombatWarm70,
    wet62:std::cell::RefCell<wet62::Water>,
    twp600:bool,
    departed518:bool,
    ambience68: Option<Vec<ObjectId>>,
    rws415: events41::Rws415,
    // Successful reads and commits only. A new playthrough must not inherit
    // the previous game's autosave just because a file exists on disk.
    checkpoint46:i32,
    recovered46:i32,
    reload46:Option<i32>,
    deferred_travel419:Option<String>,
    watch40: campaign_watch::Watch,
    root:std::path::PathBuf, campaign:usize,
    last_awards:Instant,
    vm: GameVm,
    map: String,
    screen_event:i32,
    finale:Option<i32>,
    startup_map28:bool,
    post_load_frames:u8,
    classic28:bool,
    player: ObjectId,
    pawn: ObjectId,
}

fn stage_gate518(map:&str,mut stage:impl FnMut()->i32,mut retry:impl FnMut()->bool)->bool{
    loop{
        let result=stage();
        report_line!("STAGE57 {} prepared={result}",map);
        if result==0{return true}
        report_line!("STAGE518 blocked BeginPlay for {map} status={result}");
        view500::pressure518();
        if !retry(){return false}
    }
}
enum TravelResult {
    Arrived(Camera),
    Rejected(String),
}

fn signed_angle(radians: f32) -> f32 {
    (radians + PI).rem_euclid(TAU) - PI
}

fn map_name(name: &str) -> Option<String> {
    let name = name.to_ascii_lowercase();
    let name = name.strip_suffix(".fuk").unwrap_or(&name);
    (!name.is_empty()
        && name.len() <= 48
        && name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_')))
    .then(|| name.to_owned())
}

fn package_bytes(loader: &Loader) -> u64 {
    loader
        .package_names()
        .filter_map(|name| loader.loaded_id(name))
        .map(|id| loader.package(id).data.resident_len() as u64)
        .sum()
}

fn check_package_room(loader: &Loader, name: &str) -> RunResult<()> {
    if loader.loaded_id(name).is_none_or(|id|loader.package(id).data.resident_len()==0) {
        let path = loader
            .find(name)
            .ok_or_else(|| format!("Missing package {name}"))?;
        let size = if Loader::streamed_utx422(path) {512*1024} else {std::fs::metadata(path)?.len()};
        if package_bytes(loader).saturating_add(size) > PACKAGE_BUDGET {
            return Err(format!("Package budget exceeded loading {name}").into());
        }
    }
    Ok(())
}

fn prepare_map(loader: &mut Loader, name: &str) -> RunResult<PackageId> {
    check_package_room(loader, name)?;
    let map = loader.load(name)?;
    load_heightmaps(loader, map)?;
    let total = package_bytes(loader);
    if total > PACKAGE_BUDGET {
        return Err(format!("Package budget exceeded after {name} heightmaps").into());
    }
    report_line!("Packages after preparing {name}: {total} bytes");
    Ok(map)
}

fn enter(
    vm: &mut GameVm,
    map: PackageId,
    url: &TravelUrl,
    first: bool,
    campaign_class:&str,
    selected86:i32,
) -> RunResult<(ObjectId, ObjectId)> {
    let mut resolved = url.clone();
    if !resolved.options.iter().any(|option| {
        option
            .get(..5)
            .is_some_and(|key| key.eq_ignore_ascii_case("Game="))
    }) {
        resolved.options.push(format!("Game={campaign_class}"));
    }
    let text = resolved.text();
    let class = vm.url_game_class(&text).ok_or("Missing game class")?;
    let options = &text[resolved.map.len()..];
    report_line!("BeginPlay: {text}");
    boot31!(c"begin play");
    let errors = vm.begin_play(map, class, options)?;
    if !errors.is_empty() {
        return Err(format!("BeginPlay: {errors:?}").into());
    }
    if first {
        vm.init_client()?;
    }
    boot31!(c"login");
    modes::before_login(vm)?;
    jail210::prepare(vm,&resolved);
    let start86=if first {selected86} else {0};
    let (player, pawn) = vm.login_day86(options,start86)?.ok_or("Missing player or campaign day")?;
    if resolved.map.trim_end_matches(".fuk").eq_ignore_ascii_case("police")
        && matches!(resolved.portal.to_ascii_lowercase().as_str(),"cell1"|"cell2"|"cell3"|"cell4"|"cell5")
        && let Some(owner)=pawn {
        let mut item=vm.store.object_of(owner,p2_vm::Prop::Inventory);
        for _ in 0..256 {
            let Some(it)=item else{break};
            item=vm.store.object_of(it,p2_vm::Prop::Inventory);
            if !vm.store.is_deleted(it)&&vm.store.is_a(it,"BoxLauncherWeapon"){
                vm.event(it,"DetachFromPawn",[Value::Object(Some(owner))])?;
                vm.event(owner,"DeleteInventory",[Value::Object(Some(it))])?;
                vm.destroy(it)?;
                report_line!("JAIL68 removed unclaimed BoxLauncherWeapon");
                break
            }
        }
    }
    vm.options.player_physics = true;
    Ok((player, pawn.ok_or("Missing pawn")?))
}

impl Session {
    // A native Vita frame never calls P2Screen.RenderScreen(Canvas). After
    // the new map has actually run, resume just the interactions waiting
    // for that callback. The player can already have cleared CurrentScreen.
    fn finish_load_screens(&mut self)->RunResult<()> {
        if self.post_load_frames==0 {return Ok(())}
        self.post_load_frames-=1;
        if self.post_load_frames!=0 {return Ok(())}
        let vm=&mut self.vm;
        if let Some(owner)=vm.store.object_of(self.player,p2_vm::Prop::Player) {
            let screens=vm.store.objects_of(owner,"LocalInteractions").flatten().filter(|&s|
                !vm.store.is_deleted(s) && vm.store.is_a(s,"P2Screen") && vm.store.flag_of(s,p2_vm::Prop::bIsRunning)
                && vm.store.name(vm.state_name(s)).eq_ignore_ascii_case("WaitForFrameRate")
            ).collect::<Vec<_>>();
            for s in screens {
                let next=vm.store.name_of(s,"PostSendState");
                if next!=p2_vm::NameId::NONE && !vm.store.name(next).eq_ignore_ascii_case("WaitForFrameRate"){
                    report_line!("Travel screen {} resumes {}",vm.store.name(vm.store.object(s).class_name),vm.store.name(next));
                    vm.goto_state(s,next,p2_vm::NameId::NONE)?;
                }
            }
        }
        Ok(())
    }

    // Only the original map script can complete a pending map transfer.
    // Closing it as a manual inventory map would discard the destination.
    fn transfer_screen(&mut self) -> RunResult<()> {
        self.finish_load_screens()?;
        if self.post_load_frames==1{groups66(&mut self.vm,self.player,false);}
        let store=&self.vm.store;
        let Some(screen)=store.object_of(self.player,"CurrentScreen") else {return Ok(())};
        if !store.flag_of(screen,p2_vm::Prop::bIsRunning) {return Ok(())}
        let Some((_,kind))=[("MyNewsScreen",1),("MyMapScreen",2),("MyStatsScreen",3)]
            .into_iter().find(|(key,_)|store.object_of(self.player,*key)==Some(screen)) else {return Ok(())};
        if kind==2 && store.int_of(screen,"Mode")==3 && self.campaign!=1 && self.campaign!=3 {
            // Let the modal map run before the next tick executes RevealSendPlayer.
            // Never drop or replace PostRevealSendToURL, including a detached pawn.
            let prior=store.get(screen,"PostRevealSendToURL");
            if let Some(line)=groups66(&mut self.vm,self.player,true){
                report_line!("MAP66 ShowHaters comment={line} destination={prior:?}");
                audio::map_line48(&line);
                #[cfg(not(target_os="vita"))]
                audio::audio_map_begin415();
                self.screen_event=2;
                return Ok(())
            }
        }
        let store=&self.vm.store;
        if kind==2 && matches!(store.get(screen,"PostRevealSendToURL"),Some(Value::Str(url)) if !url.is_empty())
            && info_state28(&self.vm).is_err(){
            let state=store.name(self.vm.state_name(screen));
            if !["ShowScreenTravel","RevealSendPlayer","WaitForFrameRate","RevealPostSend"].iter().any(|s|state.eq_ignore_ascii_case(s)){
                // The old FadeOutGame timer survives a direct GotoState and
                // would otherwise replay FadeInScreen and send the same URL
                // from the destination map, trapping the player in PrepSave.
                self.vm.store.set(screen,"bDelayedGoto",Value::Bool(false));
                self.vm.store.set(screen,"bWaitForEnd",Value::Bool(false));
                let send=self.vm.intern("RevealSendPlayer");
                self.vm.goto_state(screen,send,p2_vm::NameId::NONE)?;
                report_line!("Map travel resumed by RevealSendPlayer");
            }
            return Ok(())
        }
        if kind==1 {audio::news34(&mut self.vm);}
        let store=&self.vm.store;
        if kind==2 && !self.startup_map28 && !store.flag_of(screen,"bGoFast"){
            let mut writing71=0;
            let mode=store.int_of(screen,"Mode");
            if mode==1 && let Some(day)=store.object_of(screen,p2_vm::Prop::Day){
                for (i,e) in store.objects_of(day,"Errands").take(12).enumerate(){
                    let Some(e)=e else{continue};
                    if !store.flag_of(e,"bActivated")||store.flag_of(e,"bCompleted"){continue}
                    let line=match store.get(e,"DudeStartComment"){
                        Some(Value::Name(n)) if n!=p2_vm::NameId::NONE=>store.name(n).to_owned(),
                        Some(Value::Str(t))=>t.to_string(),
                        _=>String::new()
                    };
                    writing71+=1;
                    report_line!("REVEAL68 {i} {line}");
                    #[cfg(target_os="vita")]
                    if let Ok(t)=std::ffi::CString::new(line){
                        unsafe extern "C"{fn scene_reveal68(index:i32,path:*const std::ffi::c_char);}
                        unsafe{scene_reveal68(i as i32,t.as_ptr());}
                    }
                }
            }else if mode==2{
                writing71=1;
                audio::mark68();
            }
            audio::writing71(&mut self.vm,screen,writing71);
        }
        if kind==2 {
            let native_map = self.campaign!=1 && !self.loading_day().is_some_and(|d| d>5);
            if native_map && !self.startup_map28
                && matches!(self.vm.store.get(screen,"Song"), Some(Value::Str(song))
                    if song.eq_ignore_ascii_case("map_muzak.ogg"))
            {
                #[cfg(target_os="vita")]
                unsafe {
                    unsafe extern "C" { fn scene_map_music0111(); }
                    scene_map_music0111();
                }
            }
            if let Some(path) = events41::completed_line48(&self.vm, screen) {
                audio::map_line48(&path);
            }
            if let Some(path) = events41::home_line0111(&mut self.vm, screen) {
                audio::map_line48(&path);
            }
            // scene_input skips MAP21 for AW and weekend days.
            #[cfg(target_os="vita")]
            if !native_map { audio::audio_map_begin415(); }
            #[cfg(not(target_os="vita"))]
            audio::audio_map_begin415();
        }
        if kind==3 {stats212::capture(&mut self.vm,self.player,false);}
        let shutdown=self.vm.intern("Shutdown");
        self.vm.goto_state(screen,shutdown,p2_vm::NameId::NONE)?;
        // The Vita HUD already presented the opening map. End the script screen
        // normally, but do not queue it again as a manual map request.
        if kind==2 && self.startup_map28 {
            self.startup_map28=false;
            report_line!("Startup map handled by HUD");
        } else {
            self.screen_event=kind;
        }
        Ok(())
    }

    fn selected(&self) -> (&str,i32) {
        let store=&self.vm.store;
        let Some(item)=store.object_of(self.pawn,p2_vm::Prop::SelectedItem).filter(|&id|!store.is_deleted(id)) else {return ("",-1)};
        let amount=match store.get(item,"Amount"){
            Some(p2_vm::Value::Float(n))=>n as i32,
            Some(p2_vm::Value::Int(n))=>n,
            _=>-1
        };
        (store.name(store.object(item).class_name),amount)
    }

    fn camera(&mut self) -> RunResult<Camera> {
        let (position, rotation, external) = match self.vm.player_view()? {
            Some(view) => (view.location.into(), view.rotation, view.behind || view.interpolating || view.actor.is_some_and(|id|id!=self.pawn && id!=self.player)),
            None => {
                let mut position: [f32; 3] = self.vm.store.location(self.pawn).into();
                position[2] += 44.0;
                (position, self.vm.store.rotation(self.player), false)
            }
        };
        let radians = |units: i32| (units as i16) as f32 * (TAU / 65536.0);
        Ok(Camera {
            position,
            yaw: radians(rotation.yaw),
            pitch: radians(rotation.pitch), roll:radians(rotation.roll),external,
        })
    }

    fn step(
        &mut self,
        before: Camera,
        buttons: u32,
        yaw: f32,
        pitch: f32,
    ) -> RunResult<Option<String>> {
        self.step_dt(before,buttons,yaw,pitch,TICK_SECONDS)
    }
    fn step_dt(&mut self, before:Camera, buttons:u32, yaw:f32, pitch:f32, dt:f32) -> RunResult<Option<String>> {
        self.step_core54(before,buttons,yaw,pitch,dt,None)
    }
    fn platform_context96(&self, context: u32) -> u32 {
        let st = &self.vm.store;
        if matches!(context, 1 | 2) && self.vm.scene76.is_some_and(|scene|
            !st.is_deleted(scene)
                && st.flag_of(scene, p2_vm::Prop::bIsRunning)
                && st.object_of(scene, p2_vm::Prop::Viewer) == Some(self.player)
                && st.flag_of(scene, "bForbidPausing"))
        {
            context | 0x100 // Same bit decoded by scene_context76 in scene-5.0.c.
        } else {
            context
        }
    }

    fn context76(&self)->u32 {
        let st=&self.vm.store;
        if let Some(sm)=self.vm.scene76.filter(|&o|!st.is_deleted(o)&&st.flag_of(o,p2_vm::Prop::bIsRunning)&&st.object_of(o,p2_vm::Prop::Viewer)==Some(self.player)){
            return if st.flag_of(sm,p2_vm::Prop::bLetPlayerSkip){2}else{1};
        }
        if st.name(self.vm.state_name(self.player)).eq_ignore_ascii_case("PlayerSuicideByGrenade"){return 3}
        if self.vm.matinee_handoff96(self.player)
            || self.vm.cinematics().is_some() || st.flag_of(self.player, "bCinematicMode")
        {
            return 1;
        }
        if st.name(self.vm.state_name(self.player)).eq_ignore_ascii_case("PlayerWatchRocket"){return 4}
        0
    }
    fn step_pad54(&mut self, before:Camera, buttons:u32, mut axes:[f32;4], dt:f32) -> RunResult<Option<String>> {
        let walking=pad_ready58(self) && !before.external && !self.vm.paused() && self.map!="intro";
        #[cfg(target_os="vita")]
        if let Err(e)=extras41::selector65(self,walking){report_line!("PICK65 ignored: {e}");}
        // 5100 PlayerWatchRocket.PlayerMove consumes aForward/aStrafe. Do not
        // open the weapon selector or move the player while watching a rocket.
        let steering85=before.external && !self.vm.paused() && owns_pawn58(self)
            && self.vm.store.name(self.vm.state_name(self.player)).eq_ignore_ascii_case("PlayerWatchRocket")
            && self.vm.store.object_of(self.player,p2_vm::Prop::ViewTarget).is_some_and(|target|
                !self.vm.store.is_deleted(target) && self.vm.store.is_a(target,p2_vm::Kind::Projectile));
        if steering85 {axes[2]=0.;axes[3]=0.;}
        if !(walking || steering85) || !axes.iter().all(|v|v.is_finite()) {axes=[0.;4];}
        let yaw=before.yaw+axes[2]*dt;
        let pitch=if axes[3]==0. {before.pitch} else {(before.pitch+axes[3]*dt).clamp(-1.35,1.35)};
        axes[3]=(pitch-before.pitch)/dt.max(0.001);
        self.step_core54(before,buttons,yaw,pitch,dt,Some(axes))
    }
    fn step_core54(&mut self, before:Camera, buttons:u32, yaw:f32, pitch:f32, dt:f32, axes:Option<[f32;4]>) -> RunResult<Option<String>> {
        if let Some(url)=self.deferred_travel419.take(){return Ok(Some(url));}
        let ballot68=self.vm.store.object_of(self.player,"CurrentScreen").filter(|&id|
            self.vm.store.object_of(self.player,"MyVoteScreen")==Some(id)&&self.vm.store.flag_of(id,p2_vm::Prop::bIsRunning));
        let (buttons,axes,yaw,pitch)=if let Some(id)=ballot68{
            let held=buttons&(32|128)!=0;
            let was=self.vm.store.flag_of(id,"bButtonPressed");
            if was!=held && (!held||self.vm.store.flag_of(id,"bAllowNextPunch")){
                self.vm.event(id,"KeyEvent",[Value::Byte(1),Value::Byte(if held{1}else{3}),Value::Float(0.)])?;
                report_line!("BALLOT68 held={held} punch={}",self.vm.store.int_of(id,"PunchCount"));
            }
            (0,axes.map(|_|[0.;4]),before.yaw,before.pitch)
        }else{(buttons,axes,yaw,pitch)};
        #[cfg(target_os="vita")]
        unsafe{
            unsafe extern "C"{fn scene_vote68(count:i32);}
            scene_vote68(ballot68.map_or(0,|id|self.vm.store.int_of(id,"PunchCount").clamp(-1,2)+2));
        }
        let mouse = [
            signed_angle(yaw - before.yaw) * MOUSE_UNITS_PER_RADIAN,
            (pitch - before.pitch) * MOUSE_UNITS_PER_RADIAN,
        ];
        if axes.is_some(){
            input25::apply(&mut self.vm,self.pawn,buttons&!30,[0.,0.])?;
        }else{input25::apply(&mut self.vm,self.pawn,buttons,mouse)?;}
        let eligible=self.vm.awards.run_modes==0 && info_state28(&self.vm)
            .is_ok_and(|(_,s)|!self.vm.store.flag_of(s,"bCheated"));
        // take_travel consumes only audio and travel. Manual saves run in save27.
        self.vm.vita_axes54(axes.map(|a|(self.pawn,a)));
        let errors = self.vm.tick_for_travel39(dt);
        if self.vm.save_time71.is_some() && self.vm.pending_save78(){report_line!("QUEUE78 slot=21");}
        if let Some((elapsed,ok))=self.vm.finish_save78(false){
            report_line!("COMMIT78 slot=21 elapsed_us={elapsed} ok={ok}");
            #[cfg(target_os="vita")]
            if !ok{unsafe{scene::scene_save_notice41(3)};}
        }
        if let Some((dt,next,end))=self.vm.save_parts75.take(){report_line!("SAVE75 layout roots files actors bulk objects tables sync us={dt:?} objects={next} bytes={end}");}
        if let Some([room,pages,states,rest,spawn,notice])=self.vm.snapshot84.take(){
            report_line!("SNAP84 room_us={room} pages_us={pages} states_us={states} meta_us={rest} dispatch_us={spawn} notice_us={notice} warm={}",self.vm.warm_writer_used84);
        }
        if let Some((slot,pre,write,total))=self.vm.save_time71.take(){
            report_line!("SAVE71 slot={slot} pre_us={pre} write_us={write} total_us={total}");
        }
        self.vm.vita_axes54(None);
        self.observe_scripts40(dt);
        if !errors.is_empty() {
            return Err(format!("Simulation errors: {errors:?}").into());
        }
        awards_catalog::sync(&mut self.vm,self.player);
        awards_view::pump(&mut self.vm.awards,self.campaign,&mut self.last_awards,false);
        if self.finish_if_ready(eligible){return Ok(None)}
        self.transfer_screen()?;
        jail210::ensure(self)?;
        if self.startup_map28 && self.vm.store.name(self.vm.state_name(self.player))=="PlayerWalking" {
            self.startup_map28=false;
        }
        let Some(text)=self.take_travel(before) else {return Ok(None)};
        if let Some(n)=TravelUrl::parse(&text).options.iter().find_map(|s|s.split_once('=').filter(|(k,_)|k.eq_ignore_ascii_case("load")).and_then(|(_,v)|v.parse::<i32>().ok())).filter(|v|(0..=21).contains(v)){
            self.reload46=Some(100+n);return Ok(None)
        }
        if save41::continue_url46(&text,&self.map)
            && (self.vm.store.name(self.vm.state_name(self.player)).eq_ignore_ascii_case("Dead")
                || self.vm.store.int_of(self.pawn,p2_vm::Prop::Health)<=0) {
            let last=info_state28(&self.vm).ok().map(|(i,_)|self.vm.store.int_of(i,"MostRecentGameSlot"))
                .filter(|n|(0..=21).contains(n) && pc510::path(self.root.parent().unwrap_or(&self.root),self.campaign,*n).is_file());
            self.reload46=Some(last.map_or(self.checkpoint46,|n|100+n));
            report_line!("Death continue: {text}, checkpoint={}",self.checkpoint46);
            return Ok(None)
        }
        // The movie maps play media before dispatching ACTION_SendPlayer.
        // Preserve the options (day/class/inventory) supplied by the outgoing script.
        if self.campaign!=3 || self.twp600 && self.loading_day().is_some_and(|d| d<=7) {
            let mut url=TravelUrl::parse(&text);
            if let Some(gs)=self.travel_state() {
                let key=map_name(&url.map);
                let friday=self.map=="homeatnight" && self.vm.store.int_of(gs,"CurrentDay")==4;
                let weekend=matches!(self.campaign,1|2)||self.twp600;
                if weekend && key.as_deref()==Some("moviepigeons") {
                    story30(3);
                    url.map="LowerParadise2".into();url.portal="Pad2".into();
                    if !url.options.iter().any(|o|o.eq_ignore_ascii_case("peer")) {url.options.push("peer".into());}
                    report_line!("Pigeons intermission: {text} -> {}",url.text());
                    return Ok(Some(url.text()))
                }
                if (self.campaign==2||self.twp600) && key.as_deref()==Some("movieintro") && self.loading_day()==Some(6) {
                    if story30(2)<0{return Ok(Some(text))}
                    // MovieIntro's ACTION_SendPlayer destination. Keep the pending
                    // day change, game class and travelling inventory intact.
                    url.map="Hospital".into();
                    report_line!("Weekend intermission: {text} -> {}",url.text());
                    return Ok(Some(url.text()))
                }
                if (friday && self.campaign==0 && key.as_deref()==Some("credits"))
                    || (weekend && !self.twp600 && matches!(key.as_deref(),Some("movieoutro"|"credits"))) {
                    if key.as_deref()==Some("movieoutro"){story30(4);}
                    story30(1);
                    let info=self.vm.level().and_then(|l|self.vm.store.object_of(l,p2_vm::Prop::Game)).ok_or("Missing finale GameInfo")?;
                    let clean=self.vm.awards.run_modes==0 && !self.vm.store.flag_of(gs,"bCheated");
                    report_line!("Final intermission: {text} -> EndOfGame");
                    if self.vm.store.object_of(info,"TheGameState").is_none(){
                        // Undo SendPlayerTo's inventory transfer before the native
                        // EndOfGame script initiates the final stats transfer.
                        self.vm.event(self.pawn,"DeleteInventory",[Value::Object(Some(gs))])?;
                        self.vm.store.set(info,"TheGameState",Value::Object(Some(gs)));
                    }
                    self.vm.event(info,"EndOfGame",[Value::Object(Some(self.player))])?;
                    awards_catalog::sync(&mut self.vm,self.player);
                    if self.finish_if_ready(clean){return Ok(None)}
                }
            }
        }
        Ok(Some(text))
    }

    fn classic_day53c(&self)->Option<i32>{
        if self.campaign!=0 || self.vm.awards.run_modes!=0 || !pre49::classic51(self.vm.loader()){return None}
        let state=self.travel_state()?;
        let st=&self.vm.store;
        if st.flag_of(state,"bCheated") || st.flag_of(state,"bActuallyCheated"){return None}
        Some(st.int_of(state,"CurrentDay"))
    }
    fn finish_if_ready(&mut self,eligible:bool)->bool {
        if self.finale.is_some(){return true}
        if !modes::completed(&self.vm){return false}
        let eligible=eligible && info_state28(&self.vm).is_ok_and(|(_,s)|self.vm.store.int_of(s,"StartDay")==0);
        // EndOfGame redirects to the shell, not a playable level. Read the
        // StatsScreen snapshot before any screen shutdown or travel.
        stats212::capture(&mut self.vm,self.player,true);
        if eligible && self.classic_day53c()==Some(4) {
            self.vm.awards.unlock("FridayComplete");
        }
        awards_view::pump(&mut self.vm.awards,self.campaign,&mut self.last_awards,true);
        let mut access=postgame::load(&self.root);
        if eligible && self.vm.awards.run_modes==0 {
            match postgame::finish(&self.root,self.campaign){
                Ok(extra)=>access|=extra,
                Err(e)=>{report_line!("Cannot save campaign completion: {e}");access=-1;}
            }
        }
        report_line!("Final stats campaign={} eligible={eligible} access={access}",self.campaign);
        stats212::set_access(access);
        self.finale=Some(if access<0{access}else{access|postgame::menu_access86(&self.root)});
        true
    }

    fn travel_state(&self)->Option<ObjectId> {
        let st=&self.vm.store;
        let mut gs=info_state28(&self.vm).ok().map(|(_,gs)|gs);
        // SendPlayerTo detaches TheGameState while moving inventory to the next map.
        if gs.is_none(){
            let mut item=st.object_of(self.pawn,p2_vm::Prop::Inventory);
            for _ in 0..256 {
                let Some(it)=item else {break};
                if !st.is_deleted(it)&&st.is_a(it,"GameState"){gs=Some(it);break;}
                item=st.object_of(it,p2_vm::Prop::Inventory);
            }
        }
        gs
    }
    fn loading_day(&self)->Option<i32> {
        let st=&self.vm.store;
        let gs=self.travel_state()?;
        let key=if st.flag_of(gs,"bChangeDayPostTravel"){"NextDay"}else{"CurrentDay"};
        let index=st.int_of(gs,key);
        if self.twp600{return (0..14).contains(&index).then_some(index+1)}
        (0..[5,2,7,7][self.campaign]).contains(&index).then_some(index+1)
    }
    fn sync_loading_day(&self) {
        let day=self.loading_day().unwrap_or(0);
        report_line!("Loading day campaign={} day={day}",self.campaign);
        #[cfg(target_os = "vita")]
        unsafe {scene::scene_day219(day);}
    }
    fn take_travel(&mut self, rendered_view: Camera) -> Option<String> {
        if self.post_load_frames==1 {audio::resume68(&mut self.vm);}
        let (camera,chant)=if self.map=="rwsblock" {
            self.rws415.update(&mut self.vm,self.pawn,self.player)
        }else{(None,None)};
        // The player can remain interpolating between chained SceneManagers.
        let cinematic = self.vm.scene76.is_some()
            || self.vm.matinee_handoff96(self.player)
            || self.vm.cinematics().is_some()
            || self.vm.store.flag_of(self.player,"bCinematicMode");
        audio::drain(&mut self.vm, self.pawn,self.map=="intro",self.post_load_frames>0,camera,chant,rendered_view,cinematic,&mut self.ambience68);
        let wet=self.wet62.get_mut();
        self.vm
            .take_commands(|_| true)
            .inspect(|c|if let HostCommand::Particle(command)=c{wet.push(*command);})
            .filter_map(|command| {
                if let HostCommand::Travel(url) = command {
                    Some(url)
                } else {
                    None
                }
            })
            .last()
    }

    fn travel(
        &mut self,
        text: &str,
        available: impl FnOnce(&str) -> bool,
        loading: impl FnOnce(&str),
    ) -> RunResult<TravelResult> {
        if let Some((elapsed,ok))=self.vm.finish_save78(true){
            report_line!("COMMIT78 slot=21 elapsed_us={elapsed} ok={ok}");
            if !ok{return Ok(TravelResult::Rejected("Autosave write failed".into()))}
        }
        let mut url = TravelUrl::parse(text);
        if url.map.is_empty() {
            url.map.clone_from(&self.map);
        }
        let Some(name) = map_name(&url.map) else {
            return Ok(TravelResult::Rejected("Invalid destination".into()));
        };
        if !available(&name) {
            return Ok(TravelResult::Rejected(format!("No scene for {name}")));
        }
        let departing53c=self.classic_day53c();
        pre49::hint(&name,true);
        self.sync_loading_day();
        if self.map=="intro" && name=="suburbs-3" {
            #[cfg(target_os="vita")]
            unsafe {
                let show518=std::time::Instant::now();
                scene::scene_monday33();
                report_line!("MONDAY518 errands_ms={}",show518.elapsed().as_millis());
            }
            report_line!("Monday: errand map before transfer");
        }
        loading(&name);
        let travel49=Instant::now();
        pre49::memory(c"travel_start");
        // Package IDs survive the transition, including those held by game state and inventory.
        save41::trim_maps(self);
        report_line!("CACHE48 before prepare {:?}",self.vm.animation_memory33());
        self.vm.drop_clips48();
        // These are reopenable source files. Drop their buffers before the
        // destination's package table and terrain metadata occupy the heap.
        let bytes600=self.vm.release_readers600();
        report_line!("READERS600 leaving={} cleared={bytes600}",self.map);
        view500::trim_transition59(self);
        boot31!(c"before map allocation");
        report_line!("MEM514 packages_before={} incoming={}",Loader::reserved58(),name);
        let mut next = self.vm.loader().clone();
        let package = match prepare_map(&mut next, &name) {
            Ok(package) => package,
            Err(error) => {
                report_line!("Travel preparation failed for {name}: {error}");
                return Ok(TravelResult::Rejected(format!("Cannot load {name}")));
            }
        };
        #[cfg(target_os="vita")]
        unsafe {scene::scene_progress33(19);}
        report_line!("TIMING49 travel {} -> {} prepare_us={}",self.map,name,travel49.elapsed().as_micros());
        pre49::memory(c"travel_prepared");
        report_line!("Travel {} -> {}", self.map, url.text());
        self.vm.player_input(&[], [0.0, 0.0])?;
        audio::reset();
        awards_catalog::sync(&mut self.vm,self.player);
        awards_view::pump(&mut self.vm.awards,self.campaign,&mut self.last_awards,true);
        pl_control30::prepare(self, &url);
        report_line!("CACHE33 leaving {:?}",self.vm.animation_memory33());
        boot31!(c"before leave");
        view500::release56(self);
        report_line!("RECLAIM600 side_bytes={} log_lines={} native_kinds={}",self.vm.side_bytes600(),self.vm.diagnostics.log.len(),self.vm.diagnostics.missing_natives.len());
        let (retired517,released517)=self.vm.leave_level517()?;
        self.departed518=true;
        report_line!("RELEASE517 old={} objects={} storage_bytes={}",self.map,retired517,released517);
        #[cfg(target_os="vita")]
        unsafe {scene::scene_progress33(28);scene::scene_depart42();}
        if let Some(old) = next.loaded_id(&self.map).filter(|id| *id != package) {
            next.sleep_map(old);
        }
        if let Some(old)=next.loaded_id("__pcslot59").filter(|id|next.package(*id).data.resident_len()>0){next.sleep_map(old);}
        self.vm.set_loader(ResidentLoader(Arc::new(next)));
        report_line!("Resident packages after leaving {}: {} bytes",self.map,package_bytes(self.vm.loader()));
        report_line!("CACHE33 released {:?}",self.vm.animation_memory33());
        boot31!(c"released pose cache");
        // Release temporary scene data before the next level's VM allocates actors.
        self.vm.loader().lend_scene58();
        if !pre49::room(112*1024*1024) {
            let code=self.vm.trim_code600();
            report_line!("TRIM600 map={name} code={code}");
        }
        pre49::memory(c"before_scene57");
        #[cfg(target_os="vita")]
        {
            unsafe extern "C"{fn scene_stage57(name:*const std::ffi::c_char)->i32;}
            let key=std::ffi::CString::new(name.as_str())?;
            let ok=stage_gate518(&name, ||unsafe{scene_stage57(key.as_ptr())},
                ||unsafe{scene::scene_retry42(key.as_ptr(),0,0)}==1);
            if !ok{return Ok(TravelResult::Rejected("Scene preparation cancelled".into()))}
        }
        #[cfg(not(target_os="vita"))]
        {
            if std::env::var_os("QA_REFUSE518").is_some() {
                let ready=stage_gate518(&name,||-3,||false);
                assert!(!ready);
                return Ok(TravelResult::Rejected("test before BeginPlay".into()));
            }
            source500::load(&self.root,self.campaign==3,&name)?;
        }
        pre49::memory(c"after_scene57");
        let class=if self.twp600{"PLGame.TWPGameInfo"}else{CAMPAIGNS27[self.campaign].1};
        (self.player, self.pawn) = enter(&mut self.vm, package, &url, false,class,0)?;
        season600(self);
        hospital219::prepare(&mut self.vm);
        apply_classic28(&mut self.vm,self.classic28)?;
        if !pre49::classic51(self.vm.loader()){attach_awards211(&mut self.vm,self.player,"travel");}
        self.startup_map28=false;
        self.vm.transition_hint45=None;
        self.departed518=false;
        self.map = name; self.rws415=Default::default();self.ambience68=None; self.watch40 = Default::default();
        events41::shop_day(self)?;
        self.post_load_frames=10;
        jail210::ensure(self)?;
        let view = self.camera()?;
        #[cfg(target_os="vita")]
        unsafe {scene::scene_progress33(42);}
        if let Some(key)=completed_day53c(departing53c,self.classic_day53c()){
            self.vm.awards.unlock(key);
            awards_view::pump(&mut self.vm.awards,self.campaign,&mut self.last_awards,true);
        }
        #[cfg(not(target_os="vita"))]
        view500::warm56(self);
        report_line!("TRAVEL513 map={} through_login_us={}",self.map,travel49.elapsed().as_micros());
        report_line!("Arrived {} at {:?}", self.map, view.position);
        Ok(TravelResult::Arrived(view))
    }
}

const CAMPAIGNS27: [(&str,&str);4]=[
    ("suburbs-3",DEFAULT_GAME),
    ("Hospital","GameTypes.AWGameSPFinal"),
    ("suburbs-3","GameTypes.AWPGameInfo"),
    ("PL-Highlands#PlayerStart","PLGame.PLGameInfo"),
];
fn owns_pawn58(s:&Session)->bool {
    let st=&s.vm.store;
    !st.is_deleted(s.player) && !st.is_deleted(s.pawn)
        && st.object_of(s.player,p2_vm::Prop::Pawn)==Some(s.pawn)
        && st.int_of(s.pawn,p2_vm::Prop::Health)>0
}
fn player_can_use_cheats29(s:&Session)->bool {
    owns_pawn58(s) && matches!(s.vm.store.name(s.vm.state_name(s.player)),"PlayerWalking"|"PlayerFlying")
}
fn pad_ready58(s:&Session)->bool {
    let st=&s.vm.store;
    owns_pawn58(s) && match st.name(s.vm.state_name(s.player)) {
        "PlayerWalking"|"PlayerFlying"|"PlayerSniping"=>true,
        "PlayerClimbing"=>st.object_of(s.pawn,p2_vm::Prop::OnLadder).is_some_and(|id|!st.is_deleted(id)&&st.is_a(id,"LadderVolume")),
        _=>false,
    }
}
fn setting27(name:&str)->i32 {
    #[cfg(target_os="vita")]
    unsafe {scene::scene_settings27(match name{"CAMPAIGN"=>0,"LEVEL"=>1,"LOAD"=>2,"FLAGS"=>5,"SELECTED"=>86,_=>3})}
    #[cfg(not(target_os="vita"))]
    {std::env::var(format!("P2_{name}27")).ok().and_then(|v|v.parse().ok()).unwrap_or(if name=="LEVEL"{5}else{0})}
}
fn slot_path27(game:&Path,campaign:usize,slot:i32)->std::path::PathBuf {
    game.join(format!("dev29-{campaign}-{slot}.sav"))
}
fn season600(session:&mut Session){
    let Ok((info,state))=info_state28(&session.vm) else{return};
    let st=&session.vm.store;
    let Some(level)=session.vm.level() else{return};
    report_line!("SEASON600 class={} state={} twp={} day={} date={}-{}-{} disabled={} saved={} spawner={}",
        st.name(st.object(info).class_name),st.name(st.object(state).class_name),session.twp600,st.int_of(state,"CurrentDay"),
        st.int_of(level,p2_vm::Prop::Year),st.int_of(level,p2_vm::Prop::Month),st.int_of(level,p2_vm::Prop::Day),
        st.flag_of(info,"bNoHolidays"),st.flag_of(state,"bNoHolidays"),st.object_of(info,"HolidaySpawner").is_some());
}
fn set_season600(session:&mut Session,disabled:bool){
    if let Ok((info,state))=info_state28(&session.vm){
        for object in [info,state] {session.vm.store.set(object,"bNoHolidays",Value::Bool(disabled));}
        season600(session);
    }
}
fn apply_options27(session:&mut Session,opts:i32) {
    session.vm.store.set(session.player,"bEnableSubtitles",Value::Bool(opts&32!=0));
    session.vm.store.set(session.player,"SubtitleLangIndex",Value::Int(if opts&64!=0{0}else{1}));
    if opts&32==0 {session.vm.sub63.clear();} else {
        let lang=if opts&64!=0{0}else{1};
        let sys=retail422::packages(&session.root,false);
        let mut path=sys.join("System/Subtitles.ini");
        if session.campaign==3 && sys.join("Paradise Lost/System/Subtitles.ini").is_file(){path=sys.join("Paradise Lost/System/Subtitles.ini")}
        let n=session.vm.retail63.load(&path,lang);
        report_line!("SUB63 rows={n} language={lang}");
    }
    if let Ok((info,_))=info_state28(&session.vm){
       session.vm.store.set(info,"bUseAutoSave",Value::Bool(opts&1!=0));
    }
    for (name,on) in [("bNeverSwitchOnPickup",opts&2==0),
                      ("bNeverSwitchItemOnPickup",opts&4==0),("bAutoSwitchOnEmpty",opts&8!=0)] {
        if name=="bNeverSwitchItemOnPickup" && pre49::classic51(session.vm.loader()) {continue}
        session.vm.store.set(session.player,name,Value::Bool(on));
    }
}
#[path="save-4.19.rs"] mod save41;
#[path="events-4.16.rs"] mod events41;
fn save27(session:&mut Session,slot:i32)->RunResult<()> {
    session.vm.finish_save78(true);
    use std::fs;
    let started413=Instant::now();
    if !(1..=4).contains(&slot)&&!(100..=121).contains(&slot){return Err("Bad save slot".into())}
    let state=session.vm.store.name(session.vm.state_name(session.player));
    if session.map=="intro" || state=="None" || state=="PlayerPrepSave" || state.eq_ignore_ascii_case("Dead")
        || session.vm.store.int_of(session.pawn,p2_vm::Prop::Health)<=0 || session.vm.store.object_of(session.player,p2_vm::Prop::Pawn)!=Some(session.pawn) {
        return Err("Cannot save while the intro controls the camera".into());
    }
    session.vm.player_input(&[],[0.0,0.0])?;
    save41::trim_maps(session);
    #[cfg(target_os="vita")]
    if unsafe{scene::heap_pressure48()}!=0 {session.vm.drop_clips48();}
    let n=if (100..=121).contains(&slot){slot-100}else if slot==4{21}else{slot-1};
    native511(session,n)?;
    session.checkpoint46=100+n;
    report_line!("USA511 stored Save{n}.usa in {} ms",started413.elapsed().as_millis());
    Ok(())
}
fn read_slot27(game:&Path,campaign:usize,slot:i32,backup:bool)->RunResult<p2_vm::SaveGame>{
    use std::fs;
    let mut path=slot_path27(game,campaign,slot);
    if backup {path.set_extension("bak");}
    if !fs::metadata(&path).is_ok_and(|f| f.len()>0 && f.len()<=12*1024*1024){
        return Err("Missing or invalid save size".into())
    }
    let mut save=p2_vm::SaveGame::decode(&fs::read(&path)?)?;
    save.options.retain(|v|!v.starts_with("VitaDay413="));
    report_line!("Restoring campaign {campaign}, slot {slot}, {} backup={backup}",save.map);
    Ok(save)
}
// Steam 5100 ShellMenuCW.SetDiff uses a mode number and a separate AI difficulty.
// A fresh game receives the same global config before BeginPlay creates the actors.

// xPatchManager declares config(xPatch), not config(System). Register it
// before map initialization. No built-in weapon list or edits to the client.
fn classic_settings91(system:&Path)->Option<Ini>{
    use std::io::Read;
    const SECTION:&str="Postal2Game.xPatchManager";
    const LIMIT:u64=128*1024;
    let mut bytes=Vec::new();
    std::fs::File::open(system.join("xPatch.ini")).ok()?.take(LIMIT+1).read_to_end(&mut bytes).ok()?;
    if bytes.len() as u64>LIMIT{return None}
    let src=Ini::from_bytes(&bytes);
    let mut out=Ini::default();
    let mut n=0;
    for key in ["bAlwaysOGWeapons","bClassicLoadScreens","bClassicHands","bClassicBoltons",
        "bNoAWWeapons","bNoAWWeaponsRG","bAllowExceptions","bAllowExceptionsRG",
        "bClassicAnimations","bClassicAnimationsRG","bClassicHUDIcons","bClassicHUDIconsRG",
        "bClassicZombies","bClassicZombiesRG","bClassicMelee","bClassicMeleeRG",
        "bClassicCars","bClassicCarsRG","bClassicDude","bClassicDudeRG"] {
        let Some(v)=src.get(SECTION,key) else { continue };
        let v=if v.eq_ignore_ascii_case("true") || v=="1" {"True"}
            else if v.eq_ignore_ascii_case("false") || v=="0" {"False"}
            else {continue};
        out.set(SECTION,key,v);
        n+=1;
    }
    let exceptions:Vec<_>=src.get_all(SECTION,"ClassicModeExceptionList").map(str::to_owned).collect();
    if !exceptions.is_empty(){out.set_all(SECTION,"ClassicModeExceptionList",&exceptions);}
    if n==0 && exceptions.is_empty(){return None}
    report_line!("CLASSIC91 xPatch keys={} exceptions={}",n,exceptions.len());
    Some(out)
}

fn configure28(config:&mut Ini, level:i32, classic:bool) {
    let ai=if level==15 {15} else {level.min(10)};
    for section in ["Engine.GameInfo","Postal2Game.P2GameInfo"] {
        config.set(section,"GameDifficulty",&ai.to_string());
    }
    config.set("Postal2Game.P2GameInfo","GameDifficultyNumber",&level.to_string());
    for (field,enabled) in [
        ("bLieberMode",level==0),("bHestonMode",matches!(level,10|13)),
        ("bInsaneoMode",matches!(level,11|14)),("bTheyHateMeMode",level>=12),
        ("bExpertMode",level>=13),("bVeteranMode",level==15),
        ("bMasochistMode",level==15),("bLudicrousMode",level==15),
        ("bCustomMode",false),("bMeeleMode",false),("bHardLieberMode",false),
        ("bNukeMode",false),("bNoEDWeapons",classic)
    ] {
        config.set("Postal2Game.P2GameInfo",field,if enabled {"True"} else {"False"});
    }
}
// Read the actual nested UE2 struct instead of assigning portraits to days.
// A transfer may have moved TheGameState off the pawn already. MapInit's
// gs remains valid until SendPlayer finishes.
fn groups66(vm:&mut GameVm, player:ObjectId, reveal:bool)->Option<String>{
    use p2_script::Type;
    let s=&vm.store;
    #[cfg(target_os="vita")]
    unsafe extern "C"{fn scene_group66(i:u32,key:*const std::ffi::c_char,x:f32,y:f32);}
    #[cfg(target_os="vita")]
    for i in 0..6{unsafe{scene_group66(i,c"".as_ptr(),0.,0.);}}
    let screen=s.object_of(player,"MyMapScreen")?;
    let gs=info_state28(vm).ok().map(|(_,gs)|gs).or_else(||s.object_of(screen,"gs"))?;
    let class=s.object(gs).class?;
    let ix=s.property_index(class,"CurrentHaters")?;
    let Type::Array(inner)=&s.class(class).layout.properties.get(ix)?.ty else{return None};
    let Type::Struct(layout)=inner.as_ref() else{return None};
    let field=|key:&str|layout.properties.iter().position(|f|f.name.eq_ignore_ascii_case(key));
    let (pic,sound,shown)=(field("PicTex")?,field("Comment")?,field("Revealed")?);
    let Value::Array(mut list)=s.property_at(gs,ix)? else{return None};
    let Value::Array(positions)=s.get(screen,"HaterPicPositions")? else{return None};
    let waiting=s.flag_of(gs,"bAddedNewHaters");
    let mut line=None;
    let mut changed=false;
    for (i,(entry,coord)) in list.iter_mut().zip(positions).take(6).enumerate(){
        let (Value::Struct(row),Value::Vector(pos))=(entry,coord)else{continue};
        let Some(Value::Name(key))=row.get(pic)else{continue};
        if *key==p2_vm::NameId::NONE{continue}
        let image=s.name(*key);
        let pending=matches!(row.get(shown),Some(Value::Byte(0)));
        if pending&&!reveal&&waiting{continue}
        // Old Vita saves can already have passed the original reveal event
        // without ever committing the byte. Reconstruct the display only.
        if pending&&reveal{
            if line.is_none()&&let Some(Value::Name(n))=row.get(sound)&&*n!=p2_vm::NameId::NONE{
                line=Some(s.name(*n).to_string());
            }
            row[shown]=Value::Byte(1);
            changed=true;
        }
        #[cfg(target_os="vita")]
        if let Ok(path)=std::ffi::CString::new(image){unsafe{scene_group66(i as u32,path.as_ptr(),pos.x,pos.y);}}
        report_line!("MAP66 group={i} pic={image} at={:.0},{:.0} reveal={reveal} pending={pending}",pos.x,pos.y);
    }
    if changed{
        vm.store.set(gs,"CurrentHaters",Value::Array(list));
        vm.store.set(gs,"bAddedNewHaters",Value::Bool(false));
    }
    line
}


fn info_state28(vm:&GameVm)->RunResult<(ObjectId,ObjectId)> {
    let info=vm.store.object_of(vm.level().ok_or("Missing level")?,"Game").ok_or("Missing GameInfo")?;
    let state=vm.store.object_of(info,"TheGameState").ok_or("Missing game state")?;
    Ok((info,state))
}

fn apply_classic28(vm:&mut GameVm,classic:bool)->RunResult<()> {
    let (info,state)=info_state28(vm)?;
        if vm.store.get(info,"bNoEDWeapons").is_none() {return Ok(())}
    // The static and instance forms of InClassicMode read different locations.
    let enabled=if classic {"True"} else {"False"};
    for class in ["P2GameInfo","P2GameInfoSingle"] {
        vm.set_command(&format!("Postal2Game.{class} bNoEDWeapons {enabled}"));
    }
    if !vm.store.set(info,"bNoEDWeapons",Value::Bool(classic))
        || !vm.store.set(state,"bNoEDWeapons",Value::Bool(classic)){
        return Err("Missing Classic setting".into());
    }
    Ok(())
}

fn start_flags28(vm:&mut GameVm,classic:bool,force_map:bool)->RunResult<()> {
    let (info,state)=info_state28(vm)?;
    apply_classic28(vm,classic)?;
    if vm.store.get(state,"bForceMap").is_some() && !vm.store.set(state,"bForceMap",Value::Bool(force_map)){
        return Err("Missing campaign settings".into());
    }
    vm.event(info,"SetupDifficultyOnce",[])?;
    Ok(())
}

fn attach_awards211(vm:&mut GameVm,player:ObjectId,source:&str){
    match awards_catalog::attach(vm,player) {
        Ok(result) => {
            let state=info_state28(vm).ok().map(|(_,state)|state);
            let cheated=state.is_some_and(|s|vm.store.flag_of(s,"bCheated"));
            let counters=state.map(|s|["CrackSmoked","CatnipSmoked"].map(|k|vm.store.int_of(s,k)));
            report_line!("AWARDS013 source={source} arrays_before={:?} arrays_after={:?} unlocked={} cheated={cheated} crack_catnip={counters:?}",
                result.arrays_before,result.arrays_after,result.unlocked);
        }
        Err(e) => { report_line!("Achievements cannot attach ({source}): {e}"); }
    }
}

// Only the immutable libraries cross this boundary. In particular, do not
// deserialize the next slot while the old VM, actor tables or audio are live.
#[derive(Default)]
struct Reload46 { next:Option<i32>, playing:bool, backup:bool }
fn run(game: &Path, loaded: &mut Option<(usize,usize)>) -> RunResult<()> {
    let mut slot=setting27("LOAD");
    let mut state=Reload46::default();
    loop {
        let result=run_session46(game,loaded,slot,&mut state);
        if let Err(error)=result {
            if state.playing || !(100..=121).contains(&slot){return Err(error)}
            report_line!("Restore slot {slot} backup={} failed: {error}",state.backup);
            if !state.backup {
                state.backup=true;
                continue;
            }
            return reload_error46(slot)
        }
        let Some(request)=state.next else{return Ok(())};
        report_line!("Previous session dropped, requested slot={request}");
        if !(100..=121).contains(&request){return reload_error46(request)}
        slot=request;
        state=Reload46::default();
        #[cfg(target_os="vita")]
        unsafe{scene::scene_reload46(slot)};
    }
}
fn reload_error46(slot:i32)->RunResult<()> {
    report_line!("No usable checkpoint in slot {slot}. Returning to menu.");
    #[cfg(target_os="vita")]
    { unsafe{scene::scene_reload_error46(slot)}; Ok(()) }
    #[cfg(not(target_os="vita"))]
    Err(format!("No usable checkpoint in slot {slot}").into())
}
#[inline(never)]
fn run_session46(game:&Path, loaded:&mut Option<(usize,usize)>,slot:i32,reload:&mut Reload46)->RunResult<()> {
    let start49=Instant::now();
    boot31!(c"session");
    pre49::memory(c"session");
    stats212::init();
    modes::init(game);
    #[cfg(target_os="vita")]
    let _=p2_vm::RTC600.set(time600);
    let campaign=setting27("CAMPAIGN") as usize;
    let &(start,class)=CAMPAIGNS27.get(campaign).ok_or("Unknown campaign")?;
    let twp600=campaign==3 && slot==0 && setting27("FLAGS")&8!=0;
    let class=if twp600{"PLGame.TWPGameInfo"}else{class};
    if campaign==3{pre49::decline_base()}
    let pc=if (100..=121).contains(&slot){
        Some(pc510::inspect(game.parent().ok_or("no game root")?,campaign,slot-100,reload.backup)?)
    }else{None};
    let save:Option<p2_vm::SaveGame>=None;
    let pl=campaign==3;
    let dir=retail422::packages(game,pl);
    if pl{text67::init(&retail422::packages(game,false),&dir)}else{text67::init(&dir,&dir)}
    if (matches!(campaign,1|2) && !retail422::packages(game,false).join("System/AWGame.u").is_file()) || (campaign==3 && !dir.join("System/PLGame.u").is_file()) {
        return Err("Expansion is not installed".into());
    }
    report_line!("DATA422 packages={} profile={}",dir.display(),game.display());
    let fresh86=slot==0;
    let selected86=if fresh86{setting27("SELECTED")}else{0};
    let count86=if twp600 {14} else {[5,2,7,7][campaign]};
    if !(0..count86).contains(&selected86){return Err("Invalid campaign starting day".into())}
    let skip86=fresh86 && setting27("FLAGS")&2!=0;
    let story600=fresh86 && ((campaign==1 && selected86==0 && !skip86) || ((campaign==2||twp600) && selected86==5));
    let enhanced=pc.is_none() && save.is_none() && setting27("FLAGS")&4!=0;
    let start=if twp600 {"suburbs-3"} else if pl && pc.is_none() && save.is_none() {"PL-Intro"} else {start};
    let mut initial_url=TravelUrl::parse(&format!("{start}?Game={class}"));
    if selected86>0 || (skip86 && pl && !twp600) {
        let target=if twp600 && selected86>=7 || pl && !twp600 {
            let idx=if twp600{selected86-7}else{selected86};
            ["PL-Highlands#PlayerStart","PL-Church","PL-Junkyard#Junkyardstart",
             "PL-ColemanCave","PL-ToraBora","PL-Hell_ent","pl-suburbs-3#ApocPad?peer"][idx as usize]
        }else if campaign==1 || selected86==6 {"VincesHouse"}
        else if selected86==5 {"Hospital"} else {"suburbs-3"};
        initial_url=TravelUrl::parse(&format!("{target}?Game={class}"));
    }
    // The retail Matinee and its audio triggers live in a separate map.
    // Never redirect restored sessions, DEV warps or the Skip Intro option.
    if pc.is_none() && save.is_none() && (matches!(campaign,0|2)||twp600) && selected86==0 && setting27("FLAGS")&2==0 {
        let files=retail422::packages(game,false).join("Maps/intro.fuk").is_file()
            ;
        #[cfg(target_os="vita")]
        let files=files && unsafe{scene::scene_available(c"intro".as_ptr())!=0};
        if files {
            initial_url.map="intro".into();
            report_line!("Monday: starting original intro.fuk");
        } else {
            report_line!("Monday: intro assets missing, starting suburbs-3");
        }
    }
    if pc.is_none() && save.is_none() && (!pl || twp600) && night79() && !initial_url.map.to_ascii_lowercase().starts_with("ngt-"){
        let alt=format!("ngt-{}",initial_url.map);
        let exists=retail422::packages(game,false).join("Maps").join(format!("{alt}.fuk")).is_file();
        #[cfg(target_os="vita")]
        let exists=exists && std::ffi::CString::new(alt.as_str()).is_ok_and(|n|unsafe{scene::scene_available(n.as_ptr())!=0});
        if exists{initial_url.map=alt;}
    }
    if enhanced{initial_url.options.push("Enhanced=1".into());}
    if let Some((_,map))=&pc{initial_url.map=map.clone();}
    let first=map_name(save.as_ref().map(|s|s.map.as_str()).unwrap_or(&initial_url.map)).ok_or("Bad starting level")?;
    report_line!("Campaign {campaign} / {class} / {first} / slot {slot}");
    pre49::hint(&first,true);
    report_line!("TIMING49 init slot={} map={} resolve_us={}",slot,first,start49.elapsed().as_micros());
    let libs49=Instant::now();
    // The engine owns the immutable libraries in process-wide OnceLocks.
    // A restart is a new VM in the same campaign, with the same game directory.
    if let Some((owner,rigs))=*loaded {
        if owner!=campaign {return Err("Changing campaign requires a new process".into());}
        report_line!("DEV reusing collision data, clips and {rigs} skeletons");
    }else{
        boot31!(c"collision");
        let count=p2_vm::install_usx500(&retail422::packages(game,false),pl)?;
        report_line!("USX500 packages={count}");
        let rigs=pre49::rigs(game)?;
        report_line!("Physics: {rigs} skeletons");
        pre49::clips414(game)?;
        *loaded=Some((campaign,rigs));
        #[cfg(target_os="vita")]
        unsafe{scene::scene_owner46(campaign as i32)};
    }
    #[cfg(target_os="vita")]
    unsafe {scene::scene_progress33(8)};
    report_line!("TIMING49 libraries_us={}",libs49.elapsed().as_micros());
    let weapons513=view500::Prefetch513::start(game);
    let sound49=Instant::now();
    boot31!(c"audio");
    let _audio = audio::open(game,pl);
    if story600 {story30(2);}
    let started = Instant::now();
    let system=dir.join("System");
    report_line!("TIMING49 audio_us={}",sound49.elapsed().as_micros());
    let (mut loader,warmed83)=pre49::consume83(game,&dir,pl)?;
    for library in pre49::motion51(&loader) {
        let id=loader.load(library)?;
        report_line!("Motion library {library}: {} exports",loader.package(id).package.exports.len());
    }
    // Script notifies may be imports from a different UKX, even if its model
    // is absent from the current level. Resolve those before caching sequences.
    let deps517=match warmed83{Some(n)=>n,None=>loader.load_imported(&["AnimNotify_Script"])?};
    report_line!("MOTION517 notify_packages={}",deps517);
    let retail51=pre49::classic51(&loader);
    let scripts=pre49::scripts(&loader,pl)?;
    report_line!("TIMING49 animation_index_us={}",started.elapsed().as_micros());
    let script49=Instant::now();
    #[cfg(target_os="vita")]
    unsafe {scene::scene_progress33(14)};
    boot31!(c"scripts");
    for name in scripts {loader.load(&name)?;}
    emitter421::install(&loader);
    // Switches are UnrealScript objects. Their compact property streams retain
    // references to the original material table without pinning the PC mipmaps.
    let mut switched40=0;
    for name in ["hospital-sw","JW_textures","PB_MaterialSW","Zo_Base","Zo_Skies"].into_iter()
        .chain(["PL_DaC","PL_Hart2","PL-IntroTex","PL-KamekTex","PL-MeshSkins","PL-RainyFoliage"].into_iter().filter(|_|pl))
    {
        if let Some(path)=loader.find(name)
            && (Loader::streamed_utx422(path) || std::fs::metadata(path)?.len() <= 512*1024) {
            check_package_room(&loader,name)?;
            let id=loader.load(name)?;
            let n=loader.package(id).data.resident_len();
            report_line!("MATERIAL422 {name} resident={n}");
            switched40+=1;
        }
    }
    report_line!("VM40 switch packages={switched40}");
    #[cfg(target_os="vita")]
    unsafe {scene::scene_progress33(24)};
    report_line!("TIMING49 scripts_us={}",script49.elapsed().as_micros());
    let map49=Instant::now();
    boot31!(c"map");
    let map=if let Some((path,_))=&pc{
        let id=loader.pc_slot59(path)?;
        load_heightmaps(&mut loader,id)?;
        report_line!("PC510 package {} map={first}",path.display());
        id
    }else{prepare_map(&mut loader,&first)?};
    report_line!("TIMING49 map_us={}",map49.elapsed().as_micros());
    pre49::memory(c"map_ready");
    let world49=Instant::now();
    loader.lend_scene58();
    // PL can have hundreds of dynamic actors at login. Finish the temporary
    // scene decode before materializing the scripted world and its physics.
    #[cfg(target_os="vita")]
    if pl && first.starts_with("pl-") {
        unsafe extern "C"{fn scene_stage57(name:*const std::ffi::c_char)->i32;}
        let key=std::ffi::CString::new(first.as_str())?;
        let ok=stage_gate518(&first,||unsafe{scene_stage57(key.as_ptr())},||unsafe{scene::scene_retry42(key.as_ptr(),0,0)}==1);
        if !ok{return Err("Scene preparation cancelled".into())}
        pre49::memory(c"prelogin600");
    }
    let mut vm=Vm::new(ResidentLoader(Arc::new(loader)));
    #[cfg(target_os="vita")]
    {vm.save_room78=Some(pre49::room);
     vm.autosave_allowed014=Some(||unsafe{scene::scene_settings27(4)&1!=0});
     vm.autosave65=Some(|label,queued|{
        unsafe extern "C"{fn scene_autosave65(text:*const std::ffi::c_char,queued:i32);}
        unsafe{scene_autosave65(label.as_ptr(),queued as i32);}
    });
    vm.room63=Some(|depth|{
        unsafe extern "C"{fn vm_room63(depth:u32)->i32;}
        unsafe{vm_room63(depth)!=0}
    });}
    let dir511=pc510::path(game.parent().ok_or("missing game root")?,campaign,0);
    if cfg!(target_os="vita")||std::env::var_os("QA_WRITE511").is_some(){
       vm.native_slots511(dir511.parent().ok_or("missing save directory")?.to_owned());
    }
    vm.set_bank_duration(audio::bank_duration);
    vm.set_packed_sound_size(audio::packed_size40);
    #[cfg(target_os="vita")]
    {
        unsafe extern "C" { fn sceKernelGetProcessTimeWide() -> u64; }
        // VitaSDK takes no arguments and returns a process-relative timestamp.
        // Slot restore, when present, replaces this stream with the saved one.
        vm.session_start44(unsafe { sceKernelGetProcessTimeWide() });
    }
    awards_view::link(&mut vm.awards,game);
    if let Some(s)=save.as_ref(){modes::restore(&mut vm,&s.options);}
    else if enhanced{modes::prepare_enhanced(&mut vm);}
    #[cfg(target_os="vita")]
    {
        let ms=save.as_ref().and_then(|s|s.options.iter().find_map(|v|v.strip_prefix("VitaTimer41=")?.parse::<u32>().ok())).unwrap_or(0);
        unsafe{scene::timer41_restore(ms)};
    }
    let mut config=read_config(&system, "Default.ini","Postal2.ini")?;
    let level=setting27("LEVEL").clamp(0,if pl{14}else{15});
    let flags=setting27("FLAGS");
    let classic=!pl && flags&1!=0;
    let force_map=(!pl||twp600) && flags&2!=0 && selected86==0;
    if pc.is_none() && save.is_none(){
        if retail51 {config.set("Postal2Game.P2GameInfo","GameDifficulty",&level.clamp(0,10).to_string());}
        else {configure28(&mut config,level,classic);}
    }
    // Direct cycling is an original game option. The PC radial UI expects
    // a separate menu interaction and a confirmation the pad never sends.
    config.set("Postal2Game.P2GameInfo","bUseWeaponSelector","False");
    config.set("Postal2Game.P2GameInfo","bUseInventorySelector","False");
    #[cfg(target_os="vita")]
    config.set("Postal2Game.P2GameInfoSingle","bUseAutoSave",if unsafe{scene::scene_settings27(4)}&1!=0{"True"}else{"False"});
    if pc.is_none() && save.is_none(){
        config.set("Postal2Game.P2GameInfoSingle","bNoHolidays",if flags&16!=0{"True"}else{"False"});
    }
    let extra79=overrides79();
    if extra79!=0 {
        let section="Postal2Game.P2GameInfoSingle";
        let mut keys:Vec<String>=config.get_all(section,"HolidayOverrides").map(str::to_owned).collect();
        for (i,key) in SEASONS79.iter().enumerate(){
            if extra79&(1<<i)!=0 && !keys.iter().any(|n|n.eq_ignore_ascii_case(key)){keys.push((*key).to_owned());}
        }
        config.set_all(section,"HolidayOverrides",&keys);
    }
    vm.add_config("System",config);
    if !pl && let Some(settings)=classic_settings91(&system) {
        vm.add_config("xPatch",settings);
    }
    let mut bindings=read_config(&system,"DefUser.ini","User.ini")?;
    // Use the PC actions, independent of which key (E, Enter, Joy9, Joy15)
    // is bound to them. Never send WantsToSkip or ConfirmButton with Use.
    for (pad,action) in [("VitaScene","Button bWantsToSkip"),("VitaActivate","InventoryActivate"),("VitaHolster","ToggleToHands")]{
        bindings.set("Engine.Input",pad,action);
    }
    vm.add_config("User",bindings);
    let award_source=if pc.is_some(){"usa"}else if save.is_some(){"vita-save"}else{"new"};
    let (player,pawn,classic28)=if pc.is_some(){
        let (p,b)=vm.restore_pc59(map)?;
        let (_,gs)=info_state28(&vm)?;
        report_line!("PC510 restored state={} pawn={} hp={} loc={:?} day={} weapon={:?}",vm.store.name(vm.state_name(p)),vm.store.object(b).path,vm.store.int_of(b,p2_vm::Prop::Health),vm.store.location(b),vm.store.int_of(gs,"CurrentDay"),vm.store.object_of(b,p2_vm::Prop::Weapon).map(|i|&vm.store.object(i).path));
        (p,b,vm.store.flag_of(gs,"bNoEDWeapons"))
    }else if let Some(save)=save {
        vm.restore(map,&save)?;
        drop(save);
        modes::before_login(&mut vm)?;
        vm.init_client()?;
        let (p,b)=vm.login("")?.ok_or("Cannot load player")?;
        let errors=vm.post_load_game();
        if !errors.is_empty(){return Err(format!("PostLoadGame: {errors:?}").into())}
        vm.options.player_physics=true;
        let (_,state)=info_state28(&vm)?;
        let saved_classic=vm.store.flag_of(state,"bNoEDWeapons");
        apply_classic28(&mut vm,saved_classic)?;
        (p,b.ok_or("Saved pawn missing")?,saved_classic)
    }else{
        let joined=enter(&mut vm,map,&initial_url,true,class,selected86)?;
        start_flags28(&mut vm,classic,force_map)?;
        if selected86>0 {
            let (_,gs86)=info_state28(&vm)?;
            let current=vm.store.int_of(gs86,"CurrentDay");
            let start=vm.store.int_of(gs86,"StartDay");
            let pending=vm.store.flag_of(gs86,"bStartDayPostTravel");
            let cheated=vm.store.flag_of(gs86,"bCheated");
            report_line!("DAY86 selected={selected86} current={current} start={start} pending={pending} cheated={cheated}");
            if current!=selected86 || start!=selected86 || pending{return Err("Campaign day did not initialize".into())}
        }
        awards_catalog::new_game(&mut vm);
        report_line!("New game difficulty={level}, classic={classic}, force_map={force_map}");
        (joined.0,joined.1,classic)
    };
    if slot!=0 {
        let n=vm.map_hints517(&first);
        report_line!("HINTS517 map={} localized={}", first,n);
    }
    hospital219::prepare(&mut vm);
    if enhanced{modes::enhanced(&mut vm,player)?;}
    if !retail51 {attach_awards211(&mut vm,player,award_source);
    if let Err(e)=awards_view::from_vm500(&vm,player){report_line!("AWARDS500 error: {e}");}}
    report_line!("Run modes: {}",modes::flags(&vm));
    report_line!("PAD54 native axes, retail={retail51}, walk_friction={:?}",vm.store.get(pawn,"WalkFriction"));
    let actual600=info_state28(&vm).ok().is_some_and(|(info,_)|vm.store.is_a(info,"TWPGameInfo"));
    if twp600 && !actual600{return Err("PLGame.TWPGameInfo did not initialize".into())}
    let mut session=Session {
        use_labels020: None,
        warm70:Default::default(),
        twp600:actual600,
        departed518:false,
        wet62:Default::default(),
        ambience68: None,
        rws415: Default::default(),
        checkpoint46:if (100..=121).contains(&slot){slot}else{0},
        recovered46:if reload.backup{slot}else{0},reload46:None,deferred_travel419:None,
        watch40:Default::default(),vm,last_awards:Instant::now(),map:first,screen_event:0,finale:None,post_load_frames:10,startup_map28:force_map && slot==0,classic28,player,pawn,campaign,root:game.to_owned()};
    report_line!(
        "Player joined in {:.2?}. Starting first tick.",
        started.elapsed()
    );
    let disabled600=if pc.is_some(){
        info_state28(&session.vm).is_ok_and(|(_,state)|session.vm.store.flag_of(state,"bNoHolidays"))
    }else{flags&16!=0};
    set_season600(&mut session,disabled600);
    if let Ok((info,gs))=info_state28(&session.vm){
        let st=&session.vm.store;
        let n=if let Some(Value::Array(a))=st.get(info,"HolidayOverrides"){a.len()}else{0};
        report_line!("CAL79 selected={extra79} overrides={n} night={} disabled={disabled600}",st.flag_of(gs,"bNightMode"));
    }
    #[cfg(target_os="vita")]
    unsafe{
        unsafe extern "C"{fn scene_start600(twp:i32,disabled:i32);}
        scene_start600(session.twp600 as i32,disabled600 as i32);
    }
    events41::shop_day(&mut session)?;
    session.sync_loading_day();
    #[cfg(target_os="vita")]
    unsafe {scene::scene_progress33(40)};
    report_line!("TIMING49 vm_login_us={}",world49.elapsed().as_micros());
    let tick49=Instant::now();
    boot31!(c"first tick");
    let initial = session.camera()?;
    if let Some(url) = session.step(initial, 0, initial.yaw, initial.pitch)? {
        return Err(format!("Unexpected travel during first tick: {url}").into());
    }
    let view = session.camera()?;
    report_line!(
        "First tick complete. View {:?}, yaw {:.3}, pitch {:.3}",
        view.position,
        view.yaw,
        view.pitch
    );
    report_line!("TIMING49 first_tick_us={} session_to_tick_us={}",tick49.elapsed().as_micros(),start49.elapsed().as_micros());
    pre49::memory(c"first_tick");
    #[cfg(not(target_os="vita"))]
    if std::env::var_os("P2_WARM49").is_some(){
        let gates=pre49::Gates::from_vm(&session.vm,&session.map);
        report_line!("PRE49 first candidate {:?}",gates.nearest(view.position));
    }
    #[cfg(not(target_os="vita"))]
    drop(weapons513);
    #[cfg(target_os="vita")]
    let _worker_guard513=weapons513;
    report_line!("CPU514 campaign={} source={}",campaign,session.map);
    report_line!("CACHE513 init_us={}",start49.elapsed().as_micros());
    reload.playing=true;
    #[cfg(not(target_os="vita"))]
    view500::warm56(&mut session);
    let result=play(&mut session, view);
    view500::release56(&mut session);
    // After leaving a world there is no valid player for awards or save hooks.
    if session.departed518 {reload.next=None; return result}
    reload.next=session.reload46;
    awards_catalog::sync(&mut session.vm,session.player);
    awards_view::pump(&mut session.vm.awards,session.campaign,&mut session.last_awards,true);
    result
}

fn story30(kind:i32)->i32{
    #[cfg(target_os="vita")]
    let status=unsafe{scene::scene_story30(kind)};
    #[cfg(not(target_os="vita"))]
    let status=-1;
    report_line!("Media request {kind}, player status={status}");
    status
}
#[path="extras-4.16.rs"] mod extras41;
#[path="effects-4.21.rs"] mod effects30;
#[path="radar-3.0.rs"] mod radar30;
#[cfg(target_os="vita")]
#[path="boss-8.2.rs"] mod boss73;
#[path="pl-control-3.0.rs"] mod pl_control30;
#[path = "actors-4.16.rs"]
mod actors;

#[cfg(target_os = "vita")]
mod scene {
    use std::ffi::c_char;

    unsafe extern "C" {
        pub fn scene_inventory(class_name:*const c_char, amount:i32, screen:i32);
        pub fn scene_story30(kind:i32)->i32;
        pub fn scene_boot() -> i32;
        pub fn scene_clock_mhz37(out: *mut i32);
        pub fn scene_clock_exit37();
        pub fn scene_modes212(access:i32,flags:i32);
        pub fn scene_finish212(access:i32);
        pub fn scene_return212()->i32;
        pub fn scene_mode_result212(ok:i32);
        pub fn scene_settings27(kind:i32) -> i32;
        pub fn scene_world_ready29();
        pub fn scene_cheats_busy29();
        pub fn scene_owner46(campaign:i32);
        pub fn scene_reload46(slot:i32);
        pub fn scene_reload_error46(slot:i32);
        pub fn scene_saved27(ok:i32);
        pub fn heap_pressure48()->i32;
        pub fn take_resume48()->i32;
        pub fn scene_save_notice41(code:i32);
        pub fn scene_frontend() -> i32;
        pub fn timer41_step(dt:f32);
        pub fn timer41_millis()->u32;
        pub fn timer41_restore(ms:u32);
        pub fn scene_available(map: *const c_char) -> i32;
        pub fn scene_day219(day:i32);
        pub fn scene_loading(map: *const c_char);
        pub fn scene_monday33();
        pub fn scene_begin_travel33(map:*const c_char);
        pub fn scene_progress33(value:i32);
        pub fn scene_init(map: *const c_char) -> i32;
        pub fn scene_retry42(map:*const c_char,recovery:i32,status:i32)->i32;
        pub fn scene_depart42();
        pub fn vend_set410(panel:*const super::vending410::Panel);
        pub fn scene_input(axes: *mut f32, touching_use: i32) -> u32;
        pub fn scene_draw(x: f32, y: f32, z: f32, yaw: f32, pitch: f32);
    }
}

#[cfg(target_os = "vita")]
#[cfg(target_os="vita")]
fn finalize_lamps77(s:&Session){
    use std::ffi::c_void;
    unsafe extern "C" fn zones(ctx:*const c_void,x:f32,y:f32,z:f32)->u32{
        let game=unsafe{&*(ctx as *const Session)};
        game.vm.zone_number([x,y,z].into()) as u32
    }
    unsafe extern "C"{
        fn lamp_data77(n:*mut u32)->*const f32;
        fn restrict_lamps77(m:*const u64,n:u32,game:*const c_void,zone:unsafe extern "C" fn(*const c_void,f32,f32,f32)->u32);
    }
    struct AmbientContext<'a> {
        session: &'a Session,
        palette: [std::cell::Cell<Option<u32>>;256],
    }
    unsafe extern "C" fn ambient(ctx:*const c_void,x:f32,y:f32,z:f32)->u32 {
        let context=unsafe{&*(ctx as *const AmbientContext<'_>)};
        let vm=&context.session.vm;
        let point=[x,y,z].into();
        let slot=&context.palette[usize::from(vm.zone_number(point))];
        if let Some(color)=slot.get(){return color}
        let st=&vm.store;
        let Some(zone)=vm.zone_at(point) else{slot.set(Some(0));return 0};
        let brightness=st.byte_of(zone,"AmbientBrightness");
        if brightness==0 {slot.set(Some(0));return 0}
        let hue=st.byte_of(zone,"AmbientHue");
        let saturation=st.byte_of(zone,"AmbientSaturation");
        let weight=(brightness as f32 * 1.4 / 255.).sqrt().min(1.);
        let rgb=crate::light_chroma016::light_chroma(hue,saturation)
            .map(|c|(255.*(1.-weight*(1.-c))).round() as u8);
        let color=u32::from_le_bytes([rgb[0],rgb[1],rgb[2],255]);
        slot.set(Some(color));
        color
    }
    unsafe extern "C" {
        fn scene_ambient0112(game:*const c_void,ambient:unsafe extern "C" fn(*const c_void,f32,f32,f32)->u32);
    }
    let context=AmbientContext{session:s,palette:std::array::from_fn(|_|std::cell::Cell::new(None))};
    unsafe{scene_ambient0112((&context as *const AmbientContext).cast(),ambient);}
    let started=std::time::Instant::now();
    let mut count=0;
    // The main thread owns the scene. The native pass never retains this borrow.
    let p=unsafe{lamp_data77(&mut count)};
    if p.is_null() || count==0 || count>1024{return}
    let lamps=unsafe{std::slice::from_raw_parts(p.cast::<[f32;7]>(),count as usize)};
    let masks=s.vm.lamp_masks77(lamps);
    if !masks.is_empty(){
        unsafe{restrict_lamps77(masks.as_ptr(),count,(s as *const Session).cast(),zones);}
    }
    report_line!("REACH77 map={} masks={} restricted={} us={}",s.map,masks.len(),masks.iter().filter(|&&m|m!=u64::MAX).count(),started.elapsed().as_micros());
}
#[cfg(not(target_os="vita"))]
fn finalize_lamps77(_: &Session){}
fn load_scene(name:&str,mut recovery:Option<&mut Session>)->RunResult<Option<bool>> {
    let scene49=Instant::now();
    let name=std::ffi::CString::new(name)?;
    let mut checkpoint=save41::SceneCheckpoint419::default();
    loop {
        if unsafe {scene::scene_init(name.as_ptr())}==0 {
            report_line!("TIMING49 scene {:?} read_draw_us={}",name,scene49.elapsed().as_micros());
            pre49::memory(c"scene_ready");
            return Ok(Some(checkpoint.status()>0));
        }
        report_line!("Scene {name:?} not ready. Retry will only rebuild the scene.");
        loop {
            let action=unsafe{scene::scene_retry42(name.as_ptr(),recovery.is_some() as i32,checkpoint.status())};
            match action {
                1=>break,
                2=>if let Some(s)=recovery.as_deref_mut(){
                    match checkpoint.save(s) {
                        Ok(true)=>report_line!("RECOVERY419 autosave committed for {name:?}"),
                        Ok(false)=>{},
                        Err(error)=>report_line!("RECOVERY419 autosave rejected for {name:?}: {error}"),
                    }
                },
                _=>return Ok(None),
            }
        }
    }
}
#[cfg(target_os = "vita")]
fn combat_prepare519(s:&mut Session) {
    if s.map.eq_ignore_ascii_case("intro") || !pre49::room(24*1024*1024){return}
    let start=Instant::now();
    let (assets,parts)=s.vm.warm_karma519(true);
    report_line!("READY519 map={} karma={} parts={} elapsed_us={}",s.map,assets,parts,start.elapsed().as_micros());
}
#[cfg(target_os = "vita")]
fn play(session: &mut Session, mut view: Camera) -> RunResult<()> {

    use std::ffi::CString;

    jail210::ensure(session)?;
    if !session.map.eq_ignore_ascii_case("intro"){session.warm70.prepare80(&mut session.vm);}
    boot31!(c"scene init");
    if load_scene(&session.map,None)?.is_none() {return Ok(());}
                    finalize_lamps77(session);

    combat_prepare519(session);
    view500::join513();
    view500::warm56(session);
    boot31!(c"scene ready");
    let mut gates49=pre49::Gates::from_vm(&session.vm,&session.map);
    let mut scanner = actors::ActorScanner::default();
    scanner.weather75=emitter421::atmosphere75(session);
    
    radar30::reset();
    let mut frame = 0u64;
    let mut simulation_us = 0u128;
    let mut step_dt_us = 0u128;
    let mut camera_us = 0u128;
    let mut snapshot_us = 0u128;
    let mut render_us = 0u128;
    let budget = std::time::Duration::from_secs_f32(FRAME_TARGET26);
    let mut due518:Option<Instant>=None;
    let tolerance518=std::time::Duration::from_micros(3300);
    report_line!("PACE518 target=60 drift_limit_us=2000");
    let mut previous:Option<Instant> = None;
    let mut step_us = 0u64;
    let mut clipped = 0u32;
    let mut times=[0u32;120];
    // Measure real intervals independently of clipped simulation dt and work time.
    // No extra clock reads or allocations in the per-frame path.
    let mut cadence39=[0u32;120];
    let mut intervals39=0usize;
    let mut interval_start=Instant::now();
    let mut longest_us=0u128;
    let mut active_frames=0u64;
    let mut stages42=[[0u64;2];4];
    let mut worst514=[0u64;7];
    let mut budget95=[0u32;5];
    let mut slow514=0u32;
    let mut arrival514:Option<Instant>=None;
    let mut first518=true;
    let mut active_opts=-1;
    let mut observed96=None;
    let mut press96=false;
    let mut vendor=vending410::Panel::default();

    let mut retry41=save41::Retry::default();
    unsafe{scene::scene_world_ready29()};
    loop {
        let started = Instant::now();
        let mut pad54=[0.0f32;4];
        unsafe{scene::scene_modes212(-1,modes::flags(&session.vm))};
        if frame == 0 { boot31!(c"first input"); }
        unsafe extern "C" {fn scene_context76(mode:u32);}
        let ctx96=session.context76();
        unsafe{scene_context76(session.platform_context96(ctx96))};
        if observed96!=session.vm.scene76 {
            observed96=session.vm.scene76;
            if let Some(id)=observed96 {
                let st=&session.vm.store;
                report_line!("SHOT96 frame={frame} scene={} tag={} skip={} ff={} length={:.3}",
                    st.object(id).path,st.name(st.name_of(id,"Tag")),st.flag_of(id,"bLetPlayerSkip") as u8,
                    st.flag_of(id,"bLetPlayerFastForward") as u8,st.float_of(id,"TotalSceneTime"));
            } else {
                report_line!("SHOT96 frame={frame} end context={ctx96}");
            }
        }
        let touching_use = i32::from(extras41::touching_use020(session, false).is_some());
        let input = unsafe { scene::scene_input(pad54.as_mut_ptr(), touching_use) };
        let modal=input&0x80000000!=0;
        let buttons=if modal {0}else{input};
        if press96!=(buttons & 8388608 != 0){
            press96=buttons & 8388608 != 0;
            report_line!("KEY96 frame={frame} down={} context={ctx96}",press96 as u8);
        }
        let action=if modal {(input&255) as i32}else{0};
        if unsafe{scene::take_resume48()}!=0 {
            session.vm.retry_clips48();
            previous=None;
        }
        if buttons & 1 != 0 {
            report_line!("Menu: exiting after {frame} ticks in {}", session.map);
            return Ok(());
        }
        let cmd=unsafe{scene::scene_settings27(10)};
        if cmd>0 && !player_can_use_cheats29(session){
            unsafe{scene::scene_cheats_busy29()};
        }else if cmd>0{
            let result=modes::enable_cheats(&mut session.vm,session.player)
                .and_then(|_|if cmd>1 {modes::cheat(&mut session.vm,session.player,cmd)}else{Ok(())});
            if let Err(ref e)=result{report_line!("Cheat {cmd} failed: {e}");}
            unsafe{scene::scene_mode_result212(result.is_ok() as i32)};
            previous=None;
        }
        let resume_slot=unsafe{scene::scene_settings27(7)};
        if (100..=121).contains(&resume_slot) {
            if setting27("LOAD")==resume_slot {
                session.reload46=Some(resume_slot);
                audio::reset();
                return Ok(());
            }
            unsafe{scene::scene_save_notice41(1)};
        }
        let opts=unsafe{scene::scene_settings27(4)};
        if active_opts!=opts {
            if active_opts>=0 && (active_opts^opts)&16!=0 {set_season600(session,opts&16!=0);}
            apply_options27(session,opts);active_opts=opts;
        }
        let slot=unsafe{scene::scene_settings27(3)};
        if slot>0 {
            let result=retry41.manual_save(session,slot);
            if let Err(e)=&result {report_line!("Save failed: {e}");}
            unsafe{scene::scene_saved27(result.is_ok() as i32)};
            previous=None;
        }
        let simulation_started = Instant::now();
        let resumed = simulation_started.duration_since(started).as_millis()>200 || previous.is_none();
        let interval39=previous.map(|t| simulation_started.duration_since(t));
        let elapsed = interval39.map(|d| d.as_secs_f32()).unwrap_or(FRAME_TARGET26);
        previous=Some(simulation_started);
        if resumed {
            intervals39=0;
            stages42=[[0;2];4];
            interval_start=simulation_started;active_frames=0;
            simulation_us=0;snapshot_us=0;render_us=0;longest_us=0;step_us=0;clipped=0;
            step_dt_us=0;camera_us=0;
        } else if let Some(duration)=interval39 {
            cadence39[intervals39]=duration.as_micros().min(u32::MAX as u128) as u32;
            intervals39+=1;
        }
        let dt=frame_step26(elapsed,resumed);
        if !resumed && elapsed>1.0/12.0 {clipped+=1;}
        step_us+=(dt*1e6) as u64;
        let travel=if retry41.pending(){
            // The outgoing script has already detached the travelling inventory.
            // Do not advance it, lose the URL or require another Touch event.
            retry41.poll(buttons)
        }else{
            let step_started = Instant::now();
            if modal || resumed || vendor.active!=0 {pad54=[0.;4];}
            let travel = session.step_pad54(view,buttons,pad54,dt)?;
            if travel.is_none() && (session.vm.paused() || vendor.active!=0) {
                let prior=vendor.active;
                let active=vending410::update(&mut session.vm,session.player,action,&mut vendor)?;
                if prior!=vendor.active || action!=0 {
                    unsafe {scene::vend_set410(&vendor)};
                    report_line!("VEND410 active={active} action={action} selected={} count={} money={} status={}",vendor.selected,vendor.count,vendor.money,vendor.status);
                }
            }
            if session.reload46.is_some(){audio::reset();return Ok(())}
            if travel.is_none() && !modal && vendor.active==0 && !resumed && elapsed<1.0{unsafe{scene::timer41_step(elapsed)}}
            step_dt_us += step_started.elapsed().as_micros();
            travel
        };
        if let Some(access)=session.finale{
            unsafe{scene::scene_finish212(access)};
            audio::reset();
            return Ok(());
        }
        if let Some(url)=travel {
            let available = |name: &str| {
                let name = CString::new(name).expect("validated map name");
                unsafe { scene::scene_available(name.as_ptr()) != 0 }
            };
            let loading = |name: &str| {
                let name = CString::new(name).expect("validated map name");
                unsafe { scene::scene_begin_travel33(name.as_ptr()); scene::scene_loading(name.as_ptr()) };
            };
            let transfer514=Instant::now();
            let source_map=session.map.clone();
            let result=session.travel(&url,available,loading)?;
            match result {
                TravelResult::Arrived(_) => {
                    arrival514=Some(transfer514);
                    session.sync_loading_day();
                    let map=session.map.clone();
                    let recovery=save41::recoverable_scene419(&source_map,&map,false);
                    session.warm70=Default::default();
                    if !map.eq_ignore_ascii_case("intro"){session.warm70.prepare80(&mut session.vm);}
                    let Some(saved)=load_scene(&map,recovery.then_some(&mut *session))? else{return Ok(())};
                    finalize_lamps77(session);
                    combat_prepare519(session);
                    view500::warm56(session);
                    vendor=Default::default();
                    retry41=Default::default();
                    active_opts=-1;let _=saved;
                    session.screen_event=0;
                    unsafe{scene::scene_world_ready29()};
                    gates49=pre49::Gates::from_vm(&session.vm,&session.map);
                    scanner = actors::ActorScanner::default();
                    scanner.weather75=emitter421::atmosphere75(session);
                    
                    radar30::reset();
                    view = session.camera()?;
                    previous=None;
                    interval_start=Instant::now();active_frames=0;
                    continue;
                }
                TravelResult::Rejected(reason) => {
                    if session.departed518 {
                        report_line!("STAGE518 returned to menu before BeginPlay");
                        return Ok(());
                    }
                    unsafe {scene::scene_progress33(0);}
                    previous=None;
                    report_line!("Travel rejected: {reason}");
                    retry41.reject(url,buttons);
                    unsafe {scene::scene_save_notice41(2)};
                }
            }
        } else {
            let camera_started = Instant::now();
            view = session.camera()?;
            camera_us += camera_started.elapsed().as_micros();
        }
        unsafe{scene_context76(session.platform_context96(session.context76()))};
        let snapshot_started = Instant::now();
        simulation_us += snapshot_started
            .duration_since(simulation_started)
            .as_micros();
        if frame == 0 { boot31!(c"first snapshot"); }
        scanner.external41=view.external;
        scanner.set_view42(view,&session.vm,session.player);
        let mut snapshot = scanner.snapshot(&session.vm, session.player, session.pawn, view.position);
        boss73::update(&mut session.vm,session.player,session.pawn);
        radar30::update(&mut session.vm,session.player,session.pawn,view.position,view.yaw);
        let effects_start42=Instant::now();
        let fx=effects30::collect(session,view,&scanner,&snapshot);
        let pose_start42=Instant::now();
        scanner.animate31(&mut session.vm,&mut snapshot,&actors::PoseView31::new(view,fx.zoom,fx.roll));
        fx.send();
        unsafe extern "C"{fn visibility_start80(x:f32,y:f32,z:f32,yaw:f32,pitch:f32);}
        unsafe{visibility_start80(view.position[0],view.position[1],view.position[2],view.yaw,view.pitch);}
        let render_started = Instant::now();
        for (i,duration) in [effects_start42.duration_since(snapshot_started),pose_start42.duration_since(effects_start42),render_started.duration_since(pose_start42)].into_iter().enumerate(){
            let us=duration.as_micros() as u64;
            stages42[i][0]+=us;stages42[i][1]=stages42[i][1].max(us);
        }
        snapshot_us += render_started.duration_since(snapshot_started).as_micros();
        let (name,amount)=session.selected();
        let name=CString::new(name).unwrap_or_default();
        unsafe {scene::scene_inventory(name.as_ptr(),amount,std::mem::take(&mut session.screen_event))};
        extras41::Status::present(session);
        snapshot.present();
        let hands514=Instant::now();
        if fx.hide==0 {view500::sync55(session,&view);}
        let draw514=Instant::now();
        let [x, y, z] = view.position;
        if frame == 0 { boot31!(c"first draw"); }
        unsafe { scene::scene_draw(x, y, z, view.yaw, view.pitch) };
        if frame == 0 { boot31!(c"first draw returned"); }
        snapshot.mark_visible_npcs(&mut session.vm, actors::Snapshot::scene_visible_mask())?;
        scanner.recycle41(snapshot);
        let render42=render_started.elapsed().as_micros();
        stages42[3][0]+=render42 as u64;stages42[3][1]=stages42[3][1].max(render42 as u64);
        render_us += render42;
        frame += 1;
        let cost=simulation_started.elapsed().as_micros();

        if resumed {worst514=[0;7];slow514=0;budget95=[0;5];}
        // Count over-budget intervals in the original order, before sorting.
        if !resumed && elapsed > 0.020 {
            budget95[0]+=1;
            budget95[1]+=1;
            budget95[2]=budget95[2].max(budget95[1]);
        } else { budget95[1]=0; }
        if cost>20000 {budget95[3]+=1;}
        if (buttons & 0x80)!=0 {budget95[4]+=1;}
        if cost>=100000 {slow514+=1;}
        if cost as u64>worst514[0] {
            worst514=[cost as u64,snapshot_started.duration_since(simulation_started).as_micros() as u64,
                render_started.duration_since(snapshot_started).as_micros() as u64,
                hands514.duration_since(render_started).as_micros() as u64,
                draw514.duration_since(hands514).as_micros() as u64,
                draw514.elapsed().as_micros() as u64,buttons as u64];
        }
        if first518 {
            first518=false;
            unsafe extern "C"{fn report_first518();}
            unsafe{report_first518();}
        }
        if let Some(t)=arrival514.take(){
            report_line!("ARRIVAL514 map={} first_draw_ms={}",session.map,t.elapsed().as_millis());
        }
        times[active_frames as usize]=cost.min(u32::MAX as u128) as u32;
        active_frames+=1;
        longest_us=longest_us.max(cost);
        if active_frames == 120 {
            worst514=[0;7];slow514=0;budget95=[0;5];
            stages42=[[0;2];4];
            step_us=0;clipped=0;intervals39=0;
            active_frames=0;longest_us=0;interval_start=Instant::now();
            step_dt_us=0;camera_us=0;
            simulation_us = 0;
            snapshot_us = 0;
            render_us = 0;
        }
        if frame%48==0{
            let spare=started.elapsed().as_micros()<11000;
            pre49::maintenance(&mut session.vm,&gates49,view.position,spare);
        }
        // A sleep returning slightly late must not move every subsequent
        // deadline. Never catch up a slow frame, resume or loading screen.
        let anchor518=due518.filter(|t|started.saturating_duration_since(*t)<=tolerance518&&*t<=started).unwrap_or(started);
        let deadline518=anchor518+budget;
        if frame>4 && session.map!="intro" {
            session.warm70.advance(&mut session.vm,deadline518);
        }
        let now518=Instant::now();
        if let Some(remaining)=deadline518.checked_duration_since(now518){
            std::thread::sleep(remaining);
            due518=Some(deadline518);
        }else{
            due518=(now518.duration_since(deadline518)<=tolerance518).then_some(deadline518);
        }
    }
}

#[cfg(not(target_os = "vita"))]
fn object_property(vm: &GameVm, object: ObjectId, property: &str) -> Option<ObjectId> {
    match vm.store.get(object, property) {
        Some(Value::Object(value)) => value,
        _ => None,
    }
}

#[cfg(not(target_os = "vita"))]
fn game_state(vm: &GameVm) -> Option<ObjectId> {
    let game = object_property(vm, vm.level()?, "Game")?;
    object_property(vm, game, "TheGameState")
}

#[cfg(not(target_os = "vita"))]
fn inventory(vm: &GameVm, pawn: ObjectId) -> Vec<String> {
    let mut classes = Vec::new();
    let mut seen = Vec::new();
    let mut next = object_property(vm, pawn, "Inventory");
    while let Some(item) = next.filter(|item| !seen.contains(item)) {
        seen.push(item);
        classes.push(vm.store.name(vm.store.object(item).class_name).to_owned());
        next = object_property(vm, item, "Inventory");
    }
    classes.sort_unstable();
    classes
}

#[cfg(not(target_os = "vita"))]
fn gameplay_tasks(gameplay: &actors::SceneGameplay) -> Vec<(u32, String)> {
    gameplay
        .errands
        .iter()
        .take(gameplay.errand_count as usize)
        .map(|row| {
            let title: Vec<_> = row
                .title
                .iter()
                .map(|&ch| ch as u8)
                .take_while(|&ch| ch != 0)
                .collect();
            (row.status, String::from_utf8_lossy(&title).into_owned())
        })
        .collect()
}

#[cfg(not(target_os = "vita"))]
fn money_item(vm: &GameVm, pawn: ObjectId) -> Option<ObjectId> {
    let mut seen = Vec::new();
    let mut next = object_property(vm, pawn, "Inventory");
    while let Some(item) = next.filter(|item| !seen.contains(item)) {
        if vm.store.name(vm.store.object(item).class_name) == "MoneyInv" {
            return Some(item);
        }
        seen.push(item);
        next = object_property(vm, item, "Inventory");
    }
    None
}
#[cfg(not(target_os = "vita"))]
fn trigger_travel(
    session: &mut Session,
    destination: &str,
    preferred_portal: Option<&str>,
) -> RunResult<String> {
    let mut matches: Vec<_> = session
        .vm
        .actors()
        .filter(|&actor| !session.vm.store.is_deleted(actor))
        .filter_map(|actor| match session.vm.store.get(actor, "URL") {
            Some(Value::Str(url))
                if map_name(&TravelUrl::parse(&url).map).as_deref() == Some(destination) =>
            {
                Some((actor, url))
            }
            _ => None,
        })
        .collect();
    if let Some(portal) = preferred_portal {
        matches.sort_by_key(|(_, url)| !TravelUrl::parse(url).portal.eq_ignore_ascii_case(portal));
    }
    for (actor, url) in matches {
        report_line!("Trigger {} => {url}", session.vm.store.object(actor).path);
        session
            .vm
            .event(actor, "Touch", [Value::Object(Some(session.pawn))])?;
        let view = session.camera()?;
        if let Some(url) = session.take_travel(view) {
            return Ok(url);
        }
        if let Some(url) = session.step(view, 0, view.yaw, view.pitch)? {
            return Ok(url);
        }
    }
    Err(format!(
        "No VM transition from {} to {destination} after touching matching triggers",
        session.map
    )
    .into())
}

#[cfg(not(target_os = "vita"))]
fn play(session: &mut Session, mut view: Camera) -> RunResult<()> {
    if std::env::var_os("P2_SCAN73").is_some(){
        let s=session;let st=&s.vm.store;
        for a in s.vm.actors(){
            if st.is_deleted(a){continue}
            let tag=st.name(st.name_of(a,p2_vm::Prop::Tag));
            if st.is_a(a,p2_vm::Kind::Pawn) && (st.int_of(a,p2_vm::Prop::Health)>=200 || st.is_a(a,"PLBossPawn") || st.is_a(a,"AWCowBossPawn")){
                println!("ENEMY73 {} tag={} hp={} loc={:?} hidden={} state={}",st.object(a).path,tag,st.int_of(a,p2_vm::Prop::Health),st.location(a),st.flag_of(a,p2_vm::Prop::bHidden),st.name(s.vm.state_name(a)));
            }
            if let Some(Value::Array(arr))=st.get(a,"Actions"){
                for (i,x) in arr.iter().enumerate(){
                    if let Value::Object(Some(o))=x && st.is_a(*o,"ACTION_EnemyHealth"){
                        let o=*o;
                        println!("ACTION73 {} tag={} i={i} target={} bar={} text={:?} icon={:?} pct={}",st.object(a).path,tag,st.name(st.name_of(o,"EnemyTag")),st.flag_of(o,"bHealthBar"),st.get(o,"HealthBarText"),st.object_of(o,"HudPawnIcon").map(|m|&*st.object(m).path),st.flag_of(o,"bPercentageDisplay"));
                    }
                }
            }
        }
        println!("END73 {} {:?}",s.map,st.location(s.pawn));return Ok(());
    }
    if std::env::var_os("P2_TEST_HUD42").is_some(){return extras41::check(session);}

    if std::env::var_os("QA_PC510").is_some(){
        let start=session.vm.store.location(session.pawn);
        let ticks=std::env::var("QA_TICKS510").ok().and_then(|v|v.parse::<usize>().ok()).unwrap_or(600);
        for i in 0..ticks{
            if let Some(url)=session.step_pad54(view,if i==150{4096}else{0},if (60..90).contains(&i){[0.6,0.,0.,0.]}else{[0.;4]},1./30.)?{return Err(format!("PC travel {url}").into())}
            view=session.camera()?;
        }
        let (_,gs)=info_state28(&session.vm)?;
        let st=&session.vm.store;
        println!("PC510 tick={ticks} state={} hp={} day={} position={:?} initial={start:?} weapon={:?}",st.name(session.vm.state_name(session.player)),st.int_of(session.pawn,p2_vm::Prop::Health),st.int_of(gs,"CurrentDay"),st.location(session.pawn),st.object_of(session.pawn,p2_vm::Prop::Weapon).map(|i|&st.object(i).path));
        assert!(pad_ready58(session)&&view.position.iter().all(|n|n.is_finite()));
        if std::env::var_os("QA_SHOP513").is_some(){
            let dest="suburbs-1?peer";
            assert!(matches!(session.travel(dest,|n|n=="suburbs-1",|_|{})?,TravelResult::Arrived(_)));
            assert_eq!(session.map,"suburbs-1");
            let mut arrived=session.camera()?;
            for _ in 0..180 {
                if let Some(next)=session.step_pad54(arrived,0,[0.;4],1./30.)?{return Err(format!("Unexpected onward travel {next}").into())}
                arrived=session.camera()?;
            }
            report_line!("SHOP514 after=180 state={} map={}",session.vm.store.name(session.vm.state_name(session.player)),session.map);
        }
        if let Ok(route)=std::env::var("QA_ROUTE517"){
            for url in route.split(',').filter(|s|!s.is_empty()){
                if std::env::var_os("QA_REFUSE518").is_some(){
                    assert!(matches!(session.travel(url,|_|true,|_|{})?,TravelResult::Rejected(_)));
                    assert!(session.departed518);
                    let mut attempts=0;
                    assert!(stage_gate518("retry",||{attempts+=1;if attempts==1{-3}else{0}},||true));
                    assert_eq!(attempts,2);
                    report_line!("PASS518 pre-Enter rejection and retry");
                    return Ok(())
                }
                let wanted=url.split(['?','#']).next().unwrap().to_ascii_lowercase();
                assert!(matches!(session.travel(url,|n|n.eq_ignore_ascii_case(&wanted),|_|{})?,TravelResult::Arrived(_)));
                assert_eq!(session.map,wanted);
                let mut arrived=session.camera()?;
                for _ in 0..90 {
                    if let Some(next)=session.step_pad54(arrived,0,[0.;4],1./30.)?{return Err(format!("Unexpected onward travel {next}").into())}
                    arrived=session.camera()?;
                }
                report_line!("ROUTE517 after=90 state={} map={} hp={} actors={} ids={}",session.vm.store.name(session.vm.state_name(session.player)),session.map,session.vm.store.int_of(session.pawn,p2_vm::Prop::Health),session.vm.actors().count(),session.vm.object_ids().count());
            }
        }
        if std::env::var_os("QA_NPC517").is_some(){
            let mut scanner=actors::ActorScanner::default();
            let cam=session.camera()?;
            let snap=scanner.snapshot(&session.vm,session.player,session.pawn,cam.position);
            let candidates:Vec<_>=scanner.selected30().zip(&snap.actors).filter_map(|(id,a)|{
                let st=&session.vm.store;
                (a.kind==1 && st.is_a(id,p2_vm::Kind::PersonPawn) && st.int_of(id,p2_vm::Prop::Health)>0 && st.object_of(id,p2_vm::Prop::MyHead).is_some()).then_some(id)
            }).collect();
            let actor=candidates[0];
            let head=session.vm.store.object_of(actor,p2_vm::Prop::MyHead).unwrap();
            let control=session.vm.store.object_of(actor,p2_vm::Prop::Controller);
            report_line!("NPC517 {} loc={:?} near={} control={:?}",session.vm.store.object(actor).path,session.vm.store.location(actor),candidates.len(),control.map(|c|session.vm.store.name(session.vm.state_name(c))));
            session.vm.event(actor,"StartPuking",[p2_vm::Value::Int(1)])?;
            let mut counts=[0usize;4];
            for i in 0..315{
                let mut cam=session.camera()?;
                cam.position=session.vm.store.location(actor).into();
                cam.position[0]-=100.;
                let snap=scanner.snapshot(&session.vm,session.player,session.pawn,cam.position);
                let fx=effects30::collect(session,cam,&scanner,&snap);
                let st=&session.vm.store;
                let active=st.object_of(head,p2_vm::Prop::PukeStream).filter(|p|!st.is_deleted(*p));
                let feed=fx.sources.iter().find(|src|src.flags&2048!=0);
                let drop=fx.sources.iter().find(|src|src.flags&64!=0);
                let fallback=fx.sources.iter().find(|src|src.flags&2!=0);
                counts[0]+=active.is_some() as usize;
                counts[1]+=feed.is_some() as usize;
                counts[2]+=drop.is_some() as usize;
                counts[3]+=fallback.is_some() as usize;
                if i%10==0{
                    let sequence=session.vm.anim_channel(actor,0).map(|(c,_)|(st.name(c.sequence).to_string(),c.frame,c.has_notifies,c.notify_disabled));
                    let loc=st.location(head); if i%60==0 { report_line!("GAIT517 motion={:?} walk={} speed={:?}",(4..8).filter_map(|ch|session.vm.anim_channel(actor,ch).map(|(c,_)|(st.name(c.sequence),c.rate,c.frame,c.blend_alpha))).collect::<Vec<_>>(),st.flag_of(actor,p2_vm::Prop::bIsWalking),st.vector(actor,p2_vm::Prop::Velocity)); }
                    let stream=active.map(|p|(st.location(p),st.vector(p,"LastHitPos")));
                    let pose=session.vm.render_frames30(actor);
                    report_line!("VOMIT517 i={i} seq={sequence:?} head={loc:?} stream={stream:?} render={:?} bones={}",feed.map(|f|(f.position,f.hit)),pose.as_ref().map_or(0,|p|p.len()));
                }
                let view=session.camera()?;
                session.step_pad54(view,0,[0.;4],1./30.)?;
            }
            report_line!("NPC517 counts={counts:?}");
        }



        if std::env::var_os("QA_LABEL517").is_some(){
            let mut labels=[[0u8;224];22]; let mut dates=[[0u8;40];22]; let mut days=[0u8;22];
            let base=std::ffi::CString::new(session.root.parent().unwrap().to_string_lossy().as_bytes())?;
            unsafe{pc510::pc_labels511(base.as_ptr(),0,labels[0].as_mut_ptr(),days.as_mut_ptr(),dates[0].as_mut_ptr());}
            for n in 0..22{
                let s=|v:&[u8]|String::from_utf8_lossy(&v[..v.iter().position(|&b|b==0).unwrap()]).to_string();
                report_line!("LABEL517 {n} {} | {}",s(&labels[n]),s(&dates[n]));
            }
        }
        if std::env::var_os("QA_HINT517").is_some(){
            for id in session.vm.actors().filter(|id|session.vm.store.is_a(*id,"TriggeredHint")){
                report_line!("TEXT517 {} {:?}",session.vm.store.object(id).path,session.vm.store.get(id,"HintText"));
            }
        }
        if let Ok(n)=std::env::var("QA_WRITE511"){
            let n=n.parse::<i32>()?;
            if let Ok(x)=std::env::var("QA_HP511"){session.vm.store.set(session.pawn,"Health",Value::Int(x.parse()?));}
            save27(session,100+n)?;
        }
        return Ok(())
    }
    if let Ok(expect)=std::env::var("P2_MONDAY32") {
        let with_intro=expect=="1";
        assert_eq!(session.map,if with_intro{"intro"}else{"suburbs-3"});
        if with_intro {
            assert!(save27(session,1).is_err());
            let mut last=String::new();
            let mut count=0;
            let mut moving=0;
            let mut travelled=false;
            for step in 0..11000 {
                let t=session.step_dt(view,0,view.yaw,view.pitch,1./30.)?;
                if let Some(text)=t {
                    assert!(text.to_ascii_lowercase().starts_with("suburbs-3"));
                    match session.travel(&text,|n|n=="suburbs-3",|_|{})? {
                        TravelResult::Arrived(v)=>{view=v;travelled=true;break;}
                        TravelResult::Rejected(reason)=>return Err(reason.into()),
                    }
                }
                let previous=view.position;
                view=session.camera()?;
                if previous!=view.position {moving+=1;}
                if step%30==0 {
                    let st=&session.vm.store;
                    let current=session.vm.actors().find(|&a|st.is_a(a,p2_vm::Kind::SceneManager)&&st.flag_of(a,p2_vm::Prop::bIsRunning))
                        .map(|a|st.name(st.name_of(a,p2_vm::Prop::Tag)).to_string()).unwrap_or_default();
                    if !current.is_empty() && current!=last {count+=1; last=current.clone();}
                    println!("MONDAY32 t={} scene={} pos={:?} ext={}",step/30,current,view.position,view.external);
                }
            }
            assert!(travelled && count>=5 && moving>1500,"scenes={count} movement={moving} travel={travelled}");
            println!("MONDAY32 unique_segments={count} moving_frames={moving}");
        }
        for _ in 0..600 {
            assert!(session.step(view,0,view.yaw,view.pitch)?.is_none());
            view=session.camera()?;
        }
        println!("MONDAY32 ready={} state={} map={} pos={:?}",player_can_use_cheats29(session),session.vm.store.name(session.vm.state_name(session.player)),session.map,view.position);
        assert!(player_can_use_cheats29(session) && session.map=="suburbs-3");
        let snap=actors::ActorScanner::default().snapshot(&session.vm,session.player,session.pawn,view.position);
        let tasks=gameplay_tasks(&snap.gameplay);
        println!("MONDAY51 Health={} Day={} Tasks={:?}",session.vm.store.int_of(session.pawn,p2_vm::Prop::Health),snap.gameplay.day,tasks);
        assert!(snap.gameplay.day==0 && tasks.iter().filter(|(s,_)|*s==1).count()>=3);
        if std::env::var_os("P2_MONDAY_SAVE32").is_some(){save27(session,1)?;}
        if std::env::var_os("P2_CHAIN33").is_none(){return Ok(());}
    }

    if std::env::var_os("P2_SMOKE27").is_some(){
        let mut scanner=actors::ActorScanner::default();
        for n in 0..120 {
            if let Some(t)=session.step(view,0,view.yaw,view.pitch)? {return Err(format!("Unexpected travel {t}").into());}
            view=session.camera()?;
            let s=scanner.snapshot(&session.vm,session.player,session.pawn,view.position);
            if n==119 {report_line!("STATE {} day={} health={} tasks={:?}",session.map,s.gameplay.day,s.gameplay.health,gameplay_tasks(&s.gameplay));}
        }
        for cfg in [7,8]{
            apply_options27(session,cfg);
            for (field,expect) in [("bNeverSwitchOnPickup",cfg&2==0),("bNeverSwitchItemOnPickup",cfg&4==0),("bAutoSwitchOnEmpty",cfg&8!=0)]{
                if field=="bNeverSwitchItemOnPickup" && pre49::classic51(session.vm.loader()){
                    assert!(session.vm.store.get(session.player,field).is_none());
                    continue;
                }
                if session.vm.store.get(session.player,field)!=Some(Value::Bool(expect)){
                    return Err(format!("Bad preference for {field}").into())
                }
            }
        }
        report_line!("PASS player preference flags");
        if std::env::var_os("P2_TEST_SAVE27").is_some(){
            if session.campaign==3 {
                if save27(session,1).is_ok(){return Err("Saved early PL intro".into())}
                report_line!("PASS No save during PL intro");
                for _ in 0..250 {session.step(view,0,view.yaw,view.pitch)?;view=session.camera()?;}
            }
            report_line!("Player state {}",session.vm.store.name(session.vm.state_name(session.player)));
            save27(session,1)?;
            save27(session,4)?;
        }
        if std::env::var_os("P2_TEST_INPUT27").is_some(){
            session.vm.profile_functions(p2_vm::FunctionProfiling::On);
            let mut last=0;
            let mut pass=true;
            for bits in [0,128,128,0,131072,131072,0,131200,0] {
                session.vm.take_function_profile();
                input25::apply(&mut session.vm,session.pawn,bits,[0.,0.])?;
                let functions=session.vm.take_function_profile();
                let called=|key:&str|functions.iter().any(|(name,data)|data.calls>0&&name.rsplit('.').next().is_some_and(|s|s.eq_ignore_ascii_case(key)));
                let (primary,secondary)=(called("Fire"),called("AltFire"));
                let edge=bits&!last;
                last=bits;
                let st=&session.vm.store;
                report_line!("Input {bits} {primary} {secondary} values {:?} {:?}",st.get(session.player,"bFire"),st.get(session.player,"bAltFire"));
                if primary!=(edge&128!=0)||secondary!=(edge&131072!=0){pass=false;report_line!("Unexpected profile: {:?}",functions.iter().map(|(n,_)|n).take(16).collect::<Vec<_>>());}
                session.step(view,bits,view.yaw,view.pitch)?;
                view=session.camera()?;
            }
            if !pass{return Err("Input mismatch".into())}
        }
        for dest in std::env::args().skip(2){
            if let TravelResult::Arrived(v)=session.travel(&dest,|_|true,|_|{})? {view=v;}else{return Err("Travel rejected".into())}
            for _ in 0..120 {session.step(view,0,view.yaw,view.pitch)?;view=session.camera()?;}
            report_line!("Arrived {} 120 ticks",session.map);
        }
        report_line!("PASS campaign {}",session.campaign);return Ok(());
    }
    if let Some(n)=std::env::var("P2_VITA_BENCH").ok().and_then(|s|s.parse::<usize>().ok()) {
        for _ in 0..50 {session.step(view,0,view.yaw,view.pitch)?;view=session.camera()?;}
        let mut scanner=actors::ActorScanner::default();
        for pass in 0..3 {
            if pass==1 {session.vm.diagnostics.tick_profile=Some(Default::default());}
            if pass==2 {
                let mode = if std::env::var("P2_VITA_BENCH_DETAILED").as_deref() == Ok("1") {
                    report_line!("FN_PROFILE Detailed: selected shortcuts expanded; diagnostic timings only");
                    p2_vm::FunctionProfiling::Detailed
                } else {
                    report_line!("FN_PROFILE On: entered functions only; inline work belongs to measured callers or is unreported");
                    p2_vm::FunctionProfiling::On
                };
                session.vm.profile_functions(mode);
            }
            let start=Instant::now();
            let mut snapshots=std::time::Duration::ZERO;
            for _ in 0..n {
                if session.step(view,0,view.yaw,view.pitch)?.is_some(){return Err("Unexpected travel".into());}
                view=session.camera()?;
                let t=Instant::now();
                let snap=scanner.snapshot(&session.vm,session.player,session.pawn,view.position);
                std::hint::black_box(snap);
                snapshots+=t.elapsed();
            }
            report_line!("TIMES {pass} ticks {n} total {:?} snapshots {:?} pos {:?}",start.elapsed(),snapshots,view.position);
            if let Some(data)=session.vm.diagnostics.tick_profile.take() {
                let mut times:Vec<_>=data.into_iter().collect();times.sort_by_key(|x|std::cmp::Reverse(x.1));
                for (event,elapsed) in times.iter().take(24){report_line!("ACT {event} {elapsed:?}");}
            }
            if pass==2{let mut items=session.vm.take_function_profile();items.sort_by_key(|x|std::cmp::Reverse(x.1.own));
                for (name,t) in items.iter().take(18){report_line!("FN {name} {:?} {} {}",t.own,t.calls,t.native);}}
        }
        return Ok(());
    }
    let rejected = session.travel("missing-map?peer", |_| false, |_| {})?;
    let unavailable = session.travel("missing-map?peer", |_| true, |_| {})?;
    if !matches!(rejected, TravelResult::Rejected(_))
        || !matches!(unavailable, TravelResult::Rejected(_))
        || session.map != START_MAP
    {
        return Err("Missing scene or package did not preserve the current session".into());
    }
    for _ in 0..40 {
        session.step(view, 0, view.yaw, view.pitch)?;
        view = session.camera()?;
    }
    let viewport = session.vm.viewport().ok_or("Missing viewport")?;
    let state = game_state(&session.vm).ok_or("Missing game state after direct entry")?;
    let items = inventory(&session.vm, session.pawn);
    let initial_snapshot = actors::ActorScanner::default().snapshot(
        &session.vm,
        session.player,
        session.pawn,
        view.position,
    );
    report_line!(
        "Initial state {:?}, inventory {items:?}, actors {}, gameplay {:?}",
        state,
        initial_snapshot.actors.len(),
        gameplay_tasks(&initial_snapshot.gameplay)
    );
    let initial_tasks = gameplay_tasks(&initial_snapshot.gameplay);
    let initial_day = initial_snapshot.gameplay.day;
    if initial_day != 0 || !initial_tasks.iter().any(|(status, _)| *status == 1) {
        return Err("Direct Monday entry has no active errands".into());
    }
    let initial_money =
        money_item(&session.vm, session.pawn).ok_or("Missing starting money item")?;
    let amount = match session.vm.store.get(initial_money, "Amount") {
        Some(Value::Float(amount)) => amount + 7.0,
        value => return Err(format!("Missing money amount: {value:?}").into()),
    };
    if !session
        .vm
        .store
        .set(initial_money, "Amount", Value::Float(amount))
    {
        return Err("Could not set test money amount".into());
    }
    let mut legs = vec![("suburbs-1", Some("podlib"))];
    if session.vm.loader().find("rwsblock").is_some() {
        legs.extend([("rwsblock", None), ("suburbs-1", None)]);
    }
    legs.push((START_MAP, None));
    for (destination, preferred_portal) in legs {
        let url = trigger_travel(session, destination, preferred_portal)?;
        let portal = TravelUrl::parse(&url).portal;
        view = match session.travel(&url, |_| true, |_| {})? {
            TravelResult::Arrived(view) => view,
            TravelResult::Rejected(reason) => return Err(reason.into()),
        };
        let snapshot = actors::ActorScanner::default().snapshot(
            &session.vm,
            session.player,
            session.pawn,
            view.position,
        );
        report_line!(
            "{destination}: actors {}, gameplay {:?}",
            snapshot.actors.len(),
            gameplay_tasks(&snapshot.gameplay)
        );
        let next_items = inventory(&session.vm, session.pawn);
        let next_money = money_item(&session.vm, session.pawn)
            .and_then(|item| session.vm.store.get(item, "Amount"));
        let next_tasks = gameplay_tasks(&snapshot.gameplay);
        let next_state = game_state(&session.vm).ok_or("Missing game state after travel")?;
        if session.map != destination
            || session.vm.viewport() != Some(viewport)
            || snapshot.gameplay.day != initial_day
            || next_tasks != initial_tasks
            || next_money != Some(Value::Float(amount))
            || items != next_items
        {
            return Err(format!("Unexpected state after travel: map {}, viewport {:?}, state {:?}, inventory {next_items:?}, money {next_money:?}, tasks {next_tasks:?}",
                session.map, session.vm.viewport(), next_state).into());
        }
        report_line!(
            "Verified {destination}: portal {portal:?}, same viewport, day, errands and inventory with money amount {amount}"
        );
        for _ in 0..40 {
            if let Some(extra) = session.step(view, 0, view.yaw, view.pitch)? {
                return Err(format!("Unexpected repeat travel {extra} after arrival").into());
            }
            view = session.camera()?;
        }
    }
    for buttons in [32, 128, 256, 512, 0, 2048, 4096, 8192, 16384, 0] {
        if let Some(url) = session.step(view, buttons, view.yaw, view.pitch)? {
            return Err(format!("Unexpected travel {url} after input {buttons:#x}").into());
        }
        view = session.camera()?;
    }
    for name in session.vm.loader().package_names() {
        if let Some(id) = session.vm.loader().loaded_id(name) {
            report_line!("PACKAGE {}", session.vm.loader().package(id).path.display());
        }
    }
    report_line!("PASS: map round-trip and commands");
    Ok(())
}
#[cfg(not(target_os = "vita"))]
fn main() -> Result<(), Box<dyn Error>> {
    let game = std::env::args_os()
        .nth(1)
        .ok_or("Usage: runtime-probe-3-0 <POSTAL2Complete>")?;
    let mut loaded=None;
    awards_view::init(Path::new(&game));
    if let Some(mode)=std::env::var_os("P2_WARM49"){
        for _ in 0..mode.to_str().and_then(|v|v.parse::<usize>().ok()).unwrap_or(180).min(240){
            if !pre49::step(Path::new(&game)){break}
        }
    }
    run(Path::new(&game),&mut loaded)
}

#[cfg(target_os = "vita")]
fn main() {
    run_vita37();
    // All normal exits, including Quit from the front end or pause menu.
    // In-process campaign restarts remain inside run_vita37.
    unsafe extern "C" {
        fn scene_exit_workers91() -> i32;
        fn sceKernelExitProcess(status: i32) -> i32;
    }
    let pending = unsafe {scene_exit_workers91()} != 0;
    unsafe { scene::scene_clock_exit37() };
    // Only on final return, never on a map or campaign change.
    unsafe extern "C" {fn vita2d_fini()->i32;}
    unsafe {vita2d_fini();}
    report_line!("SHELL79F display closed");
    if pending {
        // Avoid CRT heap teardown under a worker that did not acknowledge a
        // final stop. Sessions, profile writes, clocks and GXM are finished.
        report_line!("EXIT91 pending worker, hand off to kernel");
        unsafe {sceKernelExitProcess(0);}
    }
}

#[cfg(target_os = "vita")]
fn run_vita37() {
    if !vita_console::open(){vita_console::wait();return;}
    // The warning scan may still select another complete data root.
    report_line!("Postal 2 - Vita Edition - ver. 0.2.0 public beta");
    std::panic::set_hook(Box::new(|info| {
        report_line!("PANIC: {info}");
        vita_console::wait();
    }));
    report_line!("GXM: initializing before VM");
    let init49=Instant::now();
    pre49::memory(c"process");
    let status = unsafe { scene::scene_boot() };
    if status == -53 {return;}
    report_line!("TIMING49 graphics_us={}",init49.elapsed().as_micros());
    pre49::memory(c"graphics");
    if status != 0 {
        if status == -3 || status == -4 || status == -51 {report_line!("Startup stopped ({status}), see resource error above");}
        else {report_line!("ERROR: Graphics startup failed ({status})");}
        vita_console::wait();
        return;
    }
    let game341=vita_console::game341();
    awards_view::init(game341);
    unsafe{scene::scene_modes212(postgame::menu_access86(game341),0)};
    boot31!(c"frontend");
    audio::audio_volume27(0,0);
    {let _menu41=audio::open41(game341,false,true);
    let play83=unsafe{scene::scene_frontend()};
    pre49::finish83(play83!=0 && setting27("CAMPAIGN")!=3);
    if play83==0 {return;}}
    boot31!(c"frontend returned");
    unsafe { vita_console::runtime_console_line(c"GXM ready. Starting VM.".as_ptr()) };
    let mut loaded=None;
    loop {
    if let Err(error) = run(game341,&mut loaded) {
        report_line!("ERROR: {error}");
        vita_console::wait();
        break;
    }
    match unsafe{scene::scene_settings27(9)} {
        1=>{},
        2=>{let _menu41=audio::open41(game341,false,true);
            if unsafe{scene::scene_return212()}==0{break;}},
        _=>break,
    }
    report_line!("DEV previous session released");
    }
}





// Only grant at a successful day boundary. A save load, a move within the
// same day or a jump across days is not evidence that the player survived.
fn completed_day53c(before:Option<i32>,after:Option<i32>)->Option<&'static str>{
    match (before,after) {
        (Some(0),Some(1))=>Some("MondayComplete"),
        (Some(1),Some(2))=>Some("TuesdayComplete"),
        (Some(2),Some(3))=>Some("WednesdayComplete"),
        (Some(3),Some(4))=>Some("ThursdayComplete"),
        _=>None,
    }
}

#[path="pc-5.10.rs"]mod pc510;

fn native511(s:&mut Session,n:i32)->RunResult<()>{

    let (info,_)=info_state28(&s.vm)?;
    let f=s.vm.find_object_function(info,"SaveGame")?.ok_or("missing SaveGame")?;
    let class=s.vm.store.object(info).class.ok_or("no GameInfo class")?;
    let args=[Value::Int(n),Value::Bool(false)];
    let result=if n==21 {
        s.vm.with_manual_autosave014(|vm|vm.call(&f,Some(info),class,args))
    }else{
        s.vm.call(&f,Some(info),class,args)
    }?;
    report_line!("USA511 SaveGame {n} result={result:?}");
    if result!=Some(Value::Bool(true)){return Err("GameInfo.SaveGame failed".into())}
    Ok(())
}

#[cfg(target_os="vita")]
fn time600()->Option<[i32;8]>{
    // The local date feeds the original LevelInfo calendar. Avoid querying
    // app0:/etc/localtime on each update through the newlib timezone loader.
    #[cfg(target_os="vita")]
    {
        #[repr(C)]
        #[derive(Default)]
        struct RtcDate600 {year:u16,month:u16,day:u16,hour:u16,minute:u16,second:u16,micros:u32}
        unsafe extern "C"{
            fn sceRtcGetCurrentClockLocalTime(value:*mut RtcDate600)->i32;
            fn sceRtcGetDayOfWeek(year:i32,month:i32,day:i32)->i32;
        }
        let mut d=RtcDate600::default();
        if unsafe{sceRtcGetCurrentClockLocalTime(&mut d)}==0 && (1..=12).contains(&d.month) && (1..=31).contains(&d.day) && d.year>=1970 {
            let (y,m,day)=(i32::from(d.year),i32::from(d.month),i32::from(d.day));
            let w=unsafe{sceRtcGetDayOfWeek(y,m,day)};
            if (0..=6).contains(&w) {
                return Some([y,m,w,day,i32::from(d.hour),i32::from(d.minute),i32::from(d.second),(d.micros/1000).min(999) as i32]);
            }
        }
    }


    None
}

// MenuStart runs before LevelInfo exists here. These are the six date
// ranges of the 5100 P2GameInfoSingle defaults, including the dated Easter list.
// In game the installed UnrealScript IsHoliday() remains authoritative.
const SEASONS79:[&str;6]=["SeasonalValentine","SeasonalStPatricks","SeasonalAprilFools","SeasonalEaster","SeasonalHalloween","NightMode"];
fn dates79(y:i32,m:i32,d:i32)->i32{
    match (m,d) {
        (2,12..=16)=>1,
        (3,14..=19)=>2,
        (10,28..=31)|(11,1..=2)=>48,
        _=>{
          let fools=matches!((m,d),(3,25..=31)|(4,1));
          let egg=matches!((y,m,d),(2014,4,16..=23)|(2014,5,1..=7)|(2015,4,1..=8)|(2016,3,23..=30)|(2017,4,12..=19));
          (i32::from(fools)<<2)|(i32::from(egg)<<3)
        }
    }
}
#[cfg(target_os="vita")]
#[unsafe(no_mangle)]
pub extern "C" fn calendar79()->i32{
    time600().map_or(0,|t|dates79(t[0],t[1],t[3]))
}
fn overrides79()->i32{
    #[cfg(target_os="vita")]
    {(unsafe{scene::scene_settings27(79)}) & 63_i32}
    #[cfg(not(target_os="vita"))]
    {0}
}
fn night79()->bool{
    #[cfg(target_os="vita")]
    {setting27("FLAGS")&16==0 && (calendar79()|overrides79())&32!=0}
    #[cfg(not(target_os="vita"))]
    {false}
}

