// NPC42: selected 0.7.0 behaviours on the 4.1 VM.
use crate::states::{EVENT_NAMES, Event};
use crate::volumes::{OldZone, ZoneEvents};
use crate::{ClassId, Error, HostCommand, InteractionOrder, Kind, ObjectId, LoaderRef, Prop, Value, Vm};
use super::{MAX_TICK, MIN_TICK, add_time};

const INTERACTIONS: &str = "interactions";

impl<L: LoaderRef> Vm<L> {
    pub fn login(&mut self, options: &str) -> Result<Option<(ObjectId, Option<ObjectId>)>, Error> {
        self.login_day86(options,0)
    }
    pub fn login_day86(&mut self,options:&str,start:i32)->Result<Option<(ObjectId,Option<ObjectId>)>,Error>{
        let Some(level) = self.level() else { return Ok(None) };
        let Some(game) = self.store.object_of(level, Prop::Game) else { return Ok(None) };
        let Some(class) = self.store.object(game).class else { return Ok(None) };
        let Some(login) = self.find_object_function(game, "Login")? else { return Ok(None) };
        let mut url = crate::travel::TravelUrl::parse(options);
        self.add_default_player_options(&mut url);
        let args = vec![Value::Str(url.portal.clone().into()), Value::Str(url.options_text().into()), Value::Str(String::new().into())];
        let Some(Value::Object(Some(player))) = self.call(&login, Some(game), class, args)? else { return Ok(None) };
        self.set_player(player)?;
        if let Some(post_login) = self.find_object_function(game, "PostLogin")? {
            self.call(&post_login, Some(game), class, vec![Value::Object(Some(player))])?;
        }
        let pawn = self.store.object_of(player, Prop::Pawn);
        if let Some(pawn) = pawn {
            let mut accepted = vec![player, pawn];
            accepted.extend(self.arrive(pawn)?);
            if start>0 {
                // A retail menu normally sends a travelling GameState. Seed only
                // the flags: PostTravel then grants the real loadout and errands.
                let Some(obj)=self.store.object_of(game,"GameStateClass") else{return Ok(None)};
                let Some(class)=self.class_of_object(obj)? else{return Ok(None)};
                let Some(state)=self.spawn(class,Some(pawn),[None,None])? else{return Ok(None)};
                let next=self.store.object_of(pawn,Prop::Inventory);
                if !self.store.set(state,"StartDay",Value::Int(start)) ||
                   !self.store.set(state,"NextDay",Value::Int(start)) ||
                   !self.store.set(state,"bStartDayPostTravel",Value::Bool(true)) ||
                   !self.store.set(state,"bChangeDayPostTravel",Value::Bool(true)) ||
                   !self.store.set(state,Prop::Inventory,Value::Object(next)) ||
                   !self.store.set(pawn,Prop::Inventory,Value::Object(Some(state))) {return Ok(None)}
                accepted.push(state);
            }
            for &actor in &accepted {
                self.event(actor, Event::TravelPreAccept, Vec::new())?;
            }
            self.event(game, Event::AcceptInventory, [Value::Object(Some(pawn))])?;
            for &actor in &accepted {
                self.event(actor, Event::TravelPostAccept, Vec::new())?;
            }
        }
        // EnterQPoint and waking cashiers can skip AwaitLinks before its
        // delayed GetPlayer. Repair only missing links once on map entry,
        // including travel and restored games. Leave all queue states intact.
        let unbound_queues310: Vec<_> = self.actors().filter(|&q| {
            !self.store.is_deleted(q) && self.store.is_a(q, "QStartPoint")
                && self.store.object_of(q, "MyPlayer").is_none_or(|p| self.store.is_deleted(p))
        }).collect();
        for q in unbound_queues310 {
            let Some(queue_class) = self.store.object(q).class else { continue };
            let Some(get_player) = self.find_object_function(q, "GetPlayer")? else { continue };
            if let Some(Value::Object(Some(found))) = self.call(&get_player, Some(q), queue_class, [])?
                && !self.store.is_deleted(found)
                && self.store.is_a(found, Kind::PlayerController)
            {
                self.store.set(q, "MyPlayer", Value::Object(Some(found)));
            }
        }
        Ok(Some((player, pawn)))
    }

