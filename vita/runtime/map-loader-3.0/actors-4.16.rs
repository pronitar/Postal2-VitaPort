#[path = "spray-2.10.rs"]
mod spray210;
#[path = "tracker-4.16.rs"]
mod world22;
use std::collections::HashMap;
use std::ffi::c_char;

use p2_vm::{ClassId, LoaderRef, ObjectId, ObjectStore, Prop, Value, Vm};

const MAX_ACTORS: usize = 48;
const MAX_ACTOR_DISTANCE: f32 = 2150.0;
const NPC_DISTANCE43: f32 = 4000.0;
const REFRESH_INTERVAL: u8 = 20;
const MAX_ERRANDS: usize = 12;

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(super) struct SceneActor {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub yaw: f32,
    pub radius: f32,
    pub height: f32,
    pub kind: u32,
    pub id: u32,
    pub speed: f32,
    pub model: u32,
    pub skin: u32,
    pub scale: f32,
    pub pitch: f32,
    pub roll: f32,
    pub head_model: u32,
    pub head_skin: u32,
    pub head_skin1:u32,
    pub flags: u32, // 1 suppress default head, 2 VM pose, 4 detached/static, 8 allow cached animation fallback
    pub bones: *const f32,
    pub bone_count: u32,
    pub weapon_model:u32,
    pub weapon_skin:u32,
    pub weapon_frame:[f32;12],
    pub pickup_scale:[f32;3],
    pub stride79g:f32,
    pub head_bones: *const f32,
    pub head_bone_count: u32,
}

#[derive(Clone, Copy, Debug)]
#[repr(C)]
pub(super) struct SceneErrand {
    pub status: u32,
    pub title: [c_char; 64],
}

impl SceneErrand {
    const EMPTY: Self = Self {
        status: 0,
        title: [0; 64],
    };
}

#[derive(Debug)]
#[repr(C)]
pub(super) struct SceneGameplay {
    pub health: i32,
    pub ammo: i32,
    pub day: i32,
    pub item: [c_char; 48],
    pub errand_count: u32,
    pub errands: [SceneErrand; MAX_ERRANDS],
}

const _: () = {
    assert!(std::mem::size_of::<SceneActor>() == if cfg!(target_pointer_width="32"){160}else{176});
    assert!(std::mem::offset_of!(SceneActor, head_bones) == if cfg!(target_pointer_width="32"){152}else{160});
    assert!(std::mem::size_of::<SceneErrand>() == 68);
    assert!(std::mem::size_of::<SceneGameplay>() == 880);
};

pub(super) struct Snapshot {
    pub actors: Vec<SceneActor>,
    pub gameplay: SceneGameplay,
    poses41: Poses41, // owns all pointers through scene_draw
    rendered_pawns: [Option<ObjectId>; MAX_ACTORS],
}

// Like upstream 0.7's per-frame scratch buffers, retain the allocation only.
// Each inner Vec owns a stable pointer until the last consumer returns.
#[derive(Default)]
struct Poses41{slots:Vec<Vec<f32>>,used:usize}
impl Poses41{
    fn take(&mut self, floats:usize)->&mut Vec<f32>{
        if self.used==self.slots.len(){self.slots.push(Vec::with_capacity(floats));}
        let buf=&mut self.slots[self.used];self.used+=1;
        buf.clear();buf.reserve(floats);
        buf
    }
}
impl Snapshot {
    pub(super) fn mark_visible_npcs(
        &self,
        vm: &mut Vm<impl LoaderRef>,
        visible_mask: u64,
    ) -> Result<(), p2_vm::Error> {
        for (index, object) in self.rendered_pawns[..self.actors.len()].iter().enumerate() {
            if visible_mask & (1 << index) != 0
                && let Some(object) = object
            {
                vm.mark_rendered(*object)?;
            }
        }
        Ok(())
    }
}

#[cfg(target_os = "vita")]
impl Snapshot {
    pub(super) fn scene_visible_mask() -> u64 {
        unsafe extern "C" {
            fn scene_visible_mask() -> u64;
        }

        unsafe { scene_visible_mask() }
    }

    pub(super) fn present(&self) {
        unsafe extern "C" {
            fn scene_gameplay(
                actors: *const SceneActor,
                actor_count: u32,
                gameplay: *const SceneGameplay,
            );
        }

        // The scene copies the snapshot before returning.
        unsafe {
            scene_gameplay(
                self.actors.as_ptr(),
                self.actors.len() as u32,
                &self.gameplay,
            )
        };
    }
}

#[derive(Clone, Copy)]
struct Candidate {
    object: ObjectId,
    kind: u32,
    id: u32,
}

struct NearbyActor {
    object: ObjectId,
    distance_squared: f32,
    scene_actor: SceneActor,
    pawn: Option<ObjectId>,
    head: Option<ObjectId>,
}

// Same conservative frustum for pose sampling and overflow selection.
pub(super) struct PoseView31 {
    origin:[f32;3], f:[f32;3], r:[f32;3], u:[f32;3], side43:f32, top43:f32,
}
impl PoseView31 {
    pub(super) fn new(view:super::Camera, zoom:f32, roll:f32)->Self {
        let (y,x)=view.yaw.sin_cos();
        let (p,q)=view.pitch.sin_cos();
        let (si,co)=if roll.is_finite() && roll.abs()>0.00001 {roll.sin_cos()} else {(0.,1.)};
        let z=if zoom.is_finite(){zoom.clamp(0.22,24.)}else{1.};
        Self{side43:(1.+z*z).sqrt(),top43:(1.+(1.765*z)*(1.765*z)).sqrt(),origin:view.position,f:[x*q,y*q,p],
             r:[(-co*y+si*x*p)*z,(co*x+si*y*p)*z,-si*q*z],
             u:[(-si*y-co*x*p)*z,(si*x-co*y*p)*z,co*q*z]}
    }
    pub(super) fn sees(&self,a:&SceneActor)->bool {
        self.bounds43([a.x,a.y,a.z],a.radius.clamp(3.,if a.kind==7 {220.}else{85.})+a.height.clamp(4.,if a.height==1024. {1024.}else{120.})+8.)
    }
    fn bounds43(&self,point:[f32;3],rad:f32)->bool {
        let [x,y,z]=self.origin;
        let dot=|v:[f32;3]|(point[0]-x)*v[0]+(point[1]-y)*v[1]+(point[2]-z)*v[2];
        let d=dot(self.f);
        // Same bounds as draw_actors plus margin for float rounding and camera motion.
        // Grow the sphere margin at high zoom so partially visible pawns survive.
        !(d < -rad || dot(self.r).abs()>d+self.side43.max(1.415)*rad || dot(self.u).abs()*1.765>d+self.top43.max(2.16)*rad)
    }
}

