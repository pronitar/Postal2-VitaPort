use p2_collision::{Primitive, mesh_box_check, pull_back_units, segment_cylinder};
use p2_math::Vector;
use crate::volumes::{OldZone, ZoneEvents};
use crate::world::trace;
use crate::{Error, Kind, LoaderRef, ObjectId, Prop, Vm};
use super::{Bases, CYLINDER_PULL_BACK, MOVE_TEST_ADJUST, MoveHit, Sweep, SweepActors, SweepAgainst, nearly_zero};

const WALL_NORMAL_Z: f32 = 0.7;

fn move_trace_flags(collide_actors: bool, collide_world: bool) -> u32 {
    let actors = if collide_actors { trace::PAWNS | trace::VOLUMES | trace::OTHERS } else { 0 };
    actors | if collide_world { trace::WORLD } else { 0 }
}

impl<L: LoaderRef> Vm<L> {
    pub(crate) fn sweep(&mut self, mover: ObjectId, sweep: Sweep, against: SweepAgainst, mut touches: Option<&mut Vec<MoveHit>>) -> MoveHit {
        let Sweep { start, delta, radius, height } = sweep;
        let SweepAgainst { world, actors, ignore_bases } = against;
        let length = delta.size();
        let mut best = MoveHit::NONE;
        if length < 1e-4 {
            return best;
        }
        let end = start + delta;
        let extent = Vector::new(radius, radius, height);
        if world {
            let key = crate::world::SweepKey83::new(start, end, radius, height, self.level);
            if let Some(hit) = self.world.sweeps83.lookup(&key) {
                best = hit;
            } else {
                let phase = self.profile_start();
                let bsp = self.trace_bsp(start, end, extent);
                self.profile_phase("sweep: bsp", phase);
                let phase = self.profile_start();
                // Both terrain and mesh hits use pull_back, clamped to [0,1]
                // for this exact segment length. A tie keeps BSP. Do not
                // skip dynamic actors, touches or queries needing hit details.
                let boxes = if bsp.is_some_and(|hit| hit.time == 0.0) && (end - start).size() > 1e-6 {
                    None
                } else {
                    self.trace_boxes(start, end, extent)
                };
                self.profile_phase("sweep: meshes and terrain", phase);
                // Keep the original strict comparison and BSP precedence on ties.
                if let Some(hit) = bsp && hit.time < best.time {
                    best = MoveHit { time: hit.time, normal: hit.normal, actor: self.level };
                }
                if let Some((actor, hit)) = boxes && hit.time < best.time {
                    best = MoveHit { time: hit.time, normal: hit.normal, actor };
                }
                self.world.sweeps83.record(key, best);
            }
        }
        let phase = self.profile_start();
        let skip_losing_tests = touches.is_none() && phase.is_none() && !self.diagnostics.count_work;
        let mut flags = move_trace_flags(self.store.flag_of(mover, Prop::bCollideActors), world);
        if actors == SweepActors::AllButPawns {
            flags &= !trace::PAWNS;
        }
        // The candidate list already checks bBlockNonZeroExtentTraces.
        // Shape queries below populate caches and do not write actor properties.
        let check_zero_extent = extent == Vector::ZERO;
        if actors != SweepActors::None && flags != 0 {
            let (low, high) = ([0, 1, 2].map(|i| start[i].min(end[i])), [0, 1, 2].map(|i| start[i].max(end[i])));
            let (nearby, total39) = self.sweep_entries39([low[0], low[1]], [high[0], high[1]], radius);
            self.count(crate::profiling::Work::Sweep);
            self.count_n(crate::profiling::Work::SweepCandidate, total39);
            // Most probes only see the floor or actors outside the swept box.
            // Read the mover flags once, only when a candidate survives.
            let mut blocking = None;
            let mesh_growth = Vector::new(radius + 1.0, radius + 1.0, height + 1.0);
            for other in nearby.iter().map(|e| e.actor) {
                self.count(crate::profiling::Work::SweepBlockingCandidate);
                if other == mover {
                    continue;
                }
                let bounds = self.placed_bounds(other);
                // Dynamic times are clamped to at least zero. Preserve lazy
                // bounds/shape population, including cached missing meshes.
                let cannot_win = skip_losing_tests && best.time == 0.0;
                if cannot_win && bounds.is_none() {
                    continue;
                }
                let read_cylinder = |vm: &Self| (
                    vm.store.vector(other, Prop::Location),
                    radius + vm.store.float_of(other, Prop::CollisionRadius),
                    height + vm.store.float_of(other, Prop::CollisionHeight),
                );
                let mut cylinder = None;
                let (min, max) = if let Some((min, max)) = bounds {
                    (min - mesh_growth, max + mesh_growth)
                } else {
                    let (centre, r, h) = read_cylinder(self);
                    cylinder = Some((centre, r, h));
                    let grow = Vector::new(r + 1.0, r + 1.0, h + 1.0);
                    (centre - grow, centre + grow)
                };
                if (0..3).any(|i| max[i] < low[i] || min[i] > high[i]) {
                    self.count(crate::profiling::Work::SweepBoundsReject);
                    continue;
                }
                if self.in_owner_chain(mover, other)
                    || self.store.is_deleted(other)
                    || !self.store.flag_of(other, Prop::bCollideActors)
                    || (check_zero_extent && !self.store.flag_of(other, Prop::bBlockZeroExtentTraces))
                    || !self.should_trace(other, Some(mover), flags)
                    || (ignore_bases && self.is_based_on(mover, other))
                {
                    continue;
                }
                let mover_flags = *blocking.get_or_insert_with(|| self.blocking(mover));
                let blocks = mover_flags.blocked_by(self.blocking(other)) && self.class_blocks(other, mover);
                if blocks && self.is_based_on(other, mover) {
                    continue;
                }
                if !blocks && touches.is_none() {
                    continue;
                }
                self.count(crate::profiling::Work::SweepTested);
                let shape = bounds.and_then(|_| self.fill_shape(other)).and_then(|placement| self.placed_shape(other, &placement));
                if cannot_win {
                    continue;
                }
                let hit = if let Some(shape) = shape {
                    let primitive = if shape.model { Primitive::Brush } else { Primitive::StaticMesh };
                    let back = pull_back_units(primitive, length) / length;
                    mesh_box_check([&*shape.boxes], start, end, extent).map(|hit| ((hit.time - back).clamp(0.0, 1.0), hit.normal))
                } else {
                    // Mesh bounds can exist even if fill_shape failed, so preserve the fallback.
                    let (centre, r, h) = cylinder.unwrap_or_else(|| read_cylinder(self));

                    let inside = (start[2] - centre[2]).abs() < h
                        && (start[0] - centre[0]).hypot(start[1] - centre[1]) < r;
                    if inside { None } else { segment_cylinder(start, end, centre, r, h).map(|hit| ((hit.time - CYLINDER_PULL_BACK).max(0.0), hit.normal)) }
                };
                let Some((time, normal)) = hit else { continue };
                if blocks {
                    if time < best.time {
                        best = MoveHit { time, normal, actor: Some(other) };
                    }
                } else if let Some(touches) = touches.as_deref_mut() {
                    touches.push(MoveHit { time, normal, actor: Some(other) });
                }
            }
            self.give_entries(nearby);
        }
        self.profile_phase("sweep: actors", phase);
        best
    }

