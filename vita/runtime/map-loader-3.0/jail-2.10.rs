use super::{RunResult, Session, Value};

// Before login, retain the original evidence pickups and their inventory counts.
// Normal visits have no cell portal. GameInfo still destroys unowned pickups.
pub(super) fn prepare(vm: &mut super::GameVm, url: &super::TravelUrl) {
    if !matches!(url.portal.to_ascii_lowercase().as_str(), "cell1"|"cell2"|"cell3"|"cell4"|"cell5")
        || !matches!(url.map.to_ascii_lowercase().as_str(), "police"|"police.fuk"|"pl-saloon"|"pl-saloon.fuk")
    {
        return;
    }
    let keep: Vec<_> = vm.actors().filter(|&id| {
        let st = &vm.store;
        !st.is_deleted(id) && st.flag_of(id, "bForTransferOnly")
            && st.flag_of(id, "bDestroyAfterTransfer")
            && matches!(st.name(st.object(id).class_name), "MoneyPickup"|"PizzaPickup"|"DonutPickup")
    }).collect();
    for id in keep {
        vm.store.set(id, "bDestroyAfterTransfer", Value::Bool(false));
    }
}

// The game controls cinematics, arrest animations and selection.
pub(super) fn ensure(s: &mut Session) -> RunResult<()> {
    if !super::player_can_use_cheats29(s) {
        return Ok(());
    }
    let st = &s.vm.store;
    let mut next = st.object_of(s.pawn, p2_vm::Prop::Inventory);
    let (mut hands, mut matches) = (false, false);
    for _ in 0..256 {
        let Some(id) = next else { break };
        next = st.object_of(id, p2_vm::Prop::Inventory);
        if st.is_deleted(id) { continue; }
        hands |= st.is_a(id, "HandsWeapon") && !st.is_a(id, "HandsWeaponLeft");
        matches |= st.is_a(id, "MatchesWeapon");
        if hands && matches { return Ok(()); }
    }
    if next.is_some() {
        return Err("Invalid inventory chain".into());
    }
    let class = if s.campaign == 3 { "PLInventory.PLHandsWeapon" } else { "Inventory.HandsWeapon" };
    for (present, path) in [(hands, class), (matches, "Inventory.MatchesWeapon")] {
        if !present {
            s.vm.event(s.pawn, "CreateInventory", [Value::Str(path.into())])?;
        }
    }
    Ok(())
}

