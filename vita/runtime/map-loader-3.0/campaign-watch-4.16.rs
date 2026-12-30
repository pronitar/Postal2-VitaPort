//! Observe engine fallbacks and scripted possession without firing any game event.
use super::{GameVm, ObjectId, Session};

#[derive(Default)]
pub(super) struct Watch {
    elapsed: f32,
    next_sample: f32,
    unknown_count: usize,
    reported: Vec<String>,
    previous: Option<(ObjectId, ObjectId, i32, p2_vm::NameId)>,
    since: f32,
    warned: bool,
    warnings: u8,
    lines_seen: usize,
}

impl Watch {
    pub(super) fn observe(&mut self, vm: &mut GameVm, map: &str, pawn: ObjectId, dt: f32) {
        // Fresh-game eligibility has already consumed the complete startup log.
        // Leave the most recent messages available to the debugger. Never retain
        // every script Log/Warning and actor path for the lifetime of a campaign.
        let log = &mut vm.diagnostics.log;
        #[cfg(not(target_os = "vita"))]
        if self.lines_seen < log.len() && std::env::var_os("P2_LOG40").is_some() {
            for line in &log[self.lines_seen..] {
                report_line!("SCRIPT40 {} {}", map, line);
            }
        }
        if log.len() > 256 {
            log.drain(..log.len() - 128);
        }
        self.lines_seen = log.len();
        let missing = &vm.diagnostics.missing_natives;
        if missing.len() != self.unknown_count {
            self.unknown_count = missing.len();
            for key in missing.keys() {
                if self.reported.len() >= 32 { break; }
                if !self.reported.contains(key) {
                    report_line!("VM40 unresolved map={} call={}", map, key);
                    self.reported.push(key.clone());
                }
            }
        }
        if vm.paused() || !(dt > 0.) || self.warnings >= 8 { return; }
        self.elapsed += dt;
        if self.elapsed < self.next_sample { return; }
        self.next_sample = self.elapsed + 1.;
        let st = &vm.store;
        let active = st.object_of(pawn,p2_vm::Prop::Controller).filter(|&c| !st.is_deleted(c))
            .and_then(|c| st.object_of(c, p2_vm::Prop::CurrentAction).filter(|&a| !st.is_deleted(a))
                .map(|a| (c, a, st.int_of(c,"ActionNum"), vm.state_name(c))));
        if active != self.previous {
            self.previous = active;
            self.since = self.elapsed;
            self.warned = false;
        }
        if let Some((c, a, index, state)) = active
            && !self.warned && self.elapsed - self.since >= 30. {
            report_line!("VM40 long action map={} controller={} state={} index={} action={} event={} external={} timer={:.2}/{:.2}",
                map, st.object(c).path, st.name(state), index, st.object(a).path,
                st.name(st.name_of(a,"Event")), st.name(st.name_of(a,"ExternalEvent")),
                st.float_of(c,p2_vm::Prop::TimerCounter), st.float_of(c,p2_vm::Prop::TimerRate));
            self.warnings += 1;
            self.warned = true;
        }
    }
}

impl Session {
    pub(crate) fn observe_scripts40(&mut self, dt: f32) {
        self.watch40.observe(&mut self.vm, &self.map, self.pawn, dt);
    }
}