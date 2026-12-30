use super::{GameVm, ObjectId, RunResult};


pub(super) fn apply(
    vm: &mut GameVm,
    _pawn: ObjectId,
    buttons: u32,
    mouse: [f32; 2],
) -> RunResult<()> {
    let mut keys = [""; 21];
    let buttons=if buttons&(4096|1048576)==4096|1048576 {buttons&!(4096|1048576)} else {buttons};
    let mut count = 0;
    for (bit, key) in [
        (2, "W"),
        (4, "S"),
        (8, "A"),
        (16, "D"),
        (32, "Space"),
        (128, "LeftMouse"),
        (131072, "RightMouse"),
        (256, "Q"),
        (512, "C"),
        (2048, "R"),
        (4096, "MouseWheelUp"),
        (1048576, "MouseWheelDown"),
        (8192, "LeftBracket"),
        (16384, "RightBracket"),
        (32768, "VitaActivate"),
        (65536, "Z"),
        (262144, "T"),
        (524288, "X"),
        (4194304, "K"),
        (8388608, "VitaScene"),
        (2097152, "VitaHolster"), // ToggleToHands in the PC input map
    ] {
        if buttons & bit != 0 {
            keys[count] = key;
            count += 1;
        }
    }
    vm.player_input(&keys[..count], mouse)?;
    Ok(())
}
use p2_package::{Loader,PackageId};
use p2_script::{Source,Objects};
use p2_assets::{read_skeletal_mesh,read_mesh_animation};
fn source(loader: &Loader, id: PackageId) -> Source<'_> {
    let loaded = loader.package(id);
    Source {
        package: &loaded.package,
        data: &loaded.data,
    }
}
fn key(path: &str) -> u32 {
    path.bytes().fold(2166136261u32, |h, b| {
        (h ^ u32::from(b.to_ascii_lowercase())).wrapping_mul(16777619)
    })
}
fn clips500(l:&Loader,id:PackageId,index:usize,name:&str,meta:&mut String,keys:&mut Vec<u32>,_supplemental:bool)->Option<()>{
    let m=l.package(id).with_export30(index,read_skeletal_mesh)?;
    let (aid, ai) = l.loaded_export(id, m.default_animation).or_else(|| {
        l.loaded_export_by_path(if name.contains("Fem_") {
            "Characters.animFem"
        } else {
            "Characters.animAvg"
        })
    })?;
    let a = source(l, aid);
    let ap = a.package;
    let anim=l.package(aid).with_export30(ai,read_mesh_animation)?;
    let mut objects = Objects::new(l);
    for seq in &anim.sequences {
        let mut row = format!(
            "{name} {} {} {}",
            ap.name(seq.name),
            seq.num_frames,
            seq.rate
        );
        for n in &seq.notifies {
            let Some(r) = l.resolve_loaded(aid, n.object) else {
                continue;
            };
            let Some(i) = r.export else { continue };
            let src = source(l, r.package);
            let ty=p2_script::class_name(src.package,&src.package.exports[i]);
            if ty=="AnimNotify_Sound" {
                if let Ok(properties)=objects.read(src,i) {
                    if let Some((pkg,p2_script::StoredValue::Object(reference)))=properties.get("Sound",0) {
                        if *reference<0 {
                            let path=p2_package::import_path(pkg,(-*reference-1) as usize);
                            if (path.starts_with("WeaponSounds.")||path.starts_with("EDWeaponSounds.")||path.starts_with("AW7Sounds.")) && !ap.name(seq.name).eq_ignore_ascii_case("Idle") && path.len()<=56 && path.bytes().all(|c|c.is_ascii_alphanumeric()||b"._".contains(&c)) {
                                row.push_str(&format!(" {} Snd33:{path}",n.time));
                            }
                        }
                    }
                }
            }
            if ty != "AnimNotify_Script" {
                continue;
            }
            let Ok(properties) = objects.read(src, i) else {
                continue;
            };
            if let Some((pkg, p2_script::StoredValue::Name(v))) = properties.get("NotifyName", 0) {
                row.push_str(&format!(" {} {}", n.time, pkg.name(*v)));
            }
        }
        meta.push_str(&row);
        meta.push('\n');
    }

    keys.push(key(name));
    Some(())
}
pub(super) fn load(game:&std::path::Path)->RunResult<()>{
    let root=super::retail422::packages(game,false);
    let mut loader=Loader::new(&root.join("System"),&["*.u".into(),"../Animations/*.ukx".into(),"../Paradise Lost/Animations/*.ukx".into()])?;
    loader.retain_scripts422(&["Core","Engine"]);
    loader.load("Core")?;
    loader.load("Engine")?;
    loader.load("Characters")?;
    let mut meta=String::new();
    let mut keys=vec![];
    let classic=loader.find("MP_Weapons").is_none();
    for pkg in [
        "MP_Weapons",
        "FUArms",
        "FP_Weapons",
        "Patch1_FP_Weapons",
        "AWWeaponAnim",
        "ED_Weapons",
        "AW7_Weapons",
        "AW7_EDWeapons",
        "P2R_Anims_D",
        "PL_Revolver_Mesh","PLWeedwhackerMESH","PL_Win_1887","MrD_PL_Anims","PL_Katana_Anims","PL_Weapons_Anims","PLBucket",
    ] {
        if loader.find(pkg).is_none(){continue}
        let id=loader.load(pkg)?;
        loader.load_imports(id)?;
        let p = &loader.package(id).package;
        for (i, e) in p.exports.iter().enumerate() {
            if p2_script::class_name(p, e) != "SkeletalMesh" {
                continue;
            }
            let name = p.name(e.object_name);
            if (pkg.starts_with("PL")||pkg=="MrD_PL_Anims") && !matches!(name,"pl_revolver_viewmodel"|"pl_weedwhacker"|"pl_win_1887_viewmodel"|"MP_LS_Dildo"|"MP_LS_FlashGrenade"|"MiniGun_D"|"FP_Katana"|"PL_LostDog"|"Collection_SM"|"Needle_SM"|"pl_bucket"){continue;}
            if name.starts_with("MP_SS_")
                || (!classic && pkg == "FP_Weapons" && !matches!(name,"FP_Dude_Foot"|"FP_Dude_Nothing"))
                || name.contains("3rd")
                || (pkg == "P2R_Anims_D" && !matches!(name,"MP_KGrenade"|"MP_LS_ShovelSign"))
            {
                continue;
            }
            let path = if name=="MP_KGrenade" {format!("{pkg}.Weapons.{name}")}else{format!("{pkg}.{name}")};
            let supplemental=matches!(name,"FP_Dude_Nothing"|"PL_LostDog"|"Collection_SM"|"Needle_SM"|"pl_bucket");
            let from500=keys.len();
            let _=clips500(&loader,id,i,&path,&mut meta,&mut keys,supplemental);
            super::view500::register500(&path,i,&keys[from500..]);
        }
    }
    keys.sort_unstable();
    keys.dedup();
    if keys.is_empty() || meta.len()>512*1024 || !meta.contains(if classic{"FP_Weapons."}else{"MP_Weapons."}){return Err("Missing UKX weapon clips".into())}
    report_line!("UKX500 clips={} keys={} events={}",meta.lines().count(),keys.len(),meta.lines().map(|s|s.split_ascii_whitespace().count().saturating_sub(4)/2).sum::<usize>());
    p2_vm::install_clips25(&meta).ok_or("Invalid UKX animation records")?;
    drop(loader);
    // 5.12: only decode equipped weapons in the normal view path.

    Ok(())
}

