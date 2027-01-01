mod shapes;
mod kbs;

use std::collections::BTreeMap;
use std::sync::Arc;

use p2_assets::{KMeshProps, read_kmesh_props, read_static_mesh};
use p2_package::Package;
use p2_physics::{BodyId, BodyParams, Impact, Shape, StaticId, World};
use rustc_hash::{FxHashMap, FxHashSet};

use p2_math::{Rotator, Vector, quat_to_rotator, rotator_to_quat};
use p2_math::matrix_to_quat;
use crate::enums::{EDrawType, EPhysics};
use crate::native_id::Native;
use crate::interp::float;
use crate::natives::{bool_arg, float_arg, vec3};
use crate::object_table::ObjectTable;
use crate::profiling::Work;
use crate::{Error, LoaderRef, ObjectId, Value, Vm, Prop};

pub(crate) const IMPULSE_SCALE: f32 = 0.01;
const MAX_KARMA_TICK: f32 = 0.05;
const OLD_CORPSE_TICKS: u32 = 1000;
const FORCE_SCALE: f32 = p2_physics::UNITS_PER_METER;
const TORQUE_SCALE: f32 = p2_physics::UNITS_PER_METER * p2_physics::UNITS_PER_METER;

#[derive(Default)]
pub(crate) struct Karma {
    joint_actors: Vec<ObjectId>,
    joints: BTreeMap<ObjectId, kbs::Link>,
    pub(crate) world: Option<World>,
    impacts: Vec<Impact>,
    gravity_pulls: Vec<(BodyId, Vector)>,
    bodies: BTreeMap<ObjectId, Body>,
    pub(crate) actors: FxHashMap<BodyId, ObjectId>,
    pub(crate) ragdolls: crate::ragdoll::Ragdolls,
    pub(crate) limbs: crate::limbs::Limbs,
    pub(crate) boltons: crate::bolton::Boltons,
    failed: FxHashSet<ObjectId>,
    meshes: ObjectTable<Option<Arc<MeshShape>>>,
    static_usx_props: FxHashMap<ObjectId, Option<KMeshProps>>,
    wreck_usx020: FxHashMap<ObjectId, Option<Arc<MeshShape>>>,
    movers: FxHashMap<ObjectId, (Option<Body>,u64)>,
    statics: FxHashMap<ObjectId, Vec<StaticId>>,
}

impl Karma {
    pub(crate) fn for_next_level(&mut self) -> Self {
        Self { ragdolls: self.ragdolls.for_next_level(), ..Default::default() }
    }
}

impl<L: LoaderRef> Vm<L> {
    pub fn karma_census(&mut self) -> String {
        let (wakes, [moved, turned]) = self.karma.world.as_mut().map_or_else(Default::default, |world| (std::mem::take(&mut world.wakes), std::mem::take(&mut world.rest_broken)));
        let Some(world) = &self.karma.world else { return String::new() };
        let count = |bodies: &mut dyn Iterator<Item = (ObjectId, BodyId)>| {
            let (mut actors, mut parts, mut awake) = (FxHashSet::default(), 0, 0);
            for (actor, id) in bodies {
                actors.insert(actor);
                parts += 1;
                awake += usize::from(!world.is_sleeping(id));
            }
            (actors.len(), parts, awake)
        };
        let (ragdolls, parts, parts_awake) = count(&mut self.karma.ragdolls.bodies());
        let slow = self.karma.ragdolls.bodies().filter(|&(_, id)| !world.is_sleeping(id) && world.is_slow(id)).count();
        let (old, old_awake) = self.karma.ragdolls.bodies_older_than(OLD_CORPSE_TICKS).fold((0, 0), |(parts, awake), id| (parts + 1, awake + usize::from(!world.is_sleeping(id))));
        let (limbs, _, limbs_awake) = count(&mut self.karma.limbs.bodies());
        let flying = self.karma.limbs.bodies().filter(|&(actor, _)| self.store.physics_of(actor) == Some(EPhysics::Projectile)).count();
        let (others, _, others_awake) = count(&mut self.karma.bodies.iter().map(|(&actor, body)| (actor, body.id)));
        format!(
            "{ragdolls} ragdolls of {parts} parts ({parts_awake} awake, {slow} of them slow; over {OLD_CORPSE_TICKS} ticks old: {old} parts, {old_awake} awake), {wakes} wake calls, rest broken {moved} times by a move and {turned} by a turn, {limbs} limbs and bolt-ons ({limbs_awake} awake, {flying} flying), {others} other bodies ({others_awake} awake)"
        )
    }
}

/// Retail gives level meshes without `KPhysicsProps` no simple collision; our movers get a hull.
#[derive(Clone, Copy, PartialEq, Eq)]
enum WithoutProps {
    Skip,
    Hull,
}

#[derive(Clone, Copy)]
struct Body {
    id: BodyId,
    location: Vector,
    rotation: Rotator,
}

pub(crate) struct MeshShape {
    props: Option<KMeshProps>,
    use_simple_collision: bool,
    min: Vector,
    max: Vector,
    pub(crate) points: Vec<[f32; 3]>,
}

struct Params {
    mass: f32,
    linear_damping: f32,
    angular_damping: f32,
    start_enabled: bool,
    stay_upright: bool,
    allow_rotate: bool,
    friction: f32,
    restitution: f32,
}

impl<L: LoaderRef> Vm<L> {
    pub fn karma_actors(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.karma.bodies.keys().copied()
    }

    pub(crate) fn karma_tick(&mut self, delta: f32) -> Vec<(String, Error)> {
        let phase = self.profile_start();
        let (mut actors, mut ragdolls, mut flying) = (Vec::new(), Vec::new(), Vec::new());
        // Preserve actor_ids order. No mutation of the Object itself on
        // classification, so an idle page stays shared during autosave.
        for w in 0..self.store.objects.karma92.words() {
          let mut pending=self.store.objects.karma92.pending(w);
          while pending!=0 {
            let at=pending.trailing_zeros();
            pending&=pending-1;
            let o=ObjectId(w as u32*32+at);
            let list = match self.store.physics_of(o) {
                Some(EPhysics::Karma) => &mut actors,
                Some(EPhysics::KarmaRagDoll) => &mut ragdolls,
                Some(EPhysics::Projectile) => &mut flying,
                _ => {
                    self.store.objects.karma92.sleep(w,1u32<<at);
                    continue;
                }
            };
            if self.store.is_a(o, crate::Kind::Actor) && !self.store.is_deleted(o) {
                list.push(o);
            }
          }
        }
        let gone: Vec<ObjectId> = self.karma.bodies.keys().filter(|&&a| self.store.is_deleted(a) || self.store.physics_of(a) != Some(EPhysics::Karma)).copied().collect();
        for actor in gone {
            self.remove_karma_body(actor);
        }
        for &actor in &actors {
            self.karma_body(actor);
        }
        if !self.karma.joint_actors.is_empty() { self.kbs_tick(); }
        self.ragdolls_before_step(ragdolls);
        self.ragdoll_leftover_hits();
        let mut errors = self.limbs_before_step(flying, delta.min(MAX_KARMA_TICK));
        self.karma_movers_tick();
        self.karma_gravity();
        self.profile_phase("karma: before step", phase);
        let phase = self.profile_start();
        let Some(world) = &mut self.karma.world else { return errors };
        if self.karma.bodies.is_empty() && self.karma.ragdolls.is_empty() && self.karma.limbs.is_empty() {
            return errors;
        }
        let timed = self.diagnostics.count_work.then(std::time::Instant::now);
        world.step_into(delta.min(MAX_KARMA_TICK), &mut self.karma.impacts);
        if let Some(started) = timed {
            self.count_n(Work::KarmaStepMicros, usize::try_from(started.elapsed().as_micros()).unwrap_or(usize::MAX));
        }
        self.profile_phase("karma: step", phase);
        let phase = self.profile_start();
        let mut impacts = std::mem::take(&mut self.karma.impacts);
        let part = self.profile_start();
        errors.extend(self.ragdolls_after_step());
        self.profile_phase("karma: ragdolls after step", part);
        let part = self.profile_start();
        errors.extend(self.limbs_after_step());
        self.profile_phase("karma: limbs after step", part);
        let bodies: Vec<(ObjectId, BodyId)> = self.karma.bodies.iter().map(|(&actor, body)| (actor, body.id)).collect();
        for (actor, id) in bodies {
            if let Err(e) = self.follow_body(actor, id) {
                errors.push((self.store.object(actor).path.clone(), e));
            }
        }
        for impact in impacts.drain(..) {
            let Some(&actor) = self.karma.actors.get(&impact.body) else { continue };
            let threshold = self.store.object_of(actor, Prop::KParams).map_or(f32::MAX, |k| self.store.float_of(k, Prop::KImpactThreshold));
            let speed = impact.velocity.size();
            if self.store.is_deleted(actor) || speed <= threshold {
                continue;
            }
            let other = impact.other.and_then(|other| self.karma.actors.get(&other).copied());
            let args = vec![Value::Object(other), Value::Vector(impact.position), Value::Vector(impact.velocity), Value::Vector(impact.normal)];
            if let Err(e) = self.event(actor, crate::states::Event::KImpact, args) {
                errors.push((self.store.object(actor).path.clone(), e));
            }
        }
        if self.karma.impacts.is_empty() && self.karma.impacts.capacity() < impacts.capacity() {
            self.karma.impacts = impacts;
        }
        self.profile_phase("karma: after step", phase);
        errors
    }

