//! Offline profile shared between campaigns. Only SaveGame is serialized in save slots.
//! The host opens this before play, then flushes on unlock, periodically and at shutdown.
use std::collections::{BTreeMap, VecDeque};
use std::fs::File;
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};

use crate::{LoaderRef, Value, Vm};
use crate::native_id::Native;
use crate::natives::{bool_arg, float_arg, int_arg};
use serde::{Deserialize, Serialize};

const MAGIC: &[u8; 8] = b"P2AWD01\0";
const FILES: [&str; 2] = ["awards-a.dat", "awards-b.dat"];
const MAX_RECORDS: usize = 512;
const MAX_FILE: u64 = 128 * 1024;
const MAX_KEY: usize = 128;

#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    Unlock(String),
    Progress(String, i32, i32),
}

#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize, PartialEq)]
struct Record {
    unlocked: bool,
    int: i32,
    float: f32,
    progress: Option<(i32, i32)>,
}

type Records = BTreeMap<String, Record>;

#[derive(Default)]
pub struct Profile {
    dir: Option<PathBuf>,
    generation: u64,
    records: Records,
    events: VecDeque<Event>,
    dirty: bool,
    // Per-VM only. Run flags are carried by the save slot, never the global profile.
    pub run_modes: u8,
}

fn valid_key(key: &str) -> bool {
    !key.is_empty() && key.len() <= MAX_KEY && !key.eq_ignore_ascii_case("none")
        && key.bytes().all(|b| b.is_ascii_graphic() || b == b' ') && key.trim() == key
}

fn invalid() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid achievements profile")
}

// CRC-32 covers the generation as well as every record, including the final one.
fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &byte in bytes {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            crc = (crc >> 1) ^ ((0u32.wrapping_sub(crc & 1)) & 0xedb88320);
        }
    }
    !crc
}

fn load(path: &Path, slot: usize) -> io::Result<(u64, Records)> {
    let mut bytes = Vec::new();
    File::open(path)?.take(MAX_FILE + 1).read_to_end(&mut bytes)?;
    if bytes.len() < 20 || bytes.len() as u64 > MAX_FILE || !bytes.starts_with(MAGIC) {
        return Err(invalid());
    }
    let (body, checksum) = bytes.split_at(bytes.len() - 4);
    if checksum != crc32(body).to_le_bytes() { return Err(invalid()); }
    let gen_bytes = body[8..16].try_into().map_err(|_| invalid())?;
    let generation = u64::from_le_bytes(gen_bytes);
    if generation == 0 || generation == u64::MAX || slot != ((generation - 1) & 1) as usize {
        return Err(invalid());
    }
    let mut records = Records::new();
    let mut input = &body[16..];
    while !input.is_empty() {
        // Borrow keys from the bounded input. Never trust a file-supplied allocation length.
        let ((key, record), rest) = postcard::take_from_bytes::<(&str, Record)>(input).map_err(|_| invalid())?;
        if records.len() >= MAX_RECORDS || !valid_key(key) || !record.float.is_finite()
            || record.progress.is_some_and(|(n, total)| n < 0 || total <= 0 || n > total)
            || records.insert(key.to_ascii_lowercase(), record).is_some() {
            return Err(invalid());
        }
        input = rest;
    }
    Ok((generation, records))
}