#[derive(Default)]
pub(super) struct ActorScanner {
    pub(super) weather75:Vec<super::emitter421::AmbientSource>,
    pub(super) external41:bool,
    view42:Option<PoseView31>,
    wake_cursor43:usize,
    world: world22::Tracker,
    spray: spray210::Spray,
    kinds: HashMap<ClassId, Option<u32>>,
    ids: HashMap<ObjectId, u32>,
    candidates: Vec<Candidate>,
    nearby: Vec<NearbyActor>,
    reusable41:Poses41,
    list41:Vec<SceneActor>,
    frames_until_refresh: u8,
    next_id: u32,
    next_object30: u32,
    resource_keys31: HashMap<ObjectId,u32>,
    last_head: HashMap<ObjectId,ObjectId>,
    seen_heads: std::collections::HashSet<ObjectId>,
}

impl ActorScanner {
    pub(super) fn set_view42(&mut self, view:super::Camera, vm:&Vm<impl LoaderRef>, pc:ObjectId) {
        let fov=vm.store.float_of(pc,"FOVAngle");
        let zoom=if (5.0..=155.0).contains(&fov){1.0/(0.5*fov.to_radians()).tan()}else{1.};
        self.view42=Some(PoseView31::new(view,zoom,view.roll));
    }
    pub(super) fn recycle41(&mut self,mut frame:Snapshot){
        frame.poses41.used=0;
        frame.actors.clear();
        self.reusable41=frame.poses41;
        self.list41=frame.actors;
    }
    fn refresh(&mut self, vm: &Vm<impl LoaderRef>) {
        // P2W2 only contains map exports. Index them once per loaded level.
        // Keep removed objects in the world tracker so hidden poses are sent
        // even after a refresh, including on restoration of the frame buffer.
        if self.next_object30==0 {self.world.refresh(vm);}
        let store=&vm.store;
        self.candidates.retain(|candidate|!store.is_deleted(candidate.object));
        // Spawned actor IDs are appended. Revisit only the suffix since the last frame.
        self.scan30(vm,self.next_object30);
        self.ids.retain(|object, _| !store.is_deleted(*object));
        self.last_head.retain(|id,_|!store.is_deleted(*id));
        self.seen_heads.retain(|id|!store.is_deleted(*id));
        // Rain actors spawn well above the pedestrian culling distance and
        // live briefly. Keep the normal scan interval outside this event.
        let storm=vm.level().and_then(|l|store.object_of(l,Prop::Game))
            .and_then(|game|store.object_of(game,"TheGameState"))
            .is_some_and(|s|store.flag_of(s,"bIsApocalypse"));
        self.frames_until_refresh = if storm {5}else{REFRESH_INTERVAL};
    }

    // Object IDs are append-only until a level change, which resets this scanner.
    fn scan30(&mut self, vm:&Vm<impl LoaderRef>, first:u32) {
        let store = &vm.store;
        for object in vm.spawned_after30(first) {
            let Some(class) = store.object(object).class else {
                continue;
            };
            let Some(kind) = *self
                .kinds
                .entry(class)
                .or_insert_with(|| actor_kind(store, object))
            else {
                continue;
            };
            if store.is_deleted(object) {
                continue;
            }
            let id = *self.ids.entry(object).or_insert_with(|| {
                self.next_id += 1;
                self.next_id
            });
            self.candidates.push(Candidate { object, kind, id });
        }
        self.next_object30=vm.object_ids().size_hint().0 as u32;
    }