    pub(crate) fn karma_physics_changed(&mut self, actor: ObjectId, old: Option<EPhysics>) {
        if old == Some(EPhysics::Karma) {
            self.remove_karma_body(actor);
        }
        self.ragdoll_physics_changed(actor, old);
        if self.store.physics_of(actor) == Some(EPhysics::Karma) {
            self.karma.failed.remove(&actor);
            self.karma_body(actor);
        }
    }

    fn follow_body(&mut self, actor: ObjectId, id: BodyId) -> Result<(), Error> {
        let Some(world) = self.karma.world.as_mut() else { return Ok(()) };
        if world.is_sleeping(id) {
            self.set_vector(actor, Prop::Velocity, [0.0; 3].into());
            return Ok(());
        }
        let max_speed = self.store.get(actor, Prop::KarmaMaxSpeed).as_ref().map_or(2500.0, float);
        world.limit_speed(id, max_speed);
        let (Some((location, quat)), Some(velocity)) = (world.pose(id), world.velocity(id)) else { return Ok(()) };
        let rotation = quat_to_rotator(quat);
        self.set_vector(actor, Prop::Velocity, velocity);
        let shown = (self.store.vector(actor, Prop::Location), self.store.rotator_of(actor, Prop::Rotation));
        // Accumulate below-threshold motion in Rapier, relative to the last
        // displayed pose. Do not write a rounded pose back into the solver.
        if !self.karma.joints.is_empty() && (location - shown.0).size() < 0.25 {
            let close = |a: i32, b: i32| (a.wrapping_sub(b) as i16).unsigned_abs() <= 10;
            if close(rotation.yaw, shown.1.yaw) && close(rotation.pitch, shown.1.pitch)
                && close(rotation.roll, shown.1.roll)
                && self.karma.joints.values().any(|j| j.endpoints.0 == id || j.endpoints.1 == Some(id)) {
                return Ok(());
            }
        }
        if shown != (location, rotation) && self.check_encroachment(actor, location, rotation)? {
            return Ok(());
        }
        self.set_vector(actor, Prop::Location, location);
        self.store.set(actor, Prop::Rotation, Value::Rotator(rotation));
        self.relocate(actor);
        let moved = self.karma.bodies.get_mut(&actor).is_some_and(|body| {
            let moved = body.location != location;
            (body.location, body.rotation) = (location, rotation);
            moved
        });
        if !moved {
            return Ok(());
        }
        self.update_touching(actor)?;
        self.set_zone(actor, crate::volumes::ZoneEvents::Sent, crate::volumes::OldZone::Region)
    }

    fn karma_body(&mut self, actor: ObjectId) -> Option<BodyId> {
        if self.store.physics_of(actor) != Some(EPhysics::Karma) || self.store.is_deleted(actor) || self.karma.failed.contains(&actor) {
            return None;
        }
        let (location, rotation) = (self.store.vector(actor, Prop::Location), self.store.rotator_of(actor, Prop::Rotation));
        if let Some(body) = self.karma.bodies.get_mut(&actor) {
            let id = body.id;
            if (body.location, body.rotation) != (location, rotation) {
                (body.location, body.rotation) = (location, rotation);
                if let Some(world) = &mut self.karma.world {
                    let quat = rotator_to_quat(rotation);
                    world.set_pose(id, location, quat);
                }
            }
            return Some(id);
        }
        // A joint is a constraint, never a free body. Discover it once per level.
        // A normal hinge has one free axis. The physics builder validates the authored frames.
        let world_hinge = self.store.is_a(actor, "KHinge")
            && self.store.object_of(actor, "KConstraintActor2").is_none()
            && matches!(self.store.get(actor, "KHingeType"), Some(Value::Byte(0)))
            && self.store.object_of(actor, "KConstraintActor1").is_some_and(|body| {
                body != actor && !self.store.is_deleted(body)
                    && self.store.physics_of(body) == Some(EPhysics::Karma)
            });
        if world_hinge || self.store.is_a(actor, "KBSJoint") {
            if !self.karma.joint_actors.contains(&actor) { self.karma.joint_actors.push(actor); }
            self.karma.failed.insert(actor);
            return None;
        }
        let Some(params) = self.karma_params(actor) else {
            self.diagnostics.log.push(format!("(Karma:) physKarma: Actor has no KParams: {}", self.store.object(actor).path));
            self.karma.failed.insert(actor);
            return None;
        };
        // Repair a 4.10 save only on first body creation in the office.
        // The obsolete unit cube settled one unit above the -1724 floor.
        // A genuine ladder cannot rest there, even on its side.
        let (location,rotation)=if (location.z+1723.01).abs()<0.1
            && (location.x+3924.).abs()<64. && (location.y+20.).abs()<64.
            && self.store.object(actor).path.eq_ignore_ascii_case("Greenbelt1.KActor8")
            && self.store.object_of(actor,Prop::StaticMesh).is_some_and(|id|
                self.store.object(id).path.eq_ignore_ascii_case("Zo_Industry_Meshes.warehouse.zo_warehouse_ladder"))
        {
            let at=Vector::new(-3924.,-20.,-1560.);
            let facing=Rotator {pitch:0,yaw:18432,roll:0};
            self.set_vector(actor,Prop::Location,at);
            self.store.set(actor,Prop::Rotation,Value::Rotator(facing));
            self.relocate(actor);
            (at,facing)
        } else {(location,rotation)};
        let mut settle_patrol411 = false;
        let mut shapes = self.karma_shapes(actor, &mut settle_patrol411);
        self.clear_hinge_ceiling020(actor, rotation, &mut shapes);
        if let Some(safe) = self.saved_wreck_floor020(actor, location, rotation, &shapes) {
            match self.far_move_actor(actor, safe, crate::Encroachment::Checked) {
                Ok(true) => self.diagnostics.log.push(format!("Karma restored wreck {} above BSP at {:?}", self.store.object(actor).path, self.store.location(actor))),
                Ok(false) => (),
                Err(error) => self.diagnostics.log.push(format!("Karma wreck recovery {}: {error}", self.store.object(actor).path)),
            }
        }
        let body = BodyParams {
            shapes,
            location: self.store.location(actor),
            rotation: rotator_to_quat(rotation),
            mass: params.mass,
            linear_damping: params.linear_damping,
            angular_damping: params.angular_damping,
            friction: params.friction,
            restitution: params.restitution,
            asleep: !params.start_enabled && !settle_patrol411,
            stay_upright: params.stay_upright,
            allow_yaw: params.allow_rotate,
        };
        self.karma_world();
        let world = self.karma.world.as_mut()?;
        let id = world.add_body(&body);
        self.karma.bodies.insert(actor, Body { id, location: body.location, rotation });
        self.karma.actors.insert(id, actor);
        Some(id)
    }

