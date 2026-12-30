//! Run-specific permissions. Unlocks belong to the frontend, never to a slot.
use super::{GameVm, ObjectId, RunResult, Value, info_state28};

const CHEATS: u8 = 1;
const ENHANCED: u8 = 2;
const CHEAT_OPTION: &str = "VitaCheats212=1";
const ENHANCED_OPTION: &str = "VitaEnhanced212=1";

pub(super) fn flags(vm: &GameVm) -> i32 {
    let mut bits = vm.awards.run_modes as i32;
    if let Some(p) = vm.player() {
        if vm.store.flag_of(p, "bGodMode") {
            bits |= 4;
        }
    }
    if let Ok((_, s)) = info_state28(vm) {
        if vm.store.flag_of(s, "bSuperMario") {
            bits |= 8;
        }
        if vm.store.flag_of(s, "bSonicBoom") {
            bits |= 16;
        }
    }
    bits
}

// EndOfGame clears TheGameState while sending the player back to the menu.
// PL uses a final statistics screen with a destination URL instead of bGameIsOver.
pub(super) fn completed(vm: &GameVm) -> bool {
    let Some(game) = vm.level().and_then(|l| vm.store.object_of(l, p2_vm::Prop::Game)) else {
        return false;
    };
    if !vm.store.flag_of(game, "bShowStatsDuringLoad") {
        return false;
    }
    vm.store.flag_of(game, "bGameIsOver")
        || vm
            .player()
            .and_then(|p| vm.store.object_of(p, "MyStatsScreen"))
            .is_some_and(|s| {
                vm.store.flag_of(s, p2_vm::Prop::bIsRunning)
                    && matches!(vm.store.get(s,"URL"),Some(Value::Str(url)) if !url.is_empty())
            })
}

pub(super) fn stamp(vm: &GameVm, options: &mut Vec<String>) {
    options.retain(|s| s != CHEAT_OPTION && s != ENHANCED_OPTION);
    if vm.awards.run_modes & CHEATS != 0 {
        options.push(CHEAT_OPTION.into());
    }
    if vm.awards.run_modes & ENHANCED != 0 {
        options.push(ENHANCED_OPTION.into());
    }
}

pub(super) fn restore(vm: &mut GameVm, options: &[String]) {
    for s in options {
        match s.as_str() {
            CHEAT_OPTION => vm.awards.run_modes |= CHEATS,
            ENHANCED_OPTION => prepare_enhanced(vm),
            _ => {}
        }
    }
}

pub(super) fn prepare_enhanced(vm: &mut GameVm) {
    vm.awards.run_modes |= ENHANCED;
    // InitGame also reads Enhanced=1 from the URL.
    vm.set_command("Postal2Game.GameState bEGameStart True");
}

fn invoke(vm: &mut GameVm, object: ObjectId, func: &str) -> RunResult<Option<Value>> {
    let f = vm
        .find_object_function(object, func)?
        .ok_or_else(|| format!("Missing mode action {func}"))?;
    let class = vm.store.object(object).class.ok_or("Missing mode class")?;
    Ok(vm.call(&f, Some(object), class, [])?)
}

pub(super) fn before_login(vm: &mut GameVm) -> RunResult<()> {
    if vm.awards.run_modes & ENHANCED == 0 {
        return Ok(());
    }
    let game = vm
        .level()
        .and_then(|l| vm.store.object_of(l, p2_vm::Prop::Game))
        .ok_or("Missing game info")?;
    set_seq_time(vm, game)
}

fn set_seq_time(vm: &mut GameVm, info: ObjectId) -> RunResult<()> {
    // Use the installed scripts' own completion value. The mode still obeys
    // difficulty checks in VerifySeqTime, common to every Enhanced effect.
    let Some(Value::Int(code)) = invoke(vm, info, "GetSeqTime")? else {
        return Err("Missing Enhanced code".into());
    };
    vm.set_command(&format!("Postal2Game.P2GameInfoSingle InfoSeqTime {code}"));
    if !vm.store.set(info, "InfoSeqTime", Value::Int(code)) {
        return Err("Missing Enhanced setting".into());
    }
    Ok(())
}