    pub(super) fn effects41(&self) -> impl Iterator<Item=(ObjectId,u32,u32)> + '_ {
        self.candidates.iter().rev().filter(|c|c.kind>=10).map(|c|(c.object,c.id,c.kind))
    }
    pub(super) fn matches33(&self) -> impl Iterator<Item=(ObjectId,u32)> + '_ {
        self.candidates.iter().filter(|c|c.kind==10).map(|c|(c.object,c.id))
    }

    pub(super) fn selected30(&self) -> impl Iterator<Item=ObjectId> + '_ {
        self.nearby.iter().map(|n|n.object)
    }

    // The animation state, blend channels, bone controls and scales are owned by the VM.
    // Keep an inexpensive cached cycle for distant actors and unanimated map props.
    pub(super) fn animate31(&self, vm:&mut Vm<impl LoaderRef>, frame:&mut Snapshot, view:&PoseView31) {
        let mut budget=10;
        let mut active_budget=6;
        for (n,a) in self.nearby.iter().zip(&mut frame.actors) {
            if n.scene_actor.id!=a.id || !matches!(a.kind,1|3|4|6) {continue}
            let spin74=a.flags&64!=0;
            if !spin74 && !view.sees(a) {continue}
            // Facial animation is independent of the body skinning budget.
            if let Some(head) = n.head
                && a.head_model != 0
                && let Some(pose) = vm.facial_frames0112(head) {
                let data = frame.poses41.take(pose.len() * 12);
                for f in &pose {
                    data.extend_from_slice(&f.origin);
                    for axis in &f.axes { data.extend_from_slice(axis); }
                }
                if data.iter().all(|n| n.is_finite()) {
                    a.head_bones = data.as_ptr();
                    a.head_bone_count = pose.len() as u32;
                }
            }
            if a.flags&2!=0 {continue}
            let id=n.object;
            let scaled=vm.bone_scales(id).any(|(_,s)|s!=1.);
            // Death clips are authoritative even after the near animation budget
            // is exhausted. A cached gait is never a valid fallback for a body.
            let terminal415=matches!(a.kind,1|3|4) && vm.store.int_of(id,Prop::Health)<=0;
            // Weapons and instruments have already claimed their slots in snapshot.
            let held92 = if a.kind==1 && a.weapon_model==0 && !terminal415 {
                hand_item92(&vm.store,id)
            } else {None};
            if let Some((child,mesh))=held92 {
                a.weapon_model=model_key(&vm.store.object(mesh).path);
                a.weapon_skin=vm.store.objects_of(child,Prop::Skins).flatten().next()
                    .map(|s|model_key(&vm.store.object(s).path)).unwrap_or_default();
            }
            let moving517=a.kind==1 && a.speed>6.;
            // Only the canonical forward track may use the 8-sample LOD.
            // A run, a strafe or an authored walk must not change into a
            // different animation at an arbitrary distance or crowd size.
            let mut plain79g=false;
            let mut gait79g=false;
            if moving517 && !terminal415 {
                if let Some((c,_))=vm.anim_channel(id,4).filter(|(c,_)|
                    c.looping && c.frame.is_finite() && c.frame>=0. && c.rate>0. && c.sequence!=p2_vm::NameId::NONE){
                    a.stride79g=c.frame.fract();
                    gait79g=c.blend_alpha>0.;
                    plain79g=c.blend_alpha>=0.999 && vm.store.name(c.sequence).eq_ignore_ascii_case("s_walk1");
                }
                for ch in 5..12 {
                    if vm.anim_channel(id,ch).is_some_and(|(c,_)|c.blend_alpha>0.001 && c.rate!=0. && c.sequence!=p2_vm::NameId::NONE){
                        gait79g=true; plain79g=false;break;
                    }
                }
                if plain79g && (1..4).any(|ch|vm.anim_channel(id,ch).is_some_and(|(c,_)|
                    c.blend_alpha>0.001 && c.sequence!=p2_vm::NameId::NONE)){plain79g=false;}
            }
            let one_shot79g=a.kind==1 && vm.anim_channel(id,0).is_some_and(|(c,_)|
                c.sequence!=p2_vm::NameId::NONE && !c.looping && c.rate!=0.);
            let action517=one_shot79g || (moving517 && !plain79g);
            let fixed412=terminal415 || action517 || (a.kind==3 &&
                vm.anim_channel(id,0).is_some_and(|(c,_)| !c.looping || c.rate==0.));
            let special=spin74 || a.weapon_model!=0 || vm.store.is_a(id,"ElephantPawn") || scaled || fixed412 || a.model==3922703570 || a.model==126683389;
            let shooting=a.flags&16!=0 && active_budget>0;
            let cine76=vm.scene76.is_some();
            if !special && !shooting && (budget==0 || (!cine76 && n.distance_squared>1340.*1340.)) {continue}
            // A looping waiting pose on layer zero is not a leg cycle.
            // Respect controllers that deliberately own the whole animation.
            if moving517 && !gait79g && !terminal415 && !one_shot79g && !cine76 &&
                !scaled && a.weapon_model==0 && vm.store.flag_of(id,p2_vm::Prop::bPhysicsAnimUpdate) &&
                !vm.store.object_of(id,Prop::Controller).is_some_and(|c|vm.store.flag_of(c,"bControlAnimations")) &&
                vm.anim_channel(id,4).is_some_and(|(c,_)|c.frame>=0. && c.sequence!=p2_vm::NameId::NONE){continue}
            let gesture76=cine76 && !moving517 && (1..12).any(|ch|vm.anim_channel(id,ch)
                .is_some_and(|(c,_)|c.blend_alpha>0. && c.sequence!=p2_vm::NameId::NONE));
            if !gesture76 && !spin74 && a.weapon_model==0 && !scaled && !moving517 && !vm.anim_channel(id,0).is_some_and(|(c,_)|c.sequence!=p2_vm::NameId::NONE) {continue}
            // A reference pose with no movement track looks like a sliding
            // statue. Use the cached walk only when the VM has no active gait.
            if moving517 && !terminal415 && a.weapon_model==0 && !vm.anim_channel(id,0).is_some_and(|(c,_)|c.sequence!=p2_vm::NameId::NONE && c.rate!=0.)
                && !(4..12).any(|ch|vm.anim_channel(id,ch).is_some_and(|(c,_)|c.blend_alpha>0. && c.rate!=0. && c.sequence!=p2_vm::NameId::NONE)){continue}
            let Some(pose)=vm.render_frames30(id).filter(|p|!p.is_empty() && p.len()<=256) else {continue};
            if a.weapon_model!=0 && let Some(child)=held92.map(|(child,_)|child).or_else(||instrument68(&vm.store,id))
                .or_else(||vm.store.object_of(id,Prop::Weapon).and_then(|w|attachment_actor58(&vm.store,id,w)))
                && let Some(f)=vm.attachment58(id,child,&pose){
                a.weapon_frame[..3].copy_from_slice(&f.origin);
                for (i,axis) in f.axes.iter().enumerate(){a.weapon_frame[3+i*3..6+i*3].copy_from_slice(axis);}
                a.flags|=32;
            }
            let data=frame.poses41.take(pose.len()*12);
            for f in pose.iter(){
                data.extend_from_slice(&f.origin);
                for axis in &f.axes { data.extend_from_slice(axis); }
            }
            if !data.iter().all(|n|n.is_finite()) {continue}
            a.bones=data.as_ptr();
            a.bone_count=pose.len() as u32;
            a.flags|=if terminal415 {2} else {10};
            if shooting{active_budget-=1;}else if !special {budget-=1;}
        }
    }

    pub(super) fn snapshot(
        &mut self,
        vm: &Vm<impl LoaderRef>,
        _player: ObjectId,
        pawn: ObjectId,
        camera: [f32; 3],
    ) -> Snapshot {
        if vm.object_ids().size_hint().0 < self.next_object30 as usize {
            *self=Self::default();
        }
        if self.frames_until_refresh == 0 {
            self.refresh(vm);
        } else if vm.object_ids().size_hint().0 > self.next_object30 as usize {
            self.scan30(vm,self.next_object30);
        }
        self.frames_until_refresh -= 1;
        self.world.sync(vm);
        self.spray.sync(vm);
        self.nearby.clear();
        let store = &vm.store;
        // Matinee often targets the controller itself (not a Camera actor).
        // Keep the pawn through near cuts and long tracking shots, but never
        // override bHidden, first person or an absent ViewTarget.
        let movie42=self.external41 && store.object_of(_player,p2_vm::Prop::ViewTarget).is_some()
            && (store.flag_of(_player,p2_vm::Prop::bInterpolating)||store.flag_of(pawn,p2_vm::Prop::bInterpolating));
        let mut poses41=std::mem::take(&mut self.reusable41);
        let hallucination = store.int_of(pawn,"HasHeadInjury")!=0;
        // Mesh and Skin references may change every frame. Their package paths are immutable.
        let mut key31=|id| *self.resource_keys31.entry(id).or_insert_with(|| model_key(&store.object(id).path));
        for &candidate in &self.candidates {
            let object = candidate.object;
            if (object == pawn && !self.external41) || store.is_deleted(object) || store.flag_of(object, Prop::bHidden) {
                continue;
            }
            if candidate.kind>=10 {continue;}
            if candidate.kind==2 && !store.flag_of(object,Prop::bCollideActors) { continue; }
            // Cull by range before querying draw type, mesh, attachment and skin. No stateful work before rejection.
            let [x, y, z]: [f32; 3] = store.location(object).into();
            let dx = x - camera[0];
            let dy = y - camera[1];
            let dz = z - camera[2];
            let distance_squared = dx * dx + dy * dy + dz * dz;
            let npc43=matches!(candidate.kind,1|3|4) && object!=pawn;
            let max_distance=if (movie42 && object==pawn) || matches!(candidate.kind,6|7|8) {5100.0}else if npc43 {NPC_DISTANCE43}else{MAX_ACTOR_DISTANCE};
            if !distance_squared.is_finite()
                || distance_squared > max_distance * max_distance
            {
                continue;
            }
            let static_mesh=store.object_of(object,Prop::StaticMesh);
            let mesh=store.object_of(object,Prop::Mesh);
            let draw_type=store.byte_of(object,Prop::DrawType);
            let chosen=match draw_type {
                2 => mesh.or(static_mesh),
                8 => static_mesh.or(mesh),
                _ if candidate.kind==8 => continue,
                _ if matches!(candidate.kind,2|7|9) => static_mesh.or(mesh),
                _ => mesh.or(static_mesh),
            };
            if candidate.kind>=5 && chosen.is_none() {continue}
            if candidate.kind==5 && (store.object_of(object,Prop::Base).is_some_and(|id|store.is_a(id,p2_vm::Kind::Pawn)) ||
                (!self.seen_heads.contains(&object) && static_mesh.is_none() && store.object_of(object,"MyBody").is_some())) {continue}
            if npc43 && distance_squared>MAX_ACTOR_DISTANCE*MAX_ACTOR_DISTANCE {
                // Extend only live, enabled pawns in front of the current camera.
                // Keep the original close population and all pickup ranges intact.
                let Some(view)=self.view42.as_ref() else {continue};
                let cull=store.float_of(object,Prop::CullDistance);
                if (cull>0. && distance_squared>cull*cull) || store.int_of(object,Prop::Health)<=0
                    || store.flag_of(object,Prop::bSliderStasis) {continue}
                let (r,h)=store.collision_size(object);
                if !view.bounds43([x,y,z],r.clamp(3.,85.)+h.clamp(4.,120.)+8.) {continue}
            }
            if object==pawn && !movie42 && distance_squared<68.*68.{continue}
            let (radius, height) = store.collision_size(object);
            // Zero collision cylinder with separate hit parts is valid. Only
            // enlarge visibility bounds. Never alter physics or hit traces.
            // DoGaryPowers spawns the heads at Pawn.Location. Clip and ease
            // only the local mesh near the eye. Do not move the projectile.
            let mut eye_scale85=1.;
            if candidate.kind==8 && !self.external41 && store.is_a(object,"GaryHeadProjectile")
                && (store.object_of(object,Prop::Owner)==Some(pawn) || store.object_of(object,"Instigator")==Some(pawn))
                && let Some(view)=self.view42.as_ref(){
                let depth=dx*view.f[0]+dy*view.f[1]+dz*view.f[2];
                let r=radius.max(height).clamp(12.,32.);
                let t=((depth-r*1.6)/(r*3.)).clamp(0.,1.);
                if t<=0. {continue;}
                eye_scale85=t*t*(3.-2.*t);
            }
            let parts73=npc43 && height<1. && store.is_a(object,"MonsterBitch");
            let height=if parts73{1024.}else{height};
            if !radius.is_finite() || !height.is_finite() {
                continue;
            }
            let [vx, vy, _]: [f32; 3] = store.vector(object, Prop::Velocity).into();
            let speed = vx.hypot(vy);
            let mut flags=if matches!(candidate.kind,5|7|8|9) {4}else{0};
            // The authored Dervish mesh has translucent layers that require
            // the late pass. The cat can replace its mesh before the controller
            // or animation references have finished unwinding the attack.
            let spin74 = candidate.kind == 3 && chosen.is_some_and(|mesh|
                store.object(mesh).path.eq_ignore_ascii_case("AWAnimals.meshDervish"));
            if spin74 { flags |= 64; }
            let mut head=None;
            let mut weapon_model=0;
            let mut weapon_skin=0;
            if candidate.kind==1 && store.int_of(object,Prop::Health)>0 &&
                let Some(w)=store.object_of(object,Prop::Weapon).filter(|&w|!store.is_deleted(w)) {
                if let Some(child)=attachment_actor58(store,object,w) {
                    weapon_model=store.object_of(child,p2_vm::Prop::StaticMesh).map(&mut key31).unwrap_or_default();
                    weapon_skin=store.objects_of(child,Prop::Skins).flatten().next().map(&mut key31).unwrap_or_default();
                }
                if weapon_model!=0 {
                    let state=store.name(vm.state_name(w));
                    if state.contains("Fire")||state.contains("Shoot")||store.object_of(object,p2_vm::Prop::Controller).is_some_and(|c|store.int_of(c,"bFire")>0 || store.int_of(c,"bAltFire")>0){flags|=16;}
                }
            }
            if candidate.kind==1 {
                if let Some(child)=instrument68(store,object){
                    weapon_model=store.object_of(child,p2_vm::Prop::StaticMesh).map(&mut key31).unwrap_or_default();
                    weapon_skin=store.objects_of(child,Prop::Skins).flatten().next().map(&mut key31).unwrap_or_default();
                }
                if let Some(h)=store.object_of(object,Prop::MyHead) {
                    let visible=!store.is_deleted(h)&&!store.flag_of(h,Prop::bHidden);
                    let attached=visible && store.object_of(h,Prop::Base)==Some(object)
                        && matches!(store.get(h,Prop::AttachmentBone),Some(Value::Name(b)) if b!=p2_vm::NameId::NONE);
                    if attached {
                        self.seen_heads.insert(h);
                        self.last_head.insert(object,h);
                    }
                    if visible && (attached || !self.seen_heads.contains(&h)) {head=Some(h)}
                    else {flags|=1}
                } else if self.last_head.contains_key(&object) || matches!(store.get(object,"bHasHead"),Some(Value::Bool(false))) {flags|=1}
            }
            let mut bones=std::ptr::null();
            let mut bone_count=0;
            if matches!(candidate.kind,1|3|4) {
                if let Some(pose)=vm.ragdoll_world_frames(object).filter(|p|!p.is_empty() && p.len()<=256) {
                    let data=poses41.take(pose.len()*12);
                    for frame in pose.iter(){
                        data.extend_from_slice(&frame.origin);
                        for axis in &frame.axes { data.extend_from_slice(axis); }
                    }
                    if !data.iter().all(|n|n.is_finite()) {continue}
                    bones=data.as_ptr();
                    bone_count=pose.len() as u32;
                    flags|=2;
                } else if store.int_of(object,Prop::Health)<=0 && vm.anim_channel(object,0).is_none() { continue; }
            }
            let rotation=store.rotation(object);
            self.nearby.push(NearbyActor {
                object,
                // Keep airborne items in the bounded actor list on crowded streets.
                distance_squared: if matches!(candidate.kind,6|7|8) {distance_squared*0.04}else{distance_squared},
                scene_actor: SceneActor {
                    x,
                    y,
                    z,
                    yaw: (rotation.yaw as i16) as f32
                        * (std::f32::consts::TAU / 65536.0),
                    radius: if spin74{radius.max(76.)}else if candidate.kind==7 {radius.max(180.)} else {radius},
                    height,
                    kind: candidate.kind,
                    id: candidate.id,
                    model: chosen.map(&mut key31)
                        .unwrap_or_default(),
                    head_model: head
                        .and_then(|id| store.object_of(id, Prop::Mesh))
                        .map(&mut key31)
                        .unwrap_or_default(),
                    head_skin1: head
                        .and_then(|id|store.objects_of(id,Prop::Skins).nth(1).flatten())
                        .map(|id|skin41(key31(id),hallucination)).unwrap_or_default(),
                    head_skin: head
                        .and_then(|id| store.objects_of(id, Prop::Skins).next().flatten())
                        .map(|id|skin41(key31(id),hallucination))
                        .unwrap_or_default(),
                    skin: store
                        .objects_of(object, Prop::Skins)
                        .flatten()
                        .next()
                        .map(|id|skin41(key31(id),hallucination))
                        .unwrap_or_default(),
                    scale: eye_scale85 * match store.get(object, Prop::DrawScale) {
                        Some(Value::Float(v)) if v.is_finite() && v > 0.0 => v,
                        _ => 1.0,
                    },
                    pitch: (rotation.pitch as i16) as f32
                        * (std::f32::consts::TAU / 65536.0),
                    roll: (rotation.roll as i16) as f32
                        * (std::f32::consts::TAU / 65536.0),
                    head_bones: std::ptr::null(), head_bone_count: 0,
                    stride79g:-1.,flags, bones, bone_count,weapon_model,weapon_skin,weapon_frame:[0.;12],
                    pickup_scale: if candidate.kind==2 {
                        pickup_scale41(store,object)
                    } else {[1.;3]},
                    speed: if speed.is_finite() { speed } else { 0.0 },
                },
                pawn: matches!(candidate.kind,1|3|4).then_some(object),
                head,
            });
        }
        let by_distance = |a: &NearbyActor, b: &NearbyActor| {
            a.distance_squared
                .total_cmp(&b.distance_squared)
                .then_with(|| a.scene_actor.id.cmp(&b.scene_actor.id))
        };
        let view=self.view42.take();
        if self.nearby.len() > MAX_ACTORS {
            // Partition once, then restore distance order below for FX and animation budgets.
            let mut first=0;
            if let Some(view)=view.as_ref() {
                for i in 0..self.nearby.len(){
                    if view.sees(&self.nearby[i].scene_actor){
                        self.nearby.swap(i,first);
                        first+=1;
                    }
                }
            }
            if first>MAX_ACTORS {
                self.nearby[..first].select_nth_unstable_by(MAX_ACTORS,by_distance);
            } else if first<MAX_ACTORS {
                self.nearby[first..].select_nth_unstable_by(MAX_ACTORS-first,by_distance);
            }
            self.nearby.truncate(MAX_ACTORS);
        }
        self.nearby.sort_unstable_by(by_distance);
        let mut rendered_pawns = [None; MAX_ACTORS];
        for (slot, actor) in rendered_pawns.iter_mut().zip(&self.nearby) {
            // The renderer still supplies the final mask. Guard narrow scopes as well.
            *slot = actor.pawn.filter(|_| actor.distance_squared <= NPC_DISTANCE43*NPC_DISTANCE43
                && view.as_ref().map_or(actor.distance_squared <= 1800.*1800.,|v|v.sees(&actor.scene_actor)));
        }
        // Check sleeping pawns across zone boundaries even at close range.
        // Rotate through sleeping pawns. Bound the total cost to four rays.
        if let Some(view)=view.as_ref() {
            let eye=view.origin;
            let mut sleepers=0u64;
            let mut eye_zone44=None;
            for (i,n) in self.nearby.iter().enumerate() {
                let Some(id)=rendered_pawns[i] else {continue};
                let Some(c)=store.object_of(id,Prop::Controller) else {continue};
                if !store.flag_of(c,Prop::bStasis) {continue}
                // A close pawn in the same BSP zone retains the original wake timing.
                // Across portals the frustum alone can see through walls and floors.
                if n.distance_squared<=1800.*1800. && !store.flag_of(id,Prop::bSliderStasis) {
                    let a=&n.scene_actor;
                    let zone=*eye_zone44.get_or_insert_with(||vm.zone_number(eye.into()));
                    if zone==vm.zone_number([a.x,a.y,a.z].into()) {continue}
                }
                rendered_pawns[i]=None;
                if !store.flag_of(id,Prop::bSliderStasis) {sleepers|=1u64<<i;}
            }
            if sleepers!=0 {
                let zones=vm.zones_seen_from(eye.into());
                let mut left=2;
                while sleepers!=0 && left>0 {
                    let after=sleepers & (u64::MAX<<self.wake_cursor43);
                    let i=if after==0 {sleepers}else{after}.trailing_zeros() as usize;
                    sleepers&=!(1u64<<i);
                    self.wake_cursor43=(i+1)%MAX_ACTORS;
                    let n=&self.nearby[i];
                    let a=&n.scene_actor;
                    let center=[a.x,a.y,a.z];
                    if zones!=u64::MAX && zones & (1u64<<(vm.zone_number(center.into())&63))==0 {continue}
                    left-=1;
                    let upper=[a.x,a.y,a.z+a.height.clamp(4.,120.)*0.85];
                    if vm.trace_world(eye.into(),center.into(),[0.;3].into()).is_none()
                        || vm.trace_world(eye.into(),upper.into(),[0.;3].into()).is_none() {
                        rendered_pawns[i]=n.pawn;
                    }
                }
            }
        }
        let mut actors=std::mem::take(&mut self.list41);
        actors.extend(self.nearby.iter().map(|actor|actor.scene_actor));
        Snapshot {
            poses41,
            actors,
            gameplay: gameplay(vm, pawn, _player),
            rendered_pawns,
        }
    }
}

