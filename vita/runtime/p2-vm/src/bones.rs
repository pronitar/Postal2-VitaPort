use std::sync::Arc;

use rustc_hash::FxHashMap;

use p2_assets::pose::{Frame, LocalBone, MeshDirection, blend_sampled015, bone_frames, channel_weight, controlled, mesh_direction, mesh_to_world, tween_pose};
use p2_assets::{MeshAnimation, SkeletalMesh, read_mesh_animation, read_primitive_sphere, read_skeletal_mesh};

use p2_math::{Rotator, Vector};
use p2_package::{Loader, PackageId};

use crate::enums::EDrawType;
use crate::anim::{AnimChannel, BoneControl, BoneDirection};
use crate::collision::Placement;
use crate::object_table::ObjectTable;
use crate::{LoaderRef, NameId, ObjectId, ObjectStore, Value, Vm, Prop};

pub(crate) struct PosedMesh {
    pub(crate) mesh: SkeletalMesh,
    pub(crate) names: Vec<String>,
    pub(crate) parents: Vec<usize>,
    pub(crate) aliases: Vec<(String, String)>,
    pub(crate) reference: Vec<Frame>,
}

impl PosedMesh {
    pub(crate) fn match_ref_bone(&self, name: &str) -> Option<usize> {
        let name = self.aliases.iter().find(|(alias, _)| alias == name).map_or(name, |(_, bone)| bone.as_str());
        self.names.iter().position(|n| n == name)
    }
}

pub(crate) struct PosedAnimation {
    source49: Option<(PackageId,usize)>,
    animation: Arc<MeshAnimation>,
    bones: Vec<String>,
    sequences: Vec<String>,
}

#[derive(Default)]
pub(crate) struct BoneData {
    idle_pose80:Option<(ObjectId,ObjectId,NameId,Arc<[LocalBone]>)>,
    meshes: FxHashMap<ObjectId, Option<Arc<PosedMesh>>>,
    animations: FxHashMap<ObjectId, Option<Arc<PosedAnimation>>>,
    pub(crate) parsed: MeshAnimations,
    epoch49: u64,
    tracks49: FxHashMap<(PackageId,usize),(u64,usize)>,
    poses: ObjectTable<Box<(PoseKey, Arc<[Frame]>)>>,
    bone_maps: FxHashMap<(ObjectId, ObjectId), Arc<[Option<usize>]>>,
    sequences: FxHashMap<(ObjectId, NameId), Option<usize>>,
    mesh_bones: FxHashMap<(ObjectId, NameId), Option<usize>>,
    ref_bones: FxHashMap<(ObjectId, NameId), Option<usize>>,
    spheres: FxHashMap<(ObjectId, &'static str), [f32; 4]>,
}

const POSE_CACHE_LIMIT: usize = 256;
pub(crate) const MESH_ANIMATION: &str = "MeshAnimation";
pub(crate) const SKELETAL_MESH: &str = "SkeletalMesh";
pub(crate) const STATIC_MESH: &str = "StaticMesh";

/// Floats compare by bits, so `-0.0` and `0.0` differ and a NaN matches itself.
#[derive(Debug, PartialEq, Eq)]
struct PoseKey {
    mesh: ObjectId,
    channels: Vec<(NameId, NameId, Option<ObjectId>, [u32; 2], Option<usize>)>,
    scales: Vec<(NameId, u32)>,
    controls: Vec<(NameId, [i32; 3], [u32; 5])>,
    directions: Vec<(NameId, [i32; 3], [u32; 4])>,
    rotation: Rotator,
    placement: [[u32; 3]; 3],
}

fn channel_key(&(c, a): &(&AnimChannel, Option<ObjectId>)) -> (NameId, NameId, Option<ObjectId>, [u32; 2], Option<usize>) {
    (c.sequence, c.blend_bone, a, [c.frame.to_bits(), c.blend_alpha.to_bits()], c.tween().map(|(from, _)| Arc::as_ptr(from).addr()))
}

fn scale_key((bone, scale): (NameId, f32)) -> (NameId, u32) {
    (bone, scale.to_bits())
}

fn control_key(control: &BoneControl) -> (NameId, [i32; 3], [u32; 5]) {
    let [x, y, z]: [f32; 3] = control.location.into();
    (control.bone, control.rotation.into(), [control.rotation_alpha, x, y, z, control.location_alpha].map(f32::to_bits))
}

fn direction_key(direction: &BoneDirection) -> (NameId, [i32; 3], [u32; 4]) {
    let [x, y, z]: [f32; 3] = direction.translation.into();
    (direction.bone, direction.turn.into(), [x, y, z, direction.alpha].map(f32::to_bits))
}

fn placement_key(Placement { location, scale, pre_pivot, .. }: Placement) -> [[u32; 3]; 3] {
    [location, scale, pre_pivot].map(|v: Vector| <[f32; 3]>::from(v).map(f32::to_bits))
}

impl PoseKey {
    fn new<'a>(
        mesh: ObjectId,
        channels: &[(&AnimChannel, Option<ObjectId>)],
        scales: impl IntoIterator<Item = (NameId, f32)>,
        controls: impl IntoIterator<Item = &'a BoneControl>,
        directions: impl IntoIterator<Item = &'a BoneDirection>,
        placement: Placement,
    ) -> Self {
        Self {
            mesh,
            channels: channels.iter().map(channel_key).collect(),
            scales: scales.into_iter().map(scale_key).collect(),
            controls: controls.into_iter().map(control_key).collect(),
            directions: directions.into_iter().map(direction_key).collect(),
            rotation: placement.rotation,
            placement: placement_key(placement),
        }
    }

    fn matches<'a>(
        &self,
        mesh: ObjectId,
        channels: &[(&AnimChannel, Option<ObjectId>)],
        scales: impl IntoIterator<Item = (NameId, f32)>,
        controls: impl IntoIterator<Item = &'a BoneControl>,
        directions: impl IntoIterator<Item = &'a BoneDirection>,
        placement: Placement,
    ) -> bool {
        self.mesh == mesh
            && self.rotation == placement.rotation
            && self.placement == placement_key(placement)
            && self.channels.iter().copied().eq(channels.iter().map(channel_key))
            && self.scales.iter().copied().eq(scales.into_iter().map(scale_key))
            && self.controls.iter().copied().eq(controls.into_iter().map(control_key))
            && self.directions.iter().copied().eq(directions.into_iter().map(direction_key))
    }
}