    fn saved_wreck_floor020(&mut self, actor: ObjectId, at: Vector, rotation: Rotator, shapes: &[Shape]) -> Option<Vector> {
        // Restrict repair to a restored, settled wreck that is demonstrably inside CSG.
        // The script's OldLocation is the start of its explosion, not a proven safe pose.
        if !self.store.flag_of(actor, "bStasis") || !self.store.flag_of(actor, "bBlownUp")
            || self.store.flag_of(actor, Prop::bCollideWorld) || self.store.flag_of(actor, Prop::bCollideWhenPlacing)
            || !self.store.is_a(actor, "CarExplodable") || !at.size().is_finite()
            || !self.solid_at020(at)? || shapes.len() < 2
        { return None; }
        let name = self.store.object(actor).path.strip_prefix("__pcslot59.")?;
        let original = format!("{}.{name}", self.map_name);
        let current_mesh = self.store.object_of(actor, Prop::StaticMesh)?;
        if self.store.object_of(actor, "BrokenStaticMesh") != Some(current_mesh) { return None; }
        let (source, index) = self.side_export(&original)?;
        let (pkg, export) = (&source.package, source.package.exports.get(index)?);
        if p2_script::class_name(pkg, export) != self.store.name(self.store.object(actor).class_name) { return None; }
        let original = pkg.read_object(&source.data, export).ok()?;
        let p2_package::TagValue::Object(mesh) = original.property(pkg, "BrokenStaticMesh")? else { return None };
        if pkg.object_name(*mesh)? != self.store.object(current_mesh).path.rsplit('.').next()? { return None; }
        let p2_package::TagValue::Struct { data, .. } = original.property(pkg, "Location")? else { return None };
        let mut reader = p2_package::Reader::new(data);
        let origin = Vector::new(reader.f32().ok()?, reader.f32().ok()?, reader.f32().ok()?);
        const MAX_DRIFT: f32 = 64.0;
        const MAX_CORRECTION: f32 = 256.0;
        if !origin.size().is_finite() || (origin.x - at.x).hypot(origin.y - at.y) > MAX_DRIFT
            || !(0.0..=MAX_CORRECTION).contains(&(origin.z - at.z))
            || self.solid_at020(origin)?
        { return None; }

        // Prove the original support and the floor over the saved wreck are the same plane.
        let authored = self.bsp_line94(origin, origin - Vector::new(0.0, 0.0, 32.0))?;
        let over = Vector::new(at.x, at.y, origin.z + 8.0);
        let floor = self.bsp_line94(over, at)?;
        if authored.normal.z < 0.99 || floor.normal.z < 0.99
            || (authored.location.z - floor.location.z).abs() > 0.5
        { return None; }

        // The restored authored parts are available. Preserve the actual saved orientation
        // and move up only far enough for the lowest point of the rotated hulls to clear.
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for shape in shapes {
            let Shape::Hull(points) = shape else { return None };
            for point in points {
                let point = rotation.rotate((*point).into());
                if !point.size().is_finite() { return None; }
                for i in 0..3 {
                    lo[i] = lo[i].min(point[i]);
                    hi[i] = hi[i].max(point[i]);
                }
            }
        }
        let z = floor.location.z - lo[2] + 1.0;
        if !(0.0..=MAX_CORRECTION).contains(&(z - at.z)) { return None; }
        let safe = Vector::new(at.x, at.y, z);
        let centre = safe + Vector::from([0, 1, 2].map(|i| (lo[i] + hi[i]) * 0.5));
        let extent = Vector::from([0, 1, 2].map(|i| (hi[i] - lo[i]) * 0.5));
        (!self.world_encroached(centre, extent)).then_some(safe)
    }

    fn clear_hinge_ceiling020(&self, actor: ObjectId, facing: Rotator, shapes: &mut [Shape]) {
        // A thin upright leaf can otherwise be pinched by the slab it was fitted under.
        // Correct a small overlap only when the whole leaf has the same horizontal ceiling.
        let [Shape::Hull(points)] = shapes else { return };
        if points.len() != 8 || !self.store.is_a(actor, "KActor") { return; }
        let bounds = |initial, combine: fn(f32, f32) -> f32| -> [f32; 3] {
            [0, 1, 2].map(|i| points.iter().map(|p| p[i]).fold(initial, combine))
        };
        let (lo, hi) = (bounds(f32::INFINITY, f32::min), bounds(f32::NEG_INFINITY, f32::max));
        let span: [f32; 3] = [0, 1, 2].map(|i| hi[i] - lo[i]);
        let long = usize::from(span[1] > span[0]);
        if span[2] < 64.0 || span[1 - long] > span[long] * 0.25
            || points.iter().any(|p| (0..3).any(|i| p[i] != lo[i] && p[i] != hi[i]))
        { return; }
        let Some(hinge) = self.actors().find(|&joint| {
            self.store.is_a(joint, "KHinge") && !self.store.is_deleted(joint)
                && matches!(self.store.get(joint, "KHingeType"), Some(Value::Byte(0)))
                && self.store.object_of(joint, "KConstraintActor2").is_none()
                && self.store.object_of(joint, "KConstraintActor1") == Some(actor)
                && ["KPriAxis1", "KPriAxis2"].into_iter().all(|key|
                    self.store.vector(joint, key).safe_normal().z.abs() > 0.99)
        }) else { return };
        const MAX_OVERLAP: f32 = 4.0;
        const CLEARANCE: f32 = 0.5;
        let upright = Rotator { pitch: 0, yaw: facing.yaw, roll: 0 };
        let pin = self.store.vector(hinge, "KPos1") * p2_physics::UNITS_PER_METER;
        // The end post of a modular fence crosses the rotation axis. A box extending
        // all the way to the pin pushes against that post on every solver step, even at
        // rest. Leave a small collar free on the hinged edge of thin upright leaves.
        let pin_local: [f32; 3] = pin.into();
        let width = span[1 - long];
        let axis = pin_local[long];
        if width > 0.0 && width <= span[long] / 24.0
            && (lo[2]..=hi[2]).contains(&pin_local[2])
            && (lo[1-long]..=hi[1-long]).contains(&pin_local[1-long])
        {
            // Only make room for a matching modular jamb at the authored hinge.
            // A free-standing panel, or an unrelated wall, keeps its full collision.
            let post = self.store.location(hinge);
            let mesh = self.store.object_of(actor, Prop::StaticMesh);
            let has_jamb = mesh.is_some() && self.actors().any(|a| {
                if a == actor || self.store.is_deleted(a)
                    || self.store.object_of(a, Prop::StaticMesh) != mesh
                    || !self.store.flag_of(a, Prop::bStatic)
                    || !self.store.flag_of(a, Prop::bBlockKarma)
                { return false; }
                let delta = post - self.store.location(a);
                delta.x.abs() <= CLEARANCE && delta.y.abs() <= CLEARANCE
                    && (delta.z - pin.z).abs() <= CLEARANCE
            });
            let collar = width + CLEARANCE;
            if has_jamb {
            if (hi[long] - axis).abs() <= CLEARANCE {
                for p in points.iter_mut() { p[long] = p[long].min(axis - collar); }
            } else if (lo[long] - axis).abs() <= CLEARANCE {
                for p in points.iter_mut() { p[long] = p[long].max(axis + collar); }
            }
            }
        }
        let pivot = self.store.location(hinge) - upright.rotate(pin);
        let mut ceiling = None::<f32>;
        for t in [0.2, 0.5, 0.8] {
            let mut probe = [0, 1, 2].map(|i| 0.5 * (lo[i] + hi[i]));
            probe[long] = lo[long] + t * span[long];
            probe[2] = hi[2];
            let top = pivot + upright.rotate(probe.into());
            let Some(hit) = self.bsp_line94(top - Vector::new(0.0, 0.0, 2.0 * MAX_OVERLAP),
                top + Vector::new(0.0, 0.0, MAX_OVERLAP)) else { return };
            if hit.normal.z > -0.99 || !(0.0..=MAX_OVERLAP).contains(&(top.z - hit.location.z))
                || ceiling.is_some_and(|z| (z - hit.location.z).abs() > 0.1)
            { return; }
            ceiling = Some(hit.location.z);
        }
        let Some(ceiling) = ceiling else { return };
        let top = ceiling - pivot.z - CLEARANCE;
        for point in points { point[2] = point[2].min(top); }
    }

