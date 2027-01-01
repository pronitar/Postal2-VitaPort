// NPC42: selected 0.7.0 behaviours on the 4.1 VM.
use p2_math::Vector;

use crate::enums::{EPhysics, EProbe};
use crate::{Error, Kind, ObjectId, LoaderRef, Prop, Value, Vm};
use super::add_time;

impl<L: LoaderRef> Vm<L> {
    pub(crate) fn profile_start(&self) -> Option<std::time::Instant> {
        self.diagnostics.tick_profile.is_some().then(std::time::Instant::now)
    }

    pub(crate) fn profile_phase(&mut self, name: &str, start: Option<std::time::Instant>) {
        if let (Some(start), Some(profile)) = (start, &mut self.diagnostics.tick_profile) {
            add_time(profile, name, start.elapsed());
        }
    }

    pub fn tick_actor(&mut self, actor: ObjectId, delta: f32) -> Result<(), Error> {
        // State/animation can wake the actor without writing its property memory.
        // Match still_rests exactly, including its strict stamp comparison.
        let obj = self.store.object(actor);
        let rested = self.script.states.rested_at(actor);
        if obj.rest_unlimited35 && rested.is_some_and(|at| obj.written() < at) {

            return Ok(());
        }
        if self.store.is_deleted(actor) {
            return Ok(());
        }
        let kinds = obj.class.map_or(0, |c| self.store.class(c).resolved.kinds());
        const ACTIVE90: u64 = (1 << Kind::Pawn as u32) | (1 << Kind::Controller as u32)
            | (1 << Kind::Mover as u32) | (1 << Kind::SceneManager as u32);
        if (kinds & ACTIVE90 == 0 || rested.is_some())
            && self.still_rests(actor, kinds & ACTIVE90 != 0, rested)? {
            let rate=self.store.float_of(actor,Prop::TimerRate);
            if !(rate>0.0) {
                self.age(actor, delta, true)?;
                return Ok(());
            }
            let counter=self.store.float_of(actor,Prop::TimerCounter)+delta;
            if counter<rate {
                // TimerCounter, like LifeSpan, does not alter activity.
                self.store.set_unstamped(actor,Prop::TimerCounter,Value::Float(counter));
                self.age(actor,delta,false)?;
                return Ok(());
            }
            self.script.states.set_rested(actor,None);
        }
        // An actor keeps its class throughout its lifetime, including callbacks.
        // Cache only the immutable inheritance flags. State and properties remain live.
        let is_kind = |kind: Kind| kinds & (1u64 << kind as u32) != 0;
        let fps_pawn = is_kind(Kind::FPSPawn);
        let delta = if fps_pawn {
            let Some(dt) = self.fps_pawn_tick(actor, delta)? else { return Ok(()) };
            dt
        } else { delta };
        let phase = self.profile_start();
        let animated = self.has_animation(actor);
        if animated { self.update_animation(actor, delta)?; }
        self.profile_phase("phase: animation", phase);

        // ComeOutOfStasis or animation callbacks may delete the actor.
        if (fps_pawn || animated) && self.store.is_deleted(actor) {
            return Ok(());
        }
        let phase = self.profile_start();
        if !is_kind(Kind::PlayerController) {
            // FireStarterRing hands off both neighbouring links before it clears
            // GasSource. The host has no particle simulation to run AutoDestroy.
            let gas420 = if is_kind(Kind::Emitter)
                && self.store.name(self.store.object(actor).class_name).eq_ignore_ascii_case("FireStarterRing") {
                self.store.object_of(actor,"GasSource")
            } else { None };
            self.dispatch_tick48(actor, delta)?;
            if let Some(gas)=gas420 {
                if self.store.object_of(actor,"GasSource").is_none()
                    && !self.store.is_deleted(gas)
                    && self.store.is_a(gas,"GasPuddle")
                    && self.store.flag_of(gas,Prop::bOnFire)
                    && self.store.flag_of(gas,"AutoDestroy")
                    && self.store.float_of(gas, Prop::LifeSpan) == 0.0 {
                    self.store.set(gas,Prop::LifeSpan,Value::Float(0.1));
                }
            }
        } else if self.player() == Some(actor) {
            self.player_tick(actor, delta)?;
        }
        self.profile_phase("phase: timer and Tick", phase);
        let phase = self.profile_start();
        self.tick(actor, delta)?;
        self.profile_phase("phase: state code", phase);
        if self.store.is_deleted(actor) {
            return Ok(());
        }
        let mut timer_fired = false;
        let rate = self.store.float_of(actor, Prop::TimerRate);
        if rate > 0.0 {
            let counter = self.store.float_of(actor, Prop::TimerCounter) + delta;
            if counter >= rate {
                if self.store.flag_of(actor, Prop::bTimerLoop) {
                    self.store.set(actor, Prop::TimerCounter, Value::Float(counter - rate));
                } else {
                    self.store.set(actor, Prop::TimerRate, Value::Float(0.0));
                    self.store.set(actor, Prop::TimerCounter, Value::Float(0.0));
                }
                timer_fired = true;
                self.event(actor, crate::states::Event::Timer, Vec::new())?;
            } else {
                self.store.set(actor, Prop::TimerCounter, Value::Float(counter));
            }
        }
        // age returns true on destruction. Only Timer can have deleted us otherwise.
        if self.age(actor, delta, false)? || (timer_fired && self.store.is_deleted(actor)) {
            return Ok(());
        }

        if is_kind(Kind::Pawn) {
            let phase = self.profile_start();
            let result = self.pawn_physics(actor, delta);
            self.profile_phase("phase: pawn physics", phase);
            result?;
            if self.store.physics_of(actor) != Some(EPhysics::None) {
                let acceleration = self.store.vector(actor, Prop::Acceleration);
                self.set_vector(actor, Prop::OldAcceleration, acceleration);
            }
            if self.store.is_deleted(actor) {
                return Ok(());
            }
            let phase = self.profile_start();
            let result = self.pawn_tick_special(actor, delta);
            self.profile_phase("phase: movement animation", phase);
            result
        } else if is_kind(Kind::Mover) {
            self.mover_physics(actor, delta)?;
            self.actor_rotation(actor, delta)
        } else {
            let phase = self.profile_start();
            self.actor_physics(actor, delta)?;
            if self.store.is_deleted(actor) {
                return Ok(());
            }
            self.actor_rotation(actor, delta)?;
            self.profile_phase("phase: actor physics", phase);
            if is_kind(Kind::Controller) {
                let phase = self.profile_start();
                if is_kind(Kind::PlayerController) {
                    self.player_sight(actor, delta)?;
                } else {
                    self.controller_tick(actor, delta)?;
                }
                self.profile_phase("phase: controller tick", phase);
            }
            if is_kind(Kind::LineOfSightTrigger) {
                self.line_of_sight_trigger_tick42(actor)?;
            }
            if is_kind(Kind::SceneManager) {
                self.scene_tick(actor, delta)?;
            }
            Ok(())
        }
    }

