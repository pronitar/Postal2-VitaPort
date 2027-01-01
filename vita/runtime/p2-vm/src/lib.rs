#![forbid(unsafe_code)]

pub mod awards211;
mod actor_natives;
mod actors;
mod bolton;
mod bullet_hole;
mod bones; pub use bones::{install_rigs500,ViewSource57};
mod ai_move;
mod ai_natives;
mod canvas;
mod client;
mod collision;
mod config;
mod damage;
mod enums;
mod anim;
mod game_natives;
mod hash;
mod injuries;
mod input;
pub mod interp;
mod matinee;
mod karma;
mod limbs;
mod memory;
mod mover;
mod movement_natives;
mod native_id;
mod operators;
mod natives;
mod object_store;
mod object_table;
mod nav;
mod nav_jump;
mod pawn_anim;
mod physics;
mod projectile;
pub mod projector;
mod props;
mod ragdoll;
mod save;
mod script_hooks;
mod senses;
mod side_packages;
mod find_spot;
mod states;
mod travel;
mod util_natives;
#[path="subtitles-8.2.rs"] mod lines63;
mod deco_list;
mod volumes;
pub use volumes::{coords_of, warp_clip_plane, warp_view};
mod profiling;
mod world;
mod class_load;
mod host_api;
mod objects;

use std::ops::Deref;
use std::sync::Arc;

use p2_package::flags::{RF_LOAD_FOR_ANY, RF_LOAD_FOR_GAME};
use p2_package::{Loader, Package, PackageId};
use rustc_hash::{FxHashMap, FxHashSet};
pub use actor_natives::{ActorFx, FluidHit, FluidPling, HeadLoss, MovieState, NEAR_CLIPPING_PLANE, PersonHit};
pub use canvas::{CanvasItem, SlotPlan, call_slots, slot_plans};
pub use enums::{ERenderStyle, ESoundOcclusion, FluidType};
pub use input::{KeyChange, PlayerView};
pub use config::{RENDER_DEVICE, VIEWPORT_MANAGER, WindowRequest, ini_truthy};
use p2_script::{Layouts, StructLayout, Type};

pub use anim::install_clips25; pub use anim::{AnimChannel, BoneControl, BoneDirection};
pub use bones::MeshAnimations;
pub use game_natives::ParticleCommand;
pub use natives::{AUDIO_DEFAULT_RADIUS, orthogonal_rotation};
pub use matinee::{ScreenOverlay, TitleOverlay};
pub use save::{SaveError, SaveGame, save_file_name, save_map};
pub use actors::Encroachment;
pub use client::{InteractionOrder, Pointer, VideoMode};
pub use travel::{ETravelType, TravelUrl};
pub use limbs::SeveredLimb;
pub use props::{ClassName, Kind, Prop, PropertyName, Slot};
pub use profiling::{FunctionProfiling, FunctionTime};