    pub(crate) fn karma_world(&mut self) {
        if self.karma.world.is_some() {
            return;
        }
        let phase = self.profile_start();
        let mut world = World::new(crate::physics::DEFAULT_GRAVITY);
        for crate::world::LevelMesh { vertices, triangles } in self.level_meshes() {
            if let Err(e) = world.add_static_mesh(&vertices, triangles) {
                self.diagnostics.log.push(format!("Karma level geometry: {e}"));
            }
        }
        let mut errors600=Vec::new();
        self.visit_terrain600(|positions,faces|{
            if let Err(e)=world.add_static_mesh(positions,faces){
                errors600.push(format!("Karma terrain geometry: {e}"));
            }
        });
        self.diagnostics.log.extend(errors600);
        self.karma.world = Some(world);
        let models: Vec<ObjectId> = self
            .actors()
            .filter(|&a| !self.store.is_deleted(a) && (self.store.is_a(a, crate::Kind::Mover) || self.store.flag_of(a, Prop::bBlockKarma) || self.karma_solid_mesh(a)))
            .collect();
        for actor in models {
            self.karma_update_model(actor);
        }
        self.profile_phase("load: karma world", phase);
    }

    fn karma_solid_mesh(&self, actor: ObjectId) -> bool {
        self.store.flag_of(actor, Prop::bStatic)
            && !self.store.flag_of(actor, Prop::bHidden)
            && self.draw_type_of(actor) == Some(EDrawType::StaticMesh)
            && self.store.object_of(actor, Prop::StaticMesh).is_some()
    }

    fn karma_solid_shapes(&mut self, actor: ObjectId) -> Option<(Vec<Shape>, Vector, [f32; 4])> {
        let mesh = self.store.object_of(actor, Prop::StaticMesh).and_then(|mesh| self.karma_mesh(mesh))?;
        if mesh.use_simple_collision && mesh.props.is_some() {
            return self.karma_placed_shapes(actor, WithoutProps::Skip);
        }
        let placement = self.fill_shape(actor)?;
        let triangles = self.placed_shape(actor, &placement)?.lines.triangles().to_vec();
        (!triangles.is_empty()).then(|| (vec![Shape::Mesh(triangles)], Vector::ZERO, [0.0, 0.0, 0.0, 1.0]))
    }

    /// As retail any `bBlockKarma` actor has a Karma model, except that pawns get none here.
    fn karma_update_model(&mut self, actor: ObjectId) {
        if let Some(ids) = self.karma.statics.remove(&actor)
            && let Some(world) = &mut self.karma.world
        {
            for id in ids {
                world.remove_static(id);
            }
        }
        let volume = self.store.is_a(actor, crate::Kind::BlockingVolume);
        if self.store.is_a(actor, crate::Kind::Pawn) {
            return;
        }
        if !volume && (self.store.is_a(actor, crate::Kind::Mover) || !self.store.flag_of(actor, Prop::bStatic)) {
            if let Some((Some(body),_)) = self.karma.movers.insert(actor, (None,0))
                && let Some(world) = &mut self.karma.world
            {
                world.remove_body(body.id);
            }
            return;
        }
        let block = self.store.flag_of(actor, Prop::bBlockKarma);
        if !(block || self.karma_solid_mesh(actor)) || matches!(self.store.physics_of(actor), Some(EPhysics::Karma | EPhysics::KarmaRagDoll)) {
            return;
        }
        let added: Vec<_> = if volume {
            let Some(points) = self.karma_blocking_hull(actor) else { return };
            let Some(world) = &mut self.karma.world else { return };
            vec![world.add_static_hull(&points)]
        } else {
            if self.store.object_of(actor, Prop::StaticMesh).is_none() {
                return;
            }
            // Three steel walls, open on the door side. The general bounding
            // box would seal the entrance and a missing shell lets doors spin.
            let shell411=self.store.object_of(actor,Prop::StaticMesh)
                .filter(|&m|self.store.object(m).path.eq_ignore_ascii_case("Zo_Greenbelt_Meshes.Junk.zo_dumpster"));
            let shapes=if let Some(mesh)=shell411 && self.karma_mesh(mesh).is_none(){
                use p2_assets::{AggGeom,BoxElem};
                let wall=|p,size|BoxElem{tm:[[0.,0.,1.,0.],[0.,1.,0.,0.],[-1.,0.,0.,0.],p],size};
                let props=KMeshProps{inertia_tensor:[25.791636,-0.0050858846,-0.005623129,58.254093,-3.0069784e-6,63.611767],
                    com_nudge:[-1.7052641,-0.00014202006,3.1969247],
                    geom:AggGeom{boxes:vec![
                        wall([-0.09121895,3.755569,3.197879,1.],[6.395758,0.15112567,15.203405]),
                        wall([-0.09121895,-3.754115,3.197879,1.],[6.395758,0.15112615,15.203405]),
                        wall([-7.59775,-0.0032930374,3.1934407,1.],[6.3868814,7.351346,0.17146015])
                    ],..Default::default()}};
                let p=self.drawn_placement(actor);
                let zero=Vector::new(0.,0.,0.);
                Some((shapes::mesh_shapes(Some(&props),(zero,zero),p.scale,p.pre_pivot),p.location,
                    matrix_to_quat(p.rotation.axes().map(Vector::from))))
            }else if block { self.karma_placed_shapes(actor, WithoutProps::Skip) } else { self.karma_solid_shapes(actor) };
            let Some((shapes, location, rotation)) = shapes else { return };
            let Some(world) = &mut self.karma.world else { return };
            shapes.iter().map(|shape| world.add_static_shape(shape, location, rotation)).collect()
        };
        let mut ids = Vec::new();
        for result in added {
            match result {
                Ok(id) => ids.push(id),
                Err(e) => self.diagnostics.log.push(format!("Karma static model {}: {e}", self.store.object(actor).path)),
            }
        }
        if !ids.is_empty() {
            self.karma.statics.insert(actor, ids);
        }
    }