    fn age(&mut self, actor: ObjectId, delta: f32, resting: bool) -> Result<bool, Error> {
        let life = self.store.float_of(actor, Prop::LifeSpan);
        if life == 0.0 {
            if resting {
                self.store.objects[actor.0 as usize].rest_unlimited35 = true;
                // Do not defer time for heads or accessories: their original
                // tick_interval514 bookkeeping must run even while resting.
                let obj=self.store.object(actor);
                if self.world.kinds514.get(obj.class_name.0 as usize)==Some(&1)
                    && self.script.states.rested_at(actor).is_some_and(|at|obj.written()<at) {
                    self.store.objects.karma92.mark_idle020(actor);
                }
            }
            return Ok(false);
        }
        let left = life - delta;
        self.store.set_unstamped(actor, Prop::LifeSpan, Value::Float(left));
        if left > 1e-4 {
            return Ok(false);
        }
        self.destroy(actor)?;
        Ok(true)
    }

    fn still_rests(&mut self, actor: ObjectId, active: bool, rested: Option<u64>) -> Result<bool, Error> {
        if rested.is_some_and(|at| self.store.object(actor).written() < at) {
            return Ok(true);
        }
        let rests = !active && self.rests(actor)?;
        self.script.states.set_rested(actor, rests.then_some(self.store.stamp));
        Ok(rests)
    }

