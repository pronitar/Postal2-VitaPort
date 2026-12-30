use p2_math::Vector;
use crate::volumes::{OldZone, ZoneEvents};
use crate::{ClassId, Error, Kind, ObjectId, LoaderRef, Prop, Value, Vm};
use super::{BEGUN_EVENTS, SPAWN_EVENTS};

impl<L: LoaderRef> Vm<L> {
    pub(crate) fn sync_dynamic72(&mut self){
        let mut dynamic=std::mem::take(&mut self.store.dynamic_ids);
        dynamic.sort_new(|o| self.store.flag_of(o,Prop::bStatic));
        self.store.dynamic_ids=dynamic;
    }
    pub(crate) fn dynamic_actors(&mut self) -> Vec<ObjectId> {
        let mut dynamic = std::mem::take(&mut self.store.dynamic_ids);
        let actors = dynamic.walk(|actor| self.store.flag_of(actor, Prop::bStatic));
        self.store.dynamic_ids = dynamic;
        actors
    }

    pub(super) fn index_link64(&mut self,target:ObjectId,source:ObjectId){
        if let Some(map)=&mut self.store.dynamic_ids.incoming64 {
            let ids=map.entry(target).or_default();
            if let Err(i)=ids.binary_search(&source){ids.insert(i,source);}
        }
    }
    fn collect_links64(&mut self,id:ObjectId){
        if self.store.is_deleted(id){return}
        if let Some(owner)=self.store.object_of(id,Prop::Owner){self.index_link64(owner,id);}
        if let Some(words)=self.store.array_words(id,Prop::Touching) && !words.is_empty(){
            for target in self.store.object_list(id,Prop::Touching){self.index_link64(target,id);}
        }
    }
    fn list_linked_statics(&mut self) {
        if self.store.dynamic_ids.incoming64.is_none(){
            self.store.dynamic_ids.incoming64=Some(Default::default());
            for id in self.actors().collect::<Vec<_>>(){self.collect_links64(id);}
        }
    }
    fn next_destroy_walk_actor(&mut self,after:Option<ObjectId>,dying:ObjectId)->Option<ObjectId>{
        while let Some(id)=self.store.dynamic_ids.new_links64.pop(){self.collect_links64(id);}
        let result=self.store.dynamic_ids.incoming64.as_ref().and_then(|m|m.get(&dying)).and_then(|ids|{
            let at=after.map_or(0,|prev|ids.partition_point(|&id|id<=prev));
            ids[at..].iter().copied().find(|&id| !self.store.is_deleted(id) &&
                (self.store.object_of(id,Prop::Owner)==Some(dying)||self.touches(id,dying)))
        });
        #[cfg(not(target_os="vita"))]
        if std::env::var_os("VERIFY_LINKS64").is_some(){
            let expected=self.actors().find(|&id|after.is_none_or(|a|id>a) && !self.store.is_deleted(id) &&
                (self.store.object_of(id,Prop::Owner)==Some(dying)||self.touches(id,dying)));
            assert_eq!(result,expected,"destroy links for {dying:?} after {after:?}");
        }
        result
    }

    pub(super) fn link_static(&mut self, actor: ObjectId) {
        let is_static = self.store.flag_of(actor, Prop::bStatic);
        if is_static && let Some(list) = &mut self.store.dynamic_ids.linked_statics {
            list.insert(actor);
        }
    }

    pub fn set_level(&mut self, level: ObjectId) {
        self.level = Some(level);
    }

    pub fn level(&self) -> Option<ObjectId> {
        self.level
    }

    pub fn spawn(&mut self, class: ClassId, owner: Option<ObjectId>, placement: [Option<Value>; 2]) -> Result<Option<ObjectId>, Error> {
        self.spawn_actor(class, owner, None, placement, None)
    }

