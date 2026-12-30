use super::{GameVm, ObjectId};
use p2_vm::Value;
pub(super) static KEYS33:std::sync::OnceLock<Vec<u32>>=std::sync::OnceLock::new();

#[cfg(target_os = "vita")]
unsafe extern "C" {
    fn scene_foot416(key: u32, pose: i32);
    fn scene_view25(key: u32, pose: i32, x: f32, y: f32, z: f32);
}

#[cfg(target_os = "vita")]
pub(super) fn sync(vm: &GameVm, pawn: ObjectId) {
    let (key, pose, [x, y, z]) = sample_packed(vm, pawn).unwrap_or_default();
    unsafe {
        scene_view25(key, pose, x, y, z);
        let (key, pose, _) = sample_foot416(vm, pawn).unwrap_or_default();
        scene_foot416(key, pose);
    }
}

#[allow(dead_code)]
pub(super) fn sample(vm: &GameVm, pawn: ObjectId) -> Option<(u32, i32, [f32; 3])> {
    sample_packed(vm, pawn).map(|(key, packed, offset)| {
        let first = packed & 7;
        let pose = if first != 0 { first } else { (packed >> 3) & 7 };
        (key, pose, offset)
    })
}

// Bits 0..2 and 3..5 are the two sample indices, the next 12 bits the blend.
// The old single-frame ABI (0..7, including the stream) stays valid.
fn blend_pose(base: i32, t: f32, knots: [f32; 3]) -> i32 {
    let frames = [0, base, base+1, base+2, 0];
    let times = [0., knots[0], knots[1], knots[2], 1.];
    let i = knots.iter().take_while(|&&at| at <= t).count();
    let w = ((t - times[i]) / (times[i+1] - times[i])).clamp(0.,1.);
    frames[i] | (frames[i+1] << 3) | (((w * 4095.).round() as i32) << 6)
}

fn sample_packed(vm: &GameVm, pawn: ObjectId) -> Option<(u32, i32, [f32; 3])> {
    sample_item416(vm, vm.store.object_of(pawn, p2_vm::Prop::Weapon)?, false)
}

#[allow(dead_code)]
pub(super) fn sample_foot416(vm: &GameVm, pawn: ObjectId) -> Option<(u32, i32, [f32; 3])> {
    let s = &vm.store;
    let foot = s.object_of(pawn, "MyFoot")?;
    if s.is_deleted(foot) || !s.flag_of(foot,"bDraw") || !s.name(vm.state_name(foot)).eq_ignore_ascii_case("NormalFire") {
        return None;
    }
    sample_item416(vm, foot, true)
}

fn sample_item416(vm: &GameVm, item: ObjectId, foot: bool) -> Option<(u32, i32, [f32; 3])> {
    let s = &vm.store;
    if s.is_deleted(item) || (s.is_a(item,"RifleWeapon") && s.flag_of(item,"bZoomed")
        && !s.name(vm.state_name(item)).eq_ignore_ascii_case("Zooming")) {
        return None;
    }
    let path = &s.object(s.object_of(item, p2_vm::Prop::Mesh)?).path;
    let hash=|h:u32,b:u8|(h^u32::from(b.to_ascii_lowercase())).wrapping_mul(16777619);
    let base=path.bytes().fold(2166136261u32,hash);
    // Shared PC meshes have different Skins arrays. Keep backward compatibility
    // with an older cache when a player upgrades only the executable.
    let suffix=if path.eq_ignore_ascii_case("MP_Weapons.MP_LS_Launcher"){
        ["BoxLauncherWeapon","AWPGrenadeLauncherWeapon","CatLauncherWeapon","NukeWeapon"]
            .into_iter().find(|class|s.is_a(item,*class))
    }else if path.eq_ignore_ascii_case("ED_Weapons.ED_Dusters_NEW")&&s.is_a(item,"FistsWeapon")&&!s.is_a(item,"DustersWeapon"){
        Some("FistsWeapon")
    }else{None};
    let key=suffix.map(|class|class.bytes().fold(hash(base,b'@'),hash))
        .filter(|id|KEYS33.get().is_some_and(|keys|keys.binary_search(id).is_ok())).unwrap_or(base);
    let mut offset = match s.get(item, "PlayerViewOffset") {
        Some(Value::Vector(v)) => <[f32; 3]>::from(v),
        _ => [2., 0., -10.],
    };
    if foot {
        offset = [1., 0., -7.];
    }
    if s.is_a(item, "UrethraWeapon")
        && s.name(vm.state_name(item))
            .eq_ignore_ascii_case("Streaming")
    {
        return Some((key, 7, offset));
    }
    let mut pose = 0;
    if let Some((channel, _)) = vm.anim_channel(item, 0)
        && !s.name(vm.state_name(item)).eq_ignore_ascii_case("Idle")
    {
        // The VM stops one-shot channels at 1 - 1 / num_frames.
        let end = if !channel.looping && channel.last > 0. { channel.last } else { 1. };
        let t = (channel.frame / end).clamp(0., 1.);
        let seq = s.name(channel.sequence);
        let variant=std::iter::once(b'#').chain(seq.bytes()).fold(key,|h,b|(h ^ u32::from(b.to_ascii_lowercase())).wrapping_mul(16777619));
        if KEYS33.get().is_some_and(|keys|keys.binary_search(&variant).is_ok()) {
            let at=t*6.;let f=(at.floor() as i32).min(5);
            let mix=((at-f as f32)*4095.).round() as i32;
            return Some((variant,f|((f+1)<<3)|(mix<<6),offset));
        }
        if seq
            .get(..6)
            .is_some_and(|p| p.eq_ignore_ascii_case("Reload"))
        {
            pose = blend_pose(4, t, [0.25, 0.52, 0.8]);
        } else if seq.eq_ignore_ascii_case("Shoot1") || seq.eq_ignore_ascii_case("Shoot") || seq.eq_ignore_ascii_case("Shoot1_auto") || seq.eq_ignore_ascii_case("Shoot1_semi")
            || seq.starts_with("Fire")
            || seq.starts_with("pl_fuckyou")
        {
            pose = blend_pose(1, t, [0.12, 0.35, 0.65]);
        } else if seq.eq_ignore_ascii_case("Holster") {
            offset[2] -= 26. * t;
        } else if seq.eq_ignore_ascii_case("Load") {
            offset[2] -= 26. * (1. - t);
        }
    }
    Some((key, pose, offset))
}