#[derive(Clone, Default)]
pub struct MeshAnimations(Arc<FxHashMap<(PackageId, usize), Option<Arc<MeshAnimation>>>>);

impl MeshAnimations {
    pub fn get(&self, package: PackageId, export: usize) -> Option<Option<Arc<MeshAnimation>>> {
        self.0.get(&(package, export)).cloned()
    }

    fn insert(&mut self, key: (PackageId, usize), read: Option<Arc<MeshAnimation>>) {
        Arc::make_mut(&mut self.0).insert(key, read);
    }
}

fn transform_sphere(frame: &Frame, [x, y, z, radius]: [f32; 4]) -> [f32; 4] {
    let [x, y, z] = frame.transform_point([x, y, z]);
    let longest = frame.axes.iter().map(|[x, y, z]| x * x + y * y + z * z).fold(0.0, f32::max);
    [x, y, z, longest.sqrt() * radius]
}

const UNIT: Frame = Frame::IDENTITY;

impl BoneData {
    fn touch49(&mut self, key:(PackageId,usize), clip:&MeshAnimation) {
        let epoch=self.epoch49;
        self.tracks49.entry(key).or_insert_with(||{
            let bytes=clip.sequences.iter().map(|s|s.tracks.iter().map(|t|
                t.rotations.capacity()*16+t.positions.capacity()*12+t.times.capacity()*4
            ).sum::<usize>()).sum::<usize>();
            (epoch,bytes)
        }).0=epoch;
    }
    fn trim49(&mut self, budget:usize)->usize {
        let now=self.epoch49;
        self.epoch49=now.saturating_add(1);
        let mut bytes=self.tracks49.values().map(|v|v.1).sum::<usize>();
        if bytes<=budget{return 0;}
        let Some(parsed)=Arc::get_mut(&mut self.parsed.0) else{return 0};
        // Each epoch spans 24 frames. Turns and off-screen animation
        // changes can go several epochs without sampling the same clip.
        // At critical pressure only the current working set stays pinned.
        let grace=if budget==0 {1} else {12};
        let mut removed=0;
        while bytes>budget {
            let Some((&key,&(_,size)))=self.tracks49.iter()
                .filter(|(_,v)|now.saturating_sub(v.0)>=grace && v.1!=0)
                .min_by_key(|(_,v)|(v.0,std::cmp::Reverse(v.1))) else {break};
            self.animations.retain(|_,a|a.as_ref().is_none_or(|a|a.source49!=Some(key)));
            parsed.remove(&key);
            self.tracks49.remove(&key);
            bytes-=size;
            removed+=1;
            // Re-sample actual room before evicting another large clip.
            if budget!=0 {break;}
        }
        removed
    }
    pub(crate) fn forget_pose(&mut self, actor: ObjectId) {
        self.poses.remove(actor);
    }

    fn keep_pose(&mut self, store: &ObjectStore, actor: ObjectId, key: PoseKey, frames: Arc<[Frame]>) {
        if self.poses.get(actor).is_none() && self.poses.count() >= POSE_CACHE_LIMIT {
            let mut poses = std::mem::take(&mut self.poses);
            poses.retain(|posed| !store.is_deleted(posed));
            if poses.count() >= POSE_CACHE_LIMIT {
                poses = ObjectTable::default();
            }
            self.poses = poses;
        }
        self.poses.insert(actor, Box::new((key, frames)));
    }

    fn ref_bone(&mut self, store: &ObjectStore, mesh_object: ObjectId, mesh: &PosedMesh, bone: NameId) -> Option<usize> {
        *self.ref_bones.entry((mesh_object, bone)).or_insert_with(|| mesh.match_ref_bone(&store.name(bone).to_ascii_lowercase()))
    }

    fn mesh_bone(&mut self, store: &ObjectStore, mesh_object: ObjectId, mesh: &PosedMesh, bone: NameId) -> Option<usize> {
        *self.mesh_bones.entry((mesh_object, bone)).or_insert_with(|| {
            let name = store.name(bone).to_ascii_lowercase();
            mesh.names.iter().position(|n| *n == name)
        })
    }

    fn sequence_index(&mut self, store: &ObjectStore, animation_object: ObjectId, animation: &PosedAnimation, sequence: NameId) -> Option<usize> {
        *self.sequences.entry((animation_object, sequence)).or_insert_with(|| {
            let name = store.name(sequence).to_ascii_lowercase();
            animation.sequences.iter().position(|s| *s == name)
        })
    }

    fn bone_map(&mut self, mesh_object: ObjectId, mesh: &PosedMesh, animation_object: ObjectId, animation: &PosedAnimation) -> Arc<[Option<usize>]> {
        let key = (mesh_object, animation_object);
        if let Some(map) = self.bone_maps.get(&key) {
            return map.clone();
        }
        let map: Arc<[Option<usize>]> = mesh.names.iter().map(|name| animation.bones.iter().position(|b| b == name)).collect();
        self.bone_maps.insert(key, map.clone());
        map
    }

    fn saved_sphere(&mut self, store: &ObjectStore, loader: &Loader, mesh: ObjectId, class: &'static str) -> Option<[f32; 4]> {
        if let Some(&sphere) = self.spheres.get(&(mesh, class)) {
            return Some(sphere);
        }
        let (package, export) = loader.loaded_export_by_path_of_class(&store.object(mesh).path, class)?;
        let loaded = loader.package(package);
        let sphere = loaded.with_export30(export,read_primitive_sphere)?;
        self.spheres.insert((mesh, class), sphere);
        Some(sphere)
    }