// Hospital uses a MaterialSwitch. The model atlas maps the switch name to
// its normal skin. These five switches all have the same second texture.
fn skin41(key:u32,injury:bool)->u32{
    if injury && ["hospital-sw.othur.insanitynurse","hospital-sw.othur.insanitydoc",
        "hospital-sw.othur.insanityfemhead1","hospital-sw.othur.insanityfemhead2","hospital-sw.othur.insanitymanhead1"]
        .iter().any(|path|model_key(path)==key){model_key("slaughterhouse-sw.Details.Cowstatue")}
    else{key}
}

// Only visible owners with a free hand-item slot reach this lookup.
// SBoltOn has bInActive at index 5, bAttachToHead at 6 and part at 8.
fn hand_item92(st:&ObjectStore, owner:ObjectId) -> Option<(ObjectId,ObjectId)> {
    if let Some(mut rows)=st.boltons92(owner) {
        return rows.find_map(|(bone,inactive,head,child)|{
            if inactive || head || st.is_deleted(child) || st.flag_of(child,Prop::bHidden) {return None}
            let name=st.name(bone);
            if !(name.eq_ignore_ascii_case("MALE01 r hand") || name.eq_ignore_ascii_case("MALE01 l hand"))
                || st.object_of(child,Prop::Base)!=Some(owner)
                || st.name_of(child,Prop::AttachmentBone)!=bone {return None}
            Some((child,st.object_of(child,Prop::StaticMesh)?))
        });
    }
    let Value::Array(rows)=st.get(owner, "Boltons")? else {return None};
    for row in rows {
        let Value::Struct(v)=row else {continue};
        if let (Some(Value::Name(bone)),Some(Value::Bool(false)),Some(Value::Bool(false)),
                Some(Value::Object(Some(child))))=(v.first(),v.get(5),v.get(6),v.get(8))
            && (st.name(*bone).eq_ignore_ascii_case("MALE01 r hand")
                || st.name(*bone).eq_ignore_ascii_case("MALE01 l hand"))
            && !st.is_deleted(*child) && !st.flag_of(*child, Prop::bHidden)
            && st.object_of(*child,Prop::Base)==Some(owner)
            && st.name_of(*child,Prop::AttachmentBone)==*bone
            && let Some(mesh)=st.object_of(*child,Prop::StaticMesh)
        {
            return Some((*child,mesh))
        }
    }
    None
}

