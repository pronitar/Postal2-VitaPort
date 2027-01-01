use std::sync::Arc;

use rustc_hash::FxHashMap;

use p2_assets::{Model, read_model, read_collision94};
use p2_collision::{BspHulls, Hit, MeshCollision, model_triangles, static_mesh_collision};

use p2_math::{HEX_ROW_SPACING, Rotator, Vector};
use crate::enums::EPhysics;
// Actor IDs grow across travel. Size both collision caches by live entries in this world.
use crate::{Kind, LoaderRef, ObjectId, Prop, Vm};

type Triangles = Vec<[[f32; 3]; 3]>;

struct LocalShape {
    boxes: Triangles,
    lines: Option<Triangles>,
    box_slots: Arc<[u32]>,
    line_slots: Arc<[u32]>,
    box_bounds: Option<([f32; 3], [f32; 3])>,
}

impl LocalShape {
    fn new(boxes: Triangles, lines: Option<Triangles>, box_slots: Arc<[u32]>, line_slots: Arc<[u32]>) -> Self {
        let box_bounds = boxes.iter().flatten().fold(None, |bounds: Option<([f32; 3], [f32; 3])>, &p| {
            let (min, max) = bounds.unwrap_or((p, p));
            Some(([0, 1, 2].map(|i| min[i].min(p[i])), [0, 1, 2].map(|i| max[i].max(p[i]))))
        });
        Self { boxes, lines, box_slots, line_slots, box_bounds }
    }
}

const BOXES_AT_ONCE: usize = 4;

#[derive(Clone, Copy, PartialEq)]
pub(crate) struct Placement {
    pub location: Vector,
    pub rotation: Rotator,
    pub scale: Vector,
    pub pre_pivot: Vector,
}

impl Placement {
    pub(crate) fn in_body(&self, p: [f32; 3]) -> [f32; 3] {
        [0, 1, 2].map(|i| (p[i] - self.pre_pivot[i]) * self.scale[i])
    }
}

#[derive(Clone)]
pub(crate) struct PlacedShape {
    pub boxes: Arc<MeshCollision>,
    pub lines: Arc<MeshCollision>,
    pub model: bool,
}

#[derive(Default)]
pub(crate) struct Primitives {
    local: FxHashMap<ObjectId, Option<Arc<LocalShape>>>,
    placed: FxHashMap<ObjectId, (Placement, PlacedShape)>,
    bounds: FxHashMap<ObjectId, (Placement, (Vector, Vector))>,
    models: FxHashMap<ObjectId, Option<Arc<Model>>>,
    hulls: FxHashMap<ObjectId, BspHulls>,
    pub(crate) physics_volumes: Option<Arc<[ObjectId]>>,
    pub(crate) volume_table: Vec<crate::volumes::VolumeBox>,
    pub(crate) volume_table_frame: Option<u64>,
    pub(crate) volume_table_next: Vec<crate::volumes::VolumeBox>,
    pub(crate) volume_grid: crate::volumes::VolumeGrid,
    pub(crate) volumes: FxHashMap<ObjectId, crate::volumes::VolumePlace>,
}

impl<L: LoaderRef> Vm<L> {
    pub(crate) fn fill_shape(&mut self, actor: ObjectId) -> Option<Placement> {
        let (primitive, brush, placement) = self.primitive_placement(actor)?;
        if self.placed_shape(actor, &placement).is_some() {
            return Some(placement);
        }
        let local = self.local_shape(primitive, brush)?;
        let phase = self.profile_start();
        let place = |triangles: &Triangles, slots: &Arc<[u32]>| {
            Arc::new(MeshCollision::placed(triangles, placement.location, placement.rotation, placement.scale, placement.pre_pivot).with_slots(slots.clone()))
        };
        let boxes = place(&local.boxes, &local.box_slots);
        let lines = local.lines.as_ref().map_or_else(|| boxes.clone(), |lines| place(lines, &local.line_slots));
        let shape = PlacedShape { boxes, lines, model: brush };
        self.world.primitives.placed.insert(actor, (placement, shape));
        if phase.is_some() {
            let class = self.store.names[self.store.object(actor).class_name.0 as usize].as_str();
            let name = format!("collision shape placed: {class}");
            self.profile_phase(&name, phase);
        }
        Some(placement)
    }

    pub(crate) fn prepare_bounds(&mut self, places: &[(ObjectId, Vector, Rotator)]) {

        let work: Vec<(ObjectId, Placement, Arc<LocalShape>)> = places
            .iter()
            .filter_map(|&(actor, location, rotation)| {
                let (primitive, brush, placement) = self.primitive_placement(actor)?;
                let placement = Placement { location, rotation, ..placement };
                let kept = self.world.primitives.bounds.get(&actor).is_some_and(|(placed, _)| *placed == placement);
                if kept || self.placed_shape(actor, &placement).is_some() {
                    return None;
                }
                Some((actor, placement, self.local_shape(primitive, brush)?))
            })
            .collect();
        if work.len() < BOXES_AT_ONCE {
            return;
        }
        let phase = self.profile_start();
        let boxes: Vec<(Vector, Vector)> = work
            .iter()
            .map(|(_, placed, local)| MeshCollision::placed_bounds(&local.boxes, placed.location, placed.rotation, placed.scale, placed.pre_pivot))
            .collect();
        for ((actor, placement, _), bounds) in work.into_iter().zip(boxes) {
            self.world.primitives.bounds.insert(actor, (placement, bounds));
        }
        self.profile_phase("collision boxes of moved shapes, at once", phase);
    }

    pub(crate) fn placed_bounds(&mut self, actor: ObjectId) -> Option<(Vector, Vector)> {
        let (primitive, brush, placement) = self.primitive_placement(actor)?;
        if let Some(shape) = self.placed_shape(actor, &placement) {
            return Some(shape.boxes.bounds());
        }
        if let Some(&(_, bounds)) = self.world.primitives.bounds.get(&actor).filter(|(placed, _)| *placed == placement) {
            return Some(bounds);
        }
        let local = self.local_shape(primitive, brush)?;
        let phase = self.profile_start();
        let bounds = MeshCollision::placed_bounds(&local.boxes, placement.location, placement.rotation, placement.scale, placement.pre_pivot);
        self.world.primitives.bounds.insert(actor, (placement, bounds));
        self.profile_phase("collision box of a moved shape", phase);
        Some(bounds)
    }

    pub(crate) fn body_triangles(&mut self, actor: ObjectId) -> Option<(Triangles, Placement)> {
        let (primitive, brush, placement) = self.primitive_placement(actor)?;
        let local = self.local_shape(primitive, brush)?;
        Some((local.boxes.iter().map(|t| t.map(|p| placement.in_body(p))).collect(), placement))
    }

    fn primitive_placement(&self, actor: ObjectId) -> Option<(ObjectId, bool, Placement)> {
        let brush = self.store.is_a(actor, Kind::Brush);
        let primitive = if brush {
            self.store.object_of(actor, Prop::Brush)?
        } else {
            let mesh = self.store.object_of(actor, Prop::StaticMesh)?;
            if self.store.object_of(actor, Prop::Mesh).is_some() || self.store.flag_of(actor, Prop::bUseCylinderCollision) {
                return None;
            }
            mesh
        };
        Some((primitive, brush, self.placement(actor)))
    }

    pub(crate) fn placement(&self, actor: ObjectId) -> Placement {
        self.placement_scaled(actor, self.store.float_of(actor, Prop::DrawScale))
    }

    /// As drawn a missing `DrawScale` reads 1; for collision (`placement`) it reads 0.
    pub(crate) fn drawn_placement(&self, actor: ObjectId) -> Placement {
        self.placement_scaled(actor, self.store.get(actor, Prop::DrawScale).as_ref().map_or(1.0, crate::interp::float))
    }

    fn placement_scaled(&self, actor: ObjectId, draw_scale: f32) -> Placement {
        Placement {
            location: self.store.vector(actor, Prop::Location),
            rotation: self.store.rotator_of(actor, Prop::Rotation),
            scale: self.store.vector(actor, Prop::DrawScale3D) * draw_scale,
            pre_pivot: self.store.vector(actor, Prop::PrePivot),
        }
    }

    pub(crate) fn placed_shape(&self, actor: ObjectId, placement: &Placement) -> Option<&PlacedShape> {
        self.world.primitives.placed.get(&actor).filter(|(placed, _)| placed == placement).map(|(_, shape)| shape)
    }

    pub(crate) fn forget_placed_shape(&mut self, actor: ObjectId) {
        self.world.primitives.placed.remove(&actor);
        self.world.primitives.bounds.remove(&actor);
    }

    pub(crate) fn collision_reach(&mut self, actor: ObjectId) -> f32 {
        let placement = self.fill_shape(actor);
        self.reach_of(actor, placement.and_then(|placement| self.placed_shape(actor, &placement)))
    }

    pub(crate) fn moved_reach(&mut self, actor: ObjectId) -> f32 {
        let radius = self.store.float_of(actor, Prop::CollisionRadius);
        let Some((primitive, brush, placement)) = self.primitive_placement(actor) else { return self.reach_of(actor, None) };
        let Some((min, max)) = self.local_shape(primitive, brush).and_then(|local| local.box_bounds) else { return radius };
        let farthest = (0..8)
            .map(|corner| placement.in_body([0, 1, 2].map(|i| if corner >> i & 1 == 0 { min[i] } else { max[i] })))
            .map(|p| p.iter().map(|c| c * c).sum::<f32>())
            .fold(0.0, f32::max)
            .sqrt();
        (farthest * std::f32::consts::SQRT_2).max(radius)
    }

    pub(crate) fn placed_reach(&self, actor: ObjectId) -> Option<f32> {
        match self.primitive_placement(actor) {
            None => Some(self.reach_of(actor, None)),
            Some((_, _, placement)) => self.placed_shape(actor, &placement).map(|shape| self.reach_of(actor, Some(shape))),
        }
    }

    fn reach_of(&self, actor: ObjectId, shape: Option<&PlacedShape>) -> f32 {
        let radius = self.store.float_of(actor, Prop::CollisionRadius);
        let Some(shape) = shape else {
            if self.store.is_a(actor, self.script.lookups.class_names.fluid_surface_info) {
                return fluid_reach(self.fluid_bounds(actor)).max(radius);
            }
            return radius;
        };
        let (min, max) = shape.boxes.bounds();
        if min[0] > max[0] {
            return radius;
        }
        let at = self.store.vector(actor, Prop::Location);
        let reach = |i: usize| (min[i] - at[i]).abs().max((max[i] - at[i]).abs());
        reach(0).hypot(reach(1)).max(radius)
    }

    pub(crate) fn brush_model(&mut self, model: ObjectId) -> Option<Arc<Model>> {
        if let Some(found) = self.world.primitives.models.get(&model) {
            return found.clone();
        }
        let loader = self.loader.clone();
        let read = loader.loaded_export_by_path_of_class(&self.store.object(model).path, "Model").and_then(|(package, export)| {
            let source = loader.package(package);
            read_model(&source.package, &source.data, &source.package.exports[export]).ok().map(Arc::new)
        });
        self.world.primitives.models.insert(model, read.clone());
        read
    }

    fn local_shape(&mut self, primitive: ObjectId, model: bool) -> Option<Arc<LocalShape>> {
        if let Some(found) = self.world.primitives.local.get(&primitive) {
            return found.clone();
        }
        let phase = self.profile_start();
        let read = if model {
            self.brush_model(primitive).map(|model| LocalShape::new(model_triangles(&model), None, Arc::default(), Arc::default()))
        } else {
            let loader = self.loader.clone();
            let path = &self.store.object(primitive).path;
            loader.loaded_export_by_path_of_class(path, "StaticMesh").and_then(|(package, export)| {
                let source = loader.package(package);
                let mesh = read_collision94(&source.package, &source.data, &source.package.exports[export]).ok()?;
                let collision_model = (mesh.use_simple_box_collision || mesh.use_simple_line_collision)
                    .then(|| loader.resolve_loaded(package, mesh.collision_model)).flatten().and_then(|found| {
                    let source = loader.package(found.package);
                    read_model(&source.package, &source.data, &source.package.exports[found.export?]).ok()
                });
                let (boxes, box_slots) = static_mesh_collision(&mesh, collision_model.as_ref(), false);
                // Identical primitive source and triangle order. NaN makes
                // the old Vec equality false: preserve its separate line shape.
                if (collision_model.is_none() || mesh.use_simple_box_collision == mesh.use_simple_line_collision)
                    && boxes.iter().flatten().flatten().all(|v| !v.is_nan()) {
                    let slots: Arc<[u32]> = box_slots.into();
                    return Some(LocalShape::new(boxes, None, slots.clone(), slots));
                }
                let (lines, line_slots) = static_mesh_collision(&mesh, collision_model.as_ref(), true);
                let lines = (lines != boxes).then_some(lines);
                Some(LocalShape::new(boxes, lines, box_slots.into(), line_slots.into()))
            }).or_else(|| collision25_shape(path))
        };
        let read = read.map(Arc::new);
        self.world.primitives.local.insert(primitive, read.clone());
        self.profile_phase("load: collision shape", phase);
        read
    }

    pub(crate) fn is_player_pawn(&self, actor: ObjectId) -> bool {
        self.store.is_a(actor, Kind::Pawn)
            && self.store.object_of(actor, Prop::Controller).is_some_and(|c| self.store.is_a(c, Kind::PlayerController) && self.store.object_of(c, Prop::Player).is_some())
    }

    pub(crate) fn is_encroacher(&self, actor: ObjectId) -> bool {
        let physics = self.store.physics_of(actor);
        (self.store.object_of(actor, Prop::StaticMesh).is_some() && self.store.is_a(actor, Kind::Mover))
            || physics == Some(EPhysics::KarmaRagDoll)
            || (physics == Some(EPhysics::Karma) && !self.store.is_a(actor, Kind::KConstraint))
    }

    pub(crate) fn is_blocked_by(&self, actor: ObjectId, other: ObjectId) -> bool {
        self.blocking(actor).blocked_by(self.blocking(other))
    }

    pub(crate) fn blocking(&self, actor: ObjectId) -> Blocking {
        let player = self.is_player_pawn(actor);
        Blocking {
            world_geometry: self.store.flag_of(actor, Prop::bWorldGeometry),
            collide_world: self.store.flag_of(actor, Prop::bCollideWorld),
            brush_or_encroacher: (self.store.object_of(actor, Prop::Brush).is_some() && self.store.is_a(actor, Kind::Brush)) || self.is_encroacher(actor),
            player,
            fast: player || self.store.is_a(actor, Kind::Projectile),
            block_actors: self.store.flag_of(actor, Prop::bBlockActors),
            block_players: self.store.flag_of(actor, Prop::bBlockPlayers),
        }
    }

    /// `bAllowOnlySpecifiedClasses` is read as retail; its comment suggests the reverse (unverified).
    pub(crate) fn class_blocks(&self, volume: ObjectId, actor: ObjectId) -> bool {
        if !self.store.is_a(volume, Kind::BlockingVolume) || !self.store.flag_of(volume, Prop::bClassBlocker) {
            return true;
        }
        let exact = self.store.flag_of(volume, Prop::bExactClassesOnly);
        let class = self.store.object(actor).class;
        let listed = match self.store.get(volume, Prop::BlockedClasses) {
            Some(crate::Value::Array(classes)) => classes.iter().any(|c| match c {
                &crate::Value::Object(Some(blocked)) => {
                    let name = self.store.object(blocked).path.rsplit('.').next().unwrap_or_default();
                    if exact { class.is_some_and(|c| self.store.name(self.store.class(c).name).eq_ignore_ascii_case(name)) } else { self.store.is_a(actor, name) }
                }
                _ => false,
            }),
            _ => false,
        };
        listed || self.store.flag_of(volume, Prop::bAllowOnlySpecifiedClasses)
    }

    pub(crate) fn shapes_overlap(&mut self, a: ObjectId, b: ObjectId) -> bool {
        let tests: [fn(&Self, ObjectId) -> bool; 3] = [|vm, actor| vm.store.is_a(actor, Kind::Projector), Self::volume_or_fluid, Self::is_encroacher];
        let tested = tests.into_iter().find_map(|test| if test(self, a) { Some((a, b)) } else { test(self, b).then_some((b, a)) });
        let Some((primitive, other)) = tested else { return self.cylinders_overlap(a, b) };
        let (center, extent) = self.encroach_box(other);
        self.primitive_meets_box(primitive, center, extent)
    }

    pub(crate) fn fluid_bounds(&self, actor: ObjectId) -> [Vector; 2] {
        fluid_box(
            self.store.vector(actor, Prop::Location),
            [self.store.float_of(actor, Prop::FluidXSize), self.store.float_of(actor, Prop::FluidYSize)],
            self.store.float_of(actor, Prop::FluidGridSpacing),
            self.store.byte_of(actor, Prop::FluidGridType) == FGT_HEXAGONAL,
        )
    }

    fn volume_or_fluid(&self, actor: ObjectId) -> bool {
        (self.store.object_of(actor, Prop::Brush).is_some() && self.store.is_a(actor, Kind::Volume)) || self.store.is_a(actor, self.script.lookups.class_names.fluid_surface_info)
    }

    pub(crate) fn overlap_primitive(&self, actor: ObjectId) -> Option<OverlapPrimitive> {
        if self.store.is_a(actor, Kind::Projector) {
            Some(OverlapPrimitive::Projector)
        } else if self.volume_or_fluid(actor) {
            Some(OverlapPrimitive::VolumeOrFluid)
        } else if self.is_encroacher(actor) {
            Some(OverlapPrimitive::Encroacher)
        } else {
            None
        }
    }

    pub(crate) fn primitive_box_overlap(&mut self, primitive: ObjectId, other: ObjectId) -> bool {
        let (center, extent) = self.encroach_box(other);
        self.primitive_meets_box(primitive, center, extent)
    }

    pub(crate) fn encroach_box(&mut self, actor: ObjectId) -> (Vector, Vector) {
        if !self.store.is_a(actor, Kind::Brush)
            && let Some((min, max)) = self.placed_bounds(actor)
            && min[0] <= max[0]
        {
            return ([0, 1, 2].map(|i| (min[i] + max[i]) * 0.5).into(), [0, 1, 2].map(|i| (max[i] - min[i]) * 0.5).into());
        }
        let (radius, height) = self.store.collision_size(actor);
        (self.store.vector(actor, Prop::Location), [radius, radius, height].into())
    }

    fn primitive_meets_box(&mut self, actor: ObjectId, center: Vector, extent: Vector) -> bool {
        let cylinder = |vm: &Self| {
            let (radius, height) = vm.store.collision_size(actor);
            cylinder_meets_box(vm.store.vector(actor, Prop::Location), radius, height, center, extent)
        };
        if self.store.is_a(actor, Kind::Projector) {
            return self.projector_meets_box(actor, center, extent).unwrap_or_else(|| cylinder(self));
        }
        if self.store.is_a(actor, self.script.lookups.class_names.fluid_surface_info) {
            return boxes_meet(self.fluid_bounds(actor), center, extent);
        }
        if self.store.is_a(actor, Kind::Brush)
            && let Some((model, _, Placement { location, rotation, scale, pre_pivot })) = self.primitive_placement(actor)
        {
            let Some(brush) = self.brush_model(model) else { return false };
            let axes = rotation.axes();
            let Some(local) = p2_collision::world_to_local(center, location, &axes, scale, pre_pivot) else { return false };
            let hulls = self.world.primitives.hulls.entry(model).or_insert_with(|| BspHulls::new(&brush));
            return p2_collision::point_check(&brush, hulls, local, local_extent(extent, &axes, scale)).is_some();
        }
        match self.fill_shape(actor).and_then(|placement| self.placed_shape(actor, &placement)) {
            Some(shape) => p2_collision::mesh_box_overlaps([&*shape.boxes], center, extent),
            None => cylinder(self),
        }
    }
}