    pub fn move_check(&mut self, actor: ObjectId, start: Vector, delta: Vector) -> Option<(f32, Vector, Option<ObjectId>)> {
        let (radius, height) = self.store.collision_size(actor);
        let hit = self.sweep(actor, Sweep { start, delta, radius, height }, SweepAgainst::WORLD_AND_ACTORS, None);
        (hit.time < 1.0).then_some((hit.time, hit.normal, hit.actor))
    }

    pub(crate) fn move_actor(&mut self, actor: ObjectId, delta: Vector, bases: Bases) -> Result<MoveHit, Error> {
        let start = self.store.vector(actor, Prop::Location);
        if nearly_zero(delta) {
            self.set_vector(actor, Prop::Location, start + delta);
            self.relocate(actor);
            self.volume_moved(actor);
            return Ok(MoveHit::NONE);
        }
        let collides = self.store.flag_of(actor, Prop::bCollideActors);
        let world = self.store.flag_of(actor, Prop::bCollideWorld);
        let mut touches = Vec::new();
        let against = SweepAgainst { world, actors: SweepActors::All, ignore_bases: bases == Bases::Ignore };
        let (moved, hit) = self.adjusted_sweep(actor, start, delta, against, collides.then_some(&mut touches));
        self.set_vector(actor, Prop::Location, start + moved);
        self.relocate(actor);
        let rotation = self.store.rotator_of(actor, Prop::Rotation);
        if !self.carry_attached(actor, start, moved, rotation, rotation)? {
            return Ok(MoveHit { time: 0.0, ..hit });
        }
        self.update_relative_location(actor);
        if let Some(other) = hit.actor
            && !self.is_based_on(actor, other)
        {
            let world_geometry = Some(other) == self.level || self.store.flag_of(other, Prop::bWorldGeometry);
            if !world_geometry {
                self.notify_bump(other, actor)?;
            }
            let wall = self.store.is_a(actor, Kind::Pawn) && hit.normal.z < WALL_NORMAL_Z && self.store.is_a(other, "StaticMeshActor");
            if !world_geometry || wall {
                self.notify_bump(actor, other)?;
            }
        }
        touches.sort_by(|a, b| a.time.total_cmp(&b.time));
        for touch in touches.into_iter().filter(|t| t.time < hit.time) {
            if self.store.is_deleted(actor) {
                break;
            }
            if let Some(other) = touch.actor {
                self.begin_touch(actor, other)?;
            }
        }
        if collides && !self.store.is_deleted(actor) {
            self.end_touches(actor)?;
        }
        self.set_zone(actor, ZoneEvents::Sent, OldZone::Region)?;
        Ok(hit)
    }