fn instrument68(st:&ObjectStore,owner:ObjectId)->Option<ObjectId>{
    if !st.is_a(owner,p2_vm::Kind::BandMembers){return None}
    if let Some(mut rows)=st.boltons92(owner) {
        return rows.find_map(|(bone,_,_,child)|{
            (st.name(bone).eq_ignore_ascii_case("instrument") && !st.is_deleted(child)
             && !st.flag_of(child,Prop::bHidden) && st.object_of(child,Prop::Base)==Some(owner)).then_some(child)
        });
    }
    let Value::Array(rows)=st.get(owner,"Boltons")? else{return None};
    for row in rows{
        let Value::Struct(v)=row else{continue};
        if let (Some(Value::Name(bone)),Some(Value::Object(Some(child))))=(v.first(),v.get(8))
            && st.name(*bone).eq_ignore_ascii_case("instrument") && !st.is_deleted(*child)
            && !st.flag_of(*child,Prop::bHidden) && st.object_of(*child,Prop::Base)==Some(owner){
            return Some(*child)
        }
    }
    None
}
fn attachment_actor58(store:&ObjectStore, owner:ObjectId, w:ObjectId)->Option<ObjectId>{
    let id=store.object_of(w,"ThirdPersonActor")?;
    (!store.is_deleted(id) && !store.flag_of(id,Prop::bHidden) &&
        store.object_of(id,Prop::Base)==Some(owner) && store.name_of(id,p2_vm::Prop::AttachmentBone)!=p2_vm::NameId::NONE).then_some(id)
}
fn model_key(path: &str) -> u32 {
    path.bytes().fold(2166136261u32, |h, b| {
        (h ^ u32::from(b.to_ascii_lowercase())).wrapping_mul(16777619)
    })
}
pub(super) fn pickup_scale41(store:&ObjectStore, object:ObjectId)->[f32;3]{
    // Per-axis scale is local to the mesh and precedes its world rotation.
    let scale:[f32;3]=store.vector(object,Prop::DrawScale3D).into();
    scale.map(|v| if v.is_finite() && v.abs()>=0.001 && v.abs()<=32. { v } else { 1. })
}
fn actor_kind(store: &ObjectStore, object: ObjectId) -> Option<u32> {
    if let Some(kind)=super::effects30::kind41(store.name(store.object(object).class_name)){return Some(kind);}
    if store.is_a(object, p2_vm::Kind::Pickup) {
        return Some(2);
    }
    if store.is_a(object,p2_vm::Kind::Head){return Some(5);}
    // Falling animals are animated map actors, not pawns. Do not assign
    // them a health gate, skeletal ragdoll data or LastRenderTime updates.
    if store.is_a(object,"CatRocket") {return Some(6);}
    if store.is_a(object,"CarExplodable") || store.is_a(object,"CarExplodable_CC") || store.is_a(object,"CarExplodable_Taxi"){return Some(7);}
    if store.name(store.object(object).class_name).eq_ignore_ascii_case("FireMatch"){return Some(10);}
    if store.is_a(object,p2_vm::Kind::Projectile){return Some(8);}
    if store.is_a(object,p2_vm::Kind::Limb){return Some(9);}
    if !store.is_a(object, p2_vm::Kind::Pawn) {
        return None;
    }
    if store.is_a(object, p2_vm::Kind::AnimalPawn) {
        let quadruped = ["DogPawn", "CatPawn", "CowPawn", "ElephantPawn", "GoatPawn"]
            .into_iter()
            .any(|base| store.is_a(object, base));
        return Some(if quadruped { 3 } else { 4 });
    }
    Some(if store.is_a(object, p2_vm::Kind::PersonPawn) {
        1
    } else {
        4
    })
}