    fn karma_follower_blocks(&self, actor: ObjectId) -> bool {
        if self.store.is_deleted(actor) {
            return false;
        }
        if self.store.is_a(actor, crate::Kind::Mover) {
            return self.store.flag_of(actor, Prop::bCollideActors) && self.store.flag_of(actor, Prop::bBlockActors);
        }
        self.store.flag_of(actor, Prop::bBlockKarma)
            && self.store.object_of(actor, Prop::StaticMesh).is_some()
            && !matches!(self.store.physics_of(actor), Some(EPhysics::Karma | EPhysics::KarmaRagDoll))
    }

    fn karma_gravity(&mut self) {
        if self.karma.world.is_none() {
            return;
        }
        let mut pulls = std::mem::take(&mut self.karma.gravity_pulls);
        let base = crate::physics::DEFAULT_GRAVITY.z;
        let props = self.karma.bodies.iter().map(|(&actor, body)| (actor, body.id));
        // All links of one skeleton share the same PhysicsVolume for this step.
        let mut last = None;
        let mut gravity = Vector::ZERO;
        pulls.extend(props.chain(self.karma.ragdolls.bodies()).map(|(actor, id)| {
            if last != Some(actor) {
                gravity = self.gravity_of(actor);
                last = Some(actor);
            }
            (id, gravity)
        }));
        let world = self.karma.world.as_mut().expect("Karma world present");
        for (id, pull) in pulls.drain(..) {
            world.set_gravity_scale(id, pull.z / base);
            if pull.x != 0.0 || pull.y != 0.0 {
                world.add_acceleration(id, Vector::new(pull.x, pull.y, 0.0));
            }
        }
        self.karma.gravity_pulls = pulls;
    }

    /// Unlike retail, every mover that blocks actors blocks Karma bodies, not only those with `bBlockKarma`.
    fn karma_movers_tick(&mut self) {
        let movers: Vec<ObjectId> = self.karma.movers.iter().filter_map(|(&id,(_,at))|{
            let obj=self.store.object(id);
            (obj.written()>=*at || self.store.is_deleted(id)).then_some(id)
        }).collect();
        for mover in movers {
            let deleted = self.store.is_deleted(mover);
            let blocks = self.karma_follower_blocks(mover);
            let (location, rotation) = (self.store.vector(mover, Prop::Location), self.store.rotator_of(mover, Prop::Rotation));
            let body = match (self.karma.movers.get(&mover).and_then(|entry|entry.0), blocks) {
                (Some(body), false) => {
                    if let Some(world) = &mut self.karma.world {
                        world.remove_body(body.id);
                    }
                    None
                }
                (Some(body), true) => {
                    if (body.location, body.rotation) != (location, rotation)
                        && let Some(world) = &mut self.karma.world
                    {
                        let quat = matrix_to_quat(rotation.axes().map(Vector::from));
                        world.move_mover(body.id, location, quat);
                    }
                    Some(Body { id: body.id, location, rotation })
                }
                (None, true) => {
                    let Some(body) = self.karma_mover_body(mover) else {
                        self.karma.movers.remove(&mover);
                        continue;
                    };
                    Some(body)
                }
                (None, false) => None,
            };
            if deleted {
                self.karma.movers.remove(&mover);
            } else {
                self.karma.movers.insert(mover, (body,self.store.stamp()));
            }
        }
    }

    pub(crate) fn karma_mover_spawned(&mut self, actor: ObjectId) {
        if self.karma.world.is_some() && (self.store.is_a(actor, crate::Kind::Mover) || self.store.flag_of(actor, Prop::bBlockKarma)) {
            self.karma_update_model(actor);
        }
    }

    fn karma_mover_body(&mut self, mover: ObjectId) -> Option<Body> {
        let path = self.store.object(mover).path.clone();
        let shapes = if self.store.flag_of(mover, Prop::bBlockKarma) {
            let without_props = if self.store.is_a(mover, crate::Kind::Mover) { WithoutProps::Hull } else { WithoutProps::Skip };
            self.karma_placed_shapes(mover, without_props)
        } else {
            self.body_triangles(mover).filter(|(triangles, _)| !triangles.is_empty()).map(|(triangles, placement)| {
                (vec![Shape::Mesh(triangles)], placement.location, matrix_to_quat(placement.rotation.axes().map(Vector::from)))
            })
        };
        let Some((shapes, location, quat)) = shapes else {
            self.diagnostics.log.push(format!("Karma mover {path}: no collision shape"));
            return None;
        };
        let added = self.karma.world.as_mut()?.add_mover(&shapes, location, quat);
        match added {
            Ok(id) => Some(Body { id, location, rotation: self.store.rotator_of(mover, Prop::Rotation) }),
            Err(e) => {
                self.diagnostics.log.push(format!("Karma mover {path}: {e}"));
                None
            }
        }
    }

    fn remove_karma_body(&mut self, actor: ObjectId) {
        if let Some(body) = self.karma.bodies.remove(&actor) {
            self.karma.actors.remove(&body.id);
            if let Some(world) = &mut self.karma.world {
                world.remove_body(body.id);
            }
        }
    }

    fn karma_params(&self, actor: ObjectId) -> Option<Params> {
        let k = self.store.object_of(actor, Prop::KParams)?;
        let or = |name: Prop, default: f32| self.store.get(k, name).as_ref().map_or(default, float);
        Some(Params {
            mass: or(Prop::KMass, 1.0).max(1e-3),
            linear_damping: or(Prop::KLinearDamping, 0.2),
            angular_damping: or(Prop::KAngularDamping, 0.2),
            start_enabled: self.store.flag_of(k, Prop::KStartEnabled),
            stay_upright: self.store.flag_of(k, Prop::bKStayUpright),
            allow_rotate: self.store.flag_of(k, Prop::bKAllowRotate),
            friction: or(Prop::KFriction, 0.7),
            restitution: or(Prop::KRestitution, 0.3),
        })
    }

    fn karma_placed_shapes(&mut self, actor: ObjectId, without_props: WithoutProps) -> Option<(Vec<Shape>, Vector, [f32; 4])> {
        let placement = self.drawn_placement(actor);
        let place = |p: &[f32; 3]| placement.in_body(*p);
        let shapes = if let Some(mesh) = self.store.object_of(actor, Prop::StaticMesh) {
            if let Some(mesh) = self.karma_mesh(mesh) {
                match (mesh.use_simple_collision, &mesh.props) {
                    (true, Some(props)) => shapes::mesh_shapes(Some(props), (mesh.min, mesh.max), placement.scale, placement.pre_pivot),
                    (true, None) if without_props == WithoutProps::Skip => return None,
                    _ => vec![Shape::Hull(mesh.points.iter().map(place).collect())],
                }
            } else {
                // Retail USX archives are indexed separately from script and
                // level packages. Only explicit static Karma blockers use
                // this fallback, and only with the authored simple geometry.
                if without_props != WithoutProps::Skip
                    || !self.store.flag_of(actor, Prop::bStatic)
                    || !self.store.flag_of(actor, Prop::bBlockKarma)
                {
                    return None;
                }
                let path = &self.store.object(mesh).path;
                let props = self.karma.static_usx_props.entry(mesh).or_insert_with(|| {
                    let (model, props) = crate::collision::karma_usx65(path)?;
                    props.filter(|props| {
                        let g = &props.geom;
                        model.use_simple_karma_collision
                            && !(g.boxes.is_empty() && g.spheres.is_empty()
                                && g.cylinders.is_empty() && g.convexes.is_empty())
                    })
                }).as_ref()?;
                shapes::mesh_shapes(Some(props), (Vector::ZERO, Vector::ZERO), placement.scale, placement.pre_pivot)
            }
        } else {
            let model = self.store.object_of(actor, Prop::Brush).and_then(|brush| self.brush_model(brush))?;
            vec![Shape::Hull(crate::world::brush_corners(&model).map(|p| place(&p)).collect())]
        };
        Some((shapes, placement.location, matrix_to_quat(placement.rotation.axes().map(Vector::from))))
    }

