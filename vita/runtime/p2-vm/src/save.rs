use rustc_hash::{FxHashMap, FxHashSet};
use serde::{Deserialize, Serialize};

use crate::object::Stamp;
use crate::ai_move::LatentMove;
use crate::memory::{self, Mem, Shape};
use crate::states::ObjectState;
use crate::{ClassId, Error, HostCommand, Kind, LoaderRef, NameId, ObjectId, Prop, Value, Vm};
use p2_script::flags::CPF_TRANSIENT;

const MAGIC: &[u8; 8] = b"P2RSAVE\0";
const VERSION: u32 = 3;
const TRANSIENT: &str = "Transient.";

pub fn save_file_name(slot: i32) -> String {
    format!("Save{slot}.usa")
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("not a save game")]
    BadMagic,
    #[error("save game version {0} (this build reads {VERSION})")]
    Version(u32),
    #[error("save game data is not valid: {0}")]
    Data(#[from] postcard::Error),
}

/// `map` stays the first field: [`save_map`] reads only it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SaveGame {
    pub map: String,
    pub options: Vec<String>,
    names: Vec<String>,
    externals: Vec<(String, String)>,
    objects: Vec<SavedObject>,
}

/// Object words in `mem` hold 0 for `None`, saved objects from 1, then externals; name words index the names.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct SavedObject {
    path: String,
    class: String,
    mem: Mem,
    state: Option<SavedState>,
    probes_disabled: u64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct SavedState {
    state: (String, u32),
    name: u32,
    code_state: (String, u32),
    code: Option<u32>,
    sleep: f32,
    finish_anim: Option<(u32, i32)>,
    finish_interpolation: u32,
    latent_move: Option<LatentMove>,
}

pub fn save_map(data: &[u8]) -> Result<String, SaveError> {
    Ok(postcard::take_from_bytes::<String>(body(data)?)?.0)
}

fn body(data: &[u8]) -> Result<&[u8], SaveError> {
    let rest = data.strip_prefix(MAGIC).ok_or(SaveError::BadMagic)?;
    let (version, body) = rest.split_first_chunk::<4>().ok_or(SaveError::BadMagic)?;
    match u32::from_le_bytes(*version) {
        VERSION => Ok(body),
        other => Err(SaveError::Version(other)),
    }
}

impl SaveGame {
    // Same version and body as encode(), without a multi-MiB growing Vec.
    pub fn encode_to41(&self, mut out: impl std::io::Write) -> std::io::Result<()> {
        out.write_all(MAGIC)?;
        out.write_all(&VERSION.to_le_bytes())?;
        postcard::to_io(self, &mut out).map_err(std::io::Error::other)?;
        out.flush()
    }

    pub fn encode(&self) -> Result<Vec<u8>, SaveError> {
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&VERSION.to_le_bytes());
        Ok(postcard::to_extend(self, bytes)?)
    }

    pub fn decode(data: &[u8]) -> Result<Self, SaveError> {
        Ok(postcard::from_bytes(body(data)?)?)
    }
}

impl<L: LoaderRef> Vm<L> {
    pub fn set_save_dir(&mut self, dir: std::path::PathBuf) {
        #[cfg(target_os="vita")]
        if self.host.save_dir.as_ref()!=Some(&dir){
                let sys=dir.parent().unwrap_or(&dir);
                let file=sys.join("System/Postal2Game.int");
                let data=std::fs::read(file).or_else(|_|std::fs::read(sys.parent().unwrap_or(sys).join("System/Postal2Game.int"))).unwrap_or_default();
                let ini=p2_package::Ini::from_bytes(&data);
                let label=std::ffi::CString::new(ini.get("P2HUD","AutoSavingMessage").unwrap_or("")).unwrap_or_default();
                self.autosave_label78=label;
        }
        self.host.save_dir = Some(dir);
    }

    pub(crate) fn save_exists(&self, slot: i32) -> bool {
        self.host.saved_slots.contains(&slot) || self.host.save_dir.as_ref().is_some_and(|dir| dir.join(save_file_name(slot)).is_file())
    }

    /// Retail erases the slot's file; ours moves it to `Deleted` in the save folder so it is recoverable.
    pub(crate) fn delete_save(&mut self, slot: i32) -> bool {
        self.finish_save78(true);
        let Some(dir) = &self.host.save_dir else { return false };
        let (name, deleted) = (save_file_name(slot), dir.join("Deleted"));
        let moved = std::fs::create_dir_all(&deleted).is_ok() && std::fs::rename(dir.join(&name), deleted.join(&name)).is_ok();
        if moved {
            self.host.saved_slots.remove(&slot);
        }
        moved
    }

    pub(crate) fn file_time_text(&self, name: &str) -> String {
        let slot = name.get(..4).filter(|prefix| prefix.eq_ignore_ascii_case("save")).and_then(|_| name[4..].rsplit_once('.')).and_then(|(slot, _)| slot.parse().ok());
        let name = slot.map_or_else(|| name.to_owned(), save_file_name);
        let Some(dir) = &self.host.save_dir else { return String::new() };
        let Ok(modified) = std::fs::metadata(dir.join(name)).and_then(|file| file.modified()) else { return String::new() };
        chrono::DateTime::<chrono::Local>::from(modified).format("%Y-%m-%d : %H:%M").to_string()
    }

