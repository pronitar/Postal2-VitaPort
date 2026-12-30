// The retail spawner passes an empty optional tag. Preserve the pickup class
// default expected by ErrandGoalGetPickup, without completing any errand here.
use super::GameVm;

pub(super) fn prepare(vm: &mut GameVm) {
    let source = vm.actors().find(|&id| {
        let st = &vm.store;
        st.is_a(id, "Spawner")
            && st.name(st.name_of(id, p2_vm::Prop::Tag)).eq_ignore_ascii_case("pillmaker")
            && st.name(st.name_of(id, "SpawnTag")).eq_ignore_ascii_case("None")
            && st.object_of(id, "SpawnClass").is_some_and(|class|
                st.object(class).path.eq_ignore_ascii_case("Inventory.PillsPickup"))
    });
    if let Some(id) = source {
        let tag = vm.intern("PillsPickup");
        vm.store.set(id, "SpawnTag", p2_vm::Value::Name(tag));
    }
}
