#[path = "audio-codec-2.1.rs"]
mod codec;
use p2_vm::{HostCommand, ObjectId};
use std::{
    fs::File,
    io::{Read, Seek, SeekFrom},
    path::Path,
    sync::Mutex,
};

#[derive(Clone, Copy)]
struct Entry {
    key: u64,
    offset: u32,
    samples: u32,
}
#[derive(Clone, Copy, PartialEq)]
enum Bank { Main, Alternate, ParadiseLost, Russian, RussianPL, Embedded414 }

// The audio thread owns the file cursors. The UI shares only immutable
// indices and commands, never a VM or a pointer to a playing voice.
use std::sync::Arc;
// The menu can hand off its immutable tables once. Never retain a file cursor.
#[derive(Clone, Default)]
struct Index {
    rows: Arc<Vec<Entry>>,
    source: std::path::PathBuf,
    modified: Option<std::time::SystemTime>,
    index_at: u32,
}
impl std::ops::Deref for Index {
    type Target = [Entry];
    fn deref(&self) -> &[Entry] { self.rows.as_slice() }
}
#[derive(Clone, Default)]
struct Catalog {
    handoff49: bool,
    main: Index,
    other: Index, dlc: Index, sizes: Vec<(String, i32)>,
    base: i32,
    alt: i32,
    ru42: Index,
    pl_ru42: Index,
    embedded414: Index,
}
fn find42(index:&Index,key:u64)->Option<Entry>{
    index.binary_search_by_key(&key,|e|e.key).ok().map(|i|index[i])
}
impl Catalog {
    fn lookup(&self, key: u64, english: bool) -> Option<(Entry, Bank)> {
        let find = |index: &[Entry]| index.binary_search_by_key(&key, |e| e.key).ok().map(|i| index[i]);
        // Use the supplied translation without mutating the retail packages or
        // language selector. Only substitute this verified foreign pain bark
        // when the same speaker's Russian "I'm hit" clip is available.
        if !english {
            if key == codec::key("MMaleDialog.mm_damage_higadov1")
                && let Some(e)=find42(&self.ru42,codec::key("MMaleDialog.mm_damage_imhitv1")) {
                return Some((e,Bank::Russian));
            }
            if let Some(e)=find(&self.pl_ru42){return Some((e,Bank::RussianPL));}
            if let Some(e)=find(&self.ru42){return Some((e,Bank::Russian));}
        }
        if self.alt == if english {2} else {1}
            && let Some(e) = find(&self.other) { return Some((e, Bank::Alternate)); }
        find(&self.main).map(|e| (e, Bank::Main))
            .or_else(|| find(&self.other).map(|e| (e, Bank::Alternate)))
            .or_else(|| find(&self.dlc).map(|e| (e, Bank::ParadiseLost)))
            .or_else(|| find(&self.embedded414).map(|e| (e, Bank::Embedded414)))
    }
}
use std::sync::atomic::{AtomicBool, Ordering};
static PAPER_IN_MOVIE34:AtomicBool=AtomicBool::new(false);
static REOPEN42:AtomicBool=AtomicBool::new(false);
static RESUME_FAILURES42:std::sync::atomic::AtomicU32=std::sync::atomic::AtomicU32::new(0);
#[unsafe(no_mangle)]
pub extern "C" fn audio_reopen42(){ REOPEN42.store(true,Ordering::Release); }
#[unsafe(no_mangle)]
pub extern "C" fn audio_reopen_failures42()->u32{RESUME_FAILURES42.load(Ordering::Acquire)}