    fn read_posed_mesh(&mut self, store: &ObjectStore, loader: &Loader, mesh: ObjectId) -> Option<Arc<PosedMesh>> {
        if let Some(rig)=RIGS26.get().and_then(|r|r.get(&store.object(mesh).path.to_ascii_lowercase())).cloned() {
            self.meshes.insert(mesh,Some(rig.clone()));
            return Some(rig);
        }
        let read = loader.loaded_export_by_path_of_class(&store.object(mesh).path, SKELETAL_MESH).and_then(|(id, export)| {
            let loaded = loader.package(id);
            let mesh = loaded.with_export30(export,read_skeletal_mesh)?;
            let names = mesh.bones.iter().map(|b| loaded.package.name(b.name).to_ascii_lowercase()).collect();
            let parents = mesh.bones.iter().map(|b| b.parent).collect();
            let name = |index: usize| loaded.package.name(index).to_ascii_lowercase();
            let aliases = mesh.attach_aliases.iter().map(|a| (name(a.alias), name(a.bone))).collect();
            let reference = mesh.bones.iter().enumerate().map(|(bone, b)| reference_frame(bone, b.orientation, b.position)).collect();
            Some(Arc::new(PosedMesh { mesh, names, parents, aliases, reference }))
        });
        self.meshes.insert(mesh, read.clone());
        read
    }

    fn prewarm_animations(&mut self, loader: &Loader) {
        let exports: Vec<(PackageId, usize)> = loader
            .package_names()
            .filter_map(|name| loader.loaded_id(name))
            .filter(|&id|!loader.package(id).motion30()).flat_map(|id| {
                let pkg = &loader.package(id).package;
                (0..pkg.exports.len()).filter(move |&e| pkg.object_name(pkg.exports[e].class_index) == Some(MESH_ANIMATION)).map(move |e| (id, e))
            })
            .filter(|key| !self.parsed.0.contains_key(key))
            .collect();
        let read: Vec<((PackageId, usize), Option<Arc<MeshAnimation>>)> = {

            exports
                .into_iter()
                .map(|(id, export)| {
                    let loaded = loader.package(id);
                    ((id, export), read_mesh_animation(&loaded.package, &loaded.data, &loaded.package.exports[export]).ok().map(Arc::new))
                })
                .collect()
        };
        for (key,clip) in &read { if let Some(m)=clip {self.touch49(*key,m);} }
        Arc::make_mut(&mut self.parsed.0).extend(read);
    }
}

impl<L: LoaderRef> Vm<L> {
    pub(crate) fn get_bone_coords(&mut self, actor: ObjectId, bone: NameId) -> Value {
        let coords = |frame: Frame| {
            let axes = frame.axes.map(|axis| normalized(axis.into()));
            Value::Struct(vec![Value::Vector(frame.origin.into()), Value::Vector(axes[0]), Value::Vector(axes[1]), Value::Vector(axes[2])])
        };
        if self.store.is_deleted(actor) {
            return coords(UNIT);
        }
        match self.bone_frame(actor, bone) {
            Some(Some(frame)) => coords(frame),
            // Head.SnapPukeStream reads lower_lip.YAxis. Compact Vita rigs may
            // omit facial bones. Never feed an all-zero world position to FX.
            _ if self.store.name(bone).eq_ignore_ascii_case("lower_lip") && self.store.is_a(actor,crate::Kind::Head) => {
                let Some(body)=self.store.object_of(actor,"MyBody").filter(|p|!self.store.is_deleted(*p)) else {return coords(UNIT)};
                let mut pos=self.store.location(actor);
                let centre=self.store.location(body);
                let h=self.store.float_of(body,crate::Prop::CollisionHeight).clamp(8.,100.);
                let delta=(pos.x-centre.x).hypot(pos.y-centre.y);
                if delta<1. && (pos.z-centre.z).abs()<2. {
                    pos.z+=h*0.72;
                }
                let angle=self.store.rotation(body).yaw as f32*(std::f32::consts::TAU/65536.);
                let (s,c)=angle.sin_cos();
                let reach=(h*0.21).clamp(3.,11.);
                pos.x+=reach*c;pos.y+=reach*s;
                coords(Frame{origin:pos.into(),axes:[[-s,c,0.],[c,s,-0.26],[0.,0.,1.]]})
            }
            Some(None) => coords(UNIT),
            None => Value::Struct(vec![Value::Vector([0.0; 3].into()); 4]),
        }
    }

    pub(crate) fn get_bone_rotation(&mut self, actor: ObjectId, bone: NameId) -> Value {
        let Some(Some(frame)) = self.bone_frame(actor, bone) else { return Value::Rotator([0; 3].into()) };
        let [x, y, z] = frame.axes.map(|axis| normalized(axis.into()));
        Value::Rotator(crate::natives::orthogonal_rotation(x, y, z))
    }

    fn bone_frame(&mut self, actor: ObjectId, bone: NameId) -> Option<Option<Frame>> {
        let mesh_object = self.store.object_of(actor, Prop::Mesh)?;
        let mesh = self.posed_mesh(mesh_object)?;
        let Some(index) = self.media.bone_data.ref_bone(&self.store, mesh_object, &mesh, bone) else { return Some(None) };
        if let Some(frames) = self.ragdoll_world_frames(actor) {
            return Some(frames.get(index).copied());
        }
        let (_, frames) = self.world_bone_frames(actor)?;
        Some(frames.get(index).copied())
    }

    pub(crate) fn world_bone_frames(&mut self, actor: ObjectId) -> Option<(Arc<PosedMesh>, Arc<[Frame]>)> {
        let mesh_object = self.store.object_of(actor, Prop::Mesh)?;
        let mesh = self.posed_mesh(mesh_object)?;
        let key = {
            let mut channels = Vec::new();
            while let Some(channel) = self.anim_channel(actor, channels.len()) {
                channels.push(channel);
            }
            let placement = self.drawn_placement(actor);
            if let Some((kept, frames)) = self.media.bone_data.poses.get(actor).map(Box::as_ref)
                && kept.matches(mesh_object, &channels, self.bone_scales(actor), self.bone_controls(actor), self.bone_directions(actor), placement)
            {
                return Some((mesh, frames.clone()));
            }
            PoseKey::new(mesh_object, &channels, self.bone_scales(actor), self.bone_controls(actor), self.bone_directions(actor), placement)
        };
        let frames: Arc<[Frame]> = self.pose_world_bone_frames(actor, mesh_object, &mesh).into();
        self.media.bone_data.keep_pose(&self.store, actor, key, frames.clone());
        Some((mesh, frames))
    }

