#[path = "original-5.0.rs"]
mod original;
use original::{Bank, Catalog, Entry, MapMusic34, Pcm, codec};
use p2_vm::{HostCommand, ObjectId};
use std::sync::atomic::{AtomicBool, Ordering};
use std::{path::Path, sync::Mutex};
static PAPER_IN_MOVIE34: AtomicBool = AtomicBool::new(false);
static REOPEN42: AtomicBool = AtomicBool::new(false);
static RESUME_FAILURES42: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
#[unsafe(no_mangle)]
pub extern "C" fn audio_reopen42() {
    REOPEN42.store(true, Ordering::Release);
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_reopen_failures42() -> u32 {
    RESUME_FAILURES42.load(Ordering::Acquire)
}

// -1 gates the entire menu mixer, including any queued voices during boot.
static MENU_THEME414: std::sync::atomic::AtomicI32 = std::sync::atomic::AtomicI32::new(-1);
#[unsafe(no_mangle)]
pub extern "C" fn audio_theme414(theme: i32) {
    MENU_THEME414.store(theme.clamp(-1, 2), Ordering::Release);
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_music34(on: i32) {
    CONTROL.lock().unwrap().music = Some(on != 0);
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_paper34() {
    let mut c = CONTROL.lock().unwrap();
    let pending = c.news.take();
    if let Some((entry, other)) = pending.and_then(|k| c.catalog.as_ref()?.lookup(k, c.english)) {
        c.cue = Some(Cue::Play(entry, other, true));
    }
}

enum Cue {
    Play(Entry, Bank, bool),
    Stop,
}
#[derive(Clone, Copy)]
struct Channels48 {
    voices: f32,
    effects: f32,
    music: i32,
}
struct Control {
    catalog: Option<std::sync::Arc<Catalog>>,
    english: bool,
    paused: bool,
    volume: i32,
    channels: Channels48,
    reverse: bool,
    cue: Option<Cue>,
    mark68:bool,
    writing71:std::collections::VecDeque<(u64,f32)>,
    map_pending415: Vec<(Entry, Bank)>,
    map_play415: Option<Vec<(Entry, Bank)>>,
    pen: bool,
    news: Option<u64>,
    music: Option<bool>,
}
static CONTROL: Mutex<Control> = Mutex::new(Control {
    channels: Channels48 {
        voices: 1.,
        effects: 1.,
        music: 100,
    },
    mark68:false,
    writing71:std::collections::VecDeque::new(),
    map_pending415: Vec::new(),
    map_play415: None,
    catalog: None,
    english: false,
    paused: false,
    volume: 100,
    reverse: false,
    cue: None,
    pen: false,
    news: None,
    music: None,
});

#[unsafe(no_mangle)]
pub extern "C" fn audio_probe27() {
    #[cfg(target_os = "vita")]
    if CONTROL.lock().unwrap().catalog.is_none() {
        probe(super::vita_console::game341());
    }
}
fn probe(game: &Path) {
    let catalog = Mixer::load(game, false, None, true).map(|mut m| {
        m.catalog.handoff49 = false;
        m.catalog
    });
    CONTROL.lock().unwrap().catalog = catalog.map(std::sync::Arc::new);
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_languages27() -> i32 {
    CONTROL.lock().unwrap().catalog.as_ref().map_or(0, |_| 2)
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_language27(english: i32) {
    CONTROL.lock().unwrap().english = english != 0;
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_channels48(voices: i32, effects: i32, music: i32) {
    CONTROL.lock().unwrap().channels = Channels48 {
        voices: voices.clamp(0, 100) as f32 / 100.,
        effects: effects.clamp(0, 100) as f32 / 100.,
        music: music.clamp(0, 100),
    };
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_volume27(percent: i32, reverse: i32) {
    let mut c = CONTROL.lock().unwrap();
    c.volume = percent.clamp(0, 100);
    c.reverse = reverse != 0;
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_pause(value: i32) {
    CONTROL.lock().unwrap().paused = value != 0;
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_map_stop27() {
    let mut c = CONTROL.lock().unwrap();
    c.cue = Some(Cue::Stop);
    c.pen = false;
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_check33() {
    CONTROL.lock().unwrap().pen = true;
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_map27(path: *const std::ffi::c_char) -> u32 {
    if path.is_null() {
        return 0;
    }
    let Ok(path) = (unsafe { std::ffi::CStr::from_ptr(path) }).to_str() else {
        return 0;
    };
    // Steam's English Movie_Trailer29 includes paper after the spoken line.
    // Suppress a second rustle only if that part was actually rendered.
    if path.eq_ignore_ascii_case("MiscSounds.Map.MapUncrumple")
        && PAPER_IN_MOVIE34.swap(false, Ordering::Relaxed)
    {
        return 0;
    }
    let mut c = CONTROL.lock().unwrap();
    let Some((e, other)) = c
        .catalog
        .as_ref()
        .and_then(|cat| cat.lookup(codec::key(path), c.english))
    else {
        return 0;
    };
    if path.starts_with("AW_") && path.contains("Soundtrack"){report_line!("STORY600 track={path} samples={}",e.samples);}
    c.cue = Some(Cue::Play(e, other, is_dialog48(path)));
    (u64::from(e.samples) * 1000).div_ceil(22050) as u32
}

fn is_dialog48(path: &str) -> bool {
    let package = path.split('.').next().unwrap_or_default();
    package
        .as_bytes()
        .windows(6)
        .any(|s| s.eq_ignore_ascii_case(b"dialog"))
}
pub(super) fn writing71(vm:&mut super::GameVm,screen:ObjectId,count:usize){
    let sounds:Vec<_>=vm.store.objects_of(screen,"WritingSounds").flatten()
        .map(|id|codec::key(&vm.store.object(id).path)).collect();
    let gain=vm.store.float_of(screen,"WritingVolume");
    let mut list=std::collections::VecDeque::with_capacity(count.min(12));
    if !sounds.is_empty() && gain.is_finite() && gain>=0.0{
        for _ in 0..count.min(12){
            let Ok(Some(p2_vm::Value::Int(i)))=vm.call_native("Rand",Some(screen),&mut [p2_vm::Value::Int(sounds.len() as i32)]) else{break};
            if let Some(&key)=sounds.get(i as usize){list.push_back((key,gain));}
        }
    }
    #[cfg(not(target_os="vita"))]
    println!("PEN71 choices={sounds:?} gain={gain} pending={list:?}");
    CONTROL.lock().unwrap().writing71=list;
}
pub(super) fn mark68(){CONTROL.lock().unwrap().mark68=true;}
pub(super) fn map_line48(path: &str) {
    let mut c = CONTROL.lock().unwrap();
    let Some((entry, bank)) = c
        .catalog
        .as_ref()
        .and_then(|cat| cat.lookup(codec::key(path), c.english))
    else {
        #[cfg(not(target_os = "vita"))]
        println!("Missing map commentary {path}");
        return;
    };
    #[cfg(not(target_os = "vita"))]
    println!("Map commentary {path} samples={}", entry.samples);
    c.map_pending415.push((entry, bank));
}
// Completion lines belong to the errand, not the paper or menu button.
// Start after reading the map. Closing it must not truncate the sentence.
#[unsafe(no_mangle)]
pub extern "C" fn audio_map_begin415() {
    let mut c = CONTROL.lock().unwrap();
    if std::mem::take(&mut c.mark68){c.pen=true;}
    if !c.map_pending415.is_empty() {
        c.map_play415 = Some(std::mem::take(&mut c.map_pending415));
    }
}
pub(super) const CHANT415: &str = "Protestors.wm_protest_rws1";
#[derive(Clone, Copy)]
struct Listener020 {
    position: p2_math::Vector,
    yaw: f32,
    local_pawn: Option<ObjectId>,
    cinematic: bool,
}

#[derive(Clone, Copy)]
struct Spatial020 {
    position: p2_math::Vector,
    radius: f32,
    voice_radius: f32,
    max_distance: f32,
    volume: f32,
}

impl Spatial020 {
    fn at(self, listener: Listener020, actor: Option<ObjectId>) -> (f32, f32) {
        if actor.is_some() && actor == listener.local_pawn {
            return (self.volume, 0.0);
        }
        let delta = self.position - listener.position;
        let distance = delta.size();
        if distance > self.max_distance {
            return (0.0, 0.0);
        }
        let [x, y, _]: [f32; 3] = delta.into();
        let (sin, cos) = listener.yaw.sin_cos();
        let pan = ((y * cos - x * sin) / distance.max(64.0)).clamp(-1.0, 1.0) * 0.8;
        let radius = if !listener.cinematic && distance <= 2000.0 {
            self.voice_radius
        } else {
            self.radius
        };
        (self.volume * distance_gain0111(distance, radius), pan)
    }
}

static CINEMATIC020: AtomicBool = AtomicBool::new(false);

struct Event {
    matinee: bool,
    vince415: bool,
    spatial020: Option<Spatial020>,
    max_priority020: bool,
    speech: bool,
    pan: f32,
    key: u64,
    actor: Option<ObjectId>,
    slot: u8,
    gain: f32,
    pitch: f32,
    keep: bool,
    priority: f32,
}
impl Event {
    fn hear_from020(&mut self, listener: Listener020) {
        let Some(spatial) = self.spatial020 else { return };
        let (gain, pan) = spatial.at(listener, self.actor);
        self.gain = gain.min(1.0);
        self.pan = pan;
        self.priority = priority020(gain, self.speech, self.max_priority020
            || (self.actor.is_some() && self.actor == listener.local_pawn));
    }
}

fn priority020(gain: f32, speech: bool, foreground: bool) -> f32 {
    gain + if speech && gain > 0.1 { 1.0 } else { 0.0 }
         + if foreground { 2.0 } else { 0.0 }
}

static FIRST_PCM: AtomicBool = AtomicBool::new(false);
struct Track68 {
    owner: ObjectId,
    handle: i32,
    file: String,
    radius: f32,
    volume: f32,
    legacy: bool,
    marching_group: bool,
}

fn track_end020(store: &p2_vm::ObjectStore, track: &Track68) -> Option<&'static str> {
    let owner = track.owner;
    if store.is_deleted(owner) {
        return Some("owner-deleted");
    }
    if !track.marching_group {
        return None;
    }
    if store.int_of(owner, "MusicHandle") == 0 {
        return Some("script-ended");
    }
    // The info can outlive its members. Use their live links and marching
    // state, since the original PawnList remains populated after dispersal.
    let active = store.objects_of(owner, "PawnList").flatten().any(|pawn| {
        !store.is_deleted(pawn)
            && store.int_of(pawn, p2_vm::Prop::Health) > 0
            && !matches!(store.get(pawn, "bMarching"), Some(p2_vm::Value::Bool(false)))
            && store.object_of(pawn, p2_vm::Prop::Controller).is_some_and(|controller| {
                !store.is_deleted(controller) && store.object_of(controller, "MyProtestInfo") == Some(owner)
            })
    });
    (!active).then_some("group-inactive")
}

static TRACK68: Mutex<Vec<Track68>> = Mutex::new(Vec::new());

const MAX_RADIUS_MULTIPLIER0111: f32 = 100.0;

fn distance_gain0111(distance: f32, radius: f32) -> f32 {
    if radius > 0.0 && distance < radius * MAX_RADIUS_MULTIPLIER0111 {
        radius / (radius + 0.9 * (distance - radius).max(0.0))
    } else {
        0.0
    }
}

fn music_gain0111(volume: f32, distance: f32, radius: f32, legacy: bool) -> f32 {
    let distance_gain = distance_gain0111(distance, radius);
    if distance_gain == 0.0 { return 0.0; }
    // Both 5100 stream modes use GAudioMaxRadiusMultiplier. Legacy fades
    // from unity; the newer mode fades from the adjusted volume.
    let past = (distance - radius).max(0.0) / ((MAX_RADIUS_MULTIPLIER0111 - 1.0) * radius);
    let fade = if legacy { 1.0 } else { volume };
    volume * distance_gain * (fade - past).clamp(0.0, 1.0)
}

fn strongest_track0111<T>(tracks: impl Iterator<Item=(T, f32, bool)>) -> Option<(T, f32)> {
    tracks.filter(|(_, gain, _)| *gain >= 0.01)
        .max_by(|a, b| (a.2 && a.1 >= 0.025).cmp(&(b.2 && b.1 >= 0.025))
            .then_with(|| a.1.total_cmp(&b.1)))
        .map(|(track, gain, _)| (track, gain))
}
static STREAM68:Mutex<Option<(String,i32)>>=Mutex::new(None);
fn song68(file:&str)->Option<String>{
    let file=file.trim();
    if file.len()>100 || file.is_empty() || file.contains("..") || !file.bytes().all(|b|b.is_ascii_alphanumeric()||b" -_().".contains(&b)){return None}
    Some(if file.to_ascii_lowercase().ends_with(".ogg"){file.to_owned()}else{format!("{file}.ogg")})
}
struct Queue {
    environment513: Option<(u64,f32,f32)>,
    clear: bool,
    kill_matinee96: bool,
    cut_vince415: bool,
    listener020: Option<Listener020>,
    chant415: Option<(f32, f32)>,
    events: Vec<Event>,
}
static QUEUE: Mutex<Queue> = Mutex::new(Queue {
    environment513: None,
    clear: false,
    kill_matinee96: false,
    cut_vince415: false,
    listener020: None,
    chant415: None,
    events: Vec::new(),
});

pub fn reset() {
    let catalog = CONTROL.lock().unwrap().catalog.clone();
    if let Some(catalog) = catalog { catalog.clear_headers82(); }
    TRACK68.lock().unwrap().clear();
    *STREAM68.lock().unwrap()=None;
    PAPER_IN_MOVIE34.store(false, Ordering::Relaxed);
    {
        let mut c = CONTROL.lock().unwrap();
        c.mark68=false;
        c.writing71.clear();
        c.map_pending415.clear();
        c.map_play415 = Some(Vec::new());
        c.music = Some(false);
        c.news = None;
        c.pen = false;
        c.cue = Some(Cue::Stop);
    }
    let mut q = QUEUE.lock().unwrap();
    q.events.clear();
    q.environment513=None;
    q.clear = true;
    q.kill_matinee96 = false;
    q.chant415 = None;
    q.cut_vince415 = false;
    q.listener020 = None;
    CINEMATIC020.store(false, Ordering::Relaxed);
}

// The port displays the newspaper at full size immediately. Resolve the
// retail NewsScreen.DoneSpinning2 cue before the VM screen shuts down.
pub(super) fn news34(vm: &mut super::GameVm) {
    let key = (|| {
        let info = vm.store.object_of(vm.level()?, "Game")?;
        let class = vm.store.object(info).class?;
        let f = vm.find_object_function(info, "GetDudeNewsComment").ok()??;
        let super::Value::Object(Some(sound)) = vm.call(&f, Some(info), class, []).ok()?? else {
            return None;
        };
        let path = &vm.store.object(sound).path;
        #[cfg(not(target_os = "vita"))]
        println!("Newspaper 34: {path}");
        Some(codec::key(path))
    })();
    CONTROL.lock().unwrap().news = key;
}

pub fn drain(
    vm: &mut super::GameVm,
    pawn: ObjectId,
    intro: bool,
    initial: bool,
    camera: Option<ObjectId>,
    chant: Option<(f32, f32)>, view: super::Camera, cinematic: bool, emit68: &mut Option<Vec<ObjectId>>,
) {
    // AmbientSound is a looping actor property, not a PlaySound command.
    // The fly-through listener is the Matinee camera, not the hidden player.
    static TICK513:std::sync::atomic::AtomicU32=std::sync::atomic::AtomicU32::new(0);
    let tick68=TICK513.fetch_add(1,Ordering::Relaxed);
    let was_cinematic = CINEMATIC020.swap(cinematic, Ordering::Relaxed);
    let camera_changed = cinematic != was_cinematic;
    let sample513 = camera_changed || tick68 % (if intro { 6 } else { 12 }) == 0;
    // Reuse the rendered view. At the two scene boundaries it can still
    // describe the previous mode, so read the freshly positioned actor.
    let boundary_actor = if cinematic && camera_changed {
        vm.scene76.and_then(|scene| vm.store.object_of(scene, p2_vm::Prop::Viewer)).or(camera)
    } else if camera_changed && view.external {
        Some(pawn)
    } else {
        None
    };
    let (position, yaw) = boundary_actor.map_or((view.position.into(), view.yaw), |actor| {
        let mut position = vm.store.location(actor);
        if !cinematic {
            position.z += vm.store.float_of(actor, "EyeHeight");
        }
        let facing = if cinematic { actor } else { vm.player().unwrap_or(actor) };
        let yaw = (vm.store.rotation(facing).yaw as i16) as f32 * (std::f32::consts::TAU / 65536.0);
        (position, yaw)
    });
    let listener = Listener020 {
        position,
        yaw,
        local_pawn: (!cinematic).then_some(pawn),
        cinematic,
    };
    let mut ambience=None;
    let mut changed68=false;
    let mut current = TRACK68.lock().unwrap();
    for command in vm.take_commands(|c|matches!(c,HostCommand::Music(_))).collect::<Vec<_>>(){
        use p2_vm::MusicCommand;
        let HostCommand::Music(command)=command else{continue};
        match command{
            MusicCommand::Play { handle, song, actor: Some(owner), radius, volume, legacy, .. } => {
                if let Some(file) = song68(&song) {
                    report_line!("MUSIC68 source={file} radius={radius} handle={handle} legacy={legacy}");
                    current.retain(|track| track.handle != handle);
                    let marching_group = vm.store.is_a(owner, "MarchingInfo");
                    current.push(Track68 { owner, handle, file, radius, volume, legacy, marching_group });
                    changed68 = true;
                }
            }
            MusicCommand::Stop { handle, .. } => {
                current.retain(|track| {
                    if track.handle != handle { return true; }
                    if track.marching_group {
                        report_line!("MUSIC020 stop handle={handle} reason=script-stop");
                    }
                    false
                });
                changed68 = true;
            }
            MusicCommand::StopAll { .. } => {
                current.clear();
                changed68 = true;
            }
            _ => {}
        }
    }
    current.retain(|track| {
        let Some(reason) = track_end020(&vm.store, track) else { return true };
        if track.marching_group {
            report_line!("MUSIC020 stop handle={} reason={}", track.handle, reason);
        }
        changed68 = true;
        false
    });
    if sample513 || changed68 {
        let ear = listener.position;
        let room = vm.zone_at(ear).filter(|&zone| Some(zone) != vm.level()
            && !vm.store.flag_of(zone, "bTerrainZone"));
        if changed68 {
            report_line!("MUSIC020 tick={tick68} remaining={}",current.len());
        }
        let strongest = strongest_track0111(current.iter().map(|track| {
            let source = vm.store.location(track.owner);
            let distance = (source - ear).size();
            let mut radius = track.radius;
            if !track.legacy && distance_gain0111(distance, radius) >= 0.01
                && vm.sound_blocked(ear, source, p2_vm::ESoundOcclusion::of(vm, Some(track.owner)))
            {
                radius *= 0.35;
            }
            let gain = music_gain0111(track.volume, distance, radius, track.legacy);
            // Only one Vorbis stream is decoded on Vita. Prefer an audible
            // source in the listener's room over music bleeding from elsewhere.
            let local = gain >= 0.025 && room.is_some_and(|zone| vm.zone_at(source) == Some(zone))
                && !vm.sound_blocked(ear, source, p2_vm::ESoundOcclusion::Bsp);
            (track, gain, local)
        }));
        *STREAM68.lock().unwrap() = strongest.map(|(track, gain)| {
            let level = (100.0 * gain) as i32;
            (track.file.clone(), level)
        });
    }
    drop(current);
    if sample513{
        let pos = listener.position;
        let (sin, cos) = listener.yaw.sin_cos();
        let mut best=0.005f32;
        if tick68%120==0 || emit68.is_none(){
            *emit68=Some(vm.actors().filter(|&id|!vm.store.is_deleted(id)
                &&(vm.store.object_of(id,p2_vm::Prop::AmbientSound).is_some()||vm.store.is_a(id,"ProtestorInfo"))).collect());
        }
        for &id in emit68.iter().flatten(){
            let Some(sound)=vm.store.object_of(id,p2_vm::Prop::AmbientSound) else{continue};
            if vm.store.is_deleted(id){continue}
            // This loop is already mixed with the dedicated RWS channel.
            if vm.store.object(sound).path.eq_ignore_ascii_case(CHANT415){continue}
            let delta=vm.store.location(id)-pos;
            let radius=vm.store.float_of(id,p2_vm::Prop::SoundRadius);
            let dist=delta.size();
            if !(radius>0. && dist<radius*MAX_RADIUS_MULTIPLIER0111){continue}
            let volume=(vm.store.float_of(id,p2_vm::Prop::SoundVolume)/255.).clamp(0.,1.);
            let path=&vm.store.object(sound).path;
            let fountain=path.as_bytes().windows(8).any(|p|p.eq_ignore_ascii_case(b"fountain"));
            let gain=if fountain{
                // A continuous point source, with a smooth tail out to 4 radii.
                // Keep enough headroom in the effects mix for nearby speech.
                fountain_gain76(volume,dist,radius)
            }else{volume * distance_gain0111(dist, radius)};
            if gain<=best{continue}
            let mode = p2_vm::ESoundOcclusion::of(vm, Some(id));
            let gain = if !fountain && vm.sound_blocked(pos, vm.store.location(id), mode) {
                volume * distance_gain0111(dist, radius * 0.35)
            } else { gain };
            if gain <= best { continue; }
            let [x,y,_]:[f32;3]=delta.into();
            let path=&vm.store.object(sound).path;
            let key=codec::key(path);
            if !CONTROL.lock().unwrap().catalog.as_ref().is_some_and(|c|c.lookup(key,false).is_some()){continue}
            best=gain;
            ambience=Some((key,gain,((y*cos-x*sin)/dist.max(64.)).clamp(-1.,1.)*0.8));
            #[cfg(not(target_os="vita"))]println!("SOUND513 listener {path} gain={gain}");
        }
    }
    #[cfg(target_os="vita")]
    if vm.scene76.is_some() || tick68 % 60==0 {
        let v=CUT_MIX96.swap(0,std::sync::atomic::Ordering::Acquire);
        if v>0 {report_line!("MIX96 frame={tick68} stopped={}",v-1);}
    }
    let events: Vec<_> = vm
        .take_commands(|c| matches!(c, HostCommand::Sound(_) | HostCommand::KillMatineeSounds))
        .collect();
    let mut q = QUEUE.lock().unwrap();
    if camera.is_some() {
        q.events.retain(|e| !e.vince415);
        q.cut_vince415 = true;
    }
    if cinematic || camera_changed {
        q.listener020 = Some(listener);
    }
    q.chant415 = chant;
    if sample513 {q.environment513=ambience;}
    if !intro && events.is_empty() && !cinematic && !camera_changed && chant.is_none() {
        return;
    }
    for cmd in events {
        if matches!(cmd, HostCommand::KillMatineeSounds) {
            // Kill buffered Matinee sources at the ordered script boundary.
            // Sound commands after this point belong to the remaining actions.
            q.events.retain(|event| !event.matinee);
            q.kill_matinee96 = true;
            #[cfg(target_os="vita")]
            report_line!("CUT96 flush frame={tick68}");
            continue;
        }
        let HostCommand::Sound(s) = cmd else { continue };
        // The native intro map already plays this cue when it becomes visible.
        if intro && s.sound.eq_ignore_ascii_case("MiscSounds.Map.MapUncrumple") {
            continue;
        }
        // Inventory recreation calls equip/eject effects for every spawned pawn.
        if initial
            && [
                "WeaponSounds.weapon_select",
                "WeaponSounds.shotgun_cock",
                "WeaponSounds.pistol_reload",
                "WeaponSounds.machinegun_reload",
            ]
            .iter()
            .any(|n| s.sound.eq_ignore_ascii_case(n))
        {
            continue;
        }
        let package = s.sound.split('.').next().unwrap_or_default();
        let vince415 = package.eq_ignore_ascii_case("VinceDialog")
            || package.eq_ignore_ascii_case("VinceDialog2");
        if camera.is_some() && vince415 {
            continue;
        }
        let key = codec::key(&s.sound);
        // Keep the existing opening cue treatment for the map and narration.
        let movie_fx = intro && (monday_effect48(key)||trailer33(key)||is_dialog48(&s.sound));
        let speech = is_dialog48(&s.sound) || (intro && monday_line32(key));
        let arcade = s.sound.get(..7).is_some_and(|s| s.eq_ignore_ascii_case("arcade."));
        let radio68 = s.sound.split('.').next().unwrap_or_default()
            .as_bytes().windows(5).any(|s|s.eq_ignore_ascii_case(b"radio"))
            ||s.sound.as_bytes().windows(11).any(|s|s.eq_ignore_ascii_case(b"policeradio"))
            ||s.sound.as_bytes().windows(9).any(|s|s.eq_ignore_ascii_case(b"cop_radio"));
        let volume = s.volume * if radio68 { 0.25 } else { 1.0 }
                              * if arcade { 0.5 } else { 1.0 };
        let spatial = if !movie_fx && s.attenuate {
            s.location.or_else(|| s.actor.map(|id| vm.store.location(id))).map(|position| {
                let mut radius = s.radius.max(1.0);
                let mut voice_radius = if speech && !radio68 { radius.max(320.0) } else { radius };
                let max_distance = if radio68 { radius * 2.0 }
                    else if arcade { radius * 4.0 } else { f32::INFINITY };
                if s.actor.is_some_and(|id| vm.store.is_a(id, "SoundThing"))
                    && vm.sound_blocked(listener.position, position, s.occlusion)
                {
                    radius *= 0.35;
                    voice_radius *= 0.35;
                }
                Spatial020 { position, radius, voice_radius, max_distance, volume }
            })
        } else {
            None
        };
        let (gain, pan) = spatial.map_or((volume, 0.0), |source| source.at(listener, s.actor));
        if !(gain > 0.005 && s.pitch.is_finite()) {
            continue;
        }
        let priority = priority020(gain, speech, s.max_priority
            || (s.actor.is_some() && s.actor == listener.local_pawn));
        let event = Event {
            matinee: s.matinee,
            vince415,
            spatial020: spatial,
            max_priority020: s.max_priority,
            speech,
            pan,
            key,
            actor: s.actor,
            slot: s.slot,
            gain: gain.min(1.0),
            pitch: s.pitch.clamp(0.25, 4.0),
            keep: s.no_override,
            priority,
        };
        #[cfg(not(target_os = "vita"))]
        println!(
            "Sound event {} gain={gain:.2} pitch={:.3}",
            s.sound, event.pitch
        );
        if q.events.len() < 48 {
            q.events.push(event)
        } else if let Some(low) = q
            .events
            .iter_mut()
            .min_by(|a, b| a.priority.total_cmp(&b.priority))
        {
            if event.priority > low.priority {
                *low = event;
            }
        }
    }
    drop(q);
    #[cfg(not(target_os = "vita"))]
    if let Some(m) = HOST.lock().unwrap().as_mut() {
        let mut pcm = [0; 512];
        m.render(&mut pcm);
        println!(
            "Audio mixer {} voices, peak {}",
            m.voices.len(),
            pcm.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0)
        );
    }
}

struct Voice {
    other: Bank,
    event: Event,
    entry: Entry,
    decoder: Pcm,
    cursor: u32,
    phase: f32,
    last: i32,
    block: Box<[u8; 4096]>,
}
impl Voice {
    fn mix(
        &mut self,
        paths: &[std::path::PathBuf],streams:&mut original::Streams519,
        epoch: u32,
        out: &mut [i32],
        channels: Channels48,
    ) -> bool {
        let gain = self.event.gain
            * if self.event.speech {
                channels.voices
            } else {
                channels.effects
            };
        let left = gain * (1. - self.event.pan.max(0.));
        let right = gain * (1. + self.event.pan.min(0.));
        for y in out.chunks_exact_mut(2) {
            while self.phase >= 1.0 {
                if self.cursor >= self.entry.samples {
                    return false;
                }
                let Some(value) = self.decoder.sample(
                    &paths[self.other as usize],streams,self.other,
                    self.entry,
                    self.cursor,
                    &mut self.block[..],
                    epoch,
                ) else {
                    return false;
                };
                self.last = value;
                self.cursor += 1;
                self.phase -= 1.0;
            }
            y[0] += (self.last as f32 * left) as i32;
            y[1] += (self.last as f32 * right) as i32;
            self.phase += self.event.pitch;
        }
        true
    }
}
// Original scene voices keep their trigger order even when localized lines
// outlast their English cues. Effects remain on their independent slots.
fn monday_line32(key: u64) -> bool {
    const KEYS: [u64; 20] = [
        codec::key("Movies.Movie_Trailer3_DudeGetsUp"),
        codec::key("Movies.Movie_Trailer4_DudeHot"),
        codec::key("Movies.Movie_Trailer5_WifeRelocate"),
        codec::key("Movies.Movie_Trailer6_DudeCrack"),
        codec::key("Movies.Movie_Trailer7_DudeWhyAC"),
        codec::key("Movies.Movie_Trailer9_DudeBroken"),
        codec::key("Movies.Movie_Trailer11_DudeStubToe"),
        codec::key("Movies.Movie_Trailer12_WifeErrands"),
        codec::key("Movies.Movie_Trailer13_DudeJesusWoman"),
        codec::key("Movies.Movie_Trailer15_DudeMilk"),
        codec::key("Movies.Movie_Trailer16_WifeOnList"),
        codec::key("Movies.Movie_Trailer17_DudeOnList"),
        codec::key("Movies.Movie_Trailer18_DudeCoat"),
        codec::key("Movies.Movie_Trailer19_DudeStepsOut"),
        codec::key("Movies.Movie_Trailer21_DudeStupidDog"),
        codec::key("Movies.Movie_Trailer22_WifeDog"),
        codec::key("Movies.Movie_Trailer23_DudeCrap"),
        codec::key("Movies.Movie_Trailer24_WifeDontForget"),
        codec::key("Movies.Movie_Trailer25_DudeWhatever"),
        codec::key("Movies.Movie_Trailer29_DudeMap"),
    ];
    KEYS.contains(&key)
}
fn trailer33(key: u64) -> bool {
    monday_line32(key)
        || monday_effect48(key)
        || ["WMaleDialog.wm_awghelpme", "WMaleDialog.wm_shutupmoron"]
            .iter()
            .any(|name| codec::key(name) == key)
}
fn monday_effect48(key: u64) -> bool {
    const KEYS: [u64; 9] = [
        codec::key("Movies.Movie_Trailer1_Alarm"),
        codec::key("Movies.Movie_Trailer2_AlarmSmashed"),
        codec::key("Movies.Movie_Trailer8_ACSwitch"),
        codec::key("Movies.Movie_Trailer10_ACShot"),
        codec::key("Movies.Movie_Trailer14_Fridge"),
        codec::key("Movies.Movie_Trailer20_DogPissing"),
        codec::key("Movies.Movie_Trailer26_GetInCar"),
        codec::key("Movies.Movie_Trailer27_TryToStartCar"),
        codec::key("Movies.Movie_Trailer28_GetOutOfCar"),
    ];
    KEYS.contains(&key)
}
// The PC scripts test the names of the source UAX packages before building
// their dialogue lists. Only advertise indexed UAX files.
pub(super) fn packed_size40(path: &str) -> Option<i32> {
    let (parent, name) = path.rsplit_once('/')?;
    if !parent.eq_ignore_ascii_case("../sounds") {
        return None;
    }
    let guard = CONTROL.lock().ok()?;
    guard
        .catalog
        .as_ref()?
        .sizes
        .iter()
        .find(|(filename, _)| filename.eq_ignore_ascii_case(name))
        .map(|(_, size)| *size)
}

struct Mixer {
    streams519: original::Streams519,
    epoch: u32,
    music: Option<MapMusic34>,
    root68:std::path::PathBuf,active68:String,local68:Option<MapMusic34>,
    is_menu: bool,
    ambient: Option<Voice>,
    theme414: i32,
    tracks414: [Option<MapMusic34>; 2],
    opening: std::collections::VecDeque<Voice>,
    catalog: Catalog,
    voices: Vec<Voice>,
    narration: Option<Voice>,
    comment415: std::collections::VecDeque<Voice>,
    chant415: Option<Voice>,
    pen: Option<Voice>,
    incoming: Vec<Event>,
}
impl Mixer {
    fn restore42(&mut self) {
        self.streams519.clear();
        self.catalog.clear_headers82();
        self.epoch = self.epoch.wrapping_add(1);
        let failed = self
            .music
            .as_mut()
            .is_some_and(|m| m.playing && m.reopen42().is_err());
        RESUME_FAILURES42.store(failed as u32, Ordering::Release);
    }
    fn load(game: &Path, pl: bool, previous: Option<Catalog>, menu:bool) -> Option<Self> {
        let catalog = Catalog::load(game, pl, previous, menu)?;
        Some(Self {
            epoch: 0,streams519: Default::default(),
            is_menu: false,
            ambient: None,
            music: MapMusic34::open(game),
            root68:game.to_owned(),active68:String::new(),local68:None,
            theme414: -1,
            tracks414: [None, None],
            catalog,
            opening: std::collections::VecDeque::with_capacity(4),
            voices: Vec::with_capacity(8),
            narration: None,
            comment415: std::collections::VecDeque::with_capacity(2),
            chant415: None,
            pen: None,
            incoming: Vec::with_capacity(48),
        })
    }
    fn select_theme414(&mut self, theme: i32) {
        if theme == self.theme414 {
            return;
        }
        self.ambient = None;
        if self.theme414 > 0 {
            if let Some(m) = &mut self.music {
                m.reset();
            }
            self.tracks414[(self.theme414 - 1) as usize] = self.music.take();
        }
        if theme > 0 {
            self.music = self.tracks414[(theme - 1) as usize].take();
            if let Some(track) = &mut self.music {
                track.playing = true;
                track.reset();
                // Also refresh descriptors that were inactive during suspend.
                if track.reopen42().is_err() {
                    track.retry48 = 22;
                }
            }
        }
        self.theme414 = theme;
    }
    fn render(&mut self, pcm: &mut [i16]) {
        if self.is_menu {
            let theme = MENU_THEME414.load(Ordering::Acquire);
            if theme < 0 {
                pcm.fill(0);
                return;
            }
            self.select_theme414(theme);
        }

        if REOPEN42.swap(false, Ordering::AcqRel) {
            self.restore42();
        }
        let (english, paused, volume, reverse, cue, pen, music, channels, comment415) = {
            let mut c = CONTROL.lock().unwrap();
            (
                c.english,
                c.paused,
                c.volume,
                c.reverse,
                c.cue.take(),
                if std::mem::take(&mut c.pen){
                    Some(c.writing71.pop_front().unwrap_or_else(||(codec::key("MiscSounds.Map.checkmark"),0.2)))
                }else{None},
                c.music.take(),
                c.channels,
                c.map_play415.take(),
            )
        };
        if !self.is_menu
            && let (Some(m), Some(on)) = (&mut self.music, music)
        {
            m.playing = on;
            m.reset();
        }
        let speech415 = |entry: Entry, other: Bank| Voice {
            event: Event {
                matinee: false,
                vince415: false,
                spatial020: None,
                max_priority020: false,
                speech: true,
                key: entry.key,
                actor: None,
                slot: 0,
                gain: 1.,
                pitch: 1.,
                keep: false,
                priority: 0.,
                pan: 0.,
            },
            other,
            entry,
            decoder: Pcm::default(),
            cursor: 0,
            phase: 1.,
            last: 0,
            block: Box::new([0; 4096]),
        };
        if let Some(lines) = comment415 {
            self.comment415.clear();
            self.comment415.extend(lines.into_iter().map(|(entry, bank)| speech415(entry, bank)));
        }
        match cue {
            Some(Cue::Play(entry, other, speech)) => {
                self.narration = Some(Voice {
                    event: Event {
                        matinee: false,
                        vince415: false,
                        spatial020: None,
                        max_priority020: false,
                        speech,
                        key: entry.key,
                        actor: None,
                        slot: 0,
                        gain: 1.,
                        pitch: 1.,
                        keep: false,
                        priority: 0.,
                        pan: 0.,
                    },
                    other,
                    entry,
                    decoder: Pcm::default(),
                    cursor: 0,
                    phase: 1.,
                    last: 0,
                    block: Box::new([0; 4096]),
                });
            }
            Some(Cue::Stop) => {
                self.narration = None;
                self.pen = None;
            }
            None => (),
        }
        if self.is_menu
            && self.theme414 == 0
            && self.ambient.is_none()
            && let Some((entry, other)) =
                self.catalog.lookup(codec::key("AmbientSounds.71"), english)
        {
            self.ambient = Some(Voice {
                event: Event {
                    matinee: false,
                    vince415: false,
                    spatial020: None,
                    max_priority020: false,
                    speech: false,
                    key: entry.key,
                    actor: None,
                    slot: 0,
                    gain: 0.36,
                    pitch: 1.,
                    keep: false,
                    priority: 0.,
                    pan: 0.,
                },
                other,
                entry,
                decoder: Pcm::default(),
                cursor: 0,
                phase: 1.,
                last: 0,
                block: Box::new([0; 4096]),
            });
        }
        if let Some((key71,volume71))=pen
            && let Some((entry,other))=self.catalog.lookup(key71,english)
                .or_else(||self.catalog.lookup(codec::key("MiscSounds.Map.checkmark"),english))
        {
            self.pen = Some(Voice {
                event: Event {
                    matinee: false,
                    vince415: false,
                    spatial020: None,
                    max_priority020: false,
                    speech: false,
                    key: entry.key,
                    actor: None,
                    slot: 0,
                    gain: volume71,
                    pitch: 1.,
                    keep: false,
                    priority: 0.,
                    pan: 0.,
                },
                other,
                entry,
                decoder: Pcm::default(),
                cursor: 0,
                phase: 1.,
                last: 0,
                block: Box::new([0; 4096]),
            });
        }
        if !paused {
            let mut q = QUEUE.lock().unwrap();
            if !self.is_menu {
                if let Some((key,gain,pan))=q.environment513{
                    if self.ambient.as_ref().is_none_or(|v|v.entry.key!=key){
                        self.ambient=self.catalog.lookup(key,english).map(|(e,b)|speech415(e,b));
                    }
                    if let Some(v)=self.ambient.as_mut(){
                        v.event.speech=false;v.event.gain=gain;v.event.pan=pan;
                    }
                }else{self.ambient=None}
            }
            if q.cut_vince415 {
                self.voices.retain(|v| !v.event.vince415);
                q.cut_vince415 = false;
            }
            if let Some((gain, pan)) = q.chant415 {
                if self.chant415.is_none()
                    && let Some((e, b)) = self.catalog.lookup(codec::key(CHANT415), english)
                {
                    self.chant415 = Some(speech415(e, b));
                    #[cfg(not(target_os = "vita"))]
                    println!("RWS chant start samples={} gain={gain:.2}", e.samples);
                }
                if let Some(v) = &mut self.chant415 {
                    v.event.gain = gain;
                    v.event.pan = pan;
                }
            } else {
                self.chant415 = None;
            }
            if std::mem::take(&mut q.kill_matinee96) {
                #[cfg(target_os="vita")]
                {
                    let stopped=self.opening.iter().chain(self.voices.iter()).filter(|v| v.event.matinee).count();
                    CUT_MIX96.store(stopped+1,std::sync::atomic::Ordering::Release);
                }
                self.opening.retain(|voice| !voice.event.matinee);
                self.voices.retain(|voice| !voice.event.matinee);
            }
            if q.clear {
                self.voices.clear();
                self.opening.clear();
                q.clear = false;
            }
            if let Some(listener) = q.listener020.take() {
                for event in q.events.iter_mut()
                    .chain(self.voices.iter_mut().map(|voice| &mut voice.event))
                {
                    event.hear_from020(listener);
                }
            }
            std::mem::swap(&mut q.events, &mut self.incoming);
        }
        for event in self.incoming.drain(..) {
            let Some((entry, other)) = self.catalog.lookup(event.key, english) else {
                #[cfg(not(target_os = "vita"))]
                println!("Missing sound hash {:016x}", event.key);
                continue;
            };
            if monday_line32(event.key) {
                if self.opening.len() < 4 {
                    self.opening.push_back(Voice {
                        event: Event {
                            speech: true,
                            pan: 0.,
                            gain: 1.,
                            ..event
                        },
                        entry,
                        other,
                        decoder: Pcm::default(),
                        cursor: 0,
                        phase: 1.,
                        last: 0,
                        block: Box::new([0; 4096]),
                    });
                }
                continue;
            }
            if event.slot != 0 && event.actor.is_some() {
                if let Some(at) = self
                    .voices
                    .iter()
                    .position(|v| v.event.actor == event.actor && v.event.slot == event.slot)
                {
                    if event.keep {
                        continue;
                    }
                    self.voices.swap_remove(at);
                }
            }
            if self.voices.len() >= 8 {
                let (at, low) = self
                    .voices
                    .iter()
                    .enumerate()
                    .min_by(|(_, a), (_, b)| a.event.priority.total_cmp(&b.event.priority))
                    .unwrap();
                if low.event.priority > event.priority {
                    continue;
                }
                self.voices.swap_remove(at);
            }
            self.voices.push(Voice {
                event,
                entry,
                other,
                decoder: Pcm::default(),
                cursor: 0,
                phase: 1.0,
                last: 0,
                block: Box::new([0; 4096]),
            });
        }
        // Stereo interleaved, with map narration independent of world pause.
        let mut block = [0i32; 1024];

        for chunk in pcm.chunks_mut(1024) {
            let mix = &mut block[..chunk.len()];
            mix.fill(0);
            let mut render = |v: &mut Voice| v.mix(&self.catalog.paths, &mut self.streams519, self.epoch, mix, channels);
            if !paused {
                self.voices.retain_mut(&mut render);
                if self.chant415.as_mut().is_some_and(|v| !render(v)) {
                    self.chant415 = None;
                }
                if self.opening.front_mut().is_some_and(|v| {
                    let live = render(v);
                    if v.entry.samples == 128827
                        && v.cursor >= 83800
                        && v.entry.key == codec::key("Movies.Movie_Trailer29_DudeMap")
                    {
                        PAPER_IN_MOVIE34.store(true, Ordering::Relaxed);
                    }
                    !live
                }) {
                    self.opening.pop_front();
                }
            }
            if self.comment415.front_mut().is_some_and(|v| !render(v)) {
                self.comment415.pop_front();
            }
            if (self.is_menu || !paused) && self.ambient.as_mut().is_some_and(|v| !render(v)) {
                self.ambient = None;
            }
            if self.pen.as_mut().is_some_and(|v| !render(v)) {
                self.pen = None;
            }
            if self.narration.as_mut().is_some_and(|v| !render(v)) {
                self.narration = None;
            }
            if !self.is_menu&&!paused{
                let (next,level)={
                    let t=STREAM68.lock().unwrap();
                    match t.as_ref(){
                        Some((name,v))=>(if *name!=self.active68{Some(name.clone())}else{None},*v),
                        None=>(if self.active68.is_empty(){None}else{Some(String::new())},0)
                    }
                };
                if let Some(name)=next{
                    self.local68=if name.is_empty(){None}else{MapMusic34::track414(&self.root68,&format!("Music/{name}"))};
                    if let Some(track)=&mut self.local68{track.playing=true;}
                    report_line!("MUSIC020 mix file={} open={} level={level}", name, self.local68.is_some());
                    self.active68=name;
                }
                if level>0&&let Some(m)=&mut self.local68{
                    if m.retry48>0{m.retry48-=1;}
                    else if m.mix(mix,channels.music*level.clamp(0,100)/100).is_err(){m.reset();m.retry48=44;}
                }
            }
            if let Some(m) = &mut self.music
                && m.playing
            {
                // Storage may return after the audio port. Preserve playback intent
                // and the last fully mixed sample while the medium is unavailable.
                if m.retry48 > 0 {
                    m.retry48 -= 1;
                    if m.retry48 == 0 && m.reopen42().is_err() {
                        m.retry48 = 44;
                    }
                } else if m.mix(mix, channels.music).is_err() {
                    m.retry48 = 22;
                }
            }
            for (dest, src) in chunk.chunks_exact_mut(2).zip(mix.chunks_exact(2)) {
                for ch in 0..2 {
                    dest[ch] =
                        (src[ch ^ usize::from(reverse)] * volume / 100).clamp(-32768, 32767) as i16;
                }
            }
            if !FIRST_PCM.load(Ordering::Relaxed)
                && chunk.iter().any(|&v| v != 0)
                && !FIRST_PCM.swap(true, Ordering::Relaxed)
            {
                report_line!(
                    "SOUND513 menu={} PCM peak={}",self.is_menu,
                    chunk.iter().map(|x| x.unsigned_abs()).max().unwrap_or(0)
                );
            }
        }
    }
}

#[cfg(target_os = "vita")]
unsafe extern "C" {
    fn p2_audio_start(
        ctx: *mut std::ffi::c_void,
        callback: unsafe extern "C" fn(*mut std::ffi::c_void, *mut i16, u32),
    ) -> i32;
    fn p2_audio_stop() -> i32;

}
#[cfg(target_os = "vita")]
unsafe extern "C" fn fill(ctx: *mut std::ffi::c_void, out: *mut i16, n: u32) {
    unsafe {
        (&mut *ctx.cast::<Mixer>()).render(std::slice::from_raw_parts_mut(out, n as usize));
    }
}
#[cfg(not(target_os = "vita"))]
static HOST: Mutex<Option<Mixer>> = Mutex::new(None);
pub struct Audio {
    #[cfg(target_os = "vita")]
    ctx: *mut std::ffi::c_void,
}
impl Drop for Audio {
    fn drop(&mut self) {
        audio_map_stop27();
        #[cfg(target_os = "vita")]
        unsafe {
            if p2_audio_stop() == 0 {
                drop(Box::from_raw(self.ctx.cast::<Mixer>()));
            }
        }
        #[cfg(not(target_os = "vita"))]
        {
            HOST.lock().unwrap().take();
        }
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn menu_sfx41(confirm: i32) {
    let name = if confirm == 0 {
        c"MiscSounds.Menu.MenuHighlight"
    } else {
        c"MiscSounds.Menu.MenuClick"
    };
    unsafe {
        audio_map27(name.as_ptr());
    }
}
pub fn open(game: &Path, pl: bool) -> Option<Audio> {
    open41(game, pl, false)
}
pub fn open41(game: &Path, pl: bool, menu: bool) -> Option<Audio> {
    // Do not keep stale timing metadata across restarts. A failed output
    // device must not disable script timing if the indices are still intact.
    let previous = CONTROL
        .lock()
        .unwrap()
        .catalog
        .take()
        .filter(|c| c.handoff49)
        .map(std::sync::Arc::unwrap_or_clone);
    let Some(mut m) = Mixer::load(game, pl, previous, menu) else {
        report_line!("Audio 5.0 UAX index unavailable");
        return None;
    };
    FIRST_PCM.store(false,Ordering::Relaxed);
    m.is_menu = menu;
    if menu {
        audio_theme414(-1);
        m.music = None;
        m.tracks414 = [
            "Music/uncledave_heavymetal.ogg",
            "Paradise Lost/Music/HeadAboveTheWater.ogg",
        ]
        .map(|name| MapMusic34::track414(game, name));
    }
    m.catalog.handoff49 = false;
    let catalog = std::sync::Arc::new(m.catalog.clone());
    let count = catalog.len();
    CONTROL.lock().unwrap().catalog = Some(catalog.clone());
    #[cfg(target_os = "vita")]
    let ctx = unsafe {
        let ptr = Box::into_raw(Box::new(m));
        let code = p2_audio_start(ptr.cast(), fill);
        if code < 0 {
            drop(Box::from_raw(ptr));
            report_line!("Audio disabled ({code})");
            return None;
        }
        ptr.cast()
    };
    #[cfg(not(target_os = "vita"))]
    {
        *HOST.lock().unwrap() = Some(m);
    }
    report_line!(
        "Audio 5.0 direct UAX={} sounds={count} root={:?}",
        catalog.paths.len(),
        catalog.root
    );
    Some(Audio {
        #[cfg(target_os = "vita")]
        ctx,
    })
}
pub(super) fn bank_duration(path: &str) -> Option<f32> {
    let (catalog, english) = {
        let c = CONTROL.lock().ok()?;
        (c.catalog.clone()?, c.english)
    };
    let (entry, _) = catalog.lookup(codec::key(path), english)?;
    (entry.samples > 0).then_some(entry.samples as f32 / 22050.0)
}



pub(super) fn resume68(vm: &mut super::GameVm) {
    if !TRACK68.lock().unwrap().is_empty() { return; }
    let Some(info) = vm.level().and_then(|level| vm.store.object_of(level, "Game")) else { return };
    let Some(class) = vm.store.object(info).class else { return };
    if let Ok(Some(restore)) = vm.find_object_function(info, "RestoreMusicAfterAudioReboot") {
        if let Err(error) = vm.call(&restore, Some(info), class, []) {
            report_line!("MUSIC68: unable to restore local tracks: {error}");
        }
    }
}

fn fountain_gain76(volume:f32,dist:f32,radius:f32)->f32{
    if !(dist>=0. && radius>0. && dist<4.*radius) {return 0.}
    let d=dist/radius;
    let tail=(1.-0.0625*d*d).max(0.);
    volume*0.52*tail*tail/(1.+0.9*d*d)
}

#[cfg(target_os="vita")]
static CUT_MIX96: std::sync::atomic::AtomicUsize=std::sync::atomic::AtomicUsize::new(0);
