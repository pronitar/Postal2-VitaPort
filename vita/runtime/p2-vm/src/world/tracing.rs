// NPC42: selected 0.7.0 behaviours on the 4.1 VM.
use std::sync::Arc;
use p2_assets::read_static_mesh_materials;
use p2_collision::{Hit, Primitive, Sides, box_check, line_check, line_check_node, mesh_box_check, mesh_line_check, mesh_line_check_at, pull_back, pull_back_units, segment_cylinder, terrain_box_check, terrain_line_check};
use p2_math::Vector;
use crate::native_id::Native;
use crate::natives::vector_arg;
use crate::{Error, LoaderRef, ObjectId, Prop, Value, Vm};
use super::trace;

const OWNER_CHAIN: usize = 64;

fn earliest(a: &(Option<ObjectId>, Hit), b: &(Option<ObjectId>, Hit)) -> std::cmp::Ordering {
    a.1.time.total_cmp(&b.1.time)
}

fn pc_zone_radius020(hops: u8) -> f32 {
    if hops == u8::MAX { return 0.0; }
    let hops = i32::from(hops);
    0.85f64.powi(hops * hops) as f32
}

// ULevel builds a directed distance table from the authored Zone.Connectivity.
// Invalid metadata has no table. A valid but disconnected pair has distance 255.
fn pc_zone_paths020(zones: &[[u64; 4]]) -> Vec<u8> {
    let count = zones.len();
    if count == 0 || count > 256 || zones.iter().enumerate()
        .any(|(i, z)| z[i / 64] & (1u64 << (i % 64)) == 0) {
        return Vec::new();
    }
    let mut paths = vec![u8::MAX; count * count];
    let mut queue = Vec::with_capacity(count);
    for (from, row) in paths.chunks_exact_mut(count).enumerate() {
        row[from] = 0;
        queue.clear();
        queue.push(from);
        let mut head = 0;
        while head < queue.len() {
            let here = queue[head];
            head += 1;
            let step = row[here].saturating_add(1);
            for (word, &mask) in zones[here].iter().enumerate() {
                let mut bits = mask;
                while bits != 0 {
                    let next = 64 * word + bits.trailing_zeros() as usize;
                    bits &= bits - 1;
                    if next >= count { return Vec::new(); }
                    if step < row[next] {
                        row[next] = step;
                        queue.push(next);
                    }
                }
            }
        }
    }
    paths
}

impl<L: LoaderRef> Vm<L> {
    // CheckHearSound passes CanHearSound before ClientHearSound (PC 5100).
    // Include SLOT_Talk outside Matinee so a camera cut cannot leak a remote conversation.
    pub(crate) fn cinematic_hears_npc020(&self, sound: &crate::PlayedSound) -> bool {
        const SLOT_TALK: u8 = 5;
        if self.scene76.is_none() && sound.slot != SLOT_TALK { return true; }
        let Some(actor) = sound.actor.filter(|&actor| {
            sound.attenuate && !sound.max_priority && !self.store.is_deleted(actor)
                && self.store.is_a(actor, crate::Kind::Pawn) && !self.is_player(actor)
        }) else { return true };
        let Some(player) = self.player() else { return true };
        let ear = if let Some(scene) = self.scene76 {
            if self.store.is_deleted(scene) || !self.store.flag_of(scene, Prop::bIsRunning)
                || self.store.object_of(scene, Prop::OldPawn) == Some(actor)
                || self.store.object_of(scene, Prop::Viewer) != Some(player) {
                return true;
            }
            self.store.location(player)
        } else {
            let Some(pawn) = self.store.object_of(player, Prop::Pawn) else { return true };
            if pawn == actor || self.store.is_deleted(pawn)
                || self.store.object_of(player, Prop::ViewTarget).is_some_and(|v| v != pawn && v != player) {
                return true;
            }
            let at = self.store.location(pawn);
            Vector::new(at[0], at[1], at[2] + self.store.float_of(pawn, Prop::EyeHeight))
        };
        let Some(model) = self.world.model.as_ref() else { return true };
        let source = sound.location.unwrap_or_else(|| self.store.location(actor));
        if sound.occlusion == crate::ESoundOcclusion::None { return true; }
        let distance_squared = (source - ear).size_squared();
        let limit = sound.radius * 100.0;
        if !(limit > 0.0 && distance_squared.is_finite()) {
            return true;
        }
        if distance_squared >= limit * limit {
            return false;
        }
        // No BSP trace is needed within the same zone or inside the occluded radius.
        let from = usize::from(p2_collision::point_zone(model, ear));
        let to = usize::from(p2_collision::point_zone(model, source));
        let count = model.zones.len();
        if from == 0 || to == 0 || from == to || from >= count || to >= count {
            return true;
        }
        let paths = self.world.hearing_zone_hops020.get_or_init(|| {
            pc_zone_paths020(&model.zones.iter().map(|z| z.connectivity).collect::<Vec<_>>())
        });
        let Some(&hops) = paths.get(from * count + to) else { return true };
        let limit = limit * pc_zone_radius020(hops);
        distance_squared < limit * limit || !self.sound_blocked(ear, source, sound.occlusion)
    }