    // The port consumes audio and travel on gameplay ticks. It has never written
    // the queued automatic save payload. Manual slots use ConsoleCommand outside
    // this scope and still need the complete snapshot, including on the host.
    pub fn tick_for_travel39(&mut self, dt: f32) -> Vec<(String, Error)> {
        let previous = std::mem::replace(&mut self.host.discard_tick_payload39, true);
        let errors = self.tick_level(dt);
        self.host.discard_tick_payload39 = previous;
        errors
    }

    // Explicit recovery writes still use GameInfo.SaveGame and the native writer.
    // Keep the exception local to that invocation, including its error path.
    pub fn with_manual_autosave014<T>(&mut self, save: impl FnOnce(&mut Self) -> T) -> T {
        let previous = std::mem::replace(&mut self.manual_autosave014, true);
        let result = save(self);
        self.manual_autosave014 = previous;
        result
    }

    pub(crate) fn save_game(&mut self, slot: i32) -> Result<bool, Error> {
        if self.level.is_none() {
            return Ok(false);
        }
        if slot == 21 && !self.manual_autosave014 && self.autosave_allowed014.is_some_and(|check| !check()) {
            // Return failure to prevent GameInfo from publishing metadata for an unwritten slot.
            self.host.last_native511 = None;
            return Ok(false);
        }
        self.finish_save78(true);
        let start71=std::time::Instant::now();
        self.each_live_actor(crate::states::Event::PreSaveGame)?;
        if let Some(dir)=self.host.save_dir.clone(){
            self.trim_clips49(4*1024*1024);
            let pre71=start71.elapsed().as_micros() as u64;
            let queued=slot==21 && self.host.discard_tick_payload39 && self.submit78(&dir);
            if slot==21 && let Some(handler)=self.autosave65{
                handler(&self.autosave_label78,queued);
            }
            let result=if queued{Ok(())}else{usa511::write(self,&dir,slot)};
            let write71=start71.elapsed().as_micros() as u64-pre71;
            if queued && let Some(p)=self.snapshot84.as_mut(){p[5]=(write71 as u32).saturating_sub(p[..5].iter().sum());}
            self.each_live_actor(crate::states::Event::PostSaveGame)?;
            self.save_time71=Some((slot,pre71,write71,start71.elapsed().as_micros() as u64));
            if let Err(e)=result {println!("USA511 failed {e}");return Ok(false)}
            self.host.last_native511=Some(slot);
            if queued{return Ok(true)}
            self.host.saved_slots.insert(slot);
            return Ok(true)
        }
        let save = self.snapshot(!self.host.discard_tick_payload39);
        self.each_live_actor(crate::states::Event::PostSaveGame)?;
        self.host.saved_slots.insert(slot);
        if let Some(save) = save {
            self.host.commands.push(HostCommand::SaveGame { slot, save: Box::new(save) });
        }
        Ok(true)
    }

    fn each_live_actor(&mut self, event: crate::states::Event) -> Result<(), Error> {
        use crate::states::EventKey;
        let (name,probe)=event.resolve(self);
        let actors:Vec<ObjectId>=self.actors().collect();
        let mut vacant=None;
        let fast81=probe.is_none() && !self.diagnostics.count_work && self.diagnostics.trace.is_none()
            && !self.diagnostics.detailed_functions91;
        let mut dispatch81=[None;128];
        // Layouts are immutable after loading. Cache only the checked offsets,
        // never object memory, channel values or event results.
        let mut slots90=[None;64];
        for actor in actors {
            if self.store.is_deleted(actor){continue}
            if fast81 {
                let Some(cl)=self.store.object(actor).class else{continue};
                let key=(cl,self.script.states.of(actor).map(|s|s.state));
                if vacant==Some(key){continue}
                let bin=((cl.0.wrapping_mul(37)^self.object_state_key(actor))&127) as usize;
                let kind=match dispatch81[bin]{
                    Some((k,mode)) if k==key=>mode,
                    _=>{
                        let Some(f)=self.find_object_function_id(actor,name)? else{vacant=Some(key);continue};
                        let mode=if f.hook.is_none(){f.idle66}else{0};
                        dispatch81[bin]=Some((key,mode));mode
                    }
                };
                if kind==84{continue}
                if kind==83 {
                    let (anim,frame,rate)=save_anim84(self.channel(actor,0));
                    let slot=&mut slots90[(cl.0&63) as usize];
                    let fields=match *slot {
                        Some((id,fields)) if id==cl => fields,
                        _ => {
                            let fields=self.store.anim_slots90(cl);
                            *slot=Some((cl,fields));
                            fields
                        }
                    };
                    self.store.save_anim84(actor,fields,anim,frame,rate);
                    continue
                }
            }
            self.event(actor,event,Vec::new())?;
        }
        Ok(())
    }