fn apply_enhanced(vm: &mut GameVm, info: ObjectId, state: ObjectId) -> RunResult<()> {
    set_seq_time(vm, info)?;
    // The script checks bCheated before calling the HUD, commenting or changing
    // offline arrays. Do not count Enhanced itself as a cheat code.
    if !vm.store.set(state, "bEGameStart", Value::Bool(true))
        || !vm.store.set(state, "bCheated", Value::Bool(true))
    {
        return Err("Missing Enhanced game settings".into());
    }
    if invoke(vm, info, "VerifySeqTime")? != Some(Value::Bool(true)) {
        return Err("Enhanced Mode unavailable on this difficulty".into());
    }
    Ok(())
}

pub(super) fn enhanced(vm: &mut GameVm, player: ObjectId) -> RunResult<()> {
    vm.awards.run_modes |= ENHANCED;
    reattach(vm, player)
}

fn cheat_manager(vm: &mut GameVm, player: ObjectId) -> RunResult<ObjectId> {
    if vm.store.object_of(player, p2_vm::Prop::CheatManager).is_none() {
        vm.event(player, "AddCheats", [])?;
    }
    vm.store
        .object_of(player, p2_vm::Prop::CheatManager)
        .ok_or_else(|| "Missing cheat manager".into())
}

pub(super) fn enable_cheats(vm: &mut GameVm, player: ObjectId) -> RunResult<()> {
    if vm.awards.run_modes & CHEATS != 0 {
        return Ok(());
    }
    let (info, state) = info_state28(vm)?;
    cheat_manager(vm, player)?;
    vm.awards.run_modes |= CHEATS;
    vm.store.set(info, "bAllowCManager", Value::Bool(true));
    vm.store.set(info, "bWarnedCheater", Value::Bool(true));
    vm.event(state, "PlayerCheated", [Value::Str("Cheat menu".into())])?;
    Ok(())
}

// The VM survives map changes. Reapply the same settings to the new GameInfo,
// while retaining the two independent markers when a slot is loaded.
pub(super) fn reattach(vm: &mut GameVm, _player: ObjectId) -> RunResult<()> {
    load_labels(vm);
    let (info, state) = info_state28(vm)?;
    if vm.store.flag_of(state, "bEGameStart") {
        vm.awards.run_modes |= ENHANCED;
    }
    if vm.awards.run_modes & ENHANCED != 0 {
        apply_enhanced(vm, info, state)?;
    }
    if vm.awards.run_modes & CHEATS != 0 {
        vm.store.set(info, "bAllowCManager", Value::Bool(true));
        vm.store.set(info, "bWarnedCheater", Value::Bool(true));
        vm.store.set(state, "bCheated", Value::Bool(true));
        vm.store.set(state, "bActuallyCheated", Value::Bool(true));
    }
    Ok(())
}

pub(super) fn cheat(vm: &mut GameVm, player: ObjectId, id: i32) -> RunResult<()> {
    if vm.awards.run_modes & CHEATS == 0 {
        return Err("Cheats disabled".into());
    }
    if id == 302 && vm.loader().loaded_id("PLInventory").is_none() {
        return Err("Paradise Lost content required".into());
    }
    let (menu, index) = match id {
        101..=120 => ("MenuCheats", id - 101),
        201..=218 => ("MenuCheatsMore", id - 201),
        301..=314 => ("MenuCheatsEvenMore", id - 301),
        _ => return Err("Invalid cheat id".into()),
    };
    let class = vm.find_class("Shell", menu)?;
    let Some(Value::Array(rows)) = vm.store.default_value(class, "CheatsText") else {
        return Err("Missing cheat list".into());
    };
    let Some(Value::Str(method)) = rows.get(index as usize) else {
        return Err("Missing cheat".into());
    };
    let manager = cheat_manager(vm, player)?;
    if invoke(vm, player, "CheatsAllowed")? != Some(Value::Bool(true)) {
        return Err("Cheats unavailable".into());
    }
    invoke(vm, manager, method)?;
    Ok(())
}