    pub(crate) fn load_level(&mut self, map: p2_package::PackageId) -> Result<Vec<ObjectId>, Error> {
        let mut actors = Vec::new();
        for export in 0..self.loader.package(map).package.exports.len() {
            let object = self.load_object(map, export)?;
            if self.store.is_a(object, Kind::LevelInfo) && self.level.is_none() {
                self.level = Some(object);
            }
            if self.store.is_a(object, Kind::Actor) {
                actors.push(object);
            }
            if self.store.is_a(object, Kind::SceneManager) {
                self.construct_scene_manager(object);
            }
        }
        // BuildPatrolPath appends tagged nodes in AllActors(PathNode) order.
        // load_level is common to normal startup and restore, before callbacks.
        self.path_order45.clear();
        let loaded = self.loader.package(map);
        let pkg = &loaded.package;
        if let Some(serialized) = pkg.exports.iter()
            .find(|e| pkg.object_name(e.class_index) == Some("Level"))
            .and_then(|e| p2_assets::read_level(pkg, &loaded.data, e).ok()) {
            let mut ranks = vec![usize::MAX; pkg.exports.len()];
            for (i,&id) in serialized.actors.iter().enumerate() {
                if id > 0 && let Some(rank) = ranks.get_mut(id as usize-1) { *rank=i; }
            }
            for &a in &actors {
                if self.store.is_a(a,"PathNode")
                    && let Some((p,index)) = self.export_of(a)
                    && p==map && let Some(&rank)=ranks.get(index) && rank!=usize::MAX {
                    self.path_order45.insert(a,rank);
                }
            }
        }
        self.build_world(map);
        self.map_name = self.loader.package(map).name.clone();
        Ok(actors)
    }