// Stream the user's own map_muzak.ogg converted by mapmusic-3.4.exe.
// Keep a small read-ahead buffer on the audio thread, no full-track allocation.
struct MapMusic34 {
    file: std::io::BufReader<File>,
    source: std::path::PathBuf,
    samples: u32,
    left: u32,
    playing: bool,
    retry48:u8,
}
// -1 gates the entire menu mixer, including any queued voices during boot.
static MENU_THEME414:std::sync::atomic::AtomicI32=std::sync::atomic::AtomicI32::new(-1);
#[unsafe(no_mangle)]
pub extern "C" fn audio_theme414(theme:i32){
    MENU_THEME414.store(theme.clamp(-1,2),Ordering::Release);
}
impl MapMusic34 {
    fn open(game:&Path)->Option<Self>{
        Self::track414(game,"mapmusic34.bin")
    }
    fn track414(game:&Path,name:&str)->Option<Self>{
        let mut f=File::open(game.join(name)).ok()?;
        let mut h=[0u8;16];f.read_exact(&mut h).ok()?;
        let n=u32::from_le_bytes(h[8..12].try_into().ok()?);
        if &h[..8]!=b"P2MUS340" || h[12..]!=22050u32.to_le_bytes() || !(22050..=22050*600).contains(&n)
            || f.metadata().ok()?.len()!=16+n as u64*2 {return None;}
        Some(Self {file:std::io::BufReader::with_capacity(16384,f),source:game.join(name),samples:n,left:0,playing:false,retry48:0})
    }
    fn reopen42(&mut self)->std::io::Result<()>{
        let mut f=File::open(&self.source)?;
        if f.metadata()?.len()!=16+self.samples as u64*2 {
            return Err(std::io::ErrorKind::InvalidData.into());
        }
        f.seek(SeekFrom::Start(16+2*u64::from(self.samples-self.left)))?;
        self.file=std::io::BufReader::with_capacity(16384,f);
        self.retry48=0;
        Ok(())
    }
    fn mix(&mut self,out:&mut [i32],music_level:i32)->std::io::Result<()>{
        if !self.playing{return Ok(())}
        let mut buf=[0u8;1024];let mut at=0;
        while at<out.len(){
            if self.left==0{self.file.seek(SeekFrom::Start(16))?;self.left=self.samples;}
            let n=((out.len()-at)/2).min(self.left as usize).min(buf.len()/2);
            if n==0{break;}
            self.file.read_exact(&mut buf[..2*n])?;
            for s in buf[..2*n].chunks_exact(2){
                let v=i16::from_le_bytes([s[0],s[1]]) as i32*68*music_level/10000;
                out[at]+=v;out[at+1]+=v;at+=2;
            }
            self.left-=n as u32;
        }
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_music34(on:i32){CONTROL.lock().unwrap().music=Some(on!=0);}
#[unsafe(no_mangle)]
pub extern "C" fn audio_paper34(){
    let mut c=CONTROL.lock().unwrap();
    let pending=c.news.take();
    if let Some((entry,other))=pending.and_then(|k|c.catalog.as_ref()?.lookup(k,c.english)) {
        c.cue=Some(Cue::Play(entry,other,true));
    }
}

enum Cue { Play(Entry,Bank,bool), Stop }
#[derive(Clone, Copy)]
struct Channels48 {
    voices: f32,
    effects: f32,
    music: i32,
}
struct Control {
    catalog: Option<Catalog>,
    english: bool,
    paused: bool,
    volume: i32,
    channels: Channels48,
    reverse: bool,
    cue: Option<Cue>,
    map_pending415: Option<(Entry,Bank)>,
    map_play415: Option<Cue>,
    pen: bool,
    news: Option<u64>,
    music: Option<bool>,
}
static CONTROL: Mutex<Control> = Mutex::new(Control {
    channels: Channels48 { voices:1., effects:1., music:100 },
    map_pending415:None,map_play415:None,catalog: None, english: false, paused: false, volume: 100, reverse: false, cue: None, pen:false, news:None, music:None,
});

#[unsafe(no_mangle)]
pub extern "C" fn audio_probe27() {
    #[cfg(target_os = "vita")]
    if CONTROL.lock().unwrap().catalog.is_none(){probe(super::vita_console::game341());}
}
fn probe(game: &Path) {
    let catalog = Mixer::load(game,false,None).map(|mut m| { m.catalog.handoff49=true; m.catalog });
    CONTROL.lock().unwrap().catalog = catalog;
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_languages27() -> i32 {
    CONTROL.lock().unwrap().catalog.as_ref().map_or(0, |c| c.base | c.alt | i32::from(!c.ru42.is_empty()))
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_language27(english: i32) {
    CONTROL.lock().unwrap().english = english != 0;
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_channels48(voices:i32,effects:i32,music:i32) {
    CONTROL.lock().unwrap().channels=Channels48 {
        voices:voices.clamp(0,100) as f32 / 100.,
        effects:effects.clamp(0,100) as f32 / 100.,
        music:music.clamp(0,100),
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
    let mut c=CONTROL.lock().unwrap();
    c.cue=Some(Cue::Stop); c.pen=false;
}
#[unsafe(no_mangle)]
pub extern "C" fn audio_check33() {
    CONTROL.lock().unwrap().pen=true;
}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn audio_map27(path: *const std::ffi::c_char) -> u32 {
    if path.is_null() { return 0; }
    let Ok(path) = (unsafe {std::ffi::CStr::from_ptr(path)}).to_str() else { return 0; };
    // Steam's English Movie_Trailer29 includes paper after the spoken line.
    // Suppress a second rustle only if that part was actually rendered.
    if path.eq_ignore_ascii_case("MiscSounds.Map.MapUncrumple") && PAPER_IN_MOVIE34.swap(false,Ordering::Relaxed){return 0;}
    let mut c = CONTROL.lock().unwrap();
    let Some((e,other)) = c.catalog.as_ref().and_then(|cat| cat.lookup(codec::key(path),c.english))
        else { return 0; };
    c.cue = Some(Cue::Play(e,other,is_dialog48(path)));
    (u64::from(e.samples)*1000).div_ceil(22050) as u32
}

fn is_dialog48(path:&str)->bool {
    let package=path.split('.').next().unwrap_or_default();
    package.as_bytes().windows(6).any(|s|s.eq_ignore_ascii_case(b"dialog"))
}
pub(super) fn map_line48(path:&str) {
    let mut c=CONTROL.lock().unwrap();
    let Some((entry,bank))=c.catalog.as_ref().and_then(|cat|cat.lookup(codec::key(path),c.english)) else {
        #[cfg(not(target_os="vita"))]
        println!("Missing map commentary {path}");
        return;
    };
    #[cfg(not(target_os="vita"))]
    println!("Map commentary {path} samples={}",entry.samples);
    c.map_pending415=Some((entry,bank));
    #[cfg(not(target_os="vita"))]
    {drop(c);audio_map_begin415();}
}
// Completion lines belong to the errand, not the paper or menu button.
// Start after reading the map. Closing it must not truncate the sentence.
#[unsafe(no_mangle)]
pub extern "C" fn audio_map_begin415(){
    let mut c=CONTROL.lock().unwrap();
    if let Some((e,b))=c.map_pending415.take(){c.map_play415=Some(Cue::Play(e,b,true));}
}
pub(super) const CHANT415:&str="Protestors.wm_protest_rws1";
struct Event {
    vince415:bool,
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
struct Queue {
    clear: bool,
    skip_movie: bool,
    cut_vince415: bool,
    chant415: Option<(f32,f32)>,
    events: Vec<Event>,
}
static QUEUE: Mutex<Queue> = Mutex::new(Queue {
    clear: false, skip_movie:false, cut_vince415:false,chant415:None,
    events: Vec::new(),
});

pub fn reset() {
    PAPER_IN_MOVIE34.store(false,Ordering::Relaxed);
    {let mut c=CONTROL.lock().unwrap();c.map_pending415=None;c.map_play415=Some(Cue::Stop);c.music=Some(false);c.news=None;c.pen=false;c.cue=Some(Cue::Stop);}
    let mut q = QUEUE.lock().unwrap();
    q.events.clear();
    q.clear = true; q.chant415=None; q.cut_vince415=false;
}

// A consumed Matinee skip jumps to the final sub-action of the outgoing
// scene. Its sounds are not the first line of the incoming shot.
pub(super) fn skip_movie33(vm:&mut super::GameVm) {
    let _=vm.take_commands(|c|matches!(c,HostCommand::Sound(s) if trailer33(codec::key(&s.sound)))).count();
    let mut q=QUEUE.lock().unwrap();
    q.events.retain(|e| !trailer33(e.key)); q.skip_movie=true;
}

// The port displays the newspaper at full size immediately. Resolve the
// retail NewsScreen.DoneSpinning2 cue before the VM screen shuts down.
pub(super) fn news34(vm:&mut super::GameVm){
    let key=(|| {
        let info=vm.store.object_of(vm.level()?,"Game")?;
        let class=vm.store.object(info).class?;
        let f=vm.find_object_function(info,"GetDudeNewsComment").ok()??;
        let super::Value::Object(Some(sound))=vm.call(&f,Some(info),class,[]).ok()?? else{return None};
        let path=&vm.store.object(sound).path;
        #[cfg(not(target_os="vita"))]
        println!("Newspaper 34: {path}");
        Some(codec::key(path))
    })();
    CONTROL.lock().unwrap().news=key;
}

pub fn drain(vm: &mut super::GameVm, pawn: ObjectId, intro:bool, initial:bool, camera:Option<ObjectId>, chant:Option<(f32,f32)>) {
    let events: Vec<_> = vm
        .take_commands(|c| matches!(c, HostCommand::Sound(_)))
        .collect();
    let mut q = QUEUE.lock().unwrap();
    if camera.is_some(){
        q.events.retain(|e|!e.vince415);
        q.cut_vince415=true;
    }
    q.chant415=chant;
    if events.is_empty() && camera.is_none() && chant.is_none() {
        return;
    }
    let listener = vm.store.location(camera.unwrap_or(pawn));
    let yaw=(vm.store.rotation(camera.unwrap_or(pawn)).yaw as i16) as f32 * (std::f32::consts::TAU/65536.);
    let (sin,cos)=yaw.sin_cos();
    for cmd in events {
        let HostCommand::Sound(s) = cmd else { continue };
        // The native intro map already plays this cue when it becomes visible.
        if intro && s.sound.eq_ignore_ascii_case("MiscSounds.Map.MapUncrumple"){continue;}
        // Inventory recreation calls equip/eject effects for every spawned pawn.
        if initial && ["WeaponSounds.weapon_select","WeaponSounds.shotgun_ejectshell","WeaponSounds.shotgun_cock","WeaponSounds.pistol_reload","WeaponSounds.machinegun_reload"].iter().any(|n|s.sound.eq_ignore_ascii_case(n)){continue;}
        let package=s.sound.split('.').next().unwrap_or_default();
        let vince415=package.eq_ignore_ascii_case("VinceDialog")||package.eq_ignore_ascii_case("VinceDialog2");
        if camera.is_some() && vince415 {continue}
        let mut gain = s.volume;
        let key = codec::key(&s.sound);
        // Intro Matinee uses the off-screen pawn as a sound emitter. Its
        // coordinates do not represent the cinematic listener. Only these
        // nine scripted effects bypass pawn distance and stereo panning.
        let movie_fx = intro && monday_effect48(key);
        let speech = is_dialog48(&s.sound) || (intro && monday_line32(key));
        let arcade = s.sound.get(..7).is_some_and(|s|s.eq_ignore_ascii_case("arcade."));
        let mut pan=0.;
        if !movie_fx && s.attenuate && s.actor != Some(pawn) {
            if let Some(pos) = s
                .location
                .or_else(|| s.actor.map(|id| vm.store.location(id)))
            {
                let delta = pos - listener;
                let dist = delta.size();
                let [x,y,_]:[f32;3]=delta.into();
                pan=((y*cos-x*sin)/dist.max(64.)).clamp(-1.,1.)*0.8;
                // A small retail radius (20 for the trailer dialogue) can bury speech under ambient effects on mono speakers.
                let radius = if speech && dist <= 2000.0 {
                    s.radius.max(320.0)
                } else {
                    s.radius.max(1.0)
                };
                if dist > 100.0 * radius || (arcade && dist > radius * 4.) {
                    continue;
                }
                gain *= radius / (radius + 0.9 * (dist - radius).max(0.0));
            }
        }
        if arcade { gain *= 0.5; }
        if !(gain > 0.005 && s.pitch.is_finite()) {
            continue;
        }
        let priority = gain
            + if speech && gain > 0.1 { 1.0 } else { 0.0 }
            + if s.max_priority || s.actor == Some(pawn) {
                2.0
            } else {
                0.0
            };
        let event = Event { vince415,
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
        println!("Sound event {} gain={gain:.2} pitch={:.3}", s.sound,event.pitch);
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

// The split install is byte-for-byte identical to the single cache. Keep at most
// two recent parts open, so simultaneous voices do not consume 20 descriptors.
const PART_SIZE: u64 = 8 * 1024 * 1024;
const PARTS: usize = 20;
const LAST_SIZE: u64 = 6_421_991;
enum Cache {
    Single(File,std::path::PathBuf),
    Split {
        root: std::path::PathBuf,
        recent: Vec<(usize, File)>,
    },
}
impl Cache {
    fn open(game: &Path) -> Option<(Self, u64)> {
        match File::open(game.join("audio21.bin")) {
            Ok(mut file) => {
                let size = file.seek(SeekFrom::End(0)).ok()?;
                return Some((Self::Single(file,game.join("audio21.bin")), size));
            }
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(_) => return None,
        }
        for i in 0..PARTS {
            let expected = if i + 1 == PARTS { LAST_SIZE } else { PART_SIZE };
            let mut f = File::open(game.join(format!("a21_{i:02}.bin"))).ok()?;
            if f.seek(SeekFrom::End(0)).ok()? != expected {
                return None;
            }
        }
        Some((
            Self::Split {
                root: game.to_owned(),
                recent: Vec::with_capacity(2),
            },
            (PARTS as u64 - 1) * PART_SIZE + LAST_SIZE,
        ))
    }
    fn reopen42(&mut self)->std::io::Result<()>{
        match self {
            Self::Single(f,path)=>{*f=File::open(path)?;}
            Self::Split{recent,..}=>recent.clear()
        }
        Ok(())
    }
    fn read_at(&mut self, mut pos: u64, mut out: &mut [u8]) -> std::io::Result<()> {
        match self {
            Self::Single(f,path) => {
                if f.seek(SeekFrom::Start(pos)).and_then(|_|f.read_exact(out)).is_ok(){return Ok(());}
                let mut next=File::open(path)?;
                next.seek(SeekFrom::Start(pos))?;
                next.read_exact(out)?;
                *f=next;
                Ok(())
            }
            Self::Split { root, recent } => {
                while !out.is_empty() {
                    let part = (pos / PART_SIZE) as usize;
                    if part >= PARTS {
                        return Err(std::io::ErrorKind::UnexpectedEof.into());
                    }
                    let offset = pos % PART_SIZE;
                    let len = out.len().min((PART_SIZE - offset) as usize);
                    if let Some(at) = recent.iter().position(|(id, _)| *id == part) {
                        recent.swap(0, at);
                    } else {
                        if recent.len() == 2 {
                            recent.pop();
                        }
                        let file = File::open(root.join(format!("a21_{part:02}.bin")))?;
                        recent.insert(0, (part, file));
                    }
                    let f = &mut recent[0].1;
                    if f.seek(SeekFrom::Start(offset)).and_then(|_|f.read_exact(&mut out[..len])).is_err(){
                        let mut fresh=File::open(root.join(format!("a21_{part:02}.bin")))?;
                        fresh.seek(SeekFrom::Start(offset))?;
                        fresh.read_exact(&mut out[..len])?;
                        *f=fresh;
                    }
                    pos += len as u64;
                    out = &mut out[len..];
                }
                Ok(())
            }
        }
    }
}
// Cache only first compressed blocks. Every playing voice retains its
// independent decoder and block, so pressure can discard this storage at once.
const FX_SLOTS49: usize = 12;
#[derive(Default)]
struct Effects49 {
    data: Vec<u8>,
    keys: [Option<(Bank,u32,u32)>; FX_SLOTS49],
    next: usize,
    ticks: u8,
}
fn room49(bytes:u32)->bool {
    #[cfg(target_os="vita")]
    unsafe { preload_room49(bytes)!=0 }
    #[cfg(not(target_os="vita"))]
    { let _=bytes; true }
}
impl Effects49 {
    fn enable(&mut self) {
        let bytes=FX_SLOTS49*4096;
        if room49(bytes as u32) && self.data.try_reserve_exact(bytes).is_ok() {
            self.data.resize(bytes,0);
        }
    }
    fn maintain(&mut self) {
        self.ticks=(self.ticks+1)%64;
        if self.ticks==0 && !self.data.is_empty() && !room49(0) {
            *self=Self::default();
        }
    }
    fn read(&mut self, file:&mut Cache, bank:Bank, offset:u32, dst:&mut [u8])->std::io::Result<()> {
        let key=Some((bank,offset,dst.len() as u32));
        if let Some(i)=self.keys.iter().position(|k|*k==key) {
            dst.copy_from_slice(&self.data[i*4096..i*4096+dst.len()]);
            return Ok(());
        }
        file.read_at(offset.into(),dst)?;
        let start=self.next*4096;
        self.data[start..start+dst.len()].copy_from_slice(dst);
        self.keys[self.next]=key;
        self.next=(self.next+1)%FX_SLOTS49;
        Ok(())
    }
}

struct Voice {
    other: Bank,
    event: Event,
    entry: Entry,
    decoder: codec::Ima,
    cursor: u32,
    phase: f32,
    last: i32,
    block: Box<[u8; 4096]>,
}
impl Voice {
    fn mix(&mut self, file: &mut Cache, fx:&mut Effects49, out: &mut [i32], channels:Channels48) -> bool {
        // The Russian wake-up line lasts 11.59 s. Matinee cues the next
        // line after 8.73 s. Only shorten measured quiet gaps in this take.
        let opening48 = self.entry.samples==255486 && self.entry.key==codec::key("Movies.Movie_Trailer3_DudeGetsUp");
        let gain=self.event.gain*if self.event.speech { channels.voices } else { channels.effects };
        let left=gain*(1.-self.event.pan.max(0.));
        let right=gain*(1.+self.event.pan.min(0.));
        for y in out.chunks_exact_mut(2) {
            while self.phase >= 1.0 {
                if self.cursor >= self.entry.samples {
                    return false;
                }
                let at = self.cursor / 2;
                let local = at as usize % self.block.len();
                if local == 0 && self.cursor % 2 == 0 {
                    let n = self
                        .block
                        .len()
                        .min((self.entry.samples - self.cursor).div_ceil(2) as usize);
                    let result=if at==0 && !self.event.speech && self.entry.samples<=32768 && !fx.data.is_empty() {
                        fx.read(file,self.other,self.entry.offset,&mut self.block[..n])
                    } else {
                        file.read_at((self.entry.offset + at) as u64, &mut self.block[..n])
                    };
                    if result.is_err() {
                        return false;
                    }
                }
                if opening48 {
                    // Verify the matching compressed block before each edit.
                    // Decode through the gap to preserve the IMA predictor.
                    let cut:Option<(u32,usize,u64)>=match self.cursor {
                        0      => Some((5000,3690,0xf819f219b021aab9)),
                        49356  => Some((56489,128,0xdc31ab031a8318a1)),
                        91107  => Some((94828,128,0xad83309009fa3528)),
                        147834 => Some((170400,128,0x218f800805320aab)),
                        192403 => Some((196105,128,0x8bd80ac839b841e9)),
                        210352 => Some((212935,128,0xac822983099909e2)),
                        247004 => Some((255486,128,0x1811aa62e99021bd)),
                        _=>None,
                    };
                    if let Some((end,offset,sign))=cut
                        && self.block[offset..offset+8]==sign.to_le_bytes() {
                        self.phase+=(end-self.cursor) as f32;
                    }
                }
                self.last = self
                    .decoder
                    .decode((self.block[local] >> ((self.cursor % 2) * 4)) & 15);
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
fn monday_line32(key:u64)->bool {
    ["Movies.Movie_Trailer3_DudeGetsUp",
    "Movies.Movie_Trailer4_DudeHot",
    "Movies.Movie_Trailer5_WifeRelocate",
    "Movies.Movie_Trailer6_DudeCrack",
    "Movies.Movie_Trailer7_DudeWhyAC",
    "Movies.Movie_Trailer9_DudeBroken",
    "Movies.Movie_Trailer11_DudeStubToe",
    "Movies.Movie_Trailer12_WifeErrands",
    "Movies.Movie_Trailer13_DudeJesusWoman",
    "Movies.Movie_Trailer15_DudeMilk",
    "Movies.Movie_Trailer16_WifeOnList",
    "Movies.Movie_Trailer17_DudeOnList",
    "Movies.Movie_Trailer18_DudeCoat",
    "Movies.Movie_Trailer19_DudeStepsOut",
    "Movies.Movie_Trailer21_DudeStupidDog",
    "Movies.Movie_Trailer22_WifeDog",
    "Movies.Movie_Trailer23_DudeCrap",
    "Movies.Movie_Trailer24_WifeDontForget",
    "Movies.Movie_Trailer25_DudeWhatever",
    "Movies.Movie_Trailer29_DudeMap"]
        .iter().any(|name|codec::key(name)==key)
}
fn trailer33(key:u64)->bool {
    monday_line32(key) || monday_effect48(key) ||
        ["WMaleDialog.wm_awghelpme","WMaleDialog.wm_shutupmoron"].iter().any(|name|codec::key(name)==key)
}
fn monday_effect48(key:u64)->bool {
    [
    "Movies.Movie_Trailer1_Alarm",
    "Movies.Movie_Trailer2_AlarmSmashed",
    "Movies.Movie_Trailer8_ACSwitch",
    "Movies.Movie_Trailer10_ACShot",
    "Movies.Movie_Trailer14_Fridge",
    "Movies.Movie_Trailer20_DogPissing",
    "Movies.Movie_Trailer26_GetInCar",
    "Movies.Movie_Trailer27_TryToStartCar",
    "Movies.Movie_Trailer28_GetOutOfCar"]
        .iter().any(|name|codec::key(name)==key)
}
// The PC scripts test the names of the source UAX packages before building
// their dialogue lists. Only advertise a file if its converted bank is open.
pub(super) fn packed_size40(path: &str) -> Option<i32> {
    let (parent, name) = path.rsplit_once('/')?;
    if !parent.eq_ignore_ascii_case("../sounds") { return None; }
    let guard = CONTROL.lock().ok()?;
    guard.catalog.as_ref()?.sizes.iter()
        .find(|(filename,_)| filename.eq_ignore_ascii_case(name)).map(|(_,size)| *size)
}

fn dlc_sizes40(game:&Path, bank_size:u64) -> Option<Vec<(String, i32)>> {
    let path=game.join("PL/sounds40.tsv");
    if std::fs::metadata(&path).ok()?.len() > 32768 { return None; }
    let text=std::fs::read_to_string(path).ok()?;
    let mut lines=text.lines();
    if lines.next()?.parse::<u64>().ok()? != bank_size { return None; }
    let mut result=Vec::new();
    for row in lines {
        let (file,n)=row.split_once('\t')?;
        let size=n.parse::<i32>().ok()?;
        if size<=0 || file.len()>128 || !file.to_ascii_lowercase().ends_with(".uax") || file.contains(['/', '\\']) || result.len()>=256 {return None;}
        result.push((file.to_owned(),size));
    }
    Some(result)
}

struct Mixer {
    fx: Effects49,
    music:Option<MapMusic34>,
    is_menu:bool,ambient:Option<Voice>,
    theme414:i32,tracks414:[Option<MapMusic34>;2],
    opening: std::collections::VecDeque<Voice>,
    file: Cache,
    alt: Option<Cache>, dlc_file: Option<Cache>,
    ru_file42: Option<Cache>, pl_file42: Option<Cache>,
    embedded_file414: Option<Cache>,
    catalog: Catalog,
    voices: Vec<Voice>,
    narration: Option<Voice>,
    comment415: Option<Voice>,
    chant415: Option<Voice>,
    pen: Option<Voice>,
    incoming: Vec<Event>,
}
impl Mixer {
    fn lang_bank42(folder:&Path, previous:Option<Index>)->Option<(Cache, Index)> {
        let path=folder.join("voices42.bin");
        let f=File::open(&path).ok()?;
        let n=f.metadata().ok()?.len();
        Self::bank(Cache::Single(f,path),n,previous)
    }
    fn restore42(&mut self) {
        self.fx.keys.fill(None);
        // Only this mixer thread owns these file handles.
        let mut failures=0;
        for bank in [Some(&mut self.file),self.alt.as_mut(),self.dlc_file.as_mut(),self.ru_file42.as_mut(),self.pl_file42.as_mut(),self.embedded_file414.as_mut()].into_iter().flatten(){
            if bank.reopen42().is_err(){failures+=1;}
        }
        if let Some(m)=&mut self.music && m.reopen42().is_err(){failures+=1;}
        RESUME_FAILURES42.store(failures,Ordering::Release);
    }
    fn load(game: &Path, pl: bool, previous:Option<Catalog>) -> Option<Self> {
        let (old_main, old_alt, old_ru) = match previous {
            Some(c) => (Some(c.main), Some(c.other), Some(c.ru42)),
            None => (None,None,None),
        };
        let (file, size) = Cache::open(game)?;
        let (file, main) = Self::bank(file, size, old_main)?;
        let config = std::fs::read_to_string(game.join("audio27.cfg")).unwrap_or_default();
        let (base, mut alt) = match config.trim() {
            "P2LANG27 RU EN" => (1, 2),
            "P2LANG27 EN RU" => (2, 1),
            "P2LANG27 RU -" => (1, 0),
            "P2LANG27 EN -" => (2, 0),
            _ => (0, 0),
        };
        let extra = (alt != 0).then(|| {
            let mut f = File::open(game.join("audio27alt.bin")).ok()?;
            let n = f.seek(SeekFrom::End(0)).ok()?;
            Self::bank(Cache::Single(f,game.join("audio27alt.bin")), n, old_alt)
        }).flatten();
        let (extra, other) = match extra {
            Some((f, index)) => (Some(f), index),
            None => { alt=0; (None, Index::default()) },
        };
        let dlc_bank = pl.then(|| {
            let f = File::open(game.join("PL/audio21.bin")).ok()?;
            let n = f.metadata().ok()?.len();
            let (f, index) = Self::bank(Cache::Single(f,game.join("PL/audio21.bin")), n, None)?;
            Some((f, index, dlc_sizes40(game,n).unwrap_or_default()))
        }).flatten();
        let (dlc_file,dlc,sizes) = match dlc_bank {
            Some((f,index,sizes)) => (Some(f),index,sizes),
            None => (None,Index::default(),Vec::new()),
        };
        let (ru_file42,ru42)=Self::lang_bank42(game,old_ru).map(|(f,i)|(Some(f),i)).unwrap_or_default();
        let (pl_file42,pl_ru42)=pl.then(||Self::lang_bank42(&game.join("PL"),None)).flatten().map(|(f,i)|(Some(f),i)).unwrap_or_default();
        let embedded_path=game.join("inventory414.bin");
        let (embedded_file414,embedded414)=File::open(&embedded_path).ok().and_then(|f|{
            let size=f.metadata().ok()?.len();
            if size>1024*1024{return None}
            Self::bank(Cache::Single(f,embedded_path),size,None)
        }).map(|(f,i)|(Some(f),i)).unwrap_or_default();
        Some(Self { fx:Effects49::default(), is_menu:false,ambient:None,music:MapMusic34::open(game),file, alt: extra, dlc_file,ru_file42,pl_file42,embedded_file414,
            theme414:-1,tracks414:[None,None],
            catalog: Catalog { handoff49:false, main, other, base, alt, dlc, sizes, ru42, pl_ru42,embedded414 },
            opening: std::collections::VecDeque::with_capacity(4), voices: Vec::with_capacity(8), narration: None, comment415:None,chant415:None,pen:None, incoming: Vec::with_capacity(48) })
    }
    fn bank(mut file: Cache, size: u64, previous:Option<Index>) -> Option<(Cache, Index)> {
        let mut b = [0u8; 16];
        file.read_at(0, &mut b).ok()?;
        if &b[..8] != b"P2AU2100" {
            return None;
        }
        let word = |a: &[u8]| u32::from_le_bytes(a.try_into().unwrap());
        let index_at = word(&b[8..12]);
        let count = word(&b[12..]);
        if !(1..=65536).contains(&count) || size != index_at as u64 + 16 * count as u64 {
            return None;
        }

        // Header, length and source must still match. Split indices are in
        // the final part. Some Vita filesystems expose no modification time.
        let (source,modified) = match &file {
            Cache::Single(f,path) => (path.clone(),f.metadata().and_then(|m|m.modified()).ok()),
            Cache::Split{root,..} => {
                let last=root.join(format!("a21_{:02}.bin",PARTS-1));
                let stamp=std::fs::metadata(&last).and_then(|m|m.modified()).ok();
                (last,stamp)
            }
        };
        if let Some(old)=previous && old.source==source && old.modified==modified
            && old.index_at==index_at && old.len()==count as usize {
            return Some((file,old));
        }

        // Bound cold-load scratch space even at the 65,536 entry limit.
        let mut raw = Vec::new();
        let scratch=(count as usize*16).min(65536);
        raw.try_reserve_exact(scratch).ok()?;
        raw.resize(scratch,0);
        let mut index: Vec<Entry> = Vec::new();
        index.try_reserve_exact(count as usize).ok()?;
        while index.len() < count as usize {
            let bytes=raw.len().min((count as usize-index.len())*16);
            file.read_at(index_at as u64 + (index.len()*16) as u64, &mut raw[..bytes]).ok()?;
            for b in raw[..bytes].chunks_exact(16) {
                let e = Entry {
                    key: u64::from_le_bytes(b[0..8].try_into().ok()?),
                    offset: word(&b[8..12]),
                    samples: word(&b[12..]),
                };
                if e.offset < 16
                    || e.samples == 0
                    || e.offset.checked_add(e.samples.div_ceil(2))? > index_at
                    || index.last().is_some_and(|p| p.key >= e.key)
                {
                    return None;
                }
                index.push(e);
            }
        }
        Some((file, Index { rows:Arc::new(index),source,modified,index_at }))
    }
    fn select_theme414(&mut self,theme:i32){
        if theme==self.theme414{return;}
        self.ambient=None;
        if self.theme414>0{
            self.tracks414[(self.theme414-1) as usize]=self.music.take();
        }
        if theme>0 {
            self.music=self.tracks414[(theme-1) as usize].take();
            if let Some(track)=&mut self.music{
                track.playing=true;track.left=0;
                // Also refresh descriptors that were inactive during suspend.
                if track.reopen42().is_err(){track.retry48=22;}
            }
        }
        self.theme414=theme;
    }
    fn render(&mut self, pcm: &mut [i16]) {
        if self.is_menu {
            let theme=MENU_THEME414.load(Ordering::Acquire);
            if theme<0{pcm.fill(0);return;}
            self.select_theme414(theme);
        }
        self.fx.maintain();
        if REOPEN42.swap(false,Ordering::AcqRel){self.restore42();}
        let (english, paused, volume, reverse, cue, pen, music, channels,comment415) = {
            let mut c = CONTROL.lock().unwrap();
            (c.english, c.paused, c.volume, c.reverse, c.cue.take(),std::mem::take(&mut c.pen),c.music.take(),c.channels,c.map_play415.take())
        };
        if !self.is_menu && let (Some(m),Some(on))=(&mut self.music,music){m.playing=on;m.left=0;}
        let speech415=|entry:Entry,other:Bank|Voice{
            event:Event{vince415:false,speech:true,key:entry.key,actor:None,slot:0,gain:1.,pitch:1.,keep:false,priority:0.,pan:0.},
            other,entry,decoder:codec::Ima::default(),cursor:0,phase:1.,last:0,block:Box::new([0;4096]),
        };
        match comment415{
            Some(Cue::Play(e,b,_))=>self.comment415=Some(speech415(e,b)),
            Some(Cue::Stop)=>self.comment415=None,
            None=>()
        }
        match cue {
            Some(Cue::Play(entry,other,speech)) => {
                self.narration=Some(Voice {
                    event: Event {vince415:false,speech,key:entry.key,actor:None,slot:0,gain:1.,pitch:1.,keep:false,priority:0.,pan:0.},
                    other, entry, decoder:codec::Ima::default(),cursor:0,phase:1.,last:0,block:Box::new([0;4096]),
                });
            },
            Some(Cue::Stop) => { self.narration=None; self.pen=None; },
            None => (),
        }
        if self.is_menu && self.theme414==0 && self.ambient.is_none() &&
            let Some((entry,other))=self.catalog.lookup(codec::key("AmbientSounds.71"),english) {
            self.ambient=Some(Voice{
                event:Event{vince415:false,speech:false,key:entry.key,actor:None,slot:0,gain:0.36,pitch:1.,keep:false,priority:0.,pan:0.},
                other,entry,decoder:codec::Ima::default(),cursor:0,phase:1.,last:0,block:Box::new([0;4096]),
            });
        }
        if pen && let Some((entry,other))=self.catalog.lookup(codec::key("MiscSounds.Map.checkmark"),english) {
            self.pen=Some(Voice {
                event:Event {vince415:false,speech:false,key:entry.key,actor:None,slot:0,gain:0.2,pitch:1.,keep:false,priority:0.,pan:0.},
                other,entry,decoder:codec::Ima::default(),cursor:0,phase:1.,last:0,block:Box::new([0;4096]),
            });
        }
        if !paused {
            let mut q = QUEUE.lock().unwrap();
            if q.cut_vince415 {
                self.voices.retain(|v|!v.event.vince415);
                q.cut_vince415=false;
            }
            if let Some((gain,pan))=q.chant415 {
                if self.chant415.is_none() && let Some((e,b))=self.catalog.lookup(codec::key(CHANT415),english){
                    self.chant415=Some(speech415(e,b));
                    #[cfg(not(target_os="vita"))]
                    println!("RWS chant start samples={} gain={gain:.2}",e.samples);
                }
                if let Some(v)=&mut self.chant415 {v.event.gain=gain;v.event.pan=pan;}
            }else{self.chant415=None;}
            if q.skip_movie {
                self.opening.clear();
                self.voices.retain(|v| !trailer33(v.entry.key));
                q.skip_movie=false;
            }
            if q.clear {
                self.voices.clear();
                self.opening.clear();
                q.clear = false;
            }
            std::mem::swap(&mut q.events, &mut self.incoming);
        }
        for event in self.incoming.drain(..) {
            let Some((entry,other)) = self.catalog.lookup(event.key,english) else {
                #[cfg(not(target_os = "vita"))]
                println!("Missing sound hash {:016x}", event.key);
                continue;
            };
            if monday_line32(event.key) {
                if self.opening.len()<4 {
                    self.opening.push_back(Voice {
                        event:Event { speech:true, pan:0., gain:1., ..event },entry,other,
                        decoder:codec::Ima::default(),cursor:0,phase:1.,last:0,
                        block:Box::new([0;4096]),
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
                entry, other,
                decoder: codec::Ima::default(),
                cursor: 0,
                phase: 1.0,
                last: 0,
                block: Box::new([0; 4096]),
            });
        }
        // Stereo interleaved, with map narration independent of world pause.
        let mut block = [0i32; 1024];
        for chunk in pcm.chunks_mut(1024) {
            let mix=&mut block[..chunk.len()];
            mix.fill(0);
            let main=&mut self.file;
            let alt=&mut self.alt;
            let dlc=&mut self.dlc_file;
            let ru42=&mut self.ru_file42;
            let pl42=&mut self.pl_file42;
            let embedded=&mut self.embedded_file414;
            let fx=&mut self.fx;
            let mut render = |v:&mut Voice| {
                match v.other {
                    Bank::Russian => ru42.as_mut().is_some_and(|f| v.mix(f,fx,mix,channels)),
                    Bank::RussianPL => pl42.as_mut().is_some_and(|f| v.mix(f,fx,mix,channels)),
                    Bank::Embedded414 => embedded.as_mut().is_some_and(|f| v.mix(f,fx,mix,channels)),
                    Bank::Main => v.mix(main,fx,mix,channels),
                    Bank::Alternate => alt.as_mut().is_some_and(|f| v.mix(f,fx,mix,channels)),
                    Bank::ParadiseLost => dlc.as_mut().is_some_and(|f| v.mix(f,fx,mix,channels)),
                }
            };
            if !paused {
                self.voices.retain_mut(&mut render);
                if self.chant415.as_mut().is_some_and(|v|!render(v)){self.chant415=None;}
                if self.opening.front_mut().is_some_and(|v| {
                    let live=render(v);
                    if v.entry.samples==128827 && v.cursor>=83800 && v.entry.key==codec::key("Movies.Movie_Trailer29_DudeMap"){
                        PAPER_IN_MOVIE34.store(true,Ordering::Relaxed);
                    }
                    !live
                }) {
                    self.opening.pop_front();
                }
            }
            if self.comment415.as_mut().is_some_and(|v|!render(v)){self.comment415=None;}
            if self.ambient.as_mut().is_some_and(|v| !render(v)){self.ambient=None;}
            if self.pen.as_mut().is_some_and(|v| !render(v)) { self.pen=None; }
            if self.narration.as_mut().is_some_and(|v| !render(v)) { self.narration=None; }
            if let Some(m)=&mut self.music && m.playing {
                // Storage may return after the audio port. Preserve playback intent
                // and the last fully mixed sample while the medium is unavailable.
                if m.retry48>0 {
                    m.retry48-=1;
                    if m.retry48==0 && m.reopen42().is_err(){m.retry48=44;}
                } else if m.mix(mix,channels.music).is_err(){m.retry48=22;}
            }
            for (dest,src) in chunk.chunks_exact_mut(2).zip(mix.chunks_exact(2)) {
                for ch in 0..2 {
                    dest[ch]=(src[ch ^ usize::from(reverse)]*volume/100).clamp(-32768,32767) as i16;
                }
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
    fn preload_room49(bytes:u32) -> i32;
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
pub extern "C" fn menu_sfx41(confirm:i32){
    let name=if confirm==0{c"MiscSounds.Menu.MenuHighlight"}else{c"MiscSounds.Menu.MenuClick"};
    unsafe{audio_map27(name.as_ptr());}
}
pub(super) fn bank_duration(path: &str) -> Option<f32> {
    let c = CONTROL.lock().ok()?;
    let (entry, _) = c.catalog.as_ref()?.lookup(codec::key(path), c.english)?;
    (entry.samples > 0).then_some(entry.samples as f32 / 22050.0)
}

pub fn open(game: &Path, pl: bool) -> Option<Audio> {open41(game,pl,false)}
pub fn open41(game:&Path,pl:bool,menu:bool)->Option<Audio>{
    // Do not keep stale timing metadata across restarts. A failed output
    // device must not disable script timing if the indices are still intact.
    let previous=CONTROL.lock().unwrap().catalog.take().filter(|c|c.handoff49);
    let Some(mut m) = Mixer::load(game, pl, previous) else {
        report_line!("Audio cache missing or invalid");
        return None;
    };
    m.is_menu=menu;
    if menu{
        audio_theme414(-1);
        m.music=None;
        m.tracks414=["menu-aw414.pcm","menu-pl414.pcm"].map(|name|MapMusic34::track414(game,name));
    }
    m.catalog.handoff49=menu;
    m.fx.enable();
    let count = m.catalog.main.len();
    report_line!("Translation 4.2 base={} PL={}",m.catalog.ru42.len(),m.catalog.pl_ru42.len());
    let catalog = m.catalog.clone();
    if pl {report_line!("PL40 audio entries={} packages={}",catalog.dlc.len(),catalog.sizes.len());}
    CONTROL.lock().unwrap().catalog=Some(catalog.clone());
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
    report_line!("Audio: {count} base, {} alternate",catalog.other.len());
    Some(Audio {
        #[cfg(target_os = "vita")]
        ctx,
    })
}