    // The reduced data omits USX Karma geometry. These oriented boxes are
    // KMeshProps from PC 5100, exports 9 and 22. Use normal mesh conversion,
    // including the same scale, pivot and units as a full package load.
    fn ladder411(path:&str) -> Option<KMeshProps> {
        use p2_assets::{AggGeom,BoxElem};
        if path.eq_ignore_ascii_case("Zo_Industry_Meshes.warehouse.zo_warehouse_ladder") {
            Some(KMeshProps {
                inertia_tensor:[4.3040824,-1.9594076e-5,-0.020407265,4.821999,-0.0005231299,1.4421113],
                com_nudge:[0.06987507,-0.80006856,-0.10198161],
                geom: AggGeom { boxes:vec![
                    BoxElem { tm:[[-0.,-0.,-1.,0.],[-0.,1.,0.,0.],[1.,0.,-0.,0.],[0.07656598,-0.799897,0.07665491,1.]],size:[6.287378,1.662002,1.5503759] },
                    BoxElem { tm:[[0.,-0.,1.,0.],[0.,1.,0.,0.],[-1.,0.,0.,0.],[-0.044363976,-0.802997,-3.151978,1.]],size:[0.18604398,1.668206,3.0573401] },
                ],..Default::default() }
            })
        } else if path.eq_ignore_ascii_case("P2_Optimized.hart_mesh.zo_warehouse_ladder_OPT") {
            Some(KMeshProps {
                inertia_tensor:[6.679904,0.,-0.13059884,6.8969126,0.,1.500947],
                com_nudge:[0.05153987,-0.826646,-0.28631312],
                geom: AggGeom { boxes:vec![
                    BoxElem { tm:[[0.117335714,0.,0.9930923,0.],[0.,1.,0.,0.],[-0.9930923,0.,0.117335714,0.],[-0.850398,-0.826646,-0.655386,1.]],size:[5.2754126,1.962604,0.9456302] },
                    BoxElem { tm:[[-0.10876852,0.,0.99406713,0.],[0.,1.,-0.,0.],[-0.99406713,0.,-0.10876852,0.],[0.75399405,-0.826646,0.0011310577,1.]],size:[6.6509686,1.962604,0.9630558] },
                ],..Default::default() }
            })
        } else {None}
    }

    fn karma_shapes(&mut self, actor: ObjectId, settle_patrol411: &mut bool) -> Vec<Shape> {
        let placement = self.drawn_placement(actor);
        let mesh = self.store.object_of(actor, Prop::StaticMesh).and_then(|mesh| {
            let known = self.karma_mesh(mesh);
            // A reloaded wreck already points at its broken mesh at body creation.
            let wreck = self.store.flag_of(actor, "bBlownUp")
                && self.store.object_of(actor, "BrokenStaticMesh") == Some(mesh)
                && self.store.is_a(actor, "CarExplodable");
            if wreck && known.as_ref().is_none_or(|shape| shape.props.is_none()) {
                let path = &self.store.object(mesh).path;
                return self.karma.wreck_usx020.entry(mesh).or_insert_with(|| {
                    let (shape, props) = crate::collision::karma_usx65(path)?;
                    let props = props?;
                    let geom = &props.geom;
                    if !shape.use_simple_karma_collision || shape.positions.is_empty()
                        || shape.positions.iter().flatten().any(|v| !v.is_finite())
                        || (geom.boxes.is_empty() && geom.cylinders.is_empty()
                            && geom.spheres.is_empty() && geom.convexes.is_empty())
                    { return None; }
                    let bounds = |initial, combine: fn(f32, f32) -> f32| -> Vector {
                        [0, 1, 2].map(|i| shape.positions.iter().map(|p| p[i]).fold(initial, combine)).into()
                    };
                    let (min, max) = (bounds(f32::INFINITY, f32::min), bounds(f32::NEG_INFINITY, f32::max));
                    Some(Arc::new(MeshShape { props: Some(props), use_simple_collision: true,
                        min, max, points: shape.positions }))
                }).clone().or(known);
            }
            if known.is_some() { return known; }
            // Static scenery has its own collision stream. Only dynamic decorations
            // use the existing direct USX hull fallback.
            let path=&self.store.object(mesh).path;
            if !self.store.is_a(actor,"KActor") {return None}
            let (m,props)=crate::collision::karma_usx65(path)?;
            let (mut lo,mut hi)=([f32::MAX;3],[f32::MIN;3]);
            if m.positions.is_empty(){return None}
            for p in &m.positions{for i in 0..3{
                if !p[i].is_finite(){return None}
                lo[i]=lo[i].min(p[i]);hi[i]=hi[i].max(p[i]);
            }}
            #[cfg(not(target_os="vita"))]
            println!("HULL65 {path} props={} bounds={lo:?}/{hi:?} shape={:?}",props.is_some(),props.as_ref().map(|p|(p.geom.boxes.len(),p.geom.spheres.len(),p.geom.convexes.len())));
            let shape=Arc::new(MeshShape{props,use_simple_collision:m.use_simple_karma_collision,min:lo.into(),max:hi.into(),points:m.positions});
            self.karma.meshes.insert(mesh,Some(shape.clone()));
            Some(shape)
        });
        let Some(mesh) = mesh else {
            // CarExplodable also labels barrels, mines and hospital equipment.
            // Match the exact class and mesh; do not activate parked vehicles.
            if self.store.name(self.store.object(actor).class_name).eq_ignore_ascii_case("CarExplodable")
                && let Some(id) = self.store.object_of(actor,Prop::StaticMesh)
                && let Some(parts) = fleet_shapes411(&self.store.object(id).path,placement.scale,placement.pre_pivot)
            {
                return parts;
            }
            // The cooked Vita data lacks the USX Karma model. The actor pivot
            // is at the wheels; a box centred on the pivot penetrates the road.
            if self.store.is_a(actor,"CarPolice")
                && let Some(id) = self.store.object_of(actor,Prop::StaticMesh)
                && let Some(parts) = patrol_shapes411(&self.store.object(id).path,placement.scale,placement.pre_pivot)
            {
                // Spawned cars from old saves can be suspended on the old box.
                // Let gravity settle them once, never change the saved position.
                *settle_patrol411 = self.store.object(actor).path.starts_with("Transient.");
                return parts;
            }
            if let Some(props)=self.store.object_of(actor,Prop::StaticMesh)
                .and_then(|id|Self::ladder411(&self.store.object(id).path)){
                // Both entries have two boxes, so the no-shape bounds fallback is unused.
                let zero=Vector::new(0.,0.,0.);
                return shapes::mesh_shapes(Some(&props),(zero,zero),placement.scale,placement.pre_pivot);
            }
            if self.store.object_of(actor,Prop::StaticMesh).is_some_and(|m|
                self.store.object(m).path.eq_ignore_ascii_case("Zo_Greenbelt_Meshes.Junk.zo_dumpsterdoor")){
                // Zo_Greenbelt_Meshes 5100, KMeshProps export 17. Leave a small
                // clearance at the pin, latch and floor for the contact solver:
                // two 194-unit colliders otherwise start inside a 380-unit gap.
                use p2_assets::{AggGeom,BoxElem};
                let props=KMeshProps{inertia_tensor:[4.676278,0.,0.,3.424659,0.,1.256519],
                    com_nudge:[0.010784,-1.9322169,3.2041578],
                    geom:AggGeom{boxes:vec![BoxElem{tm:[[0.,0.,1.,0.],[0.,1.,0.,0.],[-1.,0.,0.,0.],
                        [0.010784,-1.96,3.2041578,1.]],size:[6.25,3.52,0.17145999]}],..Default::default()}};
                let zero=Vector::new(0.,0.,0.);
                return shapes::mesh_shapes(Some(&props),(zero,zero),placement.scale,placement.pre_pivot);
            }
            if let Some(bounds)=self.store.object_of(actor,Prop::StaticMesh)
                .and_then(|id|crate::collision::packed_box48(&self.store.object(id).path)){
                return shapes::mesh_shapes(None,bounds,placement.scale,placement.pre_pivot);
            }
            let (r, h) = self.store.collision_size(actor);
            return vec![Shape::Box([r.max(1.0), r.max(1.0), h.max(1.0)].into())];
        };
        shapes::mesh_shapes(mesh.props.as_ref(), (mesh.min, mesh.max), placement.scale, placement.pre_pivot)
    }