    #[cfg_attr(target_os = "vita", inline(never))]
    pub fn begin_play(
        &mut self,
        map: p2_package::PackageId,
        game_class: ClassId,
        options: &str,
    ) -> Result<Vec<(String, &'static str, Error)>, Error> {
        self.pawn_order43.clear();
        let actors = self.load_level(map)?;
        let name517=self.loader.package(map).name.clone();
        self.map_hints517(&name517);
        let level = self.level.ok_or_else(|| Error::Unsupported("map without a LevelInfo".to_owned()))?;
        // Maps can contain the editor's last TimeSeconds. PC 5100 starts a
        // new simulation at zero, before InitGame and the first actor callbacks.
        self.store.set(level, Prop::TimeSeconds, Value::Float(0.0));
        self.store.set(level, Prop::TimeSecondsAlways, Value::Float(0.0));
        self.url_options = crate::TravelUrl::parse(options).options;
        crate::natives::update_time(self, level);
        let default_volume = self.default_physics_volume()?;
        for &actor in &actors {
            self.store.set(actor, Prop::LastRenderTime, Value::Float(0.0));
            self.store.set(actor, Prop::Touching, Value::Array(Vec::new()));
            self.store.set(actor, Prop::PhysicsVolume, Value::Object(default_volume));
        }
        let mut errors = Vec::new();
        self.store.set(level, Prop::bStartup, Value::Bool(true));
        let game = self.spawn(game_class, None, [None, None])?;
        self.store.set(level, Prop::Game, Value::Object(game));
        if let Some(game) = game
            && let Err(e) = self.event(game, Event::InitGame, [Value::Str(options.into()), Value::Str(String::new().into())])
        {
            errors.push((self.store.object(game).path.clone(), EVENT_NAMES[Event::InitGame as usize], e));
        }
        for event in [Event::PreBeginPlay, Event::BeginPlay, Event::PostBeginPlay, Event::SetInitialState] {
            let post_begin_play = matches!(event, Event::PostBeginPlay);
            if post_begin_play {
                for &actor in &actors {
                    if let Err(e) = self.set_zone(actor, ZoneEvents::Silent, OldZone::Level) {
                        errors.push((self.store.object(actor).path.clone(), "SetZone", e));
                    }
                }
                self.link_volumes(&actors);
            }
            // The component that writes Door.bBlocked last depends on MyLevel.Actors,
            // not package export order. Defer only affected one-way nodes until their
            // own mover has run. Keep all other actors in their original relative order.
            let mut door_post_order = Vec::new();
            if post_begin_play {
                let loaded = self.loader.package(map);
                let pkg = &loaded.package;
                if let Some(serialized) = pkg.exports.iter()
                    .find(|e| pkg.object_name(e.class_index) == Some("Level"))
                    .and_then(|e| p2_assets::read_level(pkg, &loaded.data, e).ok()) {
                    let mut ranks = vec![usize::MAX; pkg.exports.len()];
                    for (i, &id) in serialized.actors.iter().enumerate() {
                        if id > 0 && let Some(rank) = ranks.get_mut(id as usize - 1) { *rank = i; }
                    }
                    for &a in &actors {
                        if self.store.is_a(a, Kind::Pawn)
                            && let Some((p, index)) = self.export_of(a)
                            && p == map
                            && let Some(&rank) = ranks.get(index)
                            && rank != usize::MAX
                        {
                            self.pawn_order43.insert(a, rank);
                        }
                    }
                    let is_person = |a| self.store.is_a(a, crate::Kind::PersonPawn);
                    let mut slots: Vec<usize> = actors.iter().enumerate()
                        .filter_map(|(i,&a)| is_person(a).then_some(i)).collect();
                    if slots.is_empty() {
                        slots.extend(actors.iter().enumerate().filter_map(|(i,&a)|
                            self.store.is_a(a, Kind::FPSPawn).then_some(i)));
                    }
                    let mut people: Vec<_> = slots.iter().map(|&i| actors[i]).collect();
                    people.sort_by_key(|&a| self.export_of(a).filter(|&(p,_)|p==map)
                        .and_then(|(_,n)|ranks.get(n).copied()).unwrap_or(usize::MAX));
                    let mut deferred = Vec::new();
                    for &node in &actors {
                        if !self.store.is_a(node, Kind::Door) { continue; }
                        let Some(door) = self.store.object_of(node, Prop::MyDoor) else { continue };
                        if !self.store.is_a(door, "DoorMover") || self.store.is_deleted(door)
                            || self.store.flag_of(door, "LockedFront") == self.store.flag_of(door, "LockedBack") {
                            continue;
                        }
                        let (Some((np, n)), Some((dp, d))) = (self.export_of(node), self.export_of(door)) else { continue };
                        if np == map && dp == map && n < d && ranks[d] < ranks[n] && ranks[n] != usize::MAX {
                            deferred.push((node, door));
                        }
                    }
                    if !deferred.is_empty() || people.len() > 1 {
                        door_post_order.reserve(actors.len());
                        let mut ordered = slots.into_iter().zip(people).peekable();
                        for (i,&original) in actors.iter().enumerate() {
                            let a = if ordered.peek().is_some_and(|&(index,_)|index==i) {
                                ordered.next().unwrap().1
                            } else {original};
                            if !deferred.iter().any(|&(n, _)| n == a) { door_post_order.push(a); }
                            for &(n, d) in &deferred { if d == a { door_post_order.push(n); } }
                        }
                    }
                }
            }
            let event_actors = if door_post_order.is_empty() { &actors } else { &door_post_order };
            for &actor in event_actors {
                if self.store.is_deleted(actor) {
                    continue;
                }
                if let Err(e) = self.event(actor, event, Vec::new()) {
                    errors.push((self.store.object(actor).path.clone(), EVENT_NAMES[event as usize], e));
                }
                if post_begin_play && self.store.is_a(actor, Kind::SceneManager) && !self.store.is_deleted(actor) {
                    self.prepare_path(actor);
                }
                if post_begin_play
                    && self.store.is_a(actor, Kind::Volume)
                    && !self.store.is_deleted(actor)
                    && let Err(e) = self.spawn_deco_list(actor)
                {
                    errors.push((self.store.object(actor).path.clone(), "DecoList", e));
                }
            }
        }
        self.store.set(level, Prop::bStartup, Value::Bool(false));
        self.store.set(level,"bBegunPlay",Value::Bool(true));
        Ok(errors)
    }