fn copy_ascii<const N: usize>(text: &str) -> [c_char; N] {
    let mut buffer = [0; N];
    for (out, ch) in buffer[..N - 1].iter_mut().zip(text.chars()) {
        *out = match ch {
            ' '..='~' => ch as c_char,
            '\t' | '\r' | '\n' => b' ' as c_char,
            _ => b'?' as c_char,
        };
    }
    buffer
}

fn vm_integer(store: &ObjectStore, object: ObjectId, property: &str) -> Option<i32> {
    match store.get(object, property)? {
        Value::Int(number) => Some(number),
        Value::Byte(number) => Some(number.into()),
        Value::Float(number) if number.is_finite() => Some(number.ceil() as i32),
        _ => None,
    }
}

fn gameplay(vm: &Vm<impl LoaderRef>, pawn: ObjectId, player:ObjectId) -> SceneGameplay {
    let store = &vm.store;
    let mut output = SceneGameplay {
        // FPSPawn.GetHealthPercent() uses the actual maximum and permits overhealth.
        health: {
            let raw = store.int_of(pawn, Prop::Health);
            let max = store.float_of(pawn, "HealthMax");
            if max > 0.0 {
                (100.0 * raw as f32 / max) as i32
            } else {
                raw
            }
        },
        ammo: -1,
        day: -1,
        item: [0; 48],
        errand_count: 0,
        errands: [SceneErrand::EMPTY; MAX_ERRANDS],
    };
    if let Some(weapon) = store.object_of(pawn, Prop::Weapon) {
        // HUD keys for permanent items must survive localized ItemName strings.
        let title = if store.is_a(weapon,"MatchesWeapon") {
            copy_ascii("Matches")
        } else if store.is_a(weapon,"HandsWeapon") {
            copy_ascii("Hands")
        } else {copy_ascii(store.name(store.object(weapon).class_name))};
        output.item = title;
        if (store.is_a(weapon,"GasCanWeapon") || !store.flag_of(weapon,p2_vm::Prop::bMeleeWeapon)) && !store.is_a(weapon,"MatchesWeapon") {
        output.ammo = store
            .object_of(weapon, "AmmoType")
            .and_then(|ammo| vm_integer(store, ammo, "AmmoAmount"))
            .unwrap_or(-1);
        }
    }
    errands(vm, player, &mut output);
    output
}