impl<L: LoaderRef> Vm<L> {
    /// Without `ProjTexture` retail's planes stay zero and meet every box; ours use current properties.
    fn projector_meets_box(&mut self, projector: ObjectId, center: Vector, extent: Vector) -> Option<bool> {
        let Some(texture) = self.store.object_of(projector, Prop::ProjTexture) else { return Some(true) };
        let frustum = self.projector_frustum(projector, texture)?;
        Some(crate::projector::frustum_meets_box(&frustum.planes, center, extent))
    }

    pub(crate) fn projector_frustum(&mut self, projector: ObjectId, texture: ObjectId) -> Option<crate::projector::Frustum> {
        let base = self.base_texture(texture);
        let [u, v] = self.texture_size(base);
        if u <= 0 || v <= 0 {
            return None;
        }
        let shape = crate::projector::ProjectorShape {
            location: self.store.vector(projector, Prop::Location),
            rotation: self.store.rotator_of(projector, Prop::Rotation),
            texels: [u as f32, v as f32],
            draw_scale: self.store.float_of(projector, Prop::DrawScale),
            fov: self.store.int_of(projector, Prop::FOV),
            max_trace_distance: self.store.int_of(projector, Prop::MaxTraceDistance),
            rotating: self.store.physics_of(projector) == Some(EPhysics::Rotating),
        };
        Some(crate::projector::frustum(&shape))
    }

    fn base_texture(&mut self, mut material: ObjectId) -> ObjectId {
        for _ in 0..MAX_MATERIAL_DEPTH {
            self.load_stub(material);
            let Some(next) = MATERIAL_SOURCES.iter().find(|(class, _)| self.store.is_a(material, *class)).and_then(|&(_, source)| self.store.object_of(material, source)) else { break };
            material = next;
        }
        material
    }
}

// Matches shapes_overlap's test order. Ties keep the first actor.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum OverlapPrimitive {
    Projector,
    VolumeOrFluid,
    Encroacher,
}

const MATERIAL_SOURCES: [(&str, &str); 3] = [("Modifier", "Material"), ("Shader", "Diffuse"), ("Combiner", "Material1")];
const MAX_MATERIAL_DEPTH: usize = 8;

fn cylinder_meets_box(at: Vector, radius: f32, height: f32, center: Vector, extent: Vector) -> bool {
    crate::actors::cylinders_meet(at, center, radius + extent[0], height + extent[2])
}

const FGT_HEXAGONAL: u8 = 1;

fn fluid_box(location: Vector, counts: [f32; 2], spacing: f32, hexagonal: bool) -> [Vector; 2] {
    let half = |count: f32| (count.clamp(0.0, 256.0) - 1.0) * 0.5 * spacing;
    let (x, y) = (half(counts[0]), half(counts[1]) * if hexagonal { HEX_ROW_SPACING } else { 1.0 });
    let low = [location[0] - x, location[1] - y, location[2] - 5.0];
    let high = [location[0] + x, location[1] + y, location[2] + 5.0];
    [[0, 1, 2].map(|i| low[i].min(high[i])).into(), [0, 1, 2].map(|i| low[i].max(high[i])).into()]
}

fn boxes_meet(bounds: [Vector; 2], center: Vector, extent: Vector) -> bool {
    (0..3).all(|i| bounds[0][i] <= center[i] + extent[i] && center[i] - extent[i] <= bounds[1][i])
}

fn fluid_reach(bounds: [Vector; 2]) -> f32 {
    (bounds[1][0] - bounds[0][0]).hypot(bounds[1][1] - bounds[0][1]) * 0.5
}


pub(crate) fn fluid_line_check(bounds: [Vector; 2], height: f32, start: Vector, end: Vector, extent: Vector) -> Option<Hit> {
    let d = end - start;
    if extent == Vector::ZERO {
        let time = (height - start[2]) / d[2];
        if !(0.0..=1.0).contains(&time) {
            return None;
        }
        let location = start + d * time;
        let inside = (0..2).all(|i| bounds[0][i] <= location[i] && location[i] <= bounds[1][i]);
        return inside.then(|| Hit { time, location, normal: Vector::new(0.0, 0.0, 1.0) });
    }
    let (mut enter, mut exit) = (0.0_f32, 1.0_f32);
    let mut normal = Vector::new(0.0, 0.0, 1.0);
    for i in 0..3 {
        let (low, high) = (bounds[0][i] - extent[i], bounds[1][i] + extent[i]);
        if d[i].abs() < 1e-6 {
            if start[i] < low || start[i] > high {
                return None;
            }
            continue;
        }
        let (near, far, side) = if d[i] > 0.0 { ((low - start[i]) / d[i], (high - start[i]) / d[i], -1.0) } else { ((high - start[i]) / d[i], (low - start[i]) / d[i], 1.0) };
        if near > enter {
            enter = near;
            let mut axis = [0.0_f32; 3];
            axis[i] = side;
            normal = axis.into();
        }
        exit = exit.min(far);
        if enter > exit {
            return None;
        }
    }
    Some(Hit { time: enter, location: start + d * enter, normal })
}