use std::{ffi::c_char, io::Read, path::Path, sync::Mutex};
struct Label {
    id: i32,
    name: String,
    help: String,
    translated: String,
}
static LABELS: Mutex<Vec<Label>> = Mutex::new(Vec::new());
static TRANSLATIONS: Mutex<String> = Mutex::new(String::new());

pub(super) fn init(game: &Path) {
    let mut body = String::new();
    if let Ok(file) = std::fs::File::open(game.join("../modes212.bin"))
        && file.take(16385).read_to_string(&mut body).is_ok()
        && body.len() <= 16384
        && body.starts_with("P2MD0212\n")
        && !body.contains('\0')
        && let Ok(mut destination) = TRANSLATIONS.lock()
    {
        *destination = body;
    }
}

fn load_labels(vm: &mut GameVm) {
    let Ok(mut out) = LABELS.lock() else { return };
    if !out.is_empty() {
        return;
    }
    let Ok(dict) = TRANSLATIONS.lock() else {
        return;
    };
    // MenuCheatsEvenMore has no localization section in the installed Shell.int.
    let third = [
        "Выдать оружие Eternal Damnation",
        "Выдать оружие Paradise Lost",
        "Выдать котомёт",
        "Выдать коробкомёт",
        "Выдать карма-пушку",
        "Выдать усиленную автобиографию Гарри",
        "Выдать Крэк-колу",
        "Стрельба с двух рук (вкл/выкл)",
        "Начать апокалипсис",
        "Всем срочно нужно в туалет",
        "Вызвать рвоту у Чувака и прохожих",
        "Превратить прохожих в Майка Джея",
        "Превратить прохожих в зомби",
        "Превратить прохожих в Чуваков",
    ];
    for (class, first, count) in [
        ("MenuCheats", 101, 20),
        ("MenuCheatsMore", 201, 18),
        ("MenuCheatsEvenMore", 301, 14),
    ] {
        let Ok(c) = vm.find_class("Shell", class) else {
            continue;
        };
        let Some(Value::Array(names)) = vm.store.default_value(c, "CheatsText") else {
            continue;
        };
        let Some(Value::Array(helps)) = vm.store.default_value(c, "CheatsHelp") else {
            continue;
        };
        for (i, (n, h)) in names.into_iter().zip(helps).take(count).enumerate() {
            let (Value::Str(n), Value::Str(h)) = (n, h) else {
                continue;
            };
            let id = first + i as i32;
            let name = n.to_string();
            let help = h.split('\n').next().unwrap_or("").trim().to_owned();
            let translated = dict
                .lines()
                .filter_map(|line| line.split_once('\t'))
                .find(|(k, text)| {
                    k.parse::<i32>() == Ok(id) && !text.is_empty() && text.len() < 256
                })
                .map(|(_, text)| text)
                .unwrap_or_else(|| if first == 301 { third[i] } else { &help })
                .to_owned();
            if name.len() < 64 && help.len() < 256 && !name.is_empty() && !help.is_empty() {
                out.push(Label {
                    id,
                    name,
                    help,
                    translated,
                });
            }
        }
    }
}

// Caller supplies independent buffers of 64 and 256 bytes respectively.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn modes_label212(
    id: i32,
    lang: i32,
    name: *mut c_char,
    help: *mut c_char,
) -> i32 {
    if name.is_null() || help.is_null() || !(0..=1).contains(&lang) {
        return 0;
    }
    let Ok(rows) = LABELS.lock() else { return 0 };
    let Some(row) = rows.iter().find(|r| r.id == id) else {
        return 0;
    };
    let description = if lang == 0 {
        &row.translated
    } else {
        &row.help
    };
    for (dest, text) in [(name, &row.name), (help, description)] {
        unsafe {
            std::ptr::copy_nonoverlapping(text.as_ptr(), dest.cast::<u8>(), text.len());
            *dest.add(text.len()) = 0;
        }
    }
    1
}