    pub(crate) fn clear_bsp42(&self, start: Vector, end: Vector) -> bool {
        self.world.model.as_ref().is_none_or(|model| line_check(model, start, end).is_none())
    }

    pub fn sound_blocked(&self, start: Vector, end: Vector, mode: crate::ESoundOcclusion) -> bool {
        use crate::ESoundOcclusion::{All, Bsp, Default, None, StaticMeshes};
        match mode {
            None => false,
            Default | Bsp => !self.clear_bsp42(start, end),
            StaticMeshes | All => {
                if mode == All && !self.clear_bsp42(start, end) {
                    return true;
                }
                self.world.line_grid.with_near(start, end, 0.0, |near| {
                    mesh_line_check(near.iter().map(|&i| &*self.world.lines[i].shape), start, end).is_some()
                })
            }
        }
    }

    pub fn trace_world(&self, start: Vector, end: Vector, extent: Vector) -> Option<Hit> {
        self.trace_world_actor(start, end, extent).map(|(_, hit)| hit)
    }

    pub(crate) fn trace_world_actor(&self, start: Vector, end: Vector, extent: Vector) -> Option<(Option<ObjectId>, Hit)> {
        if extent != Vector::ZERO {
            let bsp = self.trace_bsp(start, end, extent).map(|hit| (self.level, hit));
            return bsp.into_iter().chain(self.trace_boxes(start, end, extent)).min_by(earliest);
        }
        self.world_line94::<false>(start, end, self.bsp_line94(start, end))
    }

    pub(crate) fn solid_at020(&self, at: Vector) -> Option<bool> {
        self.world.model.as_ref().map(|model| p2_collision::point_solid(model, at))
    }

    pub(crate) fn bsp_line94(&self, start: Vector, end: Vector) -> Option<Hit> {
        self.world.model.as_ref().and_then(|model| line_check(model, start, end))
    }

    // Equivalent to first_hit(..., ZERO, _, LEVEL): no dynamic candidates.
    // The caller has already checked this exact BSP segment for direct hearing.
    pub(crate) fn muffled_line94(&mut self, start: Vector, end: Vector, direct: Hit) -> Vector {
        let timed = self.diagnostics.count_work.then(std::time::Instant::now);
        self.count(crate::profiling::Work::Trace);
        let result = self.world_line94::<false>(start, end, Some(direct));
        if let Some(started) = timed {
            self.count_n(crate::profiling::Work::TraceWorldMicros, started.elapsed().as_micros() as usize);
        }
        result.map_or(Vector::ZERO, |(_, hit)| hit.location)
    }

    fn world_line94<const ANY: bool>(&self, start: Vector, end: Vector, raw: Option<Hit>) -> Option<(Option<ObjectId>, Hit)> {
        let world = &self.world;
        let bsp = raw.map(|hit| pull_back(start, end, hit, 0.5));
        let terrain = world.terrains.iter().filter_map(|t| terrain_line_check(t, start, end, Sides::FrontOnly)).map(|hit| pull_back(start, end, hit, 0.5));
        let mut level = bsp.into_iter().chain(terrain).map(|hit| (self.level, hit));
        // Only the boolean visitor returns immediately on every level hit.
        if ANY && let Some(hit) = level.next() { return Some(hit); }
        let length = (end - start).size();
        let mesh = world
            .line_grid
            .with_near(start, end, 0.0, |near| {
                let (hit, index, _) = mesh_line_check_at(near.iter().map(|&i| &*world.lines[i].shape), start, end)?;
                Some((world.lines[*near.get(index)?].actor, hit))
            })
            .map(|(actor, hit)| (Some(actor), pull_back(start, end, hit, pull_back_units(Primitive::StaticMesh, length))));
        level.chain(mesh).min_by(earliest)
    }

    pub(crate) fn trace_boxes(&self, start: Vector, end: Vector, extent: Vector) -> Option<(Option<ObjectId>, Hit)> {
        let world = &self.world;
        let length = (end - start).size();
        let terrain = world.terrains.iter().filter_map(|t| terrain_box_check(t, start, end, extent)).map(|hit| (self.level, pull_back(start, end, hit, 0.5)));
        let shape = world.box_grid.with_near(start, end, extent.x.max(extent.y), |near| {
            let query = p2_collision::BoxSweep95::new(start, end, extent);
            near.iter()
                .map(|&i| &world.boxes[i])
                .filter_map(|w| {
                    let primitive = if w.model { Primitive::Brush } else { Primitive::StaticMesh };
                    query.check(&w.shape).map(|hit| (Some(w.actor), pull_back(start, end, hit, pull_back_units(primitive, length))))
                })
                .min_by(earliest)
        });
        terrain.chain(shape).min_by(earliest)
    }

    pub(crate) fn trace_bsp(&self, start: Vector, end: Vector, extent: Vector) -> Option<Hit> {
        self.world.model.as_ref().and_then(|model| box_check(model, &self.world.hulls, start, end, extent))
    }

    pub(crate) fn world_encroached(&self, location: Vector, extent: Vector) -> bool {
        let bsp = self.world.model.as_ref().is_some_and(|model| p2_collision::point_check(model, &self.world.hulls, location, extent).is_some());
        bsp || self.world.box_grid.with_near(location, location, extent.x.max(extent.y), |near| {
            p2_collision::mesh_box_overlaps(near.iter().map(|&i| &*self.world.boxes[i].shape), location, extent)
        })
    }

    pub(crate) fn trace_lines(&self, start: Vector, end: Vector) -> Option<Hit> {
        let world = &self.world;
        let terrain = world.terrains.iter().filter_map(|t| terrain_line_check(t, start, end, Sides::FrontOnly));
        let mesh = world.line_grid.with_near(start, end, 0.0, |near| mesh_line_check(near.iter().map(|&i| &*world.lines[i].shape), start, end));
        terrain.chain(mesh).min_by(|a, b| a.time.total_cmp(&b.time))
    }

    pub(crate) fn owner_chain(&self, actor: ObjectId) -> impl Iterator<Item = ObjectId> {
        std::iter::successors(Some(actor), |&at| self.store.object_of(at, Prop::Owner)).take(OWNER_CHAIN)
    }

    pub(crate) fn is_owned_by(&self, actor: ObjectId, owner: ObjectId) -> bool {
        self.owner_chain(actor).any(|at| at == owner)
    }

    pub(crate) fn should_trace(&self, actor: ObjectId, source: Option<ObjectId>, flags: u32) -> bool {
        use crate::{Kind, Prop};
        let source_not_pawn = source.is_some_and(|s| !self.store.is_a(s, Kind::Pawn));
        if self.store.is_a(actor, Kind::Pawn) {
            return !(self.store.flag_of(actor, Prop::bOnlyAffectPawns) && source_not_pawn) && flags & trace::PAWNS != 0;
        }
        if self.store.is_a(actor, Kind::Mover) {
            return flags & trace::MOVERS != 0;
        }
        if source.is_some_and(|s| self.store.flag_of(s, Prop::bOnlyAffectPawns)) || (self.store.flag_of(actor, Prop::bOnlyAffectPawns) && source_not_pawn) {
            return false;
        }
        let volume = self.store.is_a(actor, Kind::Volume);
        if volume && self.store.is_a(actor, Kind::BlockingVolume) && source.is_none_or(|s| !self.class_blocks(actor, s)) {
            return false;
        }
        if self.store.flag_of(actor, Prop::bWorldGeometry) && flags & trace::LEVEL_GEOMETRY != 0 {
            return true;
        }
        if flags & (if volume { trace::VOLUMES } else { trace::OTHERS }) == 0 || (!volume && self.store.flag_of(actor, Prop::bWorldGeometry)) {
            return false;
        }
        if flags & trace::ONLY_PROJ_ACTOR != 0 {
            self.store.flag_of(actor, Prop::bProjTarget) || (self.store.flag_of(actor, Prop::bBlockActors) && self.store.flag_of(actor, Prop::bBlockPlayers))
        } else if flags & trace::BLOCKING != 0 {
            source.is_some_and(|s| self.is_blocked_by(s, actor))
        } else {
            true
        }
    }

    pub(crate) fn line_check(&mut self, start: Vector, end: Vector, extent: Vector, source: Option<ObjectId>, flags: u32) -> Vec<(Option<ObjectId>, Hit)> {
        let mut hits = Vec::new();
        self.line_check_each::<false>(start, end, extent, source, flags, |actor, hit| {
            hits.push((actor, hit));
            false
        });
        hits.sort_by(|a, b| a.1.time.total_cmp(&b.1.time));
        hits
    }

    pub(crate) fn first_hit(&mut self, start: Vector, end: Vector, extent: Vector, source: Option<ObjectId>, flags: u32) -> Option<(Option<ObjectId>, Hit)> {
        let mut best: Option<(Option<ObjectId>, Hit)> = None;
        self.line_check_each::<false>(start, end, extent, source, flags, |actor, hit| {
            if best.as_ref().is_none_or(|(_, b)| hit.time.total_cmp(&b.time).is_lt()) {
                best = Some((actor, hit));
            }
            false
        });
        best
    }

    pub(crate) fn keep_line_of_sight(&mut self, source: Option<ObjectId>, from: Vector, items: &mut Vec<Value>) {
        items.retain(|item| match item {
            &Value::Object(Some(object)) => {
                let to=self.ragdoll_contact57(object,from).unwrap_or_else(||self.store.vector(object,Prop::Location));
                self.first_hit(from, to, Vector::ZERO, source, trace::WORLD).is_none_or(|(actor, _)| actor == Some(object))
            }
            _ => false,
        });
    }

    pub(crate) fn any_hit(&mut self, start: Vector, end: Vector, extent: Vector, source: Option<ObjectId>, flags: u32) -> bool {
        let mut blocked = false;
        self.line_check_each::<true>(start, end, extent, source, flags, |_, _| {
            blocked = true;
            true
        });
        blocked
    }

    pub fn corona_blocked(&mut self, eye: Vector, light: Vector) -> bool {
        self.any_hit(eye, light, Vector::ZERO, None, trace::WORLD)
    }

    pub fn zones_seen_from(&self, eye: Vector) -> u64 {
        let Some(model) = self.world.model.as_ref() else { return u64::MAX };
        let Some(leaf) = p2_collision::point_leaf(model, eye).and_then(|leaf| model.leaves.get(leaf)) else { return u64::MAX };
        if leaf.visible_zones == 0 {
            return u64::MAX;
        }
        leaf.visible_zones | 1 | (1u64 << (p2_collision::point_zone(model, eye) & 63))
    }

    pub(crate) fn zones_connected(&self, from: u8, to: u8) -> bool {
        self.world.model.as_ref().and_then(|model| model.zones.get(usize::from(from))).is_some_and(|zone| zone.connectivity[usize::from(to / 64)] >> (to % 64) & 1 != 0)
    }

    pub fn zone_number(&self, point: Vector) -> u8 {
        self.world.model.as_ref().map_or(0, |model| p2_collision::point_zone(model, point))
    }

    fn line_check_each<const ANY: bool>(
        &mut self,
        start: Vector,
        end: Vector,
        extent: Vector,
        source: Option<ObjectId>,
        flags: u32,
        mut visit: impl FnMut(Option<ObjectId>, Hit) -> bool,
    ) {
        let mut reach = 1.0;
        let timed = self.diagnostics.count_work.then(std::time::Instant::now);
        self.count(crate::profiling::Work::Trace);
        let level_hit = if flags & (trace::LEVEL | trace::LEVEL_GEOMETRY) != 0 {
            if ANY && extent == Vector::ZERO {
                self.world_line94::<true>(start, end, self.bsp_line94(start, end))
            } else {
                self.trace_world_actor(start, end, extent)
            }
        } else { None };
        let timed = timed.map(|started| {
            self.count_n(crate::profiling::Work::TraceWorldMicros, started.elapsed().as_micros() as usize);
            std::time::Instant::now()
        });
        if let Some((actor, hit)) = level_hit {
            reach = hit.time;
            if visit(actor, hit) {
                return;
            }
        }
        if flags & (trace::PAWNS | trace::MOVERS | trace::VOLUMES | trace::OTHERS | trace::LEVEL_GEOMETRY) == 0 {
            return;
        }
        let zero_extent = extent == Vector::ZERO;
        let blocks_traces = if zero_extent { Prop::bBlockZeroExtentTraces } else { Prop::bBlockNonZeroExtentTraces };
        let length = (end - start).size();
        // RAYS94: leave diagnostic candidate accounting and other masks alone.
        let world_only94=flags==trace::WORLD && !self.diagnostics.count_work;
        let candidates = self.colliders_along([start.x, start.y], [end.x, end.y], extent.x.max(extent.y), world_only94);
        let mut source_owners = [None; OWNER_CHAIN];
        for (slot, owner) in source_owners.iter_mut().zip(source.into_iter().flat_map(|s| self.owner_chain(s))) {
            *slot = Some(owner);
        }
        for entry in &candidates {
            let actor = entry.actor;
            if self.world.is_static(actor)
                || Some(actor) == source
                || self.store.is_deleted(actor)
                || !self.store.flag_of(actor, Prop::bCollideActors)
                || !self.store.flag_of(actor, blocks_traces)
                || source_owners.iter().map_while(|&owner| owner).any(|owner| owner == actor)
                || !self.should_trace(actor, source, flags)
            {
                continue;
            }
            self.count(crate::profiling::Work::TraceCandidate);
            let ragdoll = if zero_extent { self.ragdoll_line_check(actor, start, end) } else { None };
            if ragdoll.is_some() {
                self.count(crate::profiling::Work::TraceRagdoll);
            }
            let hit = if let Some(hit) = ragdoll {
                hit
            } else if let Some(shape) = self.fill_shape(actor).and_then(|placement| self.placed_shape(actor, &placement)) {
                let primitive = if shape.model { Primitive::Brush } else { Primitive::StaticMesh };
                let units = if zero_extent && shape.model { 0.5 } else { pull_back_units(primitive, length) };
                if zero_extent { mesh_line_check([&*shape.lines], start, end) } else { mesh_box_check([&*shape.boxes], start, end, extent) }
                    .map(|hit| pull_back(start, end, hit, units))
            } else if self.store.is_a(actor, self.script.lookups.class_names.fluid_surface_info) {
                let height = self.store.vector(actor, Prop::Location)[2];
                crate::collision::fluid_line_check(self.fluid_bounds(actor), height, start, end, extent)
            } else {
                let radius = self.store.float_of(actor, Prop::CollisionRadius) + extent.x.max(extent.y);
                let height = self.store.float_of(actor, Prop::CollisionHeight) + extent.z;
                segment_cylinder(start, end, self.store.vector(actor, Prop::Location), radius, height)
            };
            if let Some(hit) = hit.filter(|hit| hit.time <= reach)
                && visit(Some(actor), hit)
            {
                break;
            }
        }
        self.give_entries(candidates);
        if let Some(started) = timed {
            self.count_n(crate::profiling::Work::TraceActorsMicros, started.elapsed().as_micros() as usize);
        }
    }