    pub(crate) fn kept_pose(&mut self, actor: ObjectId) -> Option<Arc<[LocalBone]>> {
        let mesh_object = self.store.object_of(actor, Prop::Mesh)?;
        let mesh = self.posed_mesh(mesh_object)?;
        if let Some((ch,Some(anim)))=self.anim_channel(actor,0)
            && ch.frame==0. && ch.last==0. && !ch.looping && ch.tween().is_none()
            && self.anim_channel(actor,1).is_none() && self.store.name(ch.sequence)=="Idle"
            && self.store.name(self.store.object(actor).class_name)=="HandsWeapon" {
            let seq=ch.sequence;
            if let Some((m,a,n,pose))=&self.media.bone_data.idle_pose80
                && (*m,*a,*n)==(mesh_object,anim,seq){return Some(pose.clone())}
            let pose:Arc<[LocalBone]>=self.local_bone_pose(actor,mesh_object,&mesh)?.into();
            self.media.bone_data.idle_pose80=Some((mesh_object,anim,seq,pose.clone()));
            return Some(pose)
        }
        self.local_bone_pose(actor, mesh_object, &mesh).map(Into::into)
    }

    fn local_bone_pose(&mut self, actor: ObjectId, mesh_object: ObjectId, mesh: &PosedMesh) -> Option<Vec<LocalBone>> {
        let mut local: Option<Vec<LocalBone>> = None;
        for channel in 0.. {
            let Some((state, animation)) = self.anim_channel(actor, channel).map(|(s, a)| (s.clone(), a)) else { break };
            if channel > 0 && state.blend_alpha <= 0.0 {
                continue;
            }
            let Some(animation_object) = animation else { continue };
            let Some(animation) = self.posed_animation(animation_object) else { continue };
            let Some(sequence) = self.media.bone_data.sequence_index(&self.store, animation_object, &animation, state.sequence) else { continue };
            // The time for a normalized pose lies in the track domain.
            // Sample movement and the original cached walk at the same phase.
            let seq79g=&animation.animation.sequences[sequence];
            let span=if (4..12).contains(&channel) && state.looping && seq79g.track_time.is_finite() && seq79g.track_time>0. {
                seq79g.track_time
            } else {seq79g.num_frames.max(1) as f32};
            let pose = animation.animation.pose_at(sequence, state.frame.max(0.0) * span);
            let tracks = self.media.bone_data.bone_map(mesh_object, mesh, animation_object, &animation);
            if channel == 0 {
                let mut posed: Vec<LocalBone> = tracks.iter().zip(&mesh.mesh.bones).map(|(&track, b)| track.and_then(|t| pose.get(t)).unwrap_or_else(|| (b.orientation,b.position))).collect();
                if let Some((from, weight)) = state.tween() {
                    tween_pose(from, &mut posed, weight);
                }
                local=Some(posed);
            } else {
                let base = local.get_or_insert_with(|| mesh.mesh.bones.iter().map(|b| (b.orientation,b.position)).collect());
                let start = (state.blend_bone != NameId::NONE).then(|| self.media.bone_data.mesh_bone(&self.store, mesh_object, mesh, state.blend_bone)).flatten();
                let bones=&mesh.mesh.bones;
                blend_sampled015(base,&tracks,&mesh.parents,start,
                    channel_weight(state.blend_alpha,state.frame,state.blend_in_time),
                    state.tween().map(|(src,w)|(src.as_ref(),w)),tracks.len().min(bones.len()),
                    |i,t| pose.get(t).unwrap_or_else(|| (bones[i].orientation,bones[i].position)));
            }
        }
        local
    }

    fn pose_world_bone_frames(&mut self, actor: ObjectId, mesh_object: ObjectId, mesh: &PosedMesh) -> Vec<Frame> {
        let world=self.mesh_to_world(actor,mesh);
        self.pose_placed55(actor,mesh_object,mesh,world)
    }

    fn pose_placed55(&mut self,actor:ObjectId,mesh_object:ObjectId,mesh:&PosedMesh,world:Frame)->Vec<Frame>{
        let mut local = self.local_bone_pose(actor, mesh_object, mesh).unwrap_or_else(|| mesh.mesh.bones.iter().map(|b| (b.orientation, b.position)).collect());
        if let Some(pin) = self.root_pin(actor)
            && let Some(root) = local.first_mut()
        {
            root.1 = pin;
        }
        let controls: Vec<BoneControl> = self.bone_controls(actor).cloned().collect();
        for control in controls {
            if let Some(index) = self.media.bone_data.mesh_bone(&self.store, mesh_object, mesh, control.bone) {
                local[index] = controlled(local[index], control.rotation.into(), control.rotation_alpha, control.location.into(), control.location_alpha);
            }
        }
        let scales: Vec<(String, f32)> =
            self.bone_scales(actor).map(|(bone, scale)| (self.store.name(bone).to_ascii_lowercase(), scale)).collect();
        let scale = |bone: usize| scales.iter().filter(|(name, _)| *name == mesh.names[bone]).map(|(_, s)| s).product::<f32>();
        let directions: Vec<(usize, MeshDirection)> = self
            .directions_in_mesh(actor, &world)
            .into_iter()
            .filter_map(|(bone, direction)| Some((self.media.bone_data.mesh_bone(&self.store, mesh_object, mesh, bone)?, direction)))
            .collect();
        let mut frames = bone_frames(&mesh.parents, &local, scale, &directions);
        for f in &mut frames { *f = world.then(f); }
        frames
    }

    pub fn mesh_directions(&mut self, actor: ObjectId) -> Vec<(NameId, MeshDirection)> {
        if self.bone_directions(actor).next().is_none() {
            return Vec::new();
        }
        let Some(mesh) = self.skeletal_mesh(actor).and_then(|mesh| self.posed_mesh(mesh)) else { return Vec::new() };
        let world = self.mesh_to_world(actor, &mesh);
        self.directions_in_mesh(actor, &world)
    }