    pub(crate) fn adjusted_sweep(&mut self, actor: ObjectId, start: Vector, delta: Vector, against: SweepAgainst, touches: Option<&mut Vec<MoveHit>>) -> (Vector, MoveHit) {
        let (radius, height) = self.store.collision_size(actor);
        let test = delta + ((delta * (1.0 / delta.size())) * MOVE_TEST_ADJUST);
        let hit = self.sweep(actor, Sweep { start, delta: test, radius, height }, against, touches);
        let (moved, time) = pulled_back(delta, hit.time);
        (moved, MoveHit { time, ..hit })
    }
}

fn pulled_back(delta: Vector, test_time: f32) -> (Vector, f32) {
    if test_time >= 1.0 {
        return (delta, test_time);
    }
    let length = delta.size();
    let direction = delta * (1.0 / length);
    let reach = (length + MOVE_TEST_ADJUST) * test_time;
    if reach <= MOVE_TEST_ADJUST {
        return (Vector::ZERO, 0.0);
    }
    let test = delta + (direction * MOVE_TEST_ADJUST);
    ((test * test_time) - (direction * MOVE_TEST_ADJUST), (reach - MOVE_TEST_ADJUST) / length)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_sweep_keeps_first_hit_and_preserves_touch_collection() {
        use crate::Value;
        use p2_test_package::{PackageBuilder, PropertyType};
        use std::sync::Arc;

        let mut package = PackageBuilder::new("Fixture");
        let vector = package.struct_type("Vector");
        for axis in ["X", "Y", "Z"] {
            package.property(vector, axis, PropertyType::Float, 0);
        }
        let actor = package.class("Actor", None);
        package.property(actor, "Location", PropertyType::Struct(vector), 0);
        for name in ["CollisionRadius", "CollisionHeight"] {
            package.property(actor, name, PropertyType::Float, 0);
        }
        for name in ["bCollideActors", "bBlockActors", "bBlockNonZeroExtentTraces"] {
            package.property(actor, name, PropertyType::Bool, 0);
        }
        let dir = package.write_to_temp("zero-sweep").unwrap();
        let mut loader = p2_package::Loader::new(&dir, &["*.u".into()]).unwrap();
        loader.load_scripts().unwrap();
        let mut vm = Vm::new(Arc::new(loader));
        let class = vm.find_class("Fixture", "Actor").unwrap();
        let [mover, first, second, touch] = [(0.0, true), (20.0, true), (20.0, true), (45.0, false)].map(|(x, blocks)| {
            let id = vm.new_object(class, None);
            vm.store.set_vector(id, Prop::Location, Vector::new(x, 0.0, 0.0));
            vm.store.set(id, Prop::CollisionRadius, Value::Float(10.0));
            vm.store.set(id, Prop::CollisionHeight, Value::Float(10.0));
            vm.store.set(id, Prop::bCollideActors, Value::Bool(true));
            vm.store.set(id, Prop::bBlockNonZeroExtentTraces, Value::Bool(true));
            vm.store.set(id, Prop::bBlockActors, Value::Bool(blocks));
            id
        });
        let sweep = Sweep { start: Vector::ZERO, delta: Vector::new(90.0, 0.0, 0.0), radius: 10.0, height: 10.0 };
        let against = SweepAgainst::WORLD_AND_ACTORS;
        let normal = Vector::new(-1.0, 0.0, 0.0);
        let hit = |vm: &mut Vm<_>| {
            let result = vm.sweep(mover, sweep, against, None);
            (result.actor, result.time.to_bits(), result.normal)
        };
        assert_eq!(hit(&mut vm), (Some(first), 0, normal));
        vm.diagnostics.count_work = true;
        assert_eq!(hit(&mut vm), (Some(first), 0, normal));
        vm.diagnostics.count_work = false;
        let mut touches = Vec::new();
        assert_eq!(vm.sweep(mover, sweep, against, Some(&mut touches)).actor, Some(first));
        assert_eq!(touches.iter().map(|hit| hit.actor).collect::<Vec<_>>(), [Some(touch)]);
        vm.level = Some(second);
        let key = crate::world::SweepKey83::new(sweep.start, sweep.start + sweep.delta, sweep.radius, sweep.height, vm.level);
        let floor = Vector::new(0.0, 0.0, 1.0);
        vm.world.sweeps83.record(key, MoveHit { actor: vm.level, time: 0.0, normal: floor });
        assert_eq!(hit(&mut vm), (Some(second), 0, floor));
    }

    #[test]
    fn movers_and_world_geometry_follow_collide_world_alone() {
        for collide_actors in [false, true] {
            for collide_world in [false, true] {
                let flags = move_trace_flags(collide_actors, collide_world);
                assert_eq!(flags & (trace::MOVERS | trace::LEVEL_GEOMETRY) != 0, collide_world);
                assert_eq!(flags & (trace::PAWNS | trace::VOLUMES | trace::OTHERS) != 0, collide_actors);
                assert_eq!(flags & (trace::ONLY_PROJ_ACTOR | trace::BLOCKING), 0);
            }
        }
    }

    #[test]
    fn a_stop_inside_the_overshoot_is_pulled_back_and_counts_as_a_hit() {
        let delta = Vector::new(10.0, 0.0, 0.0);
        assert_eq!(pulled_back(delta, 1.0), (delta, 1.0));
        let (moved, time) = pulled_back(delta, 11.0 / 12.0);
        assert!((moved.x - 9.0).abs() < 1e-4 && (time - 0.9).abs() < 1e-4);
        assert_eq!(pulled_back(delta, 2.0 / 12.0), (Vector::ZERO, 0.0));
    }
}