    #[expect(clippy::unnecessary_wraps, reason = "every native dispatcher has this shape: `natives::call` returns its result")]
    pub(crate) fn trace_native(&mut self, native: Native, this: Option<ObjectId>, args: &mut [Value]) -> Result<Option<Value>, Error> {
        let here = this.map_or(Vector::ZERO, |this| self.store.vector(this, Prop::Location));
        if native == Native::FastTrace {
            let end = vector_arg(args, 0).unwrap_or(here);
            let start = vector_arg(args, 1).unwrap_or(here);
            return Ok(Some(Value::Bool(!self.any_hit(start, end, Vector::ZERO, this, trace::WORLD))));
        }
        let end = vector_arg(args, 2).unwrap_or(here);
        let start = vector_arg(args, 3).unwrap_or(here);
        let actors = match args.get(4) {
            None | Some(Value::Map) => this.is_some_and(|this| self.store.flag_of(this, Prop::bCollideActors)),
            Some(value) => crate::interp::truthy(value),
        };
        let extent = vector_arg(args, 5).unwrap_or(Vector::ZERO);
        let flags = if actors { trace::PROJ_TARGETS } else { trace::WORLD };
        let Some((actor, hit)) = self.first_hit(start, end, extent, this, flags) else {
            // A miss still writes the zeroed result: scripts keeping `HitLocation` see (0, 0, 0), not the previous hit.
            for slot in args.iter_mut().take(2) {
                *slot = Value::Vector(Vector::ZERO);
            }
            if let Some(slot @ Value::Object(_)) = args.get_mut(6) {
                *slot = Value::Object(None);
            }
            return Ok(Some(Value::Object(None)));
        };
        if let Some(slot) = args.get_mut(0) {
            *slot = Value::Vector(hit.location);
        }
        if let Some(slot) = args.get_mut(1) {
            *slot = Value::Vector(hit.normal);
        }
        if matches!(args.get(6), Some(Value::Object(_))) {
            let material = if extent == Vector::ZERO { self.hit_material(actor, start, end, &hit) } else { None };
            args[6] = Value::Object(material);
        }
        Ok(Some(Value::Object(actor)))
    }

    fn hit_material(&mut self, actor: Option<ObjectId>, start: Vector, end: Vector, hit: &Hit) -> Option<ObjectId> {
        if actor.is_some() && actor == self.level {
            let model = self.world.model.as_ref()?;
            let (_, node) = line_check_node(model, start, end).filter(|(bsp, _)| bsp.time <= hit.time)?;
            let material = model.surfaces.get(model.nodes.get(node?)?.surface)?.material;
            let map = self.world.map?;
            let loader = self.loader.clone();
            let id = self.object_ref(&loader.package(map).package, map, material)?;
            self.load_stub(id);
            return Some(id);
        }
        let mesh_actor = actor?;
        let shape = self.fill_shape(mesh_actor).and_then(|placement| self.placed_shape(mesh_actor, &placement))?;
        let (_, _, triangle) = mesh_line_check_at([&*shape.lines], start, end)?;
        let slot = shape.lines.slot(triangle)? as usize;
        if let Some(Value::Array(skins)) = self.store.get(mesh_actor, Prop::Skins)
            && let Some(&Value::Object(Some(skin))) = skins.get(slot)
        {
            self.load_stub(skin);
            return Some(skin);
        }
        let mesh = self.store.object_of(mesh_actor, Prop::StaticMesh)?;
        let loader = self.loader.clone();
        let (package, materials) = match self.world.mesh_materials.get(&mesh) {
            Some(known) => known.clone()?,
            None => {
                let read = loader.loaded_export_by_path_of_class(&self.store.object(mesh).path, "StaticMesh").and_then(|(package, export)| {
                    let source = loader.package(package);
                    let materials = read_static_mesh_materials(&source.package, &source.data, &source.package.exports[export]).ok()?;
                    Some((package, Arc::<[i32]>::from(materials)))
                });
                self.world.mesh_materials.insert(mesh, read.clone());
                read?
            }
        };
        let source = loader.package(package);
        let id = self.object_ref(&source.package, package, *materials.get(slot)?)?;
        self.load_stub(id);
        Some(id)
    }