    fn directions_in_mesh(&self, actor: ObjectId, world: &Frame) -> Vec<(NameId, MeshDirection)> {
        self.bone_directions(actor).map(|direction| (direction.bone, mesh_direction(world, direction.turn.into(), direction.translation.into(), direction.alpha))).collect()
    }

    pub(crate) fn mesh_has_bone(&mut self, actor: ObjectId, bone: NameId) -> bool {
        let Some(mesh_object) = self.store.object_of(actor, Prop::Mesh) else { return false };
        let Some(mesh) = self.posed_mesh(mesh_object) else { return false };
        self.media.bone_data.ref_bone(&self.store, mesh_object, &mesh, bone).is_some()
    }

    pub(crate) fn mesh_to_world(&self, actor: ObjectId, mesh: &PosedMesh) -> Frame {
        let Placement { location, rotation, scale, pre_pivot } = self.drawn_placement(actor);
        mesh_to_world(
            location,
            rotation,
            scale,
            pre_pivot,
            mesh.mesh.scale,
            mesh.mesh.origin,
            mesh.mesh.rot_origin,
        )
    }

    pub(crate) fn render_bounding_sphere(&mut self, actor: ObjectId) -> Value {
        let Placement { location, rotation, scale, pre_pivot } = self.drawn_placement(actor);
        let local_to_world = mesh_to_world(location, rotation, scale, pre_pivot, [1.0; 3].into(), [0.0; 3].into(), [0; 3].into());
        let draw_type = self.draw_type_of(actor);
        let skeletal = if draw_type == Some(EDrawType::Mesh) { self.skeletal_mesh(actor).and_then(|mesh| Some((mesh, self.posed_mesh(mesh)?))) } else { None };
        let (frame, saved) = if let Some((mesh, posed)) = skeletal {
            (self.mesh_to_world(actor, &posed), self.media.bone_data.saved_sphere(&self.store, &self.loader, mesh, SKELETAL_MESH))
        } else if draw_type == Some(EDrawType::StaticMesh)
            && let Some(mesh) = self.store.object_of(actor, Prop::StaticMesh)
        {
            (local_to_world, self.media.bone_data.saved_sphere(&self.store, &self.loader, mesh, STATIC_MESH))
        } else {
            (local_to_world, None)
        };
        let sphere = saved.unwrap_or_else(|| {
            let (radius, height) = self.store.collision_size(actor);
            [0.0, 0.0, 0.0, (radius * radius + height * height).sqrt()]
        });
        let [x, y, z, w] = transform_sphere(&frame, sphere);
        Value::Struct([w, x, y, z].map(Value::Float).to_vec())
    }

    pub(crate) fn posed_mesh(&mut self, mesh: ObjectId) -> Option<Arc<PosedMesh>> {
        if let Some(found) = self.media.bone_data.meshes.get(&mesh) {
            return found.clone();
        }
        let phase = self.profile_start();
        let read = self.media.bone_data.read_posed_mesh(&self.store, &self.loader, mesh);
        self.profile_phase("load: skeletal mesh bones", phase);
        read
    }

    fn posed_animation(&mut self, animation: ObjectId) -> Option<Arc<PosedAnimation>> {
        if let Some(found) = self.media.bone_data.animations.get(&animation).cloned() {
            if let Some(m)=&found && let Some(src)=m.source49 { self.media.bone_data.touch49(src,&m.animation); }
            return found;
        }
        let loader = self.loader.clone();
        let read = loader.loaded_export_by_path_of_class(&self.store.object(animation).path, MESH_ANIMATION).and_then(|(id, export)| {
            let parsed = self.mesh_animation_at(id, export)?;
            let pkg = &loader.package(id).package;
            let bones = parsed.bones.iter().map(|b| pkg.name(b.name).to_ascii_lowercase()).collect();
            let sequences = parsed.sequences.iter().map(|s| pkg.name(s.name).to_ascii_lowercase()).collect();
            Some(Arc::new(PosedAnimation { source49:Some((id,export)), animation: parsed, bones, sequences }))
        });
        self.media.bone_data.animations.insert(animation, read.clone());
        read
    }

    pub(crate) fn mesh_animation_at(&mut self, package: PackageId, export: usize) -> Option<Arc<MeshAnimation>> {
        if let Some(found) = self.media.bone_data.parsed.get(package, export) {
            if let Some(m)=&found {self.media.bone_data.touch49((package,export),m);}
            return found;
        }
        let phase = self.profile_start();
        let loaded = self.loader.package(package);
        let read = loaded.with_export30(export,read_mesh_animation).map(Arc::new);
        if let Some(m)=&read {self.media.bone_data.touch49((package,export),m);}
        self.media.bone_data.parsed.insert((package, export), read.clone());
        self.profile_phase("load: mesh animation", phase);
        read
    }

    pub fn mesh_animations(&self) -> MeshAnimations {
        self.media.bone_data.parsed.clone()
    }

    pub fn mesh_animation(&mut self, animation: ObjectId) -> Option<Arc<MeshAnimation>> {
        let (package, export) = self.loader.loaded_export_by_path_of_class(&self.store.object(animation).path, MESH_ANIMATION)?;
        self.mesh_animation_at(package, export)
    }

    pub fn prewarm(&mut self) {
        self.media.bone_data.prewarm_animations(&self.loader);
        self.karma_assets();
    }
}

pub(crate) fn reference_frame(bone: usize, q: [f32; 4], position: [f32; 3]) -> Frame {
    let q = if bone == 0 { q } else { [-q[0], -q[1], -q[2], q[3]] };
    let length = q.iter().map(|c| c * c).sum::<f32>().sqrt().max(1e-8);
    Frame::from_quat(q.map(|c| c / length), 1.0, position)
}