    pub(crate) fn spawn_actor(
        &mut self,
        class: ClassId,
        owner: Option<ObjectId>,
        instigator: Option<ObjectId>,
        mut placement: [Option<Value>; 2],
        spawn_skin: Option<ObjectId>,
    ) -> Result<Option<ObjectId>, Error> {
        if let Some(value) = &placement[0] {
            let default_float = |vm: &Self, name: Prop| match vm.store.default_value(class, name) {
                Some(Value::Float(value)) => value,
                _ => 0.0,
            };
            if self.store.default_flag(class, Prop::bCollideWorld) || self.store.default_flag(class, Prop::bCollideWhenPlacing) {
                let (radius, height) = (default_float(self, Prop::CollisionRadius), default_float(self, Prop::CollisionHeight));
                let mut location = crate::natives::vec3(Some(value));
                if !crate::find_spot::find_spot(self, Vector::new(radius, radius, height), &mut location) {
                    let name = self.store.name(self.store.class(class).name).to_owned();
                    self.diagnostics.log.push(format!("SpawnActor failed because {name} won't fit at the specified location"));
                    return Ok(None);
                }
                placement[0] = Some(Value::Vector(location));
            }
        }
        let actor = self.new_object(class, None);
        // SpawnSkin must be present in PreBeginPlay so character setup sees
        // the placed skin instead of choosing a random chameleon appearance.
        if let Some(skin) = spawn_skin {
            let mut skins = match self.store.get(actor, Prop::Skins) {
                Some(Value::Array(skins)) => skins,
                _ => Vec::new(),
            };
            if skins.is_empty() {
                skins.push(Value::Object(Some(skin)));
            } else {
                skins[0] = Value::Object(Some(skin));
            }
            self.store.set(actor, Prop::Skins, Value::Array(skins));
        }
        self.instance_emitters(actor);
        if self.store.is_a(actor, self.script.lookups.class_names.hud) {
            self.construct_hud_movies(actor)?;
        }
        self.store.set(actor, Prop::Level, Value::Object(self.level));
        self.store.set(actor, Prop::Tag, Value::Name(self.store.class(class).name));
        for (property, value) in [Prop::Location, Prop::Rotation].into_iter().zip(placement) {
            if let Some(value @ (Value::Struct(_) | Value::Vector(_) | Value::Rotator(_))) = value {
                self.store.set(actor, property, value);
            }
        }
        self.set_owner(actor, owner)?;
        self.store.set(actor, Prop::Instigator, Value::Object(instigator));
        self.relocate(actor);
        for event in SPAWN_EVENTS {
            self.event(actor, event, Vec::new())?;
            if self.store.is_deleted(actor) {
                return Ok(None);
            }
        }
        self.set_zone(actor, ZoneEvents::Sent, OldZone::Level)?;
        if self.store.is_deleted(actor) {
            return Ok(None);
        }
        let at = self.store.vector(actor, Prop::Location);
        if self.actor_encroachment(actor, at)? {
            self.diagnostics.log.push(format!("SpawnActor failed because {} was encroaching", self.store.object(actor).path));
            self.destroy(actor)?;
            return Ok(None);
        }
        for event in BEGUN_EVENTS {
            if self.store.is_deleted(actor) {
                return Ok(None);
            }
            self.event(actor, event, Vec::new())?;
        }
        if self.store.is_deleted(actor) {
            return Ok(None);
        }
        self.karma_mover_spawned(actor);
        self.finish_burst64(actor,false);
        Ok(Some(actor))
    }

    pub(crate) fn set_owner(&mut self, actor: ObjectId, owner: Option<ObjectId>) -> Result<(), Error> {
        if let Some(old) = self.store.object_of(actor, Prop::Owner) {
            self.event(old, crate::states::Event::LostChild, [Value::Object(Some(actor))])?;
        }
        self.store.set(actor, Prop::Owner, Value::Object(owner));
        if let Some(owner)=owner{self.index_link64(owner,actor);}
        self.link_static(actor);
        if let Some(new) = owner {
            self.event(new, crate::states::Event::GainedChild, [Value::Object(Some(actor))])?;
        }
        Ok(())
    }