    pub fn post_load_game(&mut self) -> Vec<(String, Error)> {
        let actors: Vec<ObjectId> = self.actors().collect();
        let mut errors = Vec::new();
        for actor in actors {
            if !self.store.is_deleted(actor){self.finish_burst64(actor,true);}
            if !self.store.is_deleted(actor)
                && let Err(e) = self.event(actor, crate::states::Event::PostLoadGame, Vec::new())
            {
                errors.push((self.store.object(actor).path.clone(), e));
            }
        }
        errors
    }

    fn reset_transient_properties(&mut self, object: ObjectId, class: ClassId) {
        let transient: Vec<usize> =
            self.store.class(class).layout.properties.iter().enumerate().filter(|(_, f)| f.flags & CPF_TRANSIENT != 0).map(|(i, _)| i).collect();
        for index in transient {
            let Some(&field) = self.store.memory.get(self.store.class(class).mem).fields.get(index) else { continue };
            let value = self.store.memory.read_field(&field, &self.store.class(class).defaults);
            self.store.set_property_at(object, index, value);
        }
    }

    fn is_transient_object(&self, object: ObjectId) -> bool {
        let object = self.store.object(object);
        object.path.starts_with(TRANSIENT) && object.class.is_some_and(|class| !self.store.class(class).is_actor())
    }

    fn object_refs(&mut self, object: ObjectId, out: &mut Vec<ObjectId>) {
        let Some(class) = self.store.object(object).class else { return };
        let layout = self.store.class(class).mem;
        let mut mem = std::mem::take(self.store.objects[object.0 as usize].mem_mut(self.store.stamp, Stamp::Drawn));
        self.store.memory.visit_refs(layout, &mut mem, &mut |shape, word| {
            if shape == Shape::Object
                && let Some(found) = memory::object(*word)
            {
                out.push(found);
            }
        });
        *self.store.objects[object.0 as usize].mem_mut(self.store.stamp, Stamp::Drawn) = mem;
    }

    fn save_roots73(&mut self) -> FxHashSet<ObjectId> {
        let roots = [self.host.client.master, self.host.client.viewport, self.media.canvas.object];
        let mut stack: Vec<ObjectId> = roots.into_iter().flatten().collect();
        for class in &self.store.classes{
            self.store.memory.save_refs73(Shape::Struct(class.mem), &class.defaults, 0, 0, &mut stack);
        }
        let mut kept = FxHashSet::default();
        while let Some(object) = stack.pop() {
            if self.is_transient_object(object) && kept.insert(object) {
                let ob=self.store.object(object);
                if let Some(c)=ob.class{
                    self.store.memory.save_refs73(Shape::Struct(self.store.class(c).mem),ob.mem(),0,0,&mut stack);
                }
            }
        }
        kept
    }

    fn kept_transient(&mut self) -> FxHashSet<ObjectId> {
        let roots = [self.host.client.master, self.host.client.viewport, self.media.canvas.object];
        let mut stack: Vec<ObjectId> = roots.into_iter().flatten().collect();
        for class in 0..self.store.classes.len() {
            let layout = self.store.classes[class].mem;
            let mut defaults = std::mem::take(&mut self.store.classes[class].defaults);
            self.store.memory.visit_refs(layout, &mut defaults, &mut |shape, word| {
                if shape == Shape::Object
                    && let Some(found) = memory::object(*word)
                {
                    stack.push(found);
                }
            });
            self.store.classes[class].defaults = defaults;
        }
        let mut kept = FxHashSet::default();
        while let Some(object) = stack.pop() {
            if self.is_transient_object(object) && kept.insert(object) {
                self.object_refs(object, &mut stack);
            }
        }
        kept
    }