pub(crate) fn normalized(v: Vector) -> Vector {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if length < 1e-8 { v } else { v.map(|c| c / length) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p2_assets::pose::turn_local;

    fn key(frame: f32, location: f32, bone_scale: f32, animation: u32) -> PoseKey {
        turned_key(frame, location, bone_scale, animation, &[])
    }

    fn turned_key(frame: f32, location: f32, bone_scale: f32, animation: u32, controls: &[BoneControl]) -> PoseKey {
        let mut channel = AnimChannel::default();
        channel.sequence = NameId(1);
        channel.frame = frame;
        let placement = Placement { location: [location, 0.0, 0.0].into(), rotation: Rotator::default(), scale: [1.0; 3].into(), pre_pivot: Vector::default() };
        PoseKey::new(ObjectId(7), &[(&channel, Some(ObjectId(animation)))], [(NameId(2), bone_scale)], controls, [], placement)
    }

    #[test]
    fn pose_key_matches_as_it_compares() {
        let mut channel = AnimChannel::default();
        channel.sequence = NameId(1);
        let placement = Placement { location: [10.0, 0.0, 0.0].into(), rotation: Rotator::default(), scale: [1.0; 3].into(), pre_pivot: Vector::default() };
        let kept = key(0.0, 10.0, 1.0, 8);
        assert!(kept.matches(ObjectId(7), &[(&channel, Some(ObjectId(8)))], [(NameId(2), 1.0)], [], [], placement));
        assert!(!kept.matches(ObjectId(7), &[(&channel, Some(ObjectId(8)))], [(NameId(2), 2.0)], [], [], placement));
        assert!(!kept.matches(ObjectId(7), &[(&channel, Some(ObjectId(9)))], [(NameId(2), 1.0)], [], [], placement));
        assert!(!kept.matches(ObjectId(7), &[], [(NameId(2), 1.0)], [], [], placement));
    }

    #[test]
    fn pose_key_follows_bone_controls() {
        let turn = |yaw: i32| [BoneControl { bone: NameId(3), rotation: Rotator::from([0, yaw, 0]), space: 0, rotation_alpha: 1.0, location: Vector::ZERO, location_alpha: 0.0 }];
        assert_ne!(key(0.5, 10.0, 1.0, 8), turned_key(0.5, 10.0, 1.0, 8, &turn(-1200)));
        assert_ne!(turned_key(0.5, 10.0, 1.0, 8, &turn(-1200)), turned_key(0.5, 10.0, 1.0, 8, &turn(-1300)));
        assert_eq!(turned_key(0.5, 10.0, 1.0, 8, &turn(-1200)), turned_key(0.5, 10.0, 1.0, 8, &turn(-1200)));
    }

    #[test]
    fn a_turn_changes_the_pose() {
        let identity = [0.0, 0.0, 0.0, 1.0];
        let local = [(identity, [0.0; 3]), (identity, [10.0, 0.0, 0.0]), (identity, [5.0, 0.0, 0.0])];
        let plain = bone_frames(&[0, 0, 1], &local, |_| 1.0, &[]);
        let mut turned_local = local;
        turned_local[1].0 = turn_local(identity, [0, -1200, 0]);
        let turned = bone_frames(&[0, 0, 1], &turned_local, |_| 1.0, &[]);
        assert_eq!(plain[0], turned[0]);
        assert_eq!(plain[1].origin, turned[1].origin);
        assert_ne!(plain[2].origin, turned[2].origin);
    }

    #[test]
    fn pose_key_matches_only_the_same_inputs() {
        assert_eq!(key(0.5, 10.0, 1.0, 8), key(0.5, 10.0, 1.0, 8));
        assert_ne!(key(0.5, 10.0, 1.0, 8), key(0.25, 10.0, 1.0, 8));
        assert_ne!(key(0.5, 10.0, 1.0, 8), key(0.5, 11.0, 1.0, 8));
        assert_ne!(key(0.5, 10.0, 1.0, 8), key(0.5, 10.0, 2.0, 8));
        assert_ne!(key(0.5, 10.0, 1.0, 8), key(0.5, 10.0, 1.0, 9));
        assert_ne!(key(0.0, 10.0, 1.0, 8), key(-0.0, 10.0, 1.0, 8));
        assert_eq!(key(f32::NAN, 10.0, 1.0, 8), key(f32::NAN, 10.0, 1.0, 8));
    }
}

#[cfg(test)]
mod sphere_tests {
    use super::{Frame, UNIT, transform_sphere};

    fn near(a: [f32; 4], b: [f32; 4]) -> bool {
        a.iter().zip(&b).all(|(a, b)| (a - b).abs() < 1e-4)
    }

    #[test]
    fn the_identity_keeps_a_sphere() {
        assert!(near(transform_sphere(&UNIT, [1.0, 2.0, 3.0, 4.0]), [1.0, 2.0, 3.0, 4.0]));
    }

    #[test]
    fn a_sphere_moves_with_the_frame_and_grows_by_its_longest_axis() {
        let frame = Frame { axes: [[2.0, 0.0, 0.0], [0.0, 3.0, 0.0], [0.0, 0.0, 1.0]], origin: [10.0, 20.0, 30.0] };
        assert!(near(transform_sphere(&frame, [1.0, 1.0, 1.0, 5.0]), [12.0, 23.0, 31.0, 15.0]));
    }

    #[test]
    fn a_turn_does_not_change_the_radius() {
        let frame = Frame { axes: [[0.0, 1.0, 0.0], [-1.0, 0.0, 0.0], [0.0, 0.0, 1.0]], origin: [0.0; 3] };
        assert!(near(transform_sphere(&frame, [1.0, 0.0, 0.0, 7.0]), [0.0, 1.0, 0.0, 7.0]));
    }
}

// Bind-only snapshot. Vertex buffers and weights are released after each UKX export.
static RIGS26:std::sync::OnceLock<FxHashMap<String,Arc<PosedMesh>>>=std::sync::OnceLock::new();
pub fn install_rigs500(root:&std::path::Path)->Option<usize>{
    let mut loader=Loader::new(&root.join("System"),&["../Animations/*.ukx".to_owned()]).ok()?;
    let mut rigs=FxHashMap::default();
    for pack in ["Characters","AWCharacters","AW7Characters","MP_Characters","Krotchy_Characters","Animals","AWAnimals","Gary_Characters"]{
        if (pack.starts_with("AW")||pack.starts_with("MP_"))&&loader.find(pack).is_none(){continue}
        let id=loader.load(pack).ok()?;
        let source=loader.package(id);
        let p=&source.package;
        for (i,e) in p.exports.iter().enumerate(){
            if p.object_name(e.class_index)!=Some("SkeletalMesh"){continue}
            let Some(m)=source.with_export30(i,read_skeletal_mesh) else{continue};
            if m.bones.is_empty()||m.bones.len()>256||m.attach_aliases.len()>128{continue}
            let key=format!("{pack}.{}",p.name(e.object_name)).to_ascii_lowercase();
            let name=|index:usize|p.name(index).to_ascii_lowercase();
            let names=m.bones.iter().map(|b|name(b.name)).collect();
            let parents=m.bones.iter().map(|b|b.parent).collect();
            let aliases=m.attach_aliases.iter().map(|a|(name(a.alias),name(a.bone))).collect();
            let reference=m.bones.iter().enumerate().map(|(i,b)|reference_frame(i,b.orientation,b.position)).collect();
            let mesh=SkeletalMesh{materials:vec![],scale:m.scale,origin:m.origin,rot_origin:m.rot_origin,
                positions:vec![],influences:vec![],influence_starts:vec![0],wedges:vec![],indices:vec![],
                sections:vec![],bones:m.bones,default_animation:0,attach_aliases:m.attach_aliases};
            if rigs.insert(key,Arc::new(PosedMesh{mesh,names,parents,aliases,reference})).is_some(){return None}
        }
    }
    let count=rigs.len();
    if !(20..=256).contains(&count)||!rigs.contains_key("characters.avg_dude"){return None}
    RIGS26.set(rigs).ok()?;
    Some(count)
}



impl<L:LoaderRef> Vm<L> {
    // Keep the head in its model space: the renderer attaches it to the
    // exact body pose being drawn, including the baked body LOD.
    pub fn facial_frames0112(&mut self, actor: ObjectId) -> Option<Vec<Frame>> {
        let (channel, animation) = self.anim_channel(actor, 2)?;
        if channel.sequence == NameId::NONE || channel.blend_alpha <= 0.0 {
            return None;
        }
        let (animation, sequence) = (animation?, channel.sequence);
        let id = self.store.object_of(actor, Prop::Mesh)?;
        let mesh = self.posed_mesh(id)?;
        if mesh.mesh.bones.is_empty() || mesh.mesh.bones.len() > 256 {
            return None;
        }
        let m = &mesh.mesh;
        let world = mesh_to_world(
            [0.; 3].into(), [0; 3].into(), [1.; 3].into(), [0.; 3].into(),
            m.scale, m.origin, m.rot_origin,
        );
        let frames = self.pose_placed55(actor, id, &mesh, world);
        self.media.bone_data.sequences.get(&(animation, sequence))?.as_ref()?;
        Some(frames)
    }

    pub fn render_frames30(&mut self, actor:ObjectId)->Option<Arc<[Frame]>> {
        let (_,frames)=self.world_bone_frames(actor)?;
        // The VM also uses reference frames for sockets and collision. Only
        // the renderer should fall back to the baked movement cycle when
        // the requested base animation could not be resolved. A cache miss
        // alone is valid: a retained pose can outlive its decoded tracks.
        if let Some((channel,source))=self.anim_channel(actor,0)
            && channel.sequence!=NameId::NONE {
            let id=source?;
            let data=&self.media.bone_data;
            if matches!(data.animations.get(&id),Some(None))
                || matches!(data.sequences.get(&(id,channel.sequence)),Some(None)) {
                return None;
            }
        }
        Some(frames)
    }
    pub fn spawned_after30(&self, n:u32)->impl Iterator<Item=ObjectId> + '_ {
        self.store.actor_ids.range(ObjectId(n)..).copied()
    }
}
 