fn errands(vm: &Vm<impl LoaderRef>, player:ObjectId, output: &mut SceneGameplay) {
    let store = &vm.store;
    let Some(game) = vm
        .level()
        .and_then(|level| store.object_of(level, Prop::Game))
    else {
        return;
    };
    // SendPlayerTo attaches the state to the travelling inventory and
    // clears GameInfo.TheGameState BEFORE the map frame reaches the HUD.
    // The active retail MapScreen still owns its reference from MapInit.
    let Some(state) = store.object_of(game,"TheGameState").or_else(||{
        let screen=store.object_of(player,"CurrentScreen")?;
        if store.object_of(player,"MyMapScreen")!=Some(screen)||!store.flag_of(screen,p2_vm::Prop::bIsRunning){return None}
        store.object_of(screen,"gs").filter(|&o|!store.is_deleted(o))
    }) else {
        return;
    };
    let Some(day) = vm_integer(store, state, "CurrentDay").filter(|&day| day >= 0) else {
        return;
    };
    output.day = day;
    let [people, spent, doors, arrests] =
        ["PeopleKilled", "MoneySpent", "DoorsKicked", "TimesArrested"]
            .map(|key| vm_integer(store, state, key).unwrap_or(-1));
    #[cfg(target_os = "vita")]
    unsafe {
        unsafe extern "C" {
            fn scene_stats22(people: i32, spent: i32, doors: i32, arrests: i32);
            fn scene_sky_apocalypse415(active: i32);
        }
        scene_sky_apocalypse415(i32::from(store.flag_of(state, "bIsApocalypse")));
        scene_stats22(people, spent, doors, arrests);
    }
    #[cfg(not(target_os = "vita"))]
    println!("Statistics: people={people} spent={spent} doors={doors} arrests={arrests}");
    let Some(day_base) = store.objects_of(game, "Days").nth(day as usize).flatten() else {
        return;
    };
    for (row, object) in output
        .errands
        .iter_mut()
        .zip(store.objects_of(day_base, "Errands").flatten())
    {
        row.status = if store.flag_of(object, "bCompleted") {
            2
        } else if store.flag_of(object, "bActivated") {
            1
        } else {
            0
        };
        row.title = errand_title(store, object);
        errand_marker(store, object, output.errand_count);
        output.errand_count += 1;
    }
}

