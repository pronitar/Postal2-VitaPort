// Keep saves, audio and generated libraries under game/ in both layouts.
use std::path::{Path,PathBuf};
#[cfg(target_os="vita")]
unsafe extern "C" { fn retail_root422() -> i32; }
pub fn packages(game:&Path,pl:bool)->PathBuf {
    #[cfg(target_os="vita")]
    let retail=unsafe{retail_root422()!=0};
    #[cfg(not(target_os="vita"))]
    let retail=game.parent().is_some_and(|root|[
        "System/Default.ini","System/DefUser.ini","System/Core.u","System/Engine.u",
        "Maps/intro.fuk","Maps/suburbs-3.fuk","Animations/Characters.ukx","Animations/Animals.ukx",
        "System/GameTypes.u","Animations/FP_Weapons.ukx"
    ].iter().all(|rel|root.join(rel).metadata().is_ok_and(|m|m.is_file()&&m.len()>0)));
    if retail {
        let root=game.parent().expect("profile under data root");
        if pl {root.join("Paradise Lost")} else {root.to_owned()}
    } else if pl {game.join("PL")} else {game.to_owned()}
}