impl<L:LoaderRef> Vm<L>{
    // The attachment is expressed in the exact pose submitted for skinning.
    // The socket inherits the bone location and orientation, not its scale.
    pub fn attachment58(&mut self,actor:ObjectId,child:ObjectId,frames:&[Frame])->Option<Frame>{
        let mesh=self.posed_mesh(self.store.object_of(actor,Prop::Mesh)?)?;
        let st=&self.store;
        if st.is_deleted(child)||st.flag_of(child,Prop::bHidden)||st.object_of(child,Prop::Base)!=Some(actor){return None}
        let bone=st.name_of(child,crate::Prop::AttachmentBone);
        if bone==NameId::NONE{return None}
        let name=st.name(bone).to_ascii_lowercase();
        let mut f=*frames.get(mesh.match_ref_bone(&name)?)?;
        if let Some(i)=mesh.aliases.iter().position(|(tag,_)|tag==&name){
            let [origin,x,y,z]=mesh.mesh.attach_aliases.get(i)?.coords;
            f=f.then(&Frame{origin,axes:[x,y,z]});
        }
        let [a,b,c]=f.axes.map(Vector::from);
        let x=a.safe_normal();
        let z=x.cross(b).safe_normal();
        let y=z.cross(x);
        if !(z.dot(c).abs()>1e-8){return None}
        f.axes=[x.into(),y.into(),z.into()];
        let mut local=Frame::from_rotator(st.rotator_of(child,crate::Prop::RelativeRotation).into());
        local.origin=st.vector(child,crate::Prop::RelativeLocation).into();
        let mut world=f.then(&local);
        let scale:[f32;3]=(st.vector(child,crate::Prop::DrawScale3D)*st.float_of(child,crate::Prop::DrawScale)).into();
        for (axis,s) in world.axes.iter_mut().zip(scale){
            if s==0.0{return None}
            *axis=axis.map(|v|v*s);
        }
        world.origin=world.transform_point(<[f32;3]>::from(st.vector(child,crate::Prop::PrePivot)).map(|v|-v));
        world.origin.iter().chain(world.axes.iter().flatten()).all(|v|v.is_finite()).then_some(world)
    }