    fn snapshot(&mut self, materialize: bool) -> Option<SaveGame> {
        let map_prefix = format!("{}.", self.map_name.to_ascii_lowercase());
        let mut saved: Vec<ObjectId> = self
            .object_ids()
            .filter(|&o| {
                let object = self.store.object(o);
                match object.class {
                    Some(class) if self.store.class(class).is_actor() => self.store.actor_ids.contains(&o) && !self.store.is_deleted(o),
                    Some(_) => object.path.starts_with("__pcslot59.") || object.path.as_bytes().get(..map_prefix.len()).is_some_and(|s| s.eq_ignore_ascii_case(map_prefix.as_bytes())),
                    None => false,
                }
            })
            .collect();
        let mut index: FxHashMap<ObjectId, u32> = saved.iter().enumerate().map(|(i, &o)| (o, i as u32)).collect();
        let kept = self.kept_transient();
        let mut next = 0;
        let mut refs = Vec::new();
        while next < saved.len() {
            refs.clear();
            self.object_refs(saved[next], &mut refs);
            for &found in &refs {
                if !index.contains_key(&found) && !kept.contains(&found) && self.is_transient_object(found) {
                    index.insert(found, saved.len() as u32);
                    saved.push(found);
                }
            }
            next += 1;
        }
        // The discovery pass above also updates written/drawn stamps, actor
        // rest and Karma flags. The rest of snapshot only builds a detached copy.
        if !materialize { return None; }
        let mut names: Vec<String> = Vec::new();
        let mut name_index: FxHashMap<NameId, u32> = FxHashMap::default();
        let mut externals: Vec<(String, String)> = Vec::new();
        let mut external_index: FxHashMap<ObjectId, u32> = FxHashMap::default();
        let count = saved.len() as u32;
        let mut name_of = |vm: &Self, name: NameId| {
            *name_index.entry(name).or_insert_with(|| {
                names.push(vm.store.name(name).to_owned());
                names.len() as u32 - 1
            })
        };
        let mut reference = |vm: &Self, object: Option<ObjectId>| -> u32 {
            let Some(object) = object else { return 0 };
            if let Some(&i) = index.get(&object) {
                return i + 1;
            }
            let found = vm.store.object(object);
            if found.path.starts_with(TRANSIENT) || found.class.is_some_and(|class| vm.store.class(class).is_actor()) {
                return 0;
            }
            count
                + 1
                + *external_index.entry(object).or_insert_with(|| {
                    externals.push((found.path.clone(), vm.store.name(found.class_name).to_owned()));
                    externals.len() as u32 - 1
                })
        };
        let mut objects = Vec::with_capacity(saved.len());
        for &o in &saved {
            let Some(class) = self.store.object(o).class else { continue };
            let mut mem = self.store.object(o).mem().clone();
            self.store.memory.visit_refs(self.store.class(class).mem, &mut mem, &mut |shape, word| {
                *word = match shape {
                    Shape::Object => reference(self, memory::object(*word)),
                    _ => name_of(self, NameId(*word)),
                };
            });
            let package = |vm: &Self, (id, export): (p2_package::PackageId, usize)| (vm.loader.package(id).name.clone(), export as u32);
            let state = self.script.states.of(o).map(|s| SavedState {
                state: package(self, s.state),
                name: name_of(self, s.name),
                code_state: package(self, s.code_state),
                code: s.code.map(|code| code as u32),
                sleep: s.sleep,
                finish_anim: s.finish_anim.map(|(actor, channel)| (reference(self, Some(actor)), channel)),
                finish_interpolation: reference(self, s.finish_interpolation),
                latent_move: s.latent_move,
            });
            objects.push(SavedObject {
                path: {
                    let path=&self.store.object(o).path;
                    match path.strip_prefix("__pcslot59.") {
                        Some(name)=>format!("{}.{name}",self.map_name),
                        None=>path.clone()
                    }
                },
                class: self.full_class_name(class),
                mem,
                state,
                probes_disabled: self.script.states.probes_disabled.get(&o).copied().unwrap_or(0),
            });
        }
        let mut options = self.url_options.clone();
        options.retain(|v| !v.starts_with("VitaRand44="));
        options.push(format!("VitaRand44={}", self.rng.session_state44()));
        Some(SaveGame { map: self.map_name.clone(), options, names, externals, objects })
    }