    fn rests(&mut self, actor: ObjectId) -> Result<bool, Error> {
        if self.store.is_a(actor, Kind::LineOfSightTrigger)
            || self.has_animation(actor)
            || self.store.physics_of(actor) != Some(EPhysics::None)
        {
            return Ok(false);
        }
        if let Some(state) = self.script.states.of(actor)
            && (state.code.is_some()
                || state.sleep > 0.0
                || state.finish_anim.is_some()
                || state.finish_interpolation.is_some()
                || state.latent_move.is_some())
        {
            return Ok(false);
        }
        if self.cached_tick_active49(actor) { return Ok(false); }
        if self.store.rotator_of(actor, Prop::RotationRate) != [0; 3].into()
            && !self.store.flag_of(actor, Prop::bInterpolating)
            && (self.store.flag_of(actor, Prop::bRotateToDesired) || self.store.flag_of(actor, Prop::bFixedRotationDir))
        {
            return Ok(false);
        }
        Ok(!self.is_probing(actor, EProbe::Tick as u32)?)
    }

    fn fps_pawn_tick(&mut self, pawn: ObjectId, delta: f32) -> Result<Option<f32>, Error> {
        debug_assert!(self.store.is_a(pawn, Kind::FPSPawn));
        if let Some(controller) = self.store.object_of(pawn, Prop::Controller) {
            let now = self.level.map_or(0.0, |level| self.store.float_of(level, Prop::TimeSeconds));
            let rendered = self.store.float_of(pawn, Prop::LastRenderTime);
            if self.store.flag_of(controller, Prop::bStasis) {
                let wake = !self.store.flag_of(pawn, Prop::bSliderStasis) && rendered > 0.0 && rendered + delta >= now;
                if !wake {
                    return Ok(None);
                }
                self.event(controller, crate::states::Event::ComeOutOfStasis, [Value::Bool(false)])?;
                if self.store.flag_of(controller, Prop::bStasis) {
                    return Ok(None);
                }
            } else if self.store.flag_of(pawn, Prop::bAllowStasis) {
                let wait = self.store.float_of(pawn, Prop::TimeTillStasis);
                if wait > 0.0 && now - rendered > wait && !self.store.flag_of(controller, Prop::bPendingStasis) {
                    self.store.set(controller, Prop::bPendingStasis, Value::Bool(true));
                }
            }
        }
        let real_time = self.store.flag_of(pawn, Prop::bIgnoreTimeDilation)
            || self.store.object_of(pawn, Prop::Owner).is_some_and(|owner|
                self.store.is_a(owner, Kind::PlayerController) || self.is_player(owner));
        if real_time {
            let dilation = self.level.map_or(1.0, |level| self.store.float_of(level, Prop::TimeDilation));
            if dilation > 0.0 {
                return Ok(Some(delta / dilation));
            }
        }
        Ok(Some(delta))
    }

    pub fn tick_actors(&mut self, delta: f32) -> Result<(), Error> {
        self.world.frame += 1;
        let actors: Vec<ObjectId> = self.actors().filter(|&o| self.store.is_a(o, Kind::Actor)).collect();
        for actor in actors {
            self.tick_actor(actor, delta)?;
        }
        Ok(())
    }
}

const ACCELERATION_STEPS: f32 = 10.0;
const ACCELERATION_STEP: f32 = 0.1;

impl<L: LoaderRef> Vm<L> {
    pub(crate) fn autonomous_physics(&mut self, actor: ObjectId, delta: f32) -> Result<(), Error> {
        let acceleration = quantized_acceleration(self.store.vector(actor, Prop::Acceleration));
        self.set_vector(actor, Prop::Acceleration, acceleration);
        match self.store.physics_of(actor) {
            Some(EPhysics::None) => Ok(()),
            _ if self.store.is_a(actor, Kind::Pawn) => self.pawn_physics(actor, delta),
            _ if self.store.is_a(actor, Kind::Mover) => {
                self.mover_physics(actor, delta)?;
                self.actor_rotation(actor, delta)
            }
            _ => {
                self.actor_physics(actor, delta)?;
                self.actor_rotation(actor, delta)
            }
        }
    }
}

fn quantized_acceleration(acceleration: Vector) -> Vector {
    [0, 1, 2].map(|i| (acceleration[i] * ACCELERATION_STEPS) as i32 as f32 * ACCELERATION_STEP).into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn autonomous_physics_truncates_acceleration_to_tenths() {
        let rounded = quantized_acceleration([12.345, -0.07, -99.99].into());
        assert_eq!([rounded[0], rounded[1], rounded[2]], [123.0 * ACCELERATION_STEP, 0.0, -999.0 * ACCELERATION_STEP]);
    }
}