    pub fn trim_clips49(&mut self, budget:usize)->usize {
        self.media.bone_data.trim49(budget)
    }
    pub fn drop_clips48(&mut self){
        self.media.bone_data=Default::default();
    }
    pub fn retry_clips48(&mut self){
        let b=&mut self.media.bone_data;
        b.meshes.retain(|_,v|v.is_some());
        b.animations.retain(|_,v|v.is_some());
        Arc::make_mut(&mut b.parsed.0).retain(|_,v|v.is_some());
        b.poses=Default::default();
        self.media.anims.retry_missing48();
    }
    pub fn animation_memory33(&self)->(usize, usize,usize){
        let b=&self.media.bone_data;
        (b.animations.len(),b.parsed.0.len(),b.parsed.0.values().filter_map(|x|x.as_ref()).map(|m|m.sequences.iter().map(|s|s.tracks.iter().map(|t|t.rotations.capacity()*16+t.positions.capacity()*12+t.times.capacity()*4).sum::<usize>()).sum::<usize>()).sum())
    }
}

// The graphics loader owns the UKX export windows. Keep the decoded mesh and
// default animation in the VM while the item is active or in the decoded cache.
// A virtual Mesh is the default sequence source used by install_clips25.
// Do not use graphics-loader package ids as resident-loader cache keys.
#[derive(Clone)]
pub struct ViewSource57(Arc<PosedMesh>,Arc<PosedAnimation>);
impl ViewSource57{
    pub fn from_archive(mesh:SkeletalMesh,pkg:&p2_package::Package,anim:MeshAnimation,ap:&p2_package::Package)->Self{
        let name=|i:usize|pkg.name(i).to_ascii_lowercase();
        let names=mesh.bones.iter().map(|b|name(b.name)).collect();
        let parents=mesh.bones.iter().map(|b|b.parent).collect();
        let aliases=mesh.attach_aliases.iter().map(|a|(name(a.alias),name(a.bone))).collect();
        let reference=mesh.bones.iter().enumerate().map(|(i,b)|reference_frame(i,b.orientation,b.position)).collect();
        let bones=anim.bones.iter().map(|b|ap.name(b.name).to_ascii_lowercase()).collect();
        let sequences=anim.sequences.iter().map(|s|ap.name(s.name).to_ascii_lowercase()).collect();
        Self(Arc::new(PosedMesh{mesh,names,parents,aliases,reference}),
             Arc::new(PosedAnimation{source49:None,animation:Arc::new(anim),bones,sequences}))
    }
    pub fn bone_index57(&self,name:&str)->Option<usize>{
        let target=self.0.aliases.iter().find(|(a,_)|a.eq_ignore_ascii_case(name)).map_or(name,|(_,b)|b.as_str());
        self.0.names.iter().position(|n|n.eq_ignore_ascii_case(target))
    }
    pub fn cost57(&self)->usize{
        let m=&self.0.mesh; let a=&self.1.animation;
        m.positions.capacity()*16+m.wedges.capacity()*16+m.indices.capacity()*2+m.influences.capacity()*12+m.bones.capacity()*192+
        a.sequences.iter().map(|s|256+s.tracks.iter().map(|t|
             96+t.rotations.capacity()*16+t.positions.capacity()*12+t.times.capacity()*4).sum::<usize>()).sum::<usize>()
    }
}
impl<L:LoaderRef> Vm<L> {
    pub fn attach_view57(&mut self,id:ObjectId,src:&ViewSource57){
        let data=&mut self.media.bone_data;
        if data.meshes.get(&id).and_then(|v|v.as_ref()).is_some_and(|m|Arc::ptr_eq(m,&src.0)) &&
            data.animations.get(&id).and_then(|v|v.as_ref()).is_some_and(|a|Arc::ptr_eq(a,&src.1)){return}
        data.meshes.insert(id,Some(src.0.clone()));
        data.animations.insert(id,Some(src.1.clone()));
        data.sequences.retain(|(source,_),_|*source!=id);
        data.bone_maps.retain(|(m,a),_|*m!=id && *a!=id);
    }

    pub fn view_mesh55(&self,_bank:usize,id:ObjectId)->Option<&SkeletalMesh>{
        let data=&self.media.bone_data;
        if data.animations.get(&id)?.as_ref()?.source49.is_some(){return None}
        Some(&data.meshes.get(&id)?.as_ref()?.mesh)
    }

    // RenderOverlays may restore the actor after DrawActor. Use the transform
    // recorded at the actual draw, without moving the simulation object.
    pub fn view_frames55(&mut self, actor:ObjectId, location:Vector, rotation:Rotator,
        scale:Vector)->Option<Vec<Frame>>{
        let id=self.store.object_of(actor,Prop::Mesh)?;
        let mesh=self.posed_mesh(id)?;
        let pivot=self.store.vector(actor,Prop::PrePivot);
        let m=&mesh.mesh;
        let world=mesh_to_world(location,rotation,scale,pivot,m.scale,m.origin,m.rot_origin);
        let pose=self.pose_placed55(actor,id,&mesh,world);
        if let Some((channel,source))=self.anim_channel(actor,0)
            && channel.sequence!=NameId::NONE {
            let source=source?;
            self.media.bone_data.sequences.get(&(source,channel.sequence))?.as_ref()?;
        }
        Some(pose)
    }
}

impl<L:LoaderRef> Vm<L>{
    pub fn release_view56(&mut self,id:ObjectId){
        let data=&mut self.media.bone_data;
        if data.animations.get(&id).and_then(|v|v.as_ref()).is_some_and(|a|a.source49.is_none()){
            data.animations.remove(&id);data.meshes.remove(&id);
            data.sequences.retain(|(source,_),_|*source!=id);
            data.bone_maps.retain(|(m,a),_|*m!=id && *a!=id);
        }
    }
    pub fn view_bytes56(&self,id:ObjectId)->Option<usize>{
        let m=self.view_mesh55(0,id)?;
        let a=&self.media.bone_data.animations.get(&id)?.as_ref()?.animation;
        let size=|n:usize,w:usize|n*w;
        Some(size(m.positions.capacity(),16)+size(m.wedges.capacity(),16)+size(m.indices.capacity(),2)
             +size(m.influences.capacity(),12)+size(m.bones.capacity(),192)
             +a.sequences.iter().map(|s|256+s.tracks.iter().map(|t|
             96+t.rotations.capacity()*16+t.positions.capacity()*12+t.times.capacity()*4).sum::<usize>()).sum::<usize>())
    }
}