    pub(crate) fn karma_mesh(&mut self, mesh: ObjectId) -> Option<Arc<MeshShape>> {
        if let Some(shape) = self.karma.meshes.get(mesh) {
            return shape.clone();
        }
        let path = self.store.object(mesh).path.clone();
        let read = |pkg: &Package, data: &[u8], export: usize| {
            let e = pkg.exports.get(export)?;
            let m = read_static_mesh(pkg, data, e).ok()?;
            let reference = m.physics_props;
            let props = usize::try_from(reference - 1).ok().and_then(|i| pkg.exports.get(i));
            let props = props.and_then(|p| read_kmesh_props(pkg, data, p).ok());
            let (mut min, mut max) = ([f32::MAX; 3], [f32::MIN; 3]);
            for p in &m.positions {
                for i in 0..3 {
                    min[i] = min[i].min(p[i]);
                    max[i] = max[i].max(p[i]);
                }
            }
            (!m.positions.is_empty()).then(|| Arc::new(MeshShape { props, use_simple_collision: m.use_simple_karma_collision, min: min.into(), max: max.into(), points: m.positions }))
        };
        let shape = match self.loader.loaded_export_by_path_of_class(&path, "StaticMesh") {
            Some((package, export)) => {
                let loaded = self.loader.package(package);
                read(&loaded.package, &loaded.data, export)
            }
            None => self.side_export(&path).and_then(|(side, export)| read(&side.package, &side.data, export)),
        };
        self.karma.meshes.insert(mesh, shape.clone());
        shape
    }

    pub(crate) fn karma_native(&mut self, native: Native, this: Option<ObjectId>, args: &mut [Value]) -> Result<Option<Value>, Error> {
        let Some(this) = this else { return Ok(None) };
        if let Some(result) = self.ragdoll_native(native, this, args) {
            return result;
        }
        let params = self.store.object_of(this, Prop::KParams);
        let body = self.karma_body(this);
        if matches!(native,Native::KAddImpulse)
            && self.store.is_a(this,"CarExplodable") && !self.store.flag_of(this,"bBulletsMoveMe")
            && !self.store.flag_of(this,"bBlownUp")
            && let Some(id)=body && self.karma.world.as_ref().is_some_and(|w|w.is_sleeping(id))
            && let Some(Value::Vector(v))=args.first() && (v.size()-1000.).abs()<0.1
        {return Ok(None)}
        if body_command(&mut self.karma.world, native, body, args) {
            return Ok(None);
        }
        match native {
            Native::KSetBlockKarma => {
                let block = bool_arg(args, 0);
                if block != self.store.flag_of(this, Prop::bBlockKarma) && !self.store.is_a(this, crate::Kind::KConstraint) {
                    self.store.set(this, Prop::bBlockKarma, Value::Bool(block));
                    if self.karma.world.is_some() {
                        self.karma_update_model(this);
                    }
                }
            }
            Native::KEnableCollision | Native::KDisableCollision => {
                let other = match args.first() {
                    Some(&Value::Object(Some(other))) => self.karma_body(other),
                    _ => None,
                };
                if let (Some(world), Some(a), Some(other)) = (self.karma.world.as_mut(), body, other) {
                    let enabled = native == Native::KEnableCollision;
                    world.set_pair_collision(a, other, enabled);
                }
            }
            Native::KGetCOMPosition => {
                let centre = match (self.karma.world.as_mut(), body) {
                    (Some(w), Some(id)) => w.center_of_mass(id),
                    _ => None,
                };
                let centre = centre.unwrap_or_else(|| self.store.vector(this, Prop::Location));
                if let Some(out) = args.first_mut() {
                    *out = Value::Vector(centre);
                }
            }
            _ => return self.karma_params_native(native, params, body, args),
        }
        Ok(None)
    }

    fn karma_params_native(&mut self, native: Native, params: Option<ObjectId>, body: Option<BodyId>, args: &mut [Value]) -> Result<Option<Value>, Error> {
        let param = |vm: &Self, name: Prop| params.map_or(0.0, |k| vm.store.float_of(k, name));
        let set_param = |vm: &mut Self, name: Prop, value: Value| {
            if let Some(k) = params {
                vm.store.set(k, name, value);
            }
        };
        let world = &mut self.karma.world;
        let value = match native {
            Native::KSetMass => {
                let mass = float_arg(args, 0).max(1e-3);
                change_body(world, body, move |w, id| w.set_mass(id, mass));
                set_param(self, Prop::KMass, Value::Float(mass));
                None
            }
            Native::KGetMass => Some(Value::Float(match (world.as_mut(), body) {
                (Some(w), Some(id)) => w.mass(id).unwrap_or(0.0),
                _ => param(self, Prop::KMass),
            })),
            Native::KSetFriction => {
                let friction = float_arg(args, 0);
                change_body(world, body, move |w, id| w.set_friction(id, friction));
                set_param(self, Prop::KFriction, Value::Float(friction));
                None
            }
            Native::KSetRestitution => {
                let restitution = float_arg(args, 0);
                change_body(world, body, move |w, id| w.set_restitution(id, restitution));
                set_param(self, Prop::KRestitution, Value::Float(restitution));
                None
            }
            Native::KSetDampingProps => {
                let (linear, angular) = (float_arg(args, 0), float_arg(args, 1));
                change_body(&mut self.karma.world, body, move |w, id| w.set_damping(id, linear, angular));
                set_param(self, Prop::KLinearDamping, Value::Float(linear));
                set_param(self, Prop::KAngularDamping, Value::Float(angular));
                None
            }
            Native::KGetDampingProps => {
                for (slot, property) in [(0, Prop::KLinearDamping), (1, Prop::KAngularDamping)] {
                    if let Some(out) = args.get_mut(slot) {
                        *out = Value::Float(param(self, property));
                    }
                }
                None
            }
            Native::KGetFriction => Some(Value::Float(param(self, Prop::KFriction))),
            Native::KGetRestitution => Some(Value::Float(param(self, Prop::KRestitution))),
            Native::KSetImpactThreshold => {
                set_param(self, Prop::KImpactThreshold, Value::Float(float_arg(args, 0)));
                None
            }
            Native::KGetImpactThreshold => Some(Value::Float(param(self, Prop::KImpactThreshold))),
            Native::KSetStayUpright => {
                let (upright, allow) = (bool_arg(args, 0), bool_arg(args, 1));
                change_body(world, body, move |w, id| w.set_stay_upright(id, upright, allow));
                set_param(self, Prop::bKStayUpright, Value::Bool(upright));
                set_param(self, Prop::bKAllowRotate, Value::Bool(allow));
                None
            }
            _ => return Err(Error::UnknownNative(format!("{native:?}"))),
        };
        Ok(value)
    }
}