    pub fn restore(&mut self, map: p2_package::PackageId, save: &SaveGame) -> Result<(), Error> {
        let map_actors = self.load_level(map)?;
        // Restore bypasses PostBeginPlay. Rebuild only map indices, without
        // running game scripts or changing the saved slider flags.
        self.pawn_order43.clear();
        let loaded = self.loader.package(map);
        let pkg = &loaded.package;
        if let Some(serialized) = pkg.exports.iter()
            .find(|e| pkg.object_name(e.class_index) == Some("Level"))
            .and_then(|e| p2_assets::read_level(pkg, &loaded.data, e).ok())
        {
            let mut pawns = FxHashMap::default();
            for &a in &map_actors {
                if self.store.is_a(a, Kind::Pawn)
                    && let Some((p, index)) = self.export_of(a)
                    && p == map
                {
                    pawns.insert(index + 1, a);
                }
            }
            for (rank, id) in serialized.actors.iter().copied().enumerate() {
                if id > 0 && let Some(&a) = pawns.get(&(id as usize)) {
                    self.pawn_order43.insert(a, rank);
                }
            }
        }
        let level = self.level.ok_or_else(|| Error::Unsupported("map without a LevelInfo".to_owned()))?;
        crate::natives::update_time(self, level);
        self.travelling = Default::default();
        let map_prefix = format!("{}.", self.map_name.to_ascii_lowercase());
        let names: Vec<NameId> = save.names.iter().map(|name| self.intern(name)).collect();
        let mut ids: Vec<Option<ObjectId>> = Vec::with_capacity(save.objects.len());
        for saved in &save.objects {
            let class = saved.class.split_once('.').and_then(|(package, name)| self.find_class(package, name).ok());
            let Some(class) = class else {
                self.diagnostics.log.push(format!("Load: class {} of {} not found", saved.class, saved.path));
                ids.push(None);
                continue;
            };
            let key = saved.path.to_ascii_lowercase();
            let existing = key
                .starts_with(&map_prefix)
                .then(|| self.store.object_ids.get(&key).copied())
                .flatten()
                .filter(|&o| self.store.object(o).class == Some(class));
            ids.push(Some(existing.unwrap_or_else(|| {
                let name = saved.path.rsplit('.').next().unwrap_or(&saved.path);
                let free = !self.store.object_ids.contains_key(&format!("{TRANSIENT}{name}").to_ascii_lowercase());
                self.new_object(class, free.then_some(name))
            })));
        }
        let externals: Vec<ObjectId> = save.externals.iter().map(|(path, class)| self.stub(path, class)).collect();
        let reference = |word: u32| -> u32 {
            let object = match (word as usize).checked_sub(1) {
                None => None,
                Some(i) if i < ids.len() => ids[i],
                Some(i) => externals.get(i - ids.len()).copied(),
            };
            memory::object_word(object)
        };
        let name = |word: u32| names.get(word as usize).copied().unwrap_or(NameId::NONE);
        for (saved, &id) in save.objects.iter().zip(&ids) {
            let Some(id) = id else { continue };
            let Some(class) = self.store.object(id).class else { continue };
            let defaults = &self.store.class(class).defaults;
            let layout = self.store.class(class).mem;
            if saved.mem.words.len() != defaults.words.len() || saved.mem.heap.len() != defaults.heap.len() || !self.store.memory.arrays_fit(layout, &saved.mem) {
                self.diagnostics.log.push(format!("Load: {} does not match its class {}, skipped", saved.path, saved.class));
                continue;
            }
            let mut mem = saved.mem.clone();
            self.store.memory.visit_refs(self.store.class(class).mem, &mut mem, &mut |shape, word| {
                *word = match shape {
                    Shape::Object => reference(*word),
                    _ => name(*word).0,
                };
            });
            *self.store.objects[id.0 as usize].mem_mut(self.store.stamp, Stamp::Drawn) = mem;
            self.reset_transient_properties(id, class);
            if self.store.is_a(id, Kind::SceneManager) {
                self.construct_scene_manager(id);
            }
            if let Some(state) = &saved.state {
                self.restore_state(id, state, &reference, &name);
            }
            if saved.probes_disabled != 0 {
                self.script.states.probes_disabled.insert(id, saved.probes_disabled);
            }
        }
        let restored: FxHashSet<ObjectId> = ids.iter().flatten().copied().collect();
        for actor in map_actors {
            if !restored.contains(&actor) {
                self.store.set(actor, Prop::bDeleteMe, Value::Bool(true));
                self.store.track72(actor,false);
                self.store.dynamic_ids.removed(actor);
            }
        }
        self.store.dynamic_ids.forget_linked_statics();
        self.url_options.clone_from(&save.options);
        if let Some(state) = self.url_options.iter().find_map(|v| v.strip_prefix("VitaRand44=")?.parse::<u32>().ok()) {
            self.rng = p2_math::Rng::new(state);
        }
        self.url_options.retain(|v| !v.starts_with("VitaRand44="));
        self.media.subtitle_sounds = crate::util_natives::SubtitleSounds::default();
        if !self.url_options.iter().any(|option| option.to_ascii_lowercase().starts_with("game="))
            && let Some(game) = self.level.and_then(|level| self.store.object_of(level, Prop::Game))
            && let Some(class) = self.store.object(game).class
        {
            let option = format!("Game={}", self.full_class_name(class));
            self.url_options.push(option);
        }
        Ok(())
    }