    pub fn paused(&self) -> bool {
        self.level.is_some_and(|level| self.store.object_of(level, Prop::Pauser).is_some())
    }

    #[cfg(target_os="vita")]
    pub fn take_battle97(&mut self) -> [u64;6] {
        std::mem::take(&mut self.world.battle97)
    }

    #[inline(never)]
    pub fn tick_level(&mut self, real: f32) -> Vec<(String, Error)> {
        self.store.count_work = self.diagnostics.count_work;
        self.world.frame += 1;
        let mut delta = real;
        let mut paused = false;
        if let Some(level) = self.level {
            crate::natives::update_time(self, level);
            let dilation = match self.store.get(level, Prop::TimeDilation) {
                Some(Value::Float(dilation)) => dilation,
                _ => 1.0,
            };
            delta = real * dilation;
            paused = self.store.object_of(level, Prop::Pauser).is_some();
            if !paused {
                self.store.set(level, Prop::TimeSeconds, Value::Float(self.store.float_of(level, Prop::TimeSeconds) + delta));
            }
            self.store.set(level, Prop::TimeSecondsAlways, Value::Float(self.store.float_of(level, Prop::TimeSecondsAlways) + delta));
            if let Some(Value::Str(url)) = self.store.get(level, Prop::NextURL)
                && !url.is_empty()
            {
                let countdown = match self.store.get(level, Prop::NextSwitchCountdown) {
                    Some(Value::Float(countdown)) => countdown - delta,
                    _ => 0.0,
                };
                self.store.set(level, Prop::NextSwitchCountdown, Value::Float(countdown));
                if countdown <= 0.0 {
                    self.host.commands.push(HostCommand::Travel(url.to_string()));
                    self.store.set(level, Prop::NextURL, Value::Str(String::new().into()));
                }
            }
        }
        let phase = self.profile_start();
        self.sync_dynamic72();
        let mut actors=std::mem::take(&mut self.world.ticks80);
        actors.clear();
        actors.extend_from_slice(self.store.dynamic_ids.ids72());
        if paused {actors.retain(|&o|self.store.flag_of(o,Prop::bAlwaysTick));}
        self.profile_phase("actor list", phase);
        let delta = delta.clamp(MIN_TICK, MAX_TICK);
        let phase = self.profile_start();
        // Measure the outer phases only. No instrumentation in individual actors,
        // no VM profiling mode and no disk writes in the simulation loop.

        let mut errors = if paused { Vec::new() } else { self.karma_tick(delta) };

        self.profile_phase("karma", phase);
        let local416 = self.player().filter(|&pc| self.time_dilation() > 0.0
            && self.time_dilation() != 1.0 && self.store.float_of(pc, "CatnipUseTime") > 0.0);
        let pawn416 = local416.and_then(|pc| self.store.object_of(pc, Prop::Pawn));
        let viewer514=self.player().and_then(|pc|self.store.object_of(pc,Prop::Pawn))
            .filter(|_|!paused&&local416.is_none()&&!self.map_name.eq_ignore_ascii_case("intro"))
            .map(|pawn|(pawn,self.store.location(pawn)));
        let now514=self.level.map_or(0.0,|lv|self.store.float_of(lv,Prop::TimeSeconds));
        // The snapshot includes every dynamic object in its original order.
        // Query live bits AT the turn, not when constructing the snapshot:
        // an earlier callback can wake any later actor in this same frame.
        let fast020=self.diagnostics.tick_profile.is_none() && !self.diagnostics.count_work;
        for &actor in &actors {
            if fast020 && self.store.objects.karma92.idle020(actor)
                && self.script.states.rested_at(actor).is_some() {
                #[cfg(any(test,debug_assertions))]
                {
                    let obj=self.store.object(actor);
                    assert!(obj.rest_unlimited35 && self.script.states.rested_at(actor).is_some_and(|at|obj.written()<at));
                }
                continue;
            }
            let started = self.profile_start();
            let delta = if local416.is_some_and(|pc| actor == pc
                || (self.store.object_of(actor, Prop::Owner).is_some_and(|owner| owner==pc || Some(owner)==pawn416)
                    && !self.store.is_a(actor, crate::Kind::FPSPawn))) {
                real.clamp(MIN_TICK, MAX_TICK)
            } else { delta };
            let Some(delta)=self.tick_interval514(actor,delta,viewer514,now514) else{continue};
            if let Err(e) = self.tick_actor(actor, delta) {
                errors.push((self.store.object(actor).path.clone(), e));
            }
            if let Some(started) = started {
                let class = self.store.names[self.store.object(actor).class_name.0 as usize].as_str();
                add_time(self.diagnostics.tick_profile.get_or_insert_default(), class, started.elapsed());
            }
        }
        actors.clear();self.world.ticks80=actors;
        if let Err(e) = self.subtitle_tick() {
            errors.push(("subtitles".to_owned(), e));
        }
        if !paused && let Err(e) = self.injuries_tick(delta) {
            errors.push(("injuries".to_owned(), e));
        }
        let phase = self.profile_start();
        if let Err(e) = self.process_interactions("Process_Tick", Value::Float(delta), InteractionOrder::GlobalFirst) {
            errors.push((INTERACTIONS.to_owned(), e));
        }
        self.profile_phase(INTERACTIONS, phase);
        errors
    }