    // UE2 normally retires the actor after the last non-respawning particle.
    // These bursts have a Timer that spawns smoke; use LifeSpan independently.
    pub(crate) fn finish_burst64(&mut self, actor:ObjectId, restored:bool){
        let s=&self.store;
        let name=s.name(s.object(actor).class_name);
        if !matches!(name,"FirePuddleBurst"|"SmokePuddlePuff") || !s.flag_of(actor,"AutoDestroy")
            || s.float_of(actor,Prop::LifeSpan)!=0. {return}
        let mut end=0f32;
        for sub in s.objects_of(actor,"Emitters").flatten(){
            if s.flag_of(sub,"RespawnDeadParticles"){return}
            let rate=s.float_of(sub,"InitialParticlesPerSecond");
            let n=s.int_of(sub,crate::Prop::MaxParticles).max(0) as f32;
            let latest=["Min","Max"].into_iter().map(|k|match s.get_path(sub,&["LifetimeRange",k]){
                Some(Value::Float(x)) if x.is_finite()=>x,_=>0.
            }).fold(0f32,f32::max);
            if rate>0. && latest>0. {end=end.max(n/rate+latest)}
        }
        // Legacy saves did not serialize live particles. Never replay a
        // completed ignition on restore. New saves keep their remaining time.
        if restored || end<=0. || !end.is_finite(){end=0.001;}
        self.store.set(actor,Prop::LifeSpan,Value::Float(end));
    }
    fn instance_emitters(&mut self, actor: ObjectId) {
        if !self.store.is_a(actor, Kind::Emitter) {
            return;
        }
        let Some(Value::Array(templates)) = self.store.get(actor, Prop::Emitters) else { return };
        let emitters = templates
            .into_iter()
            .map(|template| match template {
                Value::Object(Some(template)) => Value::Object(Some(self.duplicate_object(template))),
                other => other,
            })
            .collect();
        self.store.set(actor, Prop::Emitters, Value::Array(emitters));
    }

    /// In retail order: `Attached` detach by a live index walk that skips every other one.
    pub fn destroy(&mut self, actor: ObjectId) -> Result<bool, Error> {
        if self.store.flag_of(actor, Prop::bStatic) || self.store.flag_of(actor, Prop::bNoDelete) {
            return Ok(false);
        }
        if self.store.is_deleted(actor) {
            return Ok(true);
        }
        self.event(actor, crate::states::Event::EndState, Vec::new())?;
        if self.store.is_deleted(actor) {
            return Ok(true);
        }
        self.event(actor, crate::states::Event::Destroyed, Vec::new())?;
        if self.store.object_of(actor, Prop::Base).is_some() {
            self.set_base(actor, None, [0.0, 0.0, 1.0].into())?;
            if self.store.is_deleted(actor) {
                return Ok(true);
            }
        }
        let mut i = 0;
        while let Some(word) = self.store.array_words(actor, Prop::Attached).and_then(|words| words.get(i).copied()) {
            if let Some(attached) = crate::memory::object(word) {
                self.set_base(attached, None, [0.0, 0.0, 1.0].into())?;
            }
            i += 1;
        }
        if self.store.is_deleted(actor) {
            return Ok(true);
        }
        self.list_linked_statics();
        let mut at = None;
        while let Some(other) = self.next_destroy_walk_actor(at,actor) {
            at = Some(other);
            if self.store.object_of(other, Prop::Owner) == Some(actor) {
                self.event(actor, crate::states::Event::LostChild, [Value::Object(Some(other))])?;
                self.store.set(other, Prop::Owner, Value::Object(None));
                if self.store.is_deleted(actor) {
                    return Ok(true);
                }
            }
            if self.touches(other, actor) {
                self.drop_touching(actor, other);
                self.event(other, crate::states::Event::UnTouch, [Value::Object(Some(actor))])?;
                self.drop_touching(other, actor);
                if self.store.is_deleted(actor) {
                    return Ok(true);
                }
            }
        }
        if let Some(owner) = self.store.object_of(actor, Prop::Owner) {
            self.event(owner, crate::states::Event::LostChild, [Value::Object(Some(actor))])?;
            if self.store.is_deleted(actor) {
                return Ok(true);
            }
        }
        self.script.states.leave(actor);
        self.store.set(actor, Prop::bDeleteMe, Value::Bool(true));
        self.store.track72(actor,false);
        self.store.dynamic_ids.removed(actor);
        self.relocate(actor);
        self.forget_placed_shape(actor);
        Ok(true)
    }
}