impl Profile {
    pub fn open(&mut self, game: &Path) -> io::Result<()> {
        if self.dirty { return Err(io::Error::other("unsaved achievements")); }
        let mut next = Self { dir: Some(game.to_owned()), ..Self::default() };
        let mut damaged = false;
        for (i, name) in FILES.iter().enumerate() {
            match load(&game.join(name), i) {
                Ok((generation, records)) if generation > next.generation => {
                    next.generation = generation;
                    next.records = records;
                }
                Ok(_) => {}
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) if e.kind() == io::ErrorKind::InvalidData => damaged = true,
                Err(e) => return Err(e),
            }
        }
        if damaged && next.generation == 0 { return Err(invalid()); }
        *self = next;
        Ok(())
    }

    pub fn earned_keys53c(&self) -> impl Iterator<Item=&str> {
        self.records.iter().filter(|(_,r)|r.unlocked).map(|(key,_)|key.as_str())
    }
    pub fn dirty(&self) -> bool { self.dirty }

    pub fn flush(&mut self) -> io::Result<()> {
        if !self.dirty { return Ok(()); }
        let dir = self.dir.as_ref().ok_or_else(|| io::Error::other("profile not open"))?;
        let generation = self.generation.checked_add(1).filter(|n| *n < u64::MAX).ok_or_else(invalid)?;
        let slot = (self.generation & 1) as usize;
        let path = dir.join(FILES[slot]);
        // On first use, a partial file must not masquerade as an existing
        // corrupt profile. A stale scratch file never overrides a committed one.
        let initial = self.generation == 0;
        let scratch = dir.join("awards-new.tmp");
        let output = if initial { &scratch } else { &path };
        let mut bytes = MAGIC.to_vec();
        bytes.extend_from_slice(&generation.to_le_bytes());
        for entry in &self.records {
            bytes = postcard::to_extend(&entry, bytes).map_err(|_| invalid())?;
        }
        bytes.extend_from_slice(&crc32(&bytes).to_le_bytes());
        if bytes.len() as u64 > MAX_FILE { return Err(invalid()); }
        // Never truncate the currently active generation. Vita uses newlib on ux0.
        {
            let mut file = File::create(output)?;
            file.write_all(&bytes)?;
            file.flush()?;
            #[cfg(not(target_os = "vita"))]
            file.sync_all()?;
        }
        let (version, records) = load(output, slot)?;
        if version != generation || self.records != records { return Err(invalid()); }
        if initial { std::fs::rename(output, &path)?; }
        self.generation = generation;
        self.dirty = false;
        Ok(())
    }

    pub fn pop_event(&mut self) -> Option<Event> { self.events.pop_front() }

    fn get(&self, key: &str) -> Option<&Record> {
        if !valid_key(key) { return None; }
        self.records.get(&key.to_ascii_lowercase())
    }

    pub fn unlocked(&self, key: &str) -> bool { self.get(key).is_some_and(|r| r.unlocked) }
    pub fn stat_int(&self, key: &str) -> i32 { self.get(key).map_or(0, |r| r.int) }
    pub fn stat_float(&self, key: &str) -> f32 { self.get(key).map_or(0.0, |r| r.float) }
    pub fn progress(&self, key: &str) -> Option<(i32, i32)> { self.get(key)?.progress }

    fn update(&mut self, key: &str, change: impl FnOnce(&mut Record)) -> bool {
        if self.run_modes != 0 || !valid_key(key) { return false; }
        let key = key.to_ascii_lowercase();
        let before = self.records.get(&key).copied();
        if self.records.len() >= MAX_RECORDS && before.is_none() { return false; }
        let mut record = before.unwrap_or_default();
        change(&mut record);
        if record == before.unwrap_or_default() { return false; }
        if record == Record::default() { self.records.remove(&key); }
        else { self.records.insert(key, record); }
        self.dirty = true;
        true
    }

    fn cancel(&mut self, key: &str) {
        self.events.retain(|event| match event {
            Event::Unlock(name) | Event::Progress(name, ..) => !name.eq_ignore_ascii_case(key),
        });
    }

    pub fn unlock(&mut self, key: &str) -> bool {
        if !self.update(key, |r| r.unlocked = true) { return false; }
        self.cancel(key);
        self.events.push_back(Event::Unlock(key.to_owned()));
        true
    }

    pub fn lock(&mut self, key: &str) {
        if self.run_modes != 0 { return; }
        self.update(key, |r| { r.unlocked = false; r.progress = None; });
        self.cancel(key);
    }

    pub fn set_stat_int(&mut self, key: &str, n: i32) { self.update(key, |r| r.int = n); }
    pub fn set_stat_float(&mut self, key: &str, n: f32) {
        if n.is_finite() { self.update(key, |r| r.float = n); }
    }

    pub fn indicate(&mut self, key: &str, n: i32, total: i32) {
        if n < 0 || total <= 0 || n > total || self.unlocked(key) { return; }
        if self.update(key, |r| r.progress = Some((n, total))) {
            self.cancel(key);
            self.events.push_back(Event::Progress(key.to_owned(), n, total));
        }
    }

    pub fn reset41(&mut self) -> io::Result<()> {
        self.reset(true);
        self.dirty=true;
        self.flush()
    }

    fn reset(&mut self, reset_achievements: bool) {
        if self.run_modes != 0 { return; }
        self.records.retain(|_, r| {
            let unlocked = r.unlocked && !reset_achievements;
            let next = Record { unlocked, ..Record::default() };
            self.dirty |= *r != next;
            *r = next;
            unlocked
        });
        self.events.retain(|e| !reset_achievements && matches!(e, Event::Unlock(_)));
    }
}

impl<L: LoaderRef> Vm<L> {
    pub(crate) fn award_native211(&mut self, native: Native, args: &[Value]) -> Option<Value> {
        let key = match args.first() {
            Some(Value::Name(id)) if *id != crate::NameId::NONE => self.store.name(*id),
            Some(Value::Str(s)) => s.as_ref(),
            _ => "",
        };
        match native {
            Native::SteamGetAchievement => return Some(Value::Bool(self.awards.unlocked(key))),
            Native::SteamGetStatInt => return Some(Value::Int(self.awards.stat_int(key))),
            Native::SteamGetStatFloat => return Some(Value::Float(self.awards.stat_float(key))),
            Native::SteamUnlockAchievement => { self.awards.unlock(key); }
            Native::SteamLockAchievement => self.awards.lock(key),
            Native::SteamIndicateAchievementProgress => self.awards.indicate(key, int_arg(args, 1), int_arg(args, 2)),
            Native::SteamSetStatInt if args.len() > 1 => self.awards.set_stat_int(key, int_arg(args, 1)),
            Native::SteamSetStatFloat if args.len() > 1 => self.awards.set_stat_float(key, float_arg(args, 1)),
            Native::SteamResetStats => self.awards.reset(bool_arg(args, 0)),
            _ => {} // SteamRequestStats: the profile is already resident.
        }
        None
    }
}