    pub fn class_of_object(&mut self, object: ObjectId) -> Result<Option<ClassId>, Error> {
        if let Some(&class) = self.script.lookups.class_objects.get(&object) {
            return Ok(class);
        }
        let Some((package, name)) = self.store.object(object).path.split_once('.') else { return Ok(None) };
        let (package, name) = (package.to_owned(), name.to_owned());
        let class = match self.find_class(&package, &name) {
            Ok(class) => Some(class),
            Err(Error::ClassNotFound(_) | Error::PackageNotLoaded(_)) => None,
            Err(e) => return Err(e),
        };
        self.script.lookups.class_objects.insert(object, class);
        Ok(class)
    }
}

impl<L:LoaderRef> Vm<L>{
    // Split distant accessory work across frames. No player equipment,
    // doors, triggers, controllers, pawn physics or active projectiles here.
    #[inline]
    fn tick_interval514(&mut self,actor:ObjectId,dt:f32,viewer:Option<(ObjectId,p2_math::Vector)>,now:f32)->Option<f32>{
        let class=self.store.object(actor).class_name;
        let key=class.0 as usize;
        if self.world.kinds514.len()<=key{self.world.kinds514.resize(key+32,0);}
        let kind=&mut self.world.kinds514[key];
        if *kind==0{
            *kind=match self.store.name(class){
                "NPCUrethraWeapon"|"HandsWeapon"=>2,
                "Head"|"AWHead"=>3,
                _=>1
            };
        }
        let kind=*kind;
        if kind==1{return Some(dt)}
        let i=actor.0 as usize;
        if self.world.deferred514.len()<=i{self.world.deferred514.resize(i+64,0.);}
        let pending=self.world.deferred514[i];
        let time=pending+dt;
        if time<0.125 && (self.world.frame+actor.0 as u64)%4!=0
            && let Some((pawn,pos))=viewer
            && let Some(owner)=self.store.object_of(actor,Prop::Owner)
            && owner!=pawn && !self.store.is_deleted(owner)
            && self.store.is_a(owner,Kind::FPSPawn)
            && ((kind==2 && self.store.object_of(owner,Prop::Weapon)!=Some(actor)
                    && self.store.object_of(owner,"PendingWeapon")!=Some(actor)
                    && self.store.name(self.state_name(actor)).eq_ignore_ascii_case("Idle"))
                || (self.store.float_of(owner,Prop::LastRenderTime)+0.4<now
                    && (self.store.location(owner)-pos).size_squared()>2200.*2200.
                    && (kind==3||self.store.object_of(owner,Prop::Weapon)!=Some(actor))))
        {
            self.world.deferred514[i]=time;return None
        }
        self.world.deferred514[i]=0.;
        Some(time)
    }
}