    pub(crate) fn trace_actors_items(&mut self, this: Option<ObjectId>, args: &[Value]) -> Vec<Value> {
        let class = match args.first() {
            Some(&Value::Object(Some(class))) => self.store.object(class).name,
            _ => self.script.lookups.class_names.actor,
        };
        let here = this.map_or(Vector::ZERO, |this| self.store.vector(this, Prop::Location));
        let (end, start, extent) = (vector_arg(args, 3).unwrap_or(here), vector_arg(args, 4).unwrap_or(here), vector_arg(args, 5).unwrap_or(Vector::ZERO));
        // A queue sweeps a wide selection box along its authored line. This box
        // can overlap the counter at t=0. Only pawns are candidates for this
        // iterator, including the reverse walk from EnterQPoint. Keep collision
        // and sight traces, other actor iterators and weapon rays unchanged.
        let queue_sweep310 = extent != Vector::ZERO
            && self.store.name(class).eq_ignore_ascii_case("P2Pawn")
            && this.is_some_and(|source| {
                self.store.is_a(source, "QPoint")
                    || self.store.object_of(source, "CurrentInterestPoint")
                        .is_some_and(|point| self.store.is_a(point, "QPoint"))
            });
        let mask = if queue_sweep310 { trace::PAWNS } else { trace::ALL_COLLIDING };
        self.line_check(start, end, extent, this, mask)
            .into_iter()
            .map(|(actor, hit)| match actor {
                Some(actor) if !self.store.is_deleted(actor) && self.store.is_a(actor, class) => Value::Struct(vec![
                    Value::Object(Some(actor)),
                    Value::Vector(hit.location),
                    Value::Vector(hit.normal),
                ]),
                _ => Value::Map,
            })
            .collect()
    }
}

impl<L: LoaderRef> Vm<L>{
    pub fn lamp_masks77(&self, lamps:&[[f32;7]])->Vec<u64>{
        let Some(model)=self.world.model.as_ref() else{return vec![]};
        if model.zones.len()<=1 || model.zones.len()>64{return vec![]}
        let mut portals=Vec::new();
        for n in &model.nodes{
            if n.zones[0]==n.zones[1] || !model.surfaces.get(n.surface).is_some_and(|s|s.poly_flags & p2_assets::poly_flags::PORTAL!=0){continue}
            if n.zones.iter().any(|&a|a>=64){return vec![]}
            let corners=model.verts.iter().skip(n.vert_pool).take(n.num_vertices as usize).filter_map(|v|model.points.get(v.point));
            let (sum,count)=corners.clone().fold((Vector::default(),0.),|(s,c),&v|(s+Vector::from(v),c+1.));
            if count==0.{continue}
            let mid=sum*(1./count);
            let d=corners.map(|&v|(Vector::from(v)-mid).size()).fold(0.,f32::max);
            portals.push((mid,d,n.zones));
        }
        let mut edges=Vec::new();
        lamps.iter().map(|l|{
            let at=Vector::from([l[0],l[1],l[2]]);
            let z=self.zone_number(at);
            // Invalid zones or fixtures embedded in solid BSP retain the original fallback.
            if z==0 || z>=64 || p2_collision::point_solid(model,at){return u64::MAX}
            edges.clear();
            for &(m,d,[a,b]) in &portals{
                if (m-at).size()<=l[3]+d{edges.push((1u64<<a)|(1u64<<b));}
            }
            let mut mask=1u64<<z;
            loop{
                let before=mask;
                for &e in &edges{if mask&e!=0{mask|=e;}}
                if mask==before{break}
            }
            mask|1
        }).collect()
    }
}
