use std::sync::OnceLock;
type Clip25 = (String, f32, f32, Vec<(f32, String)>);
static CLIPS25: OnceLock<std::collections::HashMap<String, Vec<Clip25>>> = OnceLock::new();

pub fn install_clips25(text: &str) -> Option<()> {
    let mut clips = std::collections::HashMap::<String, Vec<Clip25>>::new();
    for row in text.lines() {
        let mut fields = row.split_ascii_whitespace();
        let path = fields.next()?.to_ascii_lowercase();
        let sequence = fields.next()?;
        let frames = fields.next()?.parse::<f32>().ok()?;
        let rate = fields.next()?.parse::<f32>().ok()?;
        if path.len() > 128
            || sequence.len() > 80
            || !(1.0..=10000.).contains(&frames)
            || !(0.01..=1000.).contains(&rate)
        {
            return None;
        }
        let mut events = vec![];
        while let Some(t) = fields.next() {
            let time = t.parse::<f32>().ok()?;
            let function = fields.next()?;
            if !(0.0..=1.0).contains(&time)
                || function.len() > 64
                || !(function.starts_with("Notify") || (function.starts_with("Snd33:") && function[6..].bytes().all(|c|c.is_ascii_alphanumeric()||b"._".contains(&c))) || function == "fusesound2_kill"
                    || (path == "ed_weapons.ed_glock_new" && sequence == "shoot1_auto" && function == "play_gunshotsound"))
            {
                return None;
            }
            events.push((time, function.to_owned()));
        }
        clips
            .entry(path)
            .or_default()
            .push((sequence.to_owned(), frames, rate, events));
    }
    if clips.is_empty() {
        return None;
    }
    CLIPS25.set(clips).ok()
}
impl<L: LoaderRef> Vm<L> {
    fn clips25(&self, mesh: ObjectId) -> Option<&'static Vec<Clip25>> {
        CLIPS25
            .get()?
            .get(&self.store.object(mesh).path.to_ascii_lowercase())
    }
    fn register25(&mut self, mesh: ObjectId) -> Option<ObjectId> {
        let clips = self.clips25(mesh)?;
        let sequences: Vec<_> = clips
            .iter()
            .map(|(name, frames, rate, events)| Sequence {
                name: self.intern(name),
                groups: vec![],
                frames: *frames,
                rate: *rate,
                has_notifies: !events.is_empty(),
                notifies: events.iter().map(|(t, _)| (*t, None)).collect(),
            })
            .collect();
        self.media
            .anims
            .sequences
            .insert(mesh, Some(sequences.into()));
        Some(mesh)
    }
    fn notify25(
        &mut self,
        actor: ObjectId,
        animation: usize,
        sequence: NameId,
        time: f32,
    ) -> Result<(), Error> {
        if let Some(mesh) = self
            .instance(actor)
            .and_then(|i| i.linked.get(animation))
            .copied()
            && let Some(clips) = self.clips25(mesh)
            && let Some((_, _, _, events)) = clips
                .iter()
                .find(|c| c.0.eq_ignore_ascii_case(self.store.name(sequence)))
        {
            for (t, name) in events {
                if *t == time {
                    if let Some(path)=name.strip_prefix("Snd33:"){
                        // Load belongs to the first-person shotgun mesh, even
                        // when the VM has one kicked off by an NPC inventory.
                        // Shoot1 and DualFire deliver the separate Notify_Pump.
                        if path.eq_ignore_ascii_case("WeaponSounds.shotgun_ejectshell")
                            && self.store.name(sequence).eq_ignore_ascii_case("Load")
                            && !self.player().filter(|&player| !self.store.is_deleted(player))
                                .and_then(|player| self.store.object_of(player, crate::Prop::Pawn))
                                .is_some_and(|pawn| !self.store.is_deleted(pawn)
                                    && self.store.object_of(pawn, crate::Prop::Weapon) == Some(actor))
                        {
                            continue;
                        }
                        let matinee = self.is_matinee_sound96(Some(actor));
                        // The native first-person renderer moves the held mesh;
                        // the port draws it separately from the weapon actor.
                        let emitter = self.store.object_of(actor, "Instigator")
                            .filter(|&pawn| !self.store.is_deleted(pawn)
                                && self.store.object_of(pawn, "Weapon") == Some(actor))
                            .unwrap_or(actor);
                        self.host.commands.push(crate::HostCommand::Sound(crate::PlayedSound{
                            actor:Some(actor), matinee,sound:path.to_owned(),slot:0,volume:self.sound_volume(),radius:crate::natives::AUDIO_DEFAULT_RADIUS,
                            pitch:1.,attenuate:true,no_override:false,allow_pause:true,occlusion:crate::ESoundOcclusion::of(self,Some(actor)),
                            flashbang:None,location:Some(self.store.location(emitter)),max_priority:false
                        }));
                    }else{ self.event(actor, name.as_str(), [])?; }
                }
            }
        }
        Ok(())
    }
}