    fn restore_state(&mut self, object: ObjectId, saved: &SavedState, reference: &impl Fn(u32) -> u32, name: &impl Fn(u32) -> NameId) {
        let export = |vm: &Self, (package, export): &(String, u32)| {
            let (id, export) = (vm.loader.loaded_id(package)?, *export as usize);
            (export < vm.loader.package(id).package.exports.len()).then_some((id, export))
        };
        let (Some(state), Some(code_state)) = (export(self, &saved.state), export(self, &saved.code_state)) else {
            self.diagnostics.log.push(format!("Load: state of {} not found", self.store.object(object).path));
            return;
        };
        let key = self.state_key(state);
        let entry = ObjectState {
            state,
            name: name(saved.name),
            code_state,
            code: saved.code.map(|code| code as usize),
            sleep: saved.sleep,
            finish_anim: saved.finish_anim.and_then(|(actor, channel)| Some((memory::object(reference(actor))?, channel))),
            finish_interpolation: memory::object(reference(saved.finish_interpolation)),
            latent_move: saved.latent_move,
            generation: 0,
            key,
        };
        self.script.states.enter(object, entry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::{Array, Heap};

    fn sample() -> SaveGame {
        let mem = Mem {
            words: vec![1, 0, 3, 0x3f80_0000],
            heap: vec![
                Heap::Str("Hello, \"world\"".into()),
                Heap::Array(Array { len: 2, mem: Mem { words: vec![2, 1], heap: vec![Heap::Str(String::new().into())] } }),
            ],
        };
        let state = SavedState {
            state: ("Postal2Game".to_owned(), 12),
            name: 1,
            code_state: ("Engine".to_owned(), 7),
            code: Some(4),
            sleep: 0.5,
            finish_anim: Some((1, 0)),
            finish_interpolation: 0,
            latent_move: Some(LatentMove::MoveToward),
        };
        SaveGame {
            map: "Suburbs-3".to_owned(),
            options: vec!["Game=GameTypes.GameSinglePlayer".to_owned()],
            names: vec!["None".to_owned(), "Walking".to_owned()],
            externals: vec![("Engine.Actor".to_owned(), "Class".to_owned())],
            objects: vec![
                SavedObject { path: "Suburbs-3.Pawn3".to_owned(), class: "Postal2Game.P2Pawn".to_owned(), mem, state: Some(state), probes_disabled: 1 << 40 },
                SavedObject { path: "Transient.Foo0".to_owned(), class: "Engine.Foo".to_owned(), mem: Mem::default(), state: None, probes_disabled: 0 },
            ],
        }
    }

    #[test]
    fn round_trips() {
        let save = sample();
        let bytes = save.encode().unwrap();
        assert_eq!(SaveGame::decode(&bytes).unwrap(), save);
        assert_eq!(save_map(&bytes).unwrap(), "Suburbs-3");
    }

    #[test]
    fn refuses_bad_files() {
        let bytes = sample().encode().unwrap();
        assert!(matches!(SaveGame::decode(b"nonsense"), Err(SaveError::BadMagic)));
        let mut other = bytes.clone();
        other[MAGIC.len()] = 99;
        assert!(matches!(SaveGame::decode(&other), Err(SaveError::Version(99))));
        for cut in [MAGIC.len() + 4, bytes.len() / 2, bytes.len() - 1] {
            assert!(SaveGame::decode(&bytes[..cut]).is_err(), "cut at {cut}");
        }
        let mut huge = bytes[..MAGIC.len() + 4].to_vec();
        huge.extend_from_slice(&[0xff, 0xff, 0xff, 0xff, 0x0f]);
        assert!(matches!(SaveGame::decode(&huge), Err(SaveError::Data(_))));
    }

    #[test]
    fn refuses_old_versions() {
        let mut old = MAGIC.to_vec();
        old.extend_from_slice(&2u32.to_le_bytes());
        old.extend_from_slice(&9u32.to_le_bytes());
        old.extend_from_slice(b"Suburbs-3");
        assert!(matches!(SaveGame::decode(&old), Err(SaveError::Version(2))));
        assert!(matches!(save_map(&old), Err(SaveError::Version(2))));
    }

    #[test]
    fn console_commands() {
        let empty = std::env::temp_dir();
        let loader = p2_package::Loader::new(&empty, &[]).unwrap();
        let mut vm = Vm::new(&loader);
        let command = |vm: &mut Vm<&p2_package::Loader>, text: &str| match vm.call_native("ConsoleCommand", None, &mut [Value::Str(text.into())]) {
            Ok(Some(Value::Str(answer))) => answer,
            other => panic!("{text}: {other:?}"),
        };
        assert_eq!(command(&mut vm, "SaveGame 3"), "0".into());
        let dir = empty.join(format!("p2-save-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(save_file_name(7)), sample().encode().unwrap()).unwrap();
        vm.set_save_dir(dir.clone());
        assert_eq!(command(&mut vm, "CHECKSAVEGAME 7"), "1".into());
        assert_eq!(command(&mut vm, "CHECKSAVEGAME 8"), "0".into());
        assert_eq!(command(&mut vm, "checksavegame nonsense"), "0".into());
        assert!(command(&mut vm, "GETGMTIME").parse::<u64>().unwrap() > 1_700_000_000);
        assert!(vm.delete_save(7));
        assert_eq!(command(&mut vm, "CHECKSAVEGAME 7"), "0".into());
        assert!(dir.join("Deleted").join(save_file_name(7)).is_file());
        assert!(!vm.delete_save(7));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn latent_moves_keep_their_numbers() {
        let moves = [
            LatentMove::MoveTo,
            LatentMove::MoveToward,
            LatentMove::FinishRotation,
            LatentMove::WaitForLanding,
            LatentMove::MoveToWithRadius,
            LatentMove::MoveTowardWithRadius,
            LatentMove::WaitToSeeEnemy,
        ];
        for (number, latent) in moves.into_iter().enumerate() {
            let bytes = postcard::to_extend(&latent, Vec::new()).unwrap();
            assert_eq!(bytes, [number as u8]);
            assert_eq!(postcard::from_bytes::<LatentMove>(&bytes).unwrap(), latent);
        }
    }
}

impl<L:LoaderRef> Vm<L>{
 pub fn restore_pc59(&mut self,map:p2_package::PackageId)->Result<(ObjectId,ObjectId),Box<dyn std::error::Error>>{
  let loader=self.loader.clone();let loaded=loader.package(map);let p=&loaded.package;
  let level=p.exports.iter().find(|e|p.object_name(e.class_index)==Some("Level")).ok_or("missing MyLevel")?;
  let level=p2_assets::read_level(p,&loaded.data,level)?;
  let actors=self.load_level(map)?;
  self.pawn_order43.clear();
  for (rank,&idx) in level.actors.iter().enumerate(){
    if idx>0{let a=self.load_object(map,idx as usize-1)?; if self.store.is_a(a,crate::Kind::Pawn){self.pawn_order43.insert(a,rank);}}
  }
  self.url_options=level.url.options; self.map_name=level.url.map;
  let id=self.level.ok_or("no level")?;
  crate::natives::update_time(self,id);
  let mut players=vec![];let mut states=0;let mut latent=std::collections::BTreeMap::new();
  for obj in actors{
   if self.store.is_deleted(obj){continue}
   if self.store.is_a(obj,crate::Kind::PlayerController) && self.store.object_of(obj,crate::Prop::Pawn).is_some(){players.push(obj);}
   let Some((_,i))=self.export_of(obj) else{continue};
   let e=&p.exports[i];
   if e.object_flags&p2_package::flags::RF_HAS_STACK==0{continue}
   let end=e.serial_offset.checked_add(e.serial_size).ok_or("pc object overflow")?;
   let mut r=p2_package::Reader::new(loaded.data.get(e.serial_offset..end).ok_or("pc stack range")?);
   let node=r.compact()?;let st=r.compact()?;let mask=r.u64()?;let action=r.i32()?;
   if node==0 || st==0{continue}
   let pc=r.compact()?;
   let Some(state)=loader.loaded_export(map,st) else{continue};
   let Some(code_state)=loader.loaded_export(map,node) else{continue};
   let q=&loader.package(state.0).package;
   if q.object_name(q.exports[state.1].class_index)!=Some("State"){continue}
   let name=self.intern(q.name(q.exports[state.1].object_name));
   let key=self.state_key(state);
   *latent.entry(action).or_insert(0usize)+=1;
   let sleep=if action==384{self.store.float_of(obj,crate::Prop::LatentFloat).max(0.)}else{0.};
   let movement=match action{
    501=>Some(LatentMove::MoveTo),503=>Some(LatentMove::MoveToward),509=>Some(LatentMove::FinishRotation),
    511=>Some(LatentMove::WaitToSeeEnemy),528=>Some(LatentMove::WaitForLanding),
    1276=>Some(LatentMove::MoveToWithRadius),1278=>Some(LatentMove::MoveTowardWithRadius),_=>None
   };
   if mask!=u64::MAX{self.script.states.probes_disabled.insert(obj,!mask);}
   let entry=ObjectState{state,name,code_state,code:if pc<0{None}else{
       let function=self.load_function(code_state.0,code_state.1)?;
       function.statements.binary_search_by_key(&(pc as u32),|s|s.offset).ok()
   },sleep,finish_anim:None,finish_interpolation:None,latent_move:movement,generation:0,key};
   self.script.states.enter(obj,entry);states+=1;
  }
  #[cfg(not(target_os="vita"))] println!("USA59 states={states} latent={latent:?} players={players:?}");
  if players.len()!=1{return Err("ambiguous saved player".into())}
  let player=players[0];let pawn=self.store.object_of(player,crate::Prop::Pawn).ok_or("pawn")?;
  self.init_client()?;
  // The retail login path restores the existing controller. TravelPostAccept
  // lets a player resume after a PC autosave without restarting its state.
  let login_url=crate::TravelUrl{options:self.url_options.clone(),..Default::default()};
  let joined=self.login(&login_url.options_text())?.ok_or("PC login rejected")?;
  if joined!=(player,Some(pawn)){return Err("PC login did not return saved controller and pawn".into())}
  let errors=self.post_load_game();if !errors.is_empty(){return Err(format!("PostLoadGame {:?}",errors.first()).into())}
  self.options.player_physics=true;
  Ok((player,pawn))
 }
}

#[path="usa-5.11.rs"]mod usa511;

// A save represents the state between PreSaveGame and PostSaveGame.
// A frozen copy has neither GPU pointers nor a reference to the running VM.
type Persist78=Result<([u32;8],usize,usize),String>;

type Job84=Box<dyn FnOnce()->Persist78 + Send + 'static>;
type SaveThread84=std::thread::JoinHandle<Persist78>;

// Exactly one receiver per prepared level. The only payload transferred after
// PreSaveGame is the same immutable snapshot that 8.3 sent to thread::spawn.
// Never share a live Vm, open a save file early, or queue multiple writes.
pub(crate) struct Ready84 {
    tx: std::sync::mpsc::Sender<Job84>,
    thread: SaveThread84,
}
impl Ready84 {
    fn start()->Option<Self>{
        let (tx,rx)=std::sync::mpsc::channel::<Job84>();
        let thread=std::thread::Builder::new().stack_size(1024*1024).spawn(move||{
            match rx.recv(){
                Ok(write)=>write(),
                Err(_)=>Err(String::new()), // level closed without autosave
            }
        }).ok()?;
        Some(Self{tx,thread})
    }
    fn run(self,write:Job84)->Result<SaveThread84,Job84>{
        let Self{tx,thread}=self;
        match tx.send(write){Ok(())=>Ok(thread),Err(e)=>Err(e.0)}
    }
}
// Dropping an unused sender wakes the worker to exit. There is no captured
// save for a detached, unused worker. Actual writes always use Pending78.
impl<L:LoaderRef> Vm<L>{
    pub fn warm_writer84(&mut self){
        if self.ready84.is_none() && self.pending78.is_none() && self.save_room78.is_some_and(|ok|ok(30<<20)){
            self.ready84=Ready84::start();
        }
    }
}

#[cfg(test)]
mod worker84 {
    use super::*;
    #[test]
    fn writer84_exactly_once_and_cancellation(){
        let ready=Ready84::start().unwrap();
        let marker=std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        let copy=marker.clone();
        let job=ready.run(Box::new(move||{
            copy.fetch_add(1,std::sync::atomic::Ordering::Relaxed);
            Ok(([0;8],12,49))
        })).ok().unwrap();
        assert_eq!(job.join().unwrap().unwrap(),([0;8],12,49));
        assert_eq!(marker.load(std::sync::atomic::Ordering::Relaxed),1);
        let Ready84{tx,thread}=Ready84::start().unwrap();
        drop(tx);
        assert!(thread.join().unwrap().is_err());
    }
}

pub(crate) struct Pending78{
    handle:Option<std::thread::JoinHandle<Persist78>>,
    pub(crate) slots:Option<(String,Vec<String>)>,
    dir:std::path::PathBuf,
    began:std::time::Instant,
}
impl Pending78{
    fn complete(&mut self)->Persist78{
        let result=self.handle.take().ok_or("already joined")?.join().map_err(|_|"save worker halted")??;
        if let Some((section,entries))=self.slots.take(){
            Vm::<std::sync::Arc<p2_package::Loader>>::persist_file78(Some(&self.dir),Some(21),&section,&entries).map_err(|e|format!("metadata {e}"))?;
        }
        Ok(result)
    }
}
impl Drop for Pending78{
    fn drop(&mut self){if self.handle.is_some(){let _=self.complete();}}
}
impl<L:LoaderRef> Vm<L>{
    fn submit78(&mut self,dir:&std::path::Path)->bool{
        let start84=std::time::Instant::now();
        if self.pending78.is_some() || !self.save_room78.is_some_and(|ok|ok(28<<20)){return false}
        let Some(loader)=self.loader.save_source78() else{return false};
        let began=std::time::Instant::now();
        let room84=start84.elapsed().as_micros() as u32;
        let (mut store,ids87)=self.store.image78();
        let pages84=start84.elapsed().as_micros() as u32;
        let states=self.script.states.image78();
        let states84=start84.elapsed().as_micros() as u32;
        let level=self.level;
        let name=self.map_name.clone();
        let tails=self.tails72.clone();
        let roots=(self.host.client.master,self.host.client.viewport,self.media.canvas.object);
        let mut url=crate::TravelUrl{options:self.url_options.clone(),..Default::default()};
        self.add_default_player_options(&mut url);
        let folder=dir.to_owned();
        let rest84=start84.elapsed().as_micros() as u32;
        let write:Job84=Box::new(move||->Persist78{
            let mut view=Vm::new(loader);
            store.actor_ids=ids87.into_iter().collect();
            view.store=store;view.script.states.restore78(states);view.level=level;view.map_name=name;
            view.tails72=tails;
            (view.host.client.master,view.host.client.viewport,view.media.canvas.object)=roots;
            view.url_options=url.options;
            usa511::write(&mut view,&folder,21).map_err(|e|e.to_string())?;
            Ok(view.save_parts75.take().unwrap_or(([0;8],0,0)))
        });
        let dispatch=match self.ready84.take(){
            Some(worker)=>worker.run(write),
            None=>Err(write),
        };
        let warm84=dispatch.is_ok();
        let handle=match dispatch{
            Ok(handle)=>handle,
            Err(write)=>match std::thread::Builder::new().stack_size(1024*1024).spawn(write){
                Ok(handle)=>handle,
                Err(_)=>return false,
            },
        };
        self.warm_writer_used84=warm84;
        self.snapshot84=Some([room84,pages84-room84,states84-pages84,rest84-states84,start84.elapsed().as_micros() as u32-rest84,0]);
        self.pending78=Some(Pending78{handle:Some(handle),slots:None,dir:dir.to_owned(),began});
        true
    }
    pub fn pending_save78(&self)->bool{self.pending78.is_some()}
    pub fn finish_save78(&mut self,wait:bool)->Option<(u64,bool)>{
        if !wait && !self.pending78.as_ref()?.handle.as_ref()?.is_finished(){return None}
        let mut p=self.pending78.take()?;
        let ok=match p.complete(){
            Ok(stats)=>{self.save_parts75=Some(stats);self.host.saved_slots.insert(21);true}
            Err(e)=>{self.host.last_native511=None;println!("SAVE78 failure {e}");false}
        };
        Some((p.began.elapsed().as_micros() as u64,ok))
    }
}

// Same channel, zero-rate rule and comparisons as GetAnimParams + PreSaveGame.
// Borrow the current channel every time. Preserve NaNs and signed zeros.
#[inline]
fn save_anim84(channel:Option<&crate::AnimChannel>)->(NameId,f32,f32){
    let Some(s)=channel else{return (NameId::NONE,0.,0.)};
    let x=s.frame;
    let frame=if x<0.{0.}else if x>1.{1.}else{x};
    (s.sequence,frame,if s.orig_rate==0.{1.}else{s.rate/s.orig_rate})
}