/// Must match each program's `/STACK:67108864` linker flag.
pub const SCRIPT_STACK: usize = 64 << 20;
pub use memory::Mem as PropertyBlock;
pub use object_store::ObjectStore;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Script(#[from] p2_script::Error),
    #[error(transparent)]
    Package(#[from] p2_package::Error),
    #[error("package {0} is not loaded")]
    PackageNotLoaded(String),
    #[error("class {0} not found")]
    ClassNotFound(String),
    #[error("export {0} is missing")]
    BadExport(usize),
    #[error("not supported yet: {0}")]
    Unsupported(String),
    #[error("native function {0} is not implemented")]
    UnknownNative(String),
    #[error("assertion failed in {function}, line {line}")]
    AssertFailed { function: String, line: u16 },
    #[error("jump to {0:#x} is not a statement")]
    BadJump(u16),
    #[error("not supported yet: Infinite script recursion ({calls} calls) detected in {}", .chain.join(" <- "))]
    Recursion { calls: u32, chain: Vec<String> },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct NameId(u32);

impl NameId {
    pub const NONE: Self = Self(0);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ObjectId(u32);
impl ObjectId{pub const fn index65(self)->u32{self.0}}

impl ObjectId {
    pub const fn from_index(index: u32) -> Self {
        Self(index)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ClassId(u32);

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Byte(u8),
    Int(i32),
    Bool(bool),
    Float(f32),
    Object(Option<ObjectId>),
    Name(NameId),
    Str(Arc<str>),
    Array(Vec<Self>),
    Struct(Vec<Self>),
    Vector(p2_math::Vector),
    Rotator(p2_math::Rotator),
    Delegate { object: Option<ObjectId>, function: NameId },
    Map,
}

impl Value {
    pub(crate) fn of_struct(layout: &StructLayout, members: Vec<Self>) -> Self {
        let float = |i: usize| members.get(i).map_or(0.0, interp::float);
        let int = |i: usize| members.get(i).map_or(0, interp::int);
        match memory::StructKind::of(layout) {
            memory::StructKind::Vector => Self::Vector(p2_math::Vector::new(float(0), float(1), float(2))),
            memory::StructKind::Rotator => Self::Rotator(p2_math::Rotator::new(int(0), int(1), int(2))),
            memory::StructKind::Other => Self::Struct(members),
        }
    }
}

mod object;
pub use object::Object;

#[derive(Debug,Clone)]
pub struct Class {
    pub name: NameId,
    // Script casts use class names, including duplicate names from different packages.
    // The full, immutable list is shared with the rest of the Class by Shared78.
    ancestry020: Box<[NameId]>,
    pub package: PackageId,
    pub export: usize,
    pub super_class: Option<ClassId>,
    pub layout: Arc<StructLayout>,
    pub(crate) mem: memory::LayoutId,
    pub(crate) defaults: memory::Mem,
    index: Arc<FxHashMap<Arc<str>, usize>>,
    lower_index: Arc<FxHashMap<String, usize>>,
    resolved: props::Resolved,
    class_object: Option<ObjectId>,
    name_slot: Option<usize>,
    class_slot: Option<usize>,
    per_object_config: Option<String>,
}

impl Class {
    pub(crate) fn is_actor(&self) -> bool {
        self.resolved.kinds() & (1 << Kind::Actor as u32) != 0
    }
}

pub trait LoaderRef: Deref<Target = Loader> + Clone + Send + Sync {
    fn save_source78(&self)->Option<Arc<Loader>> { None }
    fn with_package(&self, name: &str) -> Option<Result<Self, p2_package::ResolveError>>;
}

impl LoaderRef for Arc<Loader> {
    fn with_package(&self, name: &str) -> Option<Result<Self, p2_package::ResolveError>> {
        let mut loader = Loader::clone(self);
        Some(loader.load(name).and_then(|id| loader.load_imports(id)).map(|()| Self::new(loader)))
    }
}

impl LoaderRef for &Loader {
    fn with_package(&self, _: &str) -> Option<Result<Self, p2_package::ResolveError>> {
        None
    }
}

#[derive(Default)]
pub struct Diagnostics {
    pub log: Vec<String>,
    pub missing_natives: std::collections::BTreeMap<String, usize>,
    pub trace: Option<Vec<String>>,
    pub tick_profile: Option<FxHashMap<String, std::time::Duration>>,
    pub count_work: bool,
    pub(crate) function_profile: Option<profiling::FunctionProfile>,
    pub(crate) detailed_functions91: bool,
}

#[derive(Default)]
pub struct VmOptions {
    pub(crate) bank_duration: Option<fn(&str) -> Option<f32>>,
    pub(crate) packed_sound_size: Option<fn(&str) -> Option<i32>>,
    pub player_physics: bool,
    pub data_dir: Option<std::path::PathBuf>,
    pub steam_apps: Vec<u32>,
}

#[derive(Default)]
pub(crate) struct Media {
    pub(crate) anims: anim::Anims,
    pub(crate) bone_data: bones::BoneData,
    pub(crate) canvas: canvas::Canvas,
    pub(crate) subtitle_sounds: util_natives::SubtitleSounds,
    matinee_scenes96: Vec<ObjectId>,
    pub(crate) texture_sizes: FxHashMap<ObjectId, [i32; 2]>,
    pub(crate) sound_durations: FxHashMap<ObjectId, Option<f32>>,
}

#[derive(Default)]
pub(crate) struct HostIo {
    pub(crate) commands: Vec<HostCommand>,
    pub(crate) input: input::Input,
    pub(crate) logs: FxHashMap<ObjectId, std::path::PathBuf>,
    pub(crate) client: client::Client,
    pub(crate) configs: config::Configs,
    pub(crate) fullscreen: Option<bool>,
    pub(crate) music_handle: i32,
    pub(crate) last_native511: Option<i32>,
    pub(crate) save_dir: Option<std::path::PathBuf>,
    pub(crate) saved_slots: FxHashSet<i32>,
    pub(crate) discard_tick_payload39: bool,
}

#[derive(Default)]
pub(crate) struct ScriptRuntime {
    pub(crate) frame_pool: Vec<memory::Mem>,
    pub(crate) arg_pool: Vec<Vec<Value>>,
    pub(crate) out_pool: Vec<Vec<(usize, interp::Place)>>,
    pub(crate) functions: FxHashMap<(PackageId, usize), Arc<interp::Function>>,
    pub(crate) lookups: Lookups,
    pub(crate) children: FxHashMap<(PackageId, usize), FxHashMap<(String, bool), (PackageId, usize)>>,
    pub(crate) script_depth: u32,
    pub(crate) in_singular: FxHashSet<ObjectId>,
    pub(crate) slot_lists: std::sync::Mutex<FxHashMap<(ClassId, &'static str), props::SlotList>>,
    pub(crate) states: states::States,
    pub(crate) latent: states::Latent,
}


// Save snapshots never mutate a live table. A write during persistence
// detaches just one shard. All matches still compare the complete key.
#[derive(Clone, Default)]
struct Tails87 {
    // One refcount increment per snapshot. Only the first new export after
    // a snapshot needs a private array of shard pointers.
    parts: Arc<[Arc<FxHashMap<(PackageId,usize),(ClassId,usize)>>; 32]>,
    count: usize,
}
impl Tails87 {
    #[inline]
    fn part(k: &(PackageId,usize)) -> usize {
        use std::hash::{Hash,Hasher};
        let mut h=rustc_hash::FxHasher::default();
        k.hash(&mut h);
        (h.finish() as usize >> (usize::BITS-5)) & 31
    }
    fn len(&self)->usize { self.count }
    fn get(&self,k:&(PackageId,usize))->Option<&(ClassId,usize)> {
        self.parts[Self::part(k)].get(k)
    }
    fn insert(&mut self,k:(PackageId,usize),v:(ClassId,usize)) {
        let parts = Arc::make_mut(&mut self.parts);
        if Arc::make_mut(&mut parts[Self::part(&k)]).insert(k,v).is_none(){
            self.count+=1;
        }
    }
    fn clear(&mut self) {
        let Some(parts) = Arc::get_mut(&mut self.parts) else {
            *self = Self::default();
            return;
        };
        for p in parts {
            if let Some(t)=Arc::get_mut(p){t.clear()}else{*p=Default::default()}
        }
        self.count=0;
    }
}

pub struct Vm<L> {
    pub awards: awards211::Profile,
    loader: L,
    layouts: Layouts<L>,
    nav_graph: Option<nav::Graph>,
    hash: hash::CollisionHash,
    level: Option<ObjectId>,
    // Serialized pawn order only. Keep the dynamic actor registry in creation order.
    pawn_order43: FxHashMap<ObjectId, usize>,
    path_order45: FxHashMap<ObjectId, usize>,
    rng: p2_math::Rng,
    travel_items: bool,
    travelling: Vec<travel::TravelActor>,
    map_name: String,
    url_options: Vec<String>,
    pub actor_fx: ActorFx,
    side_packages: FxHashMap<String, Option<Arc<side_packages::SidePackage>>>,
    world: world::World,
    karma: karma::Karma,
    injuries: injuries::Injuries,
    compiled: Vec<Option<Arc<interp::compile::Code<L>>>>,
    pub diagnostics: Diagnostics,
    pub options: VmOptions,
    media: Media,
    host: HostIo,
    pub store: ObjectStore,
    // Cache package identities only in this VM, for this loader generation.
    refs72:FxHashMap<(PackageId,i32),ObjectId>,
    tails72:Tails87,
    pending78: Option<save::Pending78>,
    ready84: Option<save::Ready84>,
    pub save_room78:Option<fn(u32)->bool>,
    pub save_parts75:Option<([u32;8],usize,usize)>,
    pub warm_writer_used84:bool,
    pub snapshot84:Option<[u32;6]>,
    pub save_time71:Option<(i32,u64,u64,u64)>,
    pub autosave65:Option<fn(&std::ffi::CStr,bool)>,
    pub autosave_allowed014:Option<fn()->bool>,
    manual_autosave014:bool,
    autosave_label78:std::ffi::CString,
    pub room63:Option<fn(u32)->bool>,
    pub retail63:lines63::Lines,
    pending_subtitles96: Vec<(f32, (String, String, f32, i32, u32, u32, Option<ObjectId>))>,
    pub flash63:Option<(ObjectId,f32)>,
    pub sub63:Vec<(String,String,f32,i32,u32,u32,Option<ObjectId>)>,
    pub scene76: Option<ObjectId>,
    pub notice63:Option<String>,
    pub hud_pickup42: Option<(ObjectId,ObjectId)>,
    pub transition_hint45: Option<(ObjectId, String, f32)>,
    pub dev_unseen410: bool,
    script: ScriptRuntime,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HostCommand {
    Sound(PlayedSound),
    KillMatineeSounds,
    Music(MusicCommand),
    Projector(ProjectorEvent),
    Particle(ParticleCommand),
    Travel(String),
    Window(WindowRequest),
    Quit,
    SetMouse([i32; 2]),
    SaveGame { slot: i32, save: Box<SaveGame> },
    OpenUrl(String),
    Screenshot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectorEvent {
    Attach(ObjectId),
    Detach(ObjectId),
}

#[derive(Debug, Clone, PartialEq)]
pub enum MusicCommand {
    Play {
        handle: i32,
        song: String,
        actor: Option<ObjectId>,
        fade_in: f32,
        volume: f32,
        radius: f32,
        pitch: f32,
        legacy: bool,
    },
    Stop { handle: i32, fade_out: f32 },
    StopAll { fade_out: f32 },
}

#[derive(Debug, Clone, PartialEq)]
#[expect(clippy::struct_excessive_bools, reason = "mirrors retail `PlaySound`'s independent flags")]
pub struct PlayedSound {
    pub actor: Option<ObjectId>,
    pub matinee: bool,
    pub sound: String,
    pub slot: u8,
    pub volume: f32,
    pub radius: f32,
    pub pitch: f32,
    pub attenuate: bool,
    pub no_override: bool,
    pub allow_pause: bool,
    pub occlusion: ESoundOcclusion,
    pub flashbang: Option<f32>,
    /// Where the sound starts when no actor carries it.
    pub location: Option<p2_math::Vector>,
    pub max_priority: bool,
}

#[derive(Default)]
pub(crate) struct Lookups {
    pub(crate) probed_events: Vec<[Option<states::EventCacheEntry>; 2]>,
    pub(crate) ticks48: Vec<Option<(ClassId, u32, Option<Arc<interp::Function>>)>>,
    pub(crate) members: FxHashMap<(ClassId, PackageId, i32), Option<usize>>,
    pub(crate) names: FxHashMap<(PackageId, usize), NameId>,
    pub(crate) object_consts: FxHashMap<(PackageId, i32), ObjectId>,
    pub(crate) class_objects: FxHashMap<ObjectId, Option<ClassId>>,
    pub(crate) hole_splats: FxHashMap<u32, Option<ClassId>>,
    pub(crate) casts: FxHashMap<(ClassId, PackageId, i32, bool), bool>,
    pub(crate) cast_targets: FxHashMap<(PackageId, i32), NameId>,
    pub(crate) class_tests: FxHashMap<NameId, FxHashMap<ClassId, bool>>,
    pub(crate) functions: FxHashMap<(ClassId, Option<(PackageId, usize)>, NameId), Option<Arc<interp::Function>>>,
    pub(crate) function_table: Vec<Arc<interp::Function>>,
    pub(crate) state_keys: FxHashMap<(PackageId, usize), u32>,
    // Same lifetime as functions and super_states. Only the default entry label.
    begin90: FxHashMap<(PackageId, usize), ((PackageId, usize), Option<usize>)>,
    pub(crate) super_states: FxHashMap<(PackageId, usize), Option<(PackageId, usize)>>,
    pub(crate) class_states: FxHashMap<(ClassId, NameId), Option<(PackageId, usize)>>,
    pub(crate) auto_states: FxHashMap<ClassId, Option<((PackageId, usize), NameId)>>,
    pub(crate) event_names: FxHashMap<String, (NameId, Option<u32>)>,
    pub(crate) events: Vec<(NameId, Option<u32>)>,
    pub(crate) native_declarations: FxHashMap<u16, (PackageId, usize)>,
    pub(crate) stub_calls: FxHashMap<(NameId, PackageId, usize), String>,
    pub(crate) tag_indices: FxHashMap<memory::LayoutId, Arc<FxHashMap<String, usize>>>,
    pub(crate) class_names: ClassNames,
}

#[derive(Default)]
pub(crate) struct ClassNames {
    pub(crate) object: NameId,
    pub(crate) actor: NameId,
    pub(crate) anim_notify_scripted: NameId,
    pub(crate) anim_notify_script: NameId,
    pub(crate) anim_notify_sound: NameId,
    pub(crate) anim_notify_destroy_effect: NameId,
    pub(crate) anim_notify_effect: NameId,
    pub(crate) particle_emitter: NameId,
    pub(crate) fluid_surface_info: NameId,
    pub(crate) canvas: NameId,
    pub(crate) hud: NameId,
    pub(crate) limb: NameId,
    pub(crate) bolton_part: NameId,
    pub(crate) path_node: NameId,
    pub(crate) home_node: NameId,
    pub(crate) class: NameId,
    pub(crate) auto: NameId,
    pub(crate) begin: NameId,
}

impl ClassNames {
    fn new(mut intern: impl FnMut(&str) -> NameId) -> Self {
        Self {
            object: intern("Object"),
            actor: intern("Actor"),
            anim_notify_scripted: intern("AnimNotify_Scripted"),
            anim_notify_script: intern("AnimNotify_Script"),
            anim_notify_sound: intern("AnimNotify_Sound"),
            anim_notify_destroy_effect: intern("AnimNotify_DestroyEffect"),
            anim_notify_effect: intern("AnimNotify_Effect"),
            particle_emitter: intern("ParticleEmitter"),
            fluid_surface_info: intern("FluidSurfaceInfo"),
            canvas: intern("Canvas"),
            hud: intern("HUD"),
            limb: intern("Limb"),
            bolton_part: intern("BoltonPart"),
            path_node: intern("PathNode"),
            home_node: intern("HomeNode"),
            class: intern("Class"),
            auto: intern("Auto"),
            begin: intern("Begin"),
        }
    }
}

impl<L: LoaderRef> Vm<L> {
    pub fn new(loader: L) -> Self {
        let mut vm = Self {
            awards: awards211::Profile::default(),
            layouts: Layouts::new(loader.clone()),
            loader,
            travel_items: false,
            travelling: Vec::new(),
            map_name: String::new(),
            url_options: Vec::new(),
            nav_graph: None,
            hash: hash::CollisionHash::default(),
            level: None,
            pawn_order43: FxHashMap::default(),
            path_order45: FxHashMap::default(),
            rng: p2_math::Rng::new(session_seed44()),
            actor_fx: ActorFx::default(),
            world: world::World::default(),
            karma: karma::Karma::default(),
            injuries: injuries::Injuries::default(),
            compiled: Vec::new(),
            side_packages: FxHashMap::default(),
            diagnostics: Diagnostics::default(),
            options: VmOptions::default(),
            media: Media::default(),
            host: HostIo::default(),
            store: ObjectStore::default(),
            refs72:Default::default(),tails72:Default::default(),pending78:None,ready84:None,save_room78:None,save_parts75:None,warm_writer_used84:false,snapshot84:None,save_time71:None,autosave65:None,autosave_allowed014:None,manual_autosave014:false,autosave_label78:Default::default(),room63:None,retail63:Default::default(),pending_subtitles96:Vec::new(),sub63:Vec::new(),scene76:None,notice63:None,flash63:None,
            hud_pickup42: None,
            transition_hint45: None,
            dev_unseen410: false,
            script: ScriptRuntime::default(),
        };
        vm.intern("None");
        let class_names = ClassNames::new(|name| vm.intern(name));
        vm.script.lookups.class_names = class_names;
        let events = states::EVENT_NAMES.iter().map(|name| (vm.intern(name), states::probe_bit(name))).collect();
        vm.script.lookups.events = events;
        vm
    }

    pub fn loader(&self) -> &Loader {
        &self.loader
    }

    pub fn take_commands(&mut self, mut pick: impl FnMut(&HostCommand) -> bool) -> impl Iterator<Item = HostCommand> {
        self.host.commands.extract_if(.., move |command| pick(command))
    }

    pub fn intern(&mut self, name: &str) -> NameId {
        if let Some(id) = lower_lookup(&self.store.name_ids, name) {
            return id;
        }
        let id = NameId(self.store.names.len() as u32);
        self.store.names.push(name.to_owned());
        self.store.name_ids.insert(name.to_ascii_lowercase(), id);
        id
    }

    pub fn actors(&self) -> impl Iterator<Item = ObjectId> + '_ {
        self.store.actor_ids.iter().copied()
    }

    pub fn object_ids(&self) -> impl Iterator<Item = ObjectId> + use<L> {
        (0..self.store.objects.len() as u32).map(ObjectId)
    }
}

const MAX_CLASS_DEPTH: u32 = 256;

fn editor_only(pkg: &Package, export: usize) -> bool {
    pkg.exports.get(export).is_some_and(|e| e.object_flags & RF_LOAD_FOR_ANY != 0 && e.object_flags & RF_LOAD_FOR_GAME == 0)
}

fn lowercase_index(layout: &StructLayout) -> FxHashMap<String, usize> {
    let mut index = FxHashMap::default();
    index.reserve(layout.properties.len());
    for (i, field) in layout.properties.iter().enumerate() {
        index.entry(field.name.to_ascii_lowercase()).or_insert(i);
    }
    index
}

fn lower_lookup<T: Copy>(index: &FxHashMap<String, T>, name: &str) -> Option<T> {
    let mut lower = [0u8; 64];
    match lower.get_mut(..name.len()) {
        Some(lower) => {
            lower.copy_from_slice(name.as_bytes());
            lower.make_ascii_lowercase();
            index.get(std::str::from_utf8(lower).ok()?).copied()
        }
        None => index.get(&name.to_ascii_lowercase()).copied(),
    }
}

fn class_export_index<'a>(exports: impl Iterator<Item = (i32, &'a str)>) -> FxHashMap<String, usize> {
    let mut index = FxHashMap::default();
    for (i, (class_index, name)) in exports.enumerate() {
        if class_index == 0 {
            index.entry(name.to_ascii_lowercase()).or_insert(i);
        }
    }
    index
}

fn zero_slot(ty: &Type, array_dim: u32) -> Value {
    if array_dim > 1 {
        return Value::Array((0..array_dim).map(|_| zero(ty)).collect());
    }
    zero(ty)
}

fn zero(ty: &Type) -> Value {
    match ty {
        Type::Byte => Value::Byte(0),
        Type::Int => Value::Int(0),
        Type::Bool => Value::Bool(false),
        Type::Float => Value::Float(0.0),
        Type::Object | Type::Class => Value::Object(None),
        Type::Name => Value::Name(NameId::NONE),
        Type::Delegate => Value::Delegate { object: None, function: NameId::NONE },
        Type::Str | Type::String => Value::Str(String::new().into()),
        Type::Array(_) => Value::Array(Vec::new()),
        Type::FixedArray(inner, count) => Value::Array((0..*count).map(|_| zero(inner)).collect()),
        Type::Struct(layout) => Value::of_struct(layout, layout.properties.iter().map(|f| zero_slot(&f.ty, f.array_dim)).collect()),
        Type::Map => Value::Map,
    }
}

fn set_element(slot: &mut Value, ty: &Type, array_dim: u32, index: u32, value: Value) {
    let index = index as usize;
    match slot {
        Value::Array(elements) if array_dim > 1 => {
            if let Some(element) = elements.get_mut(index) {
                *element = value;
            }
        }
        Value::Array(elements) if !matches!(value, Value::Array(_)) => {
            if index >= memory::MAX_TAGGED_ELEMENTS {
                return;
            }
            if elements.len() <= index {
                let element = if let Type::Array(inner) = ty { zero(inner) } else { Value::Map };
                elements.resize(index + 1, element);
            }
            elements[index] = value;
        }
        _ => *slot = value,
    }
}

#[cfg(test)]
mod class_export_index_tests {
    use super::class_export_index;

    #[test]
    fn finds_classes_by_any_case_first_wins() {
        let exports = [(-3, "Shotgun"), (0, "ShotgunWeapon"), (0, "Shotgun"), (0, "SHOTGUN"), (5, "Default__x")];
        let index = class_export_index(exports.into_iter());
        assert_eq!(index.get("shotgun"), Some(&2));
        assert_eq!(index.get("shotgunweapon"), Some(&1));
        assert_eq!(index.get("default__x"), None);
        assert_eq!(index.len(), 2);
    }
}

pub use collision::install_usx500;

// A session owns one stream across level changes. The regression host defaults
// to the historical replay and can supply the same initial value explicitly.
#[cfg(target_os = "vita")]
fn session_seed44() -> u32 { 1 }
// The platform layer supplies time. Keep the VM free of platform calls.
#[cfg(target_os = "vita")]
impl<L: LoaderRef> Vm<L> {
    pub fn session_start44(&mut self, clock_us: u64) {
        self.rng = p2_math::Rng::new((clock_us as u32) ^ ((clock_us >> 32) as u32));
    }
}
#[cfg(not(target_os = "vita"))]
fn session_seed44() -> u32 {
    std::env::var("P2_SESSION_SEED44").ok().and_then(|v| v.parse().ok()).unwrap_or(1)
}
pub static RTC600:std::sync::OnceLock<fn()->Option<[i32;8]>>=std::sync::OnceLock::new();