fn errand_title(store: &ObjectStore, object: ObjectId) -> [c_char; 64] {
    let name = store.get(object, "UniqueName");
    let raw = match &name {
        Some(Value::Str(name)) if !name.trim().is_empty() => name,
        Some(Value::Name(name)) if *name != p2_vm::NameId::NONE => store.name(*name),
        _ => store.name(store.object(object).name),
    };
    let mut buffer = [0; 64];
    let mut previous = None::<u8>;
    let mut length = 0;
    for byte in raw.bytes() {
        let word_break =
            byte.is_ascii_uppercase() && previous.is_some_and(|last| last.is_ascii_lowercase());
        if word_break && length < buffer.len() - 1 {
            buffer[length] = b' ' as c_char;
            length += 1;
        }
        if length == buffer.len() - 1 {
            break;
        }
        buffer[length] = match byte {
            b'_' => b' ' as c_char,
            b' '..=b'~' => byte as c_char,
            _ => b'?' as c_char,
        };
        length += 1;
        previous = Some(byte);
    }
    buffer
}
fn errand_marker(store: &ObjectStore, object: ObjectId, index: u32) {
    let path = |key: &str| match store.get(object, key) {
        Some(Value::Str(s)) => s.to_string(),
        Some(Value::Name(n)) if n != p2_vm::NameId::NONE => store.name(n).to_owned(),
        Some(Value::Object(Some(o))) => store.object(o).path.to_string(),
        _ => String::new(),
    };
    let coord = |key: &str| match store.get(object, key) {
        Some(Value::Float(f)) => f,
        _ => vm_integer(store, object, key).unwrap_or_default() as f32,
    };
    let (texture, label, x, y) = (
        path("LocationTex"),
        path("NameTex"),
        coord("LocationX"),
        coord("LocationY"),
    );
    #[cfg(target_os = "vita")]
    {
        use std::ffi::CString;
        unsafe extern "C" {
            fn scene_errand22(
                index: u32,
                texture: *const c_char,
                x: f32,
                y: f32,
                label: *const c_char,
            );
        }
        let texture = CString::new(texture).unwrap_or_default();
        let label = CString::new(label).unwrap_or_default();
        let cross=CString::new(path("LocationCrossTex")).unwrap_or_default();
        unsafe extern "C" {fn scene_cross27(index:u32,key:*const c_char,x:f32,y:f32);}
        unsafe {
            scene_errand22(index,texture.as_ptr(),x,y,label.as_ptr());
            scene_cross27(index,cross.as_ptr(),coord("LocationCrossX"),coord("LocationCrossY"));
        }
    }
    #[cfg(not(target_os = "vita"))]
    println!("Errand {index} {texture} ({x},{y}) {label} cross={} ({},{})",path("LocationCrossTex"),coord("LocationCrossX"),coord("LocationCrossY"));
}