fn local_extent(extent: Vector, axes: &[Vector; 3], scale: Vector) -> Vector {
    [0, 1, 2].map(|k| (0..3).map(|c| (axes[k][c] * extent[c]).abs()).sum::<f32>() / scale[k].abs()).into()
}

#[derive(Debug, Clone, Copy)]
#[expect(clippy::struct_excessive_bools, reason = "the flags retail's IsBlockedBy reads")]
pub(crate) struct Blocking {
    world_geometry: bool,
    collide_world: bool,
    brush_or_encroacher: bool,
    player: bool,
    fast: bool,
    block_actors: bool,
    block_players: bool,
}

impl Blocking {
    pub(crate) fn blocked_by(self, other: Self) -> bool {
        let blocks = |a: Self, for_player: bool| if for_player { a.block_players } else { a.block_actors };
        if other.world_geometry {
            return self.collide_world;
        }
        if other.brush_or_encroacher {
            return self.collide_world && blocks(other, self.player);
        }
        if self.brush_or_encroacher {
            return other.collide_world && blocks(self, other.player);
        }
        blocks(other, self.fast) && blocks(self, other.fast)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const UNROTATED: [Vector; 3] = [Vector::new(1.0, 0.0, 0.0), Vector::new(0.0, 1.0, 0.0), Vector::new(0.0, 0.0, 1.0)];

    #[test]
    fn cylinder_meets_box_takes_x_as_radius_and_z_as_height() {
        let at = Vector::new(0.0, 0.0, 0.0);
        let extent = Vector::new(10.0, 500.0, 20.0);
        assert!(cylinder_meets_box(at, 25.0, 40.0, Vector::new(34.0, 0.0, 59.0), extent));
        assert!(!cylinder_meets_box(at, 25.0, 40.0, Vector::new(35.0, 0.0, 0.0), extent));
        assert!(!cylinder_meets_box(at, 25.0, 40.0, Vector::new(0.0, 0.0, 60.0), extent));
        assert!(!cylinder_meets_box(at, 25.0, 40.0, Vector::new(0.0, 36.0, 0.0), extent));
    }

    #[test]
    fn a_line_hits_the_fluid_plane_anywhere_on_the_grid_from_both_sides() {
        let bounds = fluid_box(Vector::new(100.0, 0.0, 50.0), [33.0, 33.0], 32.0, false);
        for (from, to) in [(60.0, 40.0), (40.0, 60.0)] {
            let hit = fluid_line_check(bounds, 50.0, Vector::new(600.0, 300.0, from), Vector::new(600.0, 300.0, to), Vector::ZERO).expect("a hit");
            assert_eq!((hit.time, hit.location, hit.normal), (0.5, Vector::new(600.0, 300.0, 50.0), Vector::new(0.0, 0.0, 1.0)));
        }
        assert!(fluid_line_check(bounds, 50.0, Vector::new(700.0, 0.0, 60.0), Vector::new(700.0, 0.0, 40.0), Vector::ZERO).is_none());
        assert!(fluid_line_check(bounds, 50.0, Vector::new(600.0, 0.0, 90.0), Vector::new(600.0, 0.0, 60.0), Vector::ZERO).is_none());
        assert!(fluid_line_check(bounds, 50.0, Vector::new(600.0, 0.0, 60.0), Vector::new(800.0, 0.0, 60.0), Vector::ZERO).is_none());
    }

    #[test]
    fn a_box_sweep_hits_the_fluid_box_where_the_extent_first_reaches_it() {
        let bounds = fluid_box(Vector::ZERO, [11.0, 11.0], 10.0, false);
        let extent = Vector::new(10.0, 10.0, 10.0);
        let hit = fluid_line_check(bounds, 0.0, Vector::new(100.0, 0.0, 0.0), Vector::new(0.0, 0.0, 0.0), extent).expect("a hit");
        assert_eq!((hit.time, hit.normal), (0.4, Vector::new(1.0, 0.0, 0.0)));
        assert!(fluid_line_check(bounds, 0.0, Vector::new(100.0, 100.0, 0.0), Vector::new(70.0, 100.0, 0.0), extent).is_none());
    }

    #[test]
    fn fluid_reach_covers_the_grid_corners() {
        let bounds = fluid_box(Vector::ZERO, [33.0, 41.0], 32.0, true);
        let corner = bounds[1][0].hypot(bounds[1][1]);
        assert!((fluid_reach(bounds) - corner).abs() < 1e-3);
        assert!(fluid_reach(bounds) > 500.0);
    }

    #[test]
    fn fluid_box_spans_the_grid_and_five_units_of_height() {
        let at = Vector::new(100.0, 200.0, 300.0);
        let [min, max] = fluid_box(at, [11.0, 5.0], 20.0, false);
        assert_eq!((min, max), (Vector::new(0.0, 160.0, 295.0), Vector::new(200.0, 240.0, 305.0)));
        let [min, max] = fluid_box(at, [300.0, 5.0], 2.0, true);
        assert_eq!((min[0], max[0]), (-155.0, 355.0));
        assert!((max[1] - 200.0 - 4.0 * 0.866_025).abs() < 1e-3);
        let [min, max] = fluid_box(at, [0.0, 1.0], 20.0, false);
        assert_eq!((min[0], max[0], min[1], max[1]), (90.0, 110.0, 200.0, 200.0));
    }

    #[test]
    fn boxes_meet_counts_touching_edges() {
        let bounds = [Vector::new(0.0, 0.0, 0.0), Vector::new(10.0, 10.0, 10.0)];
        let extent = Vector::new(2.0, 2.0, 2.0);
        assert!(boxes_meet(bounds, Vector::new(12.0, 5.0, 5.0), extent));
        assert!(boxes_meet(bounds, Vector::new(5.0, -2.0, 12.0), extent));
        assert!(!boxes_meet(bounds, Vector::new(12.5, 5.0, 5.0), extent));
        assert!(!boxes_meet(bounds, Vector::new(5.0, 5.0, -2.5), extent));
    }

    #[test]
    fn local_extent_unrotated_unscaled_is_the_box() {
        let extent = Vector::new(10.0, 20.0, 30.0);
        assert_eq!(local_extent(extent, &UNROTATED, Vector::new(1.0, 1.0, 1.0)), extent);
    }

    #[test]
    fn local_extent_follows_rotation_and_scale() {
        let axes = [Vector::new(0.0, 1.0, 0.0), Vector::new(-1.0, 0.0, 0.0), Vector::new(0.0, 0.0, 1.0)];
        let extent = Vector::new(10.0, 20.0, 30.0);
        assert_eq!(local_extent(extent, &axes, Vector::new(1.0, 1.0, 1.0)), Vector::new(20.0, 10.0, 30.0));
        assert_eq!(local_extent(extent, &UNROTATED, Vector::new(2.0, -4.0, 0.5)), Vector::new(5.0, 5.0, 60.0));
    }
}

use std::{fs::File,io::{Read,Seek,SeekFrom},path::{Path,PathBuf},sync::{Mutex,OnceLock}};
use p2_package::{Package,Reader,Summary,Export,Import,Name};
struct Usx500 {
    files: FxHashMap<String,PathBuf>,
    recent: Vec<(String,UsxTable500)>,
    bounds: FxHashMap<String,Option<(Vector,Vector)>>
}
struct UsxTable500 {
    file: File,
    package: Package,
    exports: FxHashMap<String,usize>
}
static USX500:OnceLock<Mutex<Usx500>>=OnceLock::new();
pub fn install_usx500(root:&Path,pl:bool)->std::io::Result<usize>{
    let mut files=FxHashMap::default();
    for dir in std::iter::once(root.join("StaticMeshes")).chain(pl.then(||root.join("Paradise Lost/StaticMeshes"))){
        for entry in std::fs::read_dir(dir)? {
            let path=entry?.path();
            if path.extension().is_some_and(|s|s.eq_ignore_ascii_case("usx")) &&
                let Some(stem)=path.file_stem().and_then(|s|s.to_str()){
                files.insert(stem.to_ascii_lowercase(),path);
            }
        }
    }
    let n=files.len();
    if n==0{return Err(std::io::Error::other("Missing StaticMeshes/*.usx"))}
    USX500.set(Mutex::new(Usx500{files,recent:Vec::new(),bounds:FxHashMap::default()}))
        .map_err(|_|std::io::Error::other("USX root already set"))?;
    Ok(n)
}
impl UsxTable500 {
    fn open(path:&Path)->Option<Self>{
        let mut file=File::open(path).ok()?;
        let size=usize::try_from(file.metadata().ok()?.len()).ok()?;
        let mut window=|offset:usize,cap:usize|->Option<Vec<u8>>{
            let mut buf=vec![0;size.checked_sub(offset)?.min(cap)];
            file.seek(SeekFrom::Start(offset as u64)).ok()?;
            file.read_exact(&mut buf).ok()?;
            Some(buf)
        };
        let summary=Summary::read(&mut Reader::new(&window(0,4096)?)).ok()?;
        if summary.name_count>65536||summary.import_count>65536||summary.export_count>65536{return None}
        let names={
            let buf=window(summary.name_offset,summary.name_count.checked_mul(128)?.min(2<<20))?;
            let mut r=Reader::new(&buf);
            (0..summary.name_count).map(|_|Name::read(&mut r)).collect::<Result<Vec<_>,_>>().ok()?
        };
        let imports={
            let buf=window(summary.import_offset,summary.import_count.checked_mul(32)?)?;
            let mut r=Reader::new(&buf);
            (0..summary.import_count).map(|_|Import::read(&mut r,names.len())).collect::<Result<Vec<_>,_>>().ok()?
        };
        let entries={
            let buf=window(summary.export_offset,summary.export_count.checked_mul(48)?)?;
            let mut r=Reader::new(&buf);
            (0..summary.export_count).map(|_|Export::read(&mut r,names.len())).collect::<Result<Vec<_>,_>>().ok()?
        };
        let package=Package{summary,names,imports,exports:entries};
        let mut exports=FxHashMap::default();
        for (i,e) in package.exports.iter().enumerate(){
            if e.serial_offset.checked_add(e.serial_size)?>size{return None}
            if package.object_name(e.class_index)!=Some("StaticMesh"){continue}
            let mut chain=Vec::new();
            let mut j=i as i32+1;
            while j>0 && chain.len()<32 {
                chain.push(package.object_name(j)?);
                j=package.exports.get((j-1) as usize)?.package_index;
            }
            if j!=0{return None}
            chain.reverse();
            exports.insert(chain.join(".").to_ascii_lowercase(),i);
        }
        Some(Self{file,package,exports})
    }
    fn read<T,E>(&mut self,i:usize,decode:impl FnOnce(&Package,&[u8],&Export)->Result<T,E>)->Option<T>{
        let e=self.package.exports.get(i)?;
        if e.serial_size==0||e.serial_size>12<<20{return None}
        let mut buf=vec![0;e.serial_size];
        self.file.seek(SeekFrom::Start(e.serial_offset as u64)).ok()?;
        self.file.read_exact(&mut buf).ok()?;
        decode(&self.package,&buf,e).ok()
    }
    fn shape(&mut self,name:&str)->Option<LocalShape>{
        let i=*self.exports.get(name)?;
        let e=self.package.exports.get(i)?;
        let mesh=if e.serial_size<=2<<20{self.read(i,read_collision94)?}else{
            self.file.seek(SeekFrom::Start(e.serial_offset as u64)).ok()?;
            let mut buf=Vec::new();
            let mut parsed=None;
            for mb in [2,4,8,12]{
                let start=buf.len();
                let limit=e.serial_size.min(mb<<20);
                buf.try_reserve_exact(limit-start).ok()?;
                buf.resize(limit,0);
                self.file.read_exact(&mut buf[start..]).ok()?;
                if let Ok(mesh)=p2_assets::read_collision94_prefix500(&self.package,&buf,e){parsed=Some(mesh);break}
                if limit==e.serial_size{break}
            }
            parsed?
        };
        let model=mesh.use_simple_box_collision.then(||usize::try_from(mesh.collision_model).ok()).flatten().and_then(|i|i.checked_sub(1)).and_then(|i|self.read(i,read_model));
        let (boxes,slots)=static_mesh_collision(&mesh,model.as_ref(),false);
        if boxes.iter().flatten().flatten().any(|x|!x.is_finite()){return None}
        Some(LocalShape::new(boxes,None,slots.into(),Arc::default()))
    }
}
pub(crate) fn karma_usx65(path:&str)->Option<(p2_assets::StaticMesh,Option<p2_assets::KMeshProps>)>{
    let mut state=USX500.get()?.lock().ok()?;
    let key=path.to_ascii_lowercase();
    let (pkg,name)=key.split_once('.')?;
    if let Some(i)=state.recent.iter().position(|(id,_)|id==pkg){
        let item=state.recent.remove(i);
        state.recent.push(item);
    }else{
        if state.recent.len()>=4{state.recent.remove(0);}
        let table=UsxTable500::open(state.files.get(pkg)?)?;
        state.recent.push((pkg.to_owned(),table));
    }

    let table=&mut state.recent.last_mut()?.1;
    let i=*table.exports.get(name)?;
    let m=table.read(i,read_collision94)?;
    let props=usize::try_from(m.physics_props).ok().and_then(|i|i.checked_sub(1)).and_then(|i|table.read(i,p2_assets::read_kmesh_props));
    Some((m,props))
}
fn collision25_shape(path:&str)->Option<LocalShape>{
    let mut state=USX500.get()?.lock().ok()?;
    let key=path.to_ascii_lowercase();
    let (pkg,name)=key.split_once('.')?;
    if let Some(i)=state.recent.iter().position(|(id,_)|id==pkg){
        let item=state.recent.remove(i);
        state.recent.push(item);
    }else{
        if state.recent.len()>=4{state.recent.remove(0);}
        let table=UsxTable500::open(state.files.get(pkg)?)?;
        state.recent.push((pkg.to_owned(),table));
    }
    let shape=state.recent.last_mut()?.1.shape(name)?;
    state.bounds.insert(key,box500(&shape));
    Some(shape)
}
pub(crate) fn packed_box48(path:&str)->Option<(Vector,Vector)>{
    if let Some(b)=USX500.get()?.lock().ok()?.bounds.get(&path.to_ascii_lowercase()).copied(){return b}
    box500(&collision25_shape(path)?)
}
fn box500(shape:&LocalShape)->Option<(Vector,Vector)>{
    if shape.boxes.len()!=12{return None}
    let (lo,hi)=shape.box_bounds?;
    if (0..3).any(|i|hi[i]-lo[i]<0.01){return None}
    let mut corners=0u32;
    for p in shape.boxes.iter().flatten(){
        let mut mask=0;
        for i in 0..3{
            if (p[i]-hi[i]).abs()<0.001{mask|=1<<i;}
            else if (p[i]-lo[i]).abs()>=0.001{return None}
        }
        corners|=1<<mask;
    }
    (corners==255).then_some((lo.into(),hi.into()))
}