fn body_command(world: &mut Option<World>, native: Native, body: Option<BodyId>, args: &[Value]) -> bool {
    let v = |n: usize| vec3(args.get(n));
    match native {
        Native::KAddImpulse => {
            let (impulse, at) = (v(0).map(|c| c * IMPULSE_SCALE), v(1));
            change_body(world, body, move |w, id| w.apply_impulse(id, impulse, Some(at)));
        }
        Native::KAddForce => {
            let force = v(0).map(|c| c * FORCE_SCALE);
            let at = Some(v(1)).filter(|p| *p != [0.0; 3].into());
            change_body(world, body, move |w, id| w.add_force(id, force, at));
        }
        Native::KAddTorque => {
            let torque = v(0).map(|c| c * TORQUE_SCALE);
            change_body(world, body, move |w, id| w.add_torque(id, torque));
        }
        Native::KWake => change_body(world, body, World::wake),
        Native::KDisableKarma => change_body(world, body, World::sleep),
        _ => return false,
    }
    true
}

fn change_body(world: &mut Option<World>, body: Option<BodyId>, change: impl FnOnce(&mut World, BodyId)) {
    if let (Some(world), Some(id)) = (world.as_mut(), body) {
        change(world, id);
    }
}


// Local-space dimensions in game units, measured from 5100 KMeshProps.
// Combine overlapping parts of the modern collision model. No map coordinates.
// Each axle has two transverse wheel cylinders. Keep DrawScale and PrePivot.
fn patrol_shapes411(path:&str, scale:Vector, pivot:Vector)->Option<Vec<Shape>> {
    let classic = ["Timb_mesh.cars.cop_car2_timb","Timb_mesh.cars.cop_car2_burnt_timb"]
        .iter().any(|key|path.eq_ignore_ascii_case(key));
    if !classic && !["P2R_Meshes_D.cars.PoliceCar_New","P2R_Meshes_D.cars.PoliceCar_Sploded",
        "P2_Vehicles.cars.PoliceCar_New","P2_Vehicles.cars.PoliceCar_Sploded"]
        .iter().any(|key|path.eq_ignore_ascii_case(key)) { return None; }
    let (boxes,axles,sides,z,radius,half_width) = if classic {
        ([
            ([-205.7,-60.8,21.2],[183.3,65.4,53.2]),
            ([-58.8,-42.2,82.8],[58.0,46.8,105.7]),
            ([-11.8,-38.1,108.3],[6.8,42.8,131.1]),
        ],[-132.5,95.5],[-64.8,64.9],27.44,30.39,11.42)
    } else {
        ([
            ([-208.8,-69.9,19.0],[194.9,67.1,53.5]),
            ([-30.5,-49.4,85.5],[99.1,46.8,110.1]),
            ([10.7,-45.0,101.4],[31.0,42.3,126.7]),
        ],[-138.0,111.7],[-73.7,77.5],22.4,30.37,11.84)
    };
    let mut parts=Vec::with_capacity(7);
    for (lo,hi) in boxes {
        parts.extend(shapes::mesh_shapes(None,(lo.into(),hi.into()),scale,pivot));
    }
    for x in axles {
        for y in sides {
            let points=(0..24).map(|i|{
                let angle=(i%12) as f32 * std::f32::consts::TAU/12.0;
                let local=[x+radius*angle.cos(), y+if i<12{-half_width}else{half_width}, z+radius*angle.sin()];
                [0,1,2].map(|j|(local[j]-pivot[j])*scale[j])
            }).collect();
            parts.push(Shape::Hull(points));
        }
    }
    Some(parts)
}


// Local centres and half extents from PC 5100 KMeshProps in Unreal units.
// Only used for supported meshes without their own loaded physics geometry.
fn fleet_shapes411(path:&str, scale:Vector, pivot:Vector)->Option<Vec<Shape>> {
    if let Some(patrol)=patrol_shapes411(path,scale,pivot){return Some(patrol)}
    let mut van=false;
    let boxes:&[([f32;3],[f32;3])]=if [
        "Timb_mesh.cars.car_smocklar_hood_open","Timb_mesh.cars.car_smocklar_timb","Timb_mesh.cars.car_smocklar_red_timb",
        "Timb_mesh.cars.car_smocklar_gold_timb","Timb_mesh.cars.car_smocklar_blue_timb",
    ].iter().any(|key|path.eq_ignore_ascii_case(key)){
        &[
            ([1.61,18.26,52.076],[163.42,74.07,18.647]),
            ([-34.60,19.15,119.17],[81.30,42.57,18.647]),
            ([-151.56,19.15,81.88],[5.83,64.28,10.025]),
            ([79.41,19.15,81.88],[5.83,64.28,10.025]),
            ([-106.07,18.26,24.078],[23.68,74.07,23.308]),
            ([104.71,18.26,24.078],[23.68,74.07,23.308]),
        ]
    }else if [
        "Timb_mesh.cars.car_minivan_new_timb","Timb_mesh.cars.car_minivan_green_timb",
        "Timb_mesh.cars.car_minivan_tan_timb","Timb_mesh.cars.car_minivan_gold_timb",
    ].iter().any(|key|path.eq_ignore_ascii_case(key)){
        van=true;
        &[
            ([22.80,-0.79,58.69],[210.45,88.39,35.39]),
            ([-25.69,-0.79,147.55],[141.24,56.30,35.39]),
            ([247.18,-0.79,51.21],[9.10,77.69,5.06]),
            ([-228.17,-0.79,51.31],[9.10,77.69,5.06]),
        ]
    }else if path.eq_ignore_ascii_case("PL-RainyFoliageMesh.cars.car_smocklar_timb-green"){
        &[
            ([-2.05,15.42,34.604],[184.71,77.82,39.758]),
            ([-52.68,16.72,104.26],[123.84,73.08,28.72]),
        ]
    }else if path.eq_ignore_ascii_case("PL-RainyFoliageMesh.cars.PoliceCar_New_green"){
        &[
            ([1.86,1.49,28.418],[214.71,94.57,33.571]),
            ([38.92,2.38,82.27],[100.55,61.57,18.11]),
            ([27.59,2.38,107.71],[8.61,54.17,6.88]),
        ]
    }else{return None};
    let mut parts=Vec::with_capacity(boxes.len()+if van{2}else{0});
    for &(centre,half) in boxes {
        let lo=[0,1,2].map(|i|centre[i]-half[i]);
        let hi=[0,1,2].map(|i|centre[i]+half[i]);
        parts.extend(shapes::mesh_shapes(None,(lo.into(),hi.into()),scale,pivot));
    }
    if van {
        for x in [167.91,-127.56] {
            let points=(0..24).map(|i|{
                let angle=(i%12) as f32 * std::f32::consts::TAU/12.0;
                let local=[x+41.968*angle.cos(),if i<12{-104.199}else{104.435},32.494+41.968*angle.sin()];
                [0,1,2].map(|j|(local[j]-pivot[j])*scale[j])
            }).collect();
            parts.push(Shape::Hull(points));
        }
    }
    Some(parts)
}
