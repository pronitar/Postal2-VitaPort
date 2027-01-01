// NPC42: selected 0.7.0 behaviours on the 4.1 VM.
use p2_math::Vector;
use crate::world::trace;
use rustc_hash::FxHashSet;
use crate::enums::EProbe;
use crate::{Error, LoaderRef, ObjectId, Value, Vm, Prop, Kind};

const SIGHT_CHECK_SECONDS: f32 = 0.1;
const SIGHT_IDLE_SECONDS: f32 = 0.2;
const NOISE_SLOTS: [[Prop; 3]; 2] = [[Prop::noise1spot, Prop::noise1time, Prop::noise1loudness], [Prop::noise2spot, Prop::noise2time, Prop::noise2loudness]];
const MAX_CONTROLLERS: usize = 100_000;

// SIGHT95: one byte per addressable id, allocated only once a chain exists.
// The linked list itself stays authoritative. A byte is its one-based ordinal.
#[derive(Default)]
pub(crate) struct Sight95 {
    positions: Vec<u8>,
    nodes: Vec<ObjectId>,
    dirty: [u32;8],
    waiting: [u32;8],
    players: [u32;8],
    level: Option<ObjectId>,
    rejected: Option<(Option<ObjectId>, ObjectId)>,
    
}
impl Sight95 {
    #[inline]
    pub(crate) fn wake(&mut self,id:usize) {
        
        if let Some(&slot)=self.positions.get(id) && slot!=0 {
            let i=(slot-1) as usize;
            self.dirty[i>>5]|=1u32<<(i&31);
        }
    }
    pub(crate) fn clear(&mut self) {
        for id in self.nodes.drain(..) {self.positions[id.0 as usize]=0;}
        self.level=None;self.rejected=None;
        self.dirty=[0;8];self.waiting=[0;8];self.players=[0;8];
    }
    fn position(&self, id: ObjectId) -> Option<usize> {
        usize::from(*self.positions.get(id.0 as usize)?).checked_sub(1)
    }

    fn next_watcher(&self, start: usize, player: bool) -> Option<usize> {
        let masks = if player { &self.waiting } else { &self.players };
        let first = start / 32;
        for (word, &mask) in masks[..self.nodes.len().div_ceil(32)].iter().enumerate().skip(first) {
            let mask = if word == first { mask & (u32::MAX << (start % 32)) } else { mask };
            if mask != 0 {
                return Some(word * 32 + mask.trailing_zeros() as usize);
            }
        }
        None
    }

    fn mark(&mut self,i:usize,waiting:bool,player:bool) {
        let word=i>>5;
        let bit=1u32<<(i&31);
        self.waiting[word]=(self.waiting[word]&!bit)|if waiting {bit}else{0};
        self.players[word]=(self.players[word]&!bit)|if player {bit}else{0};
    }
}

impl<L:LoaderRef> Vm<L> {
    // Do not touch the VM outside the cache or speculate on events. The only
    // properties read here are scalar slots. A write dirties its ordinal even
    // when made through an alias, an unstamped edit or a nested callback.
    fn sight_read95(&mut self,i:usize,id:ObjectId)->Option<ObjectId> {
        let next=self.store.object_of(id,Prop::nextController);
        let wait=self.store.float_of(id,Prop::SightCounter)<0.0;
        let player=wait && self.store.flag_of(id,Prop::bIsPlayer);
        self.store.objects.sight95.mark(i,wait,player);
        next
    }
    fn sight_rebuild95(&mut self,head:ObjectId)->bool {
        self.store.objects.sight95.clear();
        
        let mut next=Some(head);
        while let Some(id)=next {
            let slot=id.0 as usize;
            let size=self.store.objects.len();
            let index=&mut self.store.objects.sight95;
            let i=index.nodes.len();
            if i>=255 || slot>=size || slot>=131072 || index.positions.get(slot).copied().unwrap_or(0)!=0 {
                index.clear();
                // Avoid a failed rebuild per pawn in very large or modded maps.
                // Reverting to vanilla is safe even if this list later shrinks.
                index.rejected=Some((self.level,head));
                return false;
            }
            if slot>=index.positions.len(){index.positions.resize(size.min(131072),0);}
            index.positions[slot]=(i+1) as u8;
            index.nodes.push(id);
            
            next=self.sight_read95(i,id);
        }
        self.store.objects.sight95.level=self.level;
        true
    }
    fn sight_refresh95(&mut self,head:ObjectId)->bool {
        let index=&self.store.objects.sight95;
        if index.rejected==Some((self.level,head)){return false}
        if index.level!=self.level || index.nodes.first().copied()!=Some(head) {
            return self.sight_rebuild95(head);
        }
        let words=index.nodes.len().div_ceil(32);
        for k in 0..words {
            let mut mask=std::mem::take(&mut self.store.objects.sight95.dirty[k]);
            while mask!=0 {
                let i=k*32+mask.trailing_zeros() as usize;
                mask&=mask-1;
                let id=self.store.objects.sight95.nodes[i];
                
                let next=self.sight_read95(i,id);
                if self.store.objects.sight95.nodes.get(i+1).copied()!=next {
                    return self.sight_rebuild95(head);
                }
            }
        }
        true
    }

}


const REPEAT_DISTANCE_SQUARED: f32 = 2500.0;
const REPEAT_SECONDS: f32 = 0.2;
const REPEAT_LOUDNESS: f32 = 0.9;
const SLOT_SECONDS: f32 = 0.18;
const SIGHT_FAR_SQUARED: f32 = 64_000_000.0;
const SIGHT_NEAR_SQUARED: f32 = 4_000_000.0;
const SIGHT_SIDE_RATIO: f32 = 0.0001;
const SIGHT_HEAD: f32 = 0.8;
const SEEN_SECONDS: f32 = 1.0;
const MUFFLED_DISTANCE: f32 = 4.0;
const CORNER_REACH: f32 = 0.125;
const MAX_SOUND_CORNERS: usize = 32;
const MAX_NAVIGATION_POINTS: usize = 100_000;

// Only the first MAX_SOUND_CORNERS entries are traced. A later equal cost
// precedes the earlier one, including a tie with the last retained entry.
fn insert_sound_corner82<T: Copy>(corners: &mut Vec<(i32, T)>, cost: i32, spot: T) {
    // A later tie wins, so only strictly worse candidates may be skipped.
    if corners.len() == MAX_SOUND_CORNERS && cost > corners[MAX_SOUND_CORNERS-1].0 { return; }
    let index = corners.partition_point(|&(other, _)| other < cost);
    if index < MAX_SOUND_CORNERS {
        if corners.len() == MAX_SOUND_CORNERS { corners.pop(); }
        corners.insert(index, (cost, spot));
    }
}

#[cfg(test)]
#[test]
fn sound_corners82_match_full_order_after_every_insert() {
    for modulus in [1, 7, 31, 32, 33, 263] {
        let mut full = Vec::new();
        let mut bounded = Vec::new();
        for i in 0..512 {
            let spot = Vector::new(i as f32, 0.0, 0.0);
            let cost = i * 19 % modulus;
            full.insert(full.partition_point(|&(other, _)| other < cost), (cost, spot));
            insert_sound_corner82(&mut bounded, cost, spot);
            assert_eq!(bounded.as_slice(), &full[..full.len().min(MAX_SOUND_CORNERS)]);
        }
    }
}

// One snapshot per uninterrupted portion of a single noise dispatch.
// The maker and the noise can differ after a callback. Only the maker is
// used for ranking. BSP probes still originate at the original noise.
#[derive(Default)]
struct Sound84 {
    ready: bool,
    points: Vec<(Vector, f32, Option<bool>)>,
    ranked: Vec<(i32, usize)>,
}

impl Sound84 {
    fn prepare(&mut self, maker: Vector, spots: impl Iterator<Item = Vector>) {
        // Re-read the list and the maker after every event. The BSP is loaded
        // by the host between dispatches. During this dispatch the noise start
        // is fixed, so the exact same endpoint gives the same static ray.
        let mut count = 0;
        for spot in spots {
            let d = spot - maker;
            let distance = d.dot(d);
            if let Some((old, cost, result)) = self.points.get_mut(count) {
                if old.x.to_bits() != spot.x.to_bits() || old.y.to_bits() != spot.y.to_bits()
                    || old.z.to_bits() != spot.z.to_bits() {
                    *result = None;
                }
                *old = spot;
                *cost = distance;
            } else {
                self.points.push((spot, distance, None));
            }
            count += 1;
        }
        self.points.truncate(count);
        self.ready = true;
    }

    fn rank(&mut self, listener: Vector, reach: f32) {
        self.ranked.clear();
        for (i, &(spot, maker, _)) in self.points.iter().enumerate() {
            if !(maker < reach) { continue; }
            let d = spot - listener;
            let distance = d.dot(d);
            if distance < reach {
                insert_sound_corner82(&mut self.ranked, (distance + maker) as i32, i);
            }
        }
    }

    fn audible(&mut self, mut source: impl FnMut(Vector) -> bool, mut ear: impl FnMut(Vector) -> bool) -> bool {
        for &(_, i) in &self.ranked {
            let (spot, _, visible) = &mut self.points[i];
            if *visible.get_or_insert_with(|| source(*spot)) && ear(*spot) { return true; }
        }
        false
    }
}

#[test]
fn noise84_matches_independent_listeners_and_refreshes_after_script() {
    let mut batch = Sound84::default();
    for offset in [0.0, 100.0] {
        let maker = Vector::new(offset, 3.0, 0.0);
        let points: Vec<_> = (0..160).map(|i|
            Vector::new((i % 23) as f32 + offset, (i / 23) as f32, 1.0)).collect();
        batch.prepare(maker, points.iter().copied());
        let mut probes = 0;
        let mut naive = 0;
        for i in 0..64 {
            let listener = Vector::new(offset + (i % 9) as f32, 2.0, 0.0);
            let reach = [0.0, 10.0, 100.0, 500.0][i % 4];
            let mut reference = Vec::new();
            for &spot in &points {
                let a = (spot - listener).dot(spot - listener);
                let b = (spot - maker).dot(spot - maker);
                if a < reach && b < reach {
                    let cost = (a + b) as i32;
                    reference.insert(reference.partition_point(|&(n, _)| n < cost), (cost, spot));
                }
            }
            reference.truncate(MAX_SOUND_CORNERS);
            batch.rank(listener, reach);
            assert_eq!(reference, batch.ranked.iter().map(|&(n,j)| (n,batch.points[j].0)).collect::<Vec<_>>());
            let clear = |v: Vector| (v.x as i32) % 3 == 0;
            let ear = |v: Vector| v.y > listener.y;
            let expected = reference.iter().any(|&(_,v)| { naive += 1; clear(v) && ear(v) });
            assert_eq!(expected, batch.audible(|v| { probes += 1; clear(v) }, ear));
        }
        assert!(probes > 0 && probes < naive);
    }
}

const MONITOR_NEAR: f32 = 0.25;
const MONITOR_SPEED: f32 = 0.6;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum SightCheck {
    Full,
    Periodic,
}

impl<L: LoaderRef> Vm<L> {
    pub(crate) fn make_noise(&mut self, actor: ObjectId, mut loudness: f32) -> Result<(), Error> {
        let Some(instigator) = self.store.object_of(actor, Prop::Instigator) else { return Ok(()) };
        if self.store.object_of(actor, Prop::Owner) == Some(instigator) || instigator == actor {
            loudness *= self.store.float_of(instigator, Prop::SoundDampening);
        }
        self.check_noise_hearing(actor, instigator, loudness)
    }

    fn check_noise_hearing(&mut self, actor: ObjectId, instigator: ObjectId, loudness: f32) -> Result<(), Error> {
        let Some(controller) = self.store.object_of(instigator, Prop::Controller) else { return Ok(()) };
        let now = self.level.map_or(0.0, |level| self.store.float_of(level, Prop::TimeSeconds));
        let location = self.store.vector(actor, Prop::Location);
        let slot = |vm: &Self, [spot, time, loud]: [Prop; 3]| {
            let offset = vm.store.vector(instigator, spot) - location;
            (vm.store.float_of(instigator, time), offset.dot(offset) < REPEAT_DISTANCE_SQUARED, vm.store.float_of(instigator, loud))
        };
        let (first, second) = (slot(self, NOISE_SLOTS[0]), slot(self, NOISE_SLOTS[1]));
        for (time, near, louder) in [first, second] {
            if now - REPEAT_SECONDS < time && near && loudness * REPEAT_LOUDNESS <= louder {
                return Ok(());
            }
        }
        let taken = if now - SLOT_SECONDS > first.0 {
            Some(0)
        } else if now - SLOT_SECONDS > second.0 {
            Some(1)
        } else {
            ((first.1 && first.2 <= loudness) || second.2 <= loudness).then_some(0)
        };
        if let Some(n) = taken {
            let [spot, time, loud] = NOISE_SLOTS[n];
            self.store.set(instigator, time, Value::Float(now));
            self.set_vector(instigator, spot, location);
            self.store.set(instigator, loud, Value::Float(loudness));
        }
        let everyone = self.is_player(instigator) || self.store.object_of(controller, Prop::Enemy).is_some_and(|enemy| self.is_player(enemy));
        let tag = self.store.name_of(actor, Prop::Tag);
        // Own both buffers across callbacks. A nested noise takes separate
        // storage. No cached visibility or actor IDs survive a dispatch.
        std::thread_local! {
            static SPARE90: std::cell::Cell<(Sound84, Vec<ObjectId>)> =
                std::cell::Cell::new(Default::default());
        }
        let (mut sound, mut listeners) = SPARE90.take();
        self.collect_controllers90(&mut listeners);
        let mut source_has_controller = Some(true);
        for &listener in &listeners {
            let pawn = self.store.object_of(listener, Prop::Pawn);
            if pawn == Some(instigator) || (!everyone && self.store.name_of(listener, Prop::Tag) != tag) {
                continue;
            }
            if !self.is_probing(listener, EProbe::HearNoise as u32)? {
                continue;
            }
            let Some(pawn) = pawn else { continue };
            if !*source_has_controller.get_or_insert_with(|| {
                self.store.object_of(actor, Prop::Instigator)
                    .and_then(|current| self.store.object_of(current, Prop::Controller))
                    .is_some()
            }) {
                continue;
            }
            if self.can_hear(listener, pawn, location, loudness, actor, &mut sound) {
                // The script can replace both the source's instigator and any
                // listener's pawn or state. Keep no such facts across it.
                source_has_controller = None;
                sound.ready = false;
                self.event_after_probe(listener, crate::states::Event::HearNoise,
                    [Value::Float(loudness), Value::Object(Some(actor))])?;
            }
        }
        if sound.points.capacity() <= 4096 && listeners.capacity() <= 2048 {
            sound.ready = false;
            sound.points.clear();
            sound.ranked.clear();
            listeners.clear();
            SPARE90.set((sound, listeners));
        }
        Ok(())
    }

    fn can_hear(&mut self, listener: ObjectId, pawn: ObjectId, noise: Vector, loudness: f32, other: ObjectId, sound: &mut Sound84) -> bool {
        let at = self.store.vector(pawn, Prop::Location);
        let distance_squared = (at - noise).dot(at - noise);
        let threshold = self.store.float_of(pawn, Prop::HearingThreshold);
        let perceived = (self.store.float_of(pawn, Prop::Alertness) + 1.0).max(0.0) * threshold * threshold * loudness;
        if distance_squared > perceived {
            return false;
        }
        let adjacent = self.store.flag_of(pawn, Prop::bAdjacentZoneHearing);
        if adjacent || self.store.flag_of(pawn, Prop::bSameZoneHearing) {
            let own = self.region_of(pawn);
            let heard = self.region_of(other);
            if own.and_then(|region| region.0) == heard.and_then(|region| region.0) {
                return true;
            }
            if adjacent && let (Some((_, _, own)), Some((_, _, heard))) = (own, heard)
                && self.zones_connected(own, heard)
            {
                return true;
            }
        }
        if !self.store.flag_of(pawn, Prop::bLOSHearing) {
            return false;
        }
        let eyes = Vector::new(at.x, at.y, at.z + self.store.float_of(pawn, Prop::BaseEyeHeight));
        let Some(direct) = self.bsp_line94(eyes, noise) else { return true };
        if self.store.flag_of(pawn, Prop::bMuffledHearing) && distance_squared * MUFFLED_DISTANCE < perceived {
            let from_eyes = self.muffled_line94(eyes, noise, direct);
            let from_noise = self.first_hit(noise, eyes, Vector::ZERO, Some(listener), trace::LEVEL).map_or(from_eyes, |(_, hit)| hit.location);
            let wall = (from_eyes - from_noise).dot(from_eyes - from_noise);
            if distance_squared * MUFFLED_DISTANCE + wall * wall < perceived {
                return true;
            }
        }
        if !self.store.flag_of(pawn, Prop::bAroundCornerHearing) {
            return false;
        }
        if !sound.ready {
            let first = self.level.and_then(|level| self.store.object_of(level, Prop::NavigationPointList));
            let spots = std::iter::successors(first, |&nav| self.store.object_of(nav, Prop::nextNavigationPoint))
                .take(MAX_NAVIGATION_POINTS)
                .filter(|&nav| self.store.flag_of(nav, Prop::bPropagatesSound))
                .map(|nav| self.store.vector(nav, Prop::Location));
            sound.prepare(self.store.vector(other, Prop::Location), spots);
        }
        sound.rank(at, perceived * CORNER_REACH);
        sound.audible(|corner| self.clear_bsp42(noise, corner), |corner| self.clear_bsp42(eyes, corner))
    }

    pub(crate) fn region_zone(&self, actor: ObjectId) -> Option<ObjectId> {
        self.region_of(actor).and_then(|(zone, _, _)| zone)
    }

    pub(crate) fn line_of_sight_to(&mut self, controller: ObjectId, other: ObjectId, check: SightCheck) -> bool {
        if self.dev_unseen410 && self.store.is_a(controller, crate::Kind::FPSController)
            && self.player().is_some_and(|p| p != controller && self.store.object_of(p, Prop::Pawn) == Some(other)) {
            return false;
        }
        let pawn = self.store.object_of(controller, Prop::Pawn);
        let target = self.store.object_of(controller, Prop::ViewTarget).or(pawn).unwrap_or(controller);
        let mut view = self.store.vector(target, Prop::Location);
        if Some(target) == pawn {
            view[2] += self.store.float_of(target, Prop::BaseEyeHeight);
        }
        let world_target = self.level == Some(other) || self.store.is_a(other, Kind::Mover)
            || self.store.flag_of(other, Prop::bWorldGeometry) || self.store.is_a(other, "TerrainInfo")
            || self.store.is_a(other, "StaticMeshActor");
        let clear = |vm: &mut Self, point: Vector| {
            if !world_target {
                return !vm.any_hit(view, point, Vector::ZERO, Some(controller), trace::WORLD);
            }
            // 4.1 merges LEVEL and LEVEL_GEOMETRY hits. Accept the target's own surface.
            vm.first_hit(view, point, Vector::ZERO, Some(controller), trace::WORLD)
                .is_none_or(|(hit, _)| hit == Some(other))
        };
        let location = self.store.vector(other, Prop::Location);
        let offset = location - self.store.vector(target, Prop::Location);
        let distance_squared = offset.dot(offset);
        let radius = self.store.float_of(other, Prop::CollisionRadius);
        if self.store.object_of(controller, Prop::Enemy) == Some(other) {
            let eyes = [location[0], location[1], location[2] + self.store.float_of(other, Prop::BaseEyeHeight)];
            if clear(self, location) || clear(self, eyes.into()) {
                let now = self.level.map_or(0.0, |level| self.store.float_of(level, Prop::TimeSeconds));
                self.store.set(controller, Prop::LastSeenTime, Value::Float(now));
                self.set_vector(controller, Prop::LastSeeingPos, self.store.vector(target, Prop::Location));
                self.set_vector(controller, Prop::LastSeenPos, location);
                self.store.set(controller, Prop::bEnemyInfoValid, Value::Bool(true));
                return true;
            }
        } else {
            if clear(self, location) {
                return true;
            }
            let player = self.store.flag_of(controller, Prop::bIsPlayer);
            if distance_squared > SIGHT_FAR_SQUARED || ((!player || !self.store.is_a(other, Kind::Pawn)) && distance_squared > SIGHT_NEAR_SQUARED) {
                return false;
            }
            let los_flag = self.store.flag_of(controller, Prop::bLOSflag);
            if check == SightCheck::Full || !los_flag {
                let head = [location[0], location[1], location[2] + self.store.float_of(other, Prop::CollisionHeight) * SIGHT_HEAD];
                if clear(self, head.into()) {
                    return true;
                }
            }
            if check == SightCheck::Periodic && !los_flag {
                return false;
            }
        }
        if radius * radius / distance_squared < SIGHT_SIDE_RATIO {
            return false;
        }
        let Vector { x, y, z } = location;
        let points = [Vector::new(x - radius, y + radius, z), Vector::new(x + radius, y + radius, z), Vector::new(x - radius, y - radius, z), Vector::new(x + radius, y - radius, z)];
        let (mut nearest, mut farthest) = (0, 0);
        let (mut min, mut max) = (points[0].dot(points[0]), points[0].dot(points[0]));
        for (index, point) in points.iter().enumerate().skip(1) {
            let size = (*point).dot(*point);
            if size > max {
                (max, farthest) = (size, index);
            } else if size < min {
                (min, nearest) = (size, index);
            }
        }
        (0..3).any(|index| index != nearest && index != farthest && clear(self, points[index]))
    }

    pub(crate) fn player_can_see_me(&self, actor: ObjectId) -> bool {
        let now = self.level.map_or(0.0, |level| self.store.float_of(level, Prop::TimeSeconds));
        now - self.store.float_of(actor, Prop::LastRenderTime) < SEEN_SECONDS
    }

    pub(crate) fn sight_paused(&self) -> bool {
        self.level.is_some_and(|level| self.store.object_of(level, Prop::Pauser).is_some())
    }

    pub(crate) fn controller_sight(&mut self, controller: ObjectId, delta: f32) -> Result<(), Error> {
        if self.sight_paused() || self.store.flag_of(controller, Prop::bStasis) {
            return Ok(());
        }
        let mut counter = self.store.float_of(controller, Prop::SightCounter);
        if counter < 0.0 {
            let gain = if self.is_probing(controller, EProbe::EnemyNotVisible as u32)? {
                self.check_enemy_visible(controller)?;
                // This event can set SightCounter through script or an alias.
                counter = self.store.float_of(controller, Prop::SightCounter);
                SIGHT_CHECK_SECONDS
            } else {
                SIGHT_IDLE_SECONDS
            };
            self.store.set(controller, Prop::SightCounter, Value::Float(counter + gain));
            // Preserve the storage conversion for custom property layouts.
            counter = self.store.float_of(controller, Prop::SightCounter);
        }
        self.store.set(controller, Prop::SightCounter, Value::Float(counter - delta));
        if self.store.is_deleted(controller) {
            return Ok(());
        }
        if let Some(pawn) = self.store.object_of(controller, Prop::Pawn).filter(|&p| !self.store.is_deleted(p))
            && !self.store.flag_of(pawn, Prop::bHidden)
            && !self.store.flag_of(pawn, Prop::bAmbientCreature)
        {
            self.show_self(controller)?;
        }
        Ok(())
    }

    pub(crate) fn check_monitored_pawn(&mut self, controller: ObjectId) -> Result<(), Error> {
        let Some(monitored) = self.store.object_of(controller, Prop::MonitoredPawn) else { return Ok(()) };
        let pawn = self.store.object_of(controller, Prop::Pawn).filter(|&p| !self.store.is_deleted(p));
        let alert = match pawn {
            Some(pawn) if !self.store.is_deleted(monitored) && self.store.object_of(monitored, Prop::Controller).is_some() => {
                let reach = self.store.float_of(controller, Prop::MonitorMaxDistSq);
                let start = self.store.vector(controller, Prop::MonitorStartLoc);
                let (at, location) = (self.store.vector(pawn, Prop::Location), self.store.vector(monitored, Prop::Location));
                let velocity = self.store.vector(monitored, Prop::Velocity);
                let apart = (location - at).dot(location - at);
                apart > reach
                    || (location - start).dot(location - start) > reach * MONITOR_NEAR
                    || (velocity.dot(velocity) > self.store.float_of(monitored, Prop::GroundSpeed) * MONITOR_SPEED && velocity.dot(start - at) > 0.0 && apart > reach * MONITOR_NEAR)
            }
            _ => true,
        };
        if alert {
            self.event(controller, crate::states::Event::MonitoredPawnAlert, Vec::new())?;
        }
        Ok(())
    }

    pub(crate) fn player_sight(&mut self, controller: ObjectId, delta: f32) -> Result<(), Error> {
        if self.sight_paused() {
            return Ok(());
        }
        let dilation = self.time_dilation();
        let seconds = if dilation > 0.0 { delta / dilation } else { delta };
        let counter = self.store.float_of(controller, Prop::SightCounter);
        let counter = if counter < 0.0 { counter + SIGHT_IDLE_SECONDS } else { counter };
        self.store.set(controller, Prop::SightCounter, Value::Float(counter - seconds));
        let Some(pawn) = self.store.object_of(controller, Prop::Pawn).filter(|&p| !self.store.is_deleted(p)) else { return Ok(()) };
        if !self.store.flag_of(pawn, Prop::bHidden) {
            self.show_self(controller)?;
        }
        Ok(())
    }

    fn check_enemy_visible(&mut self, controller: ObjectId) -> Result<(), Error> {
        let Some(enemy) = self.store.object_of(controller, Prop::Enemy) else { return Ok(()) };
        if !self.line_of_sight_to(controller, enemy, SightCheck::Full) {
            self.event(controller, crate::states::Event::EnemyNotVisible, Vec::new())?;
        }
        Ok(())
    }

    fn show_self(&mut self, controller: ObjectId) -> Result<(), Error> {
        if self.dev_unseen410 && self.player() == Some(controller) { return Ok(()); }
        self.walk_sight(controller, Self::notify_sight_observer)
    }

    fn sight_head(&self) -> Option<ObjectId> {
        self.level.and_then(|level| self.store.object_of(level, Prop::ControllerList))
    }

    // The observer returns true whenever script may have changed the chain
    // or its filters. Native visibility changes only LOS and stimulus fields.
    fn walk_sight(
        &mut self,
        controller: ObjectId,
        mut notify: impl FnMut(&mut Self, ObjectId, ObjectId, bool) -> Result<bool, Error>,
    ) -> Result<(), Error> {
        let mut next = self.sight_head();
        let mut player = self.store.flag_of(controller, Prop::bIsPlayer);
        let mut visited = 0;
        let mut indexed = !self.diagnostics.count_work
            && next.is_some_and(|head| self.sight_refresh95(head));
        while let Some(current) = next {
            if visited == MAX_CONTROLLERS { break; }
            if indexed {
                let sight = &self.store.objects.sight95;
                if let Some(start) = sight.position(current) {
                    let Some(index) = sight.next_watcher(start, player) else { break };
                    visited += index - start + 1;
                    if visited > MAX_CONTROLLERS { break; }
                    let other = sight.nodes[index];
                    if other != controller && notify(self, controller, other, player)? {
                        player = self.store.flag_of(controller, Prop::bIsPlayer);
                        // Continue from the current observer's live successor.
                        // The callback can detach that observer from the head,
                        // or run a nested sight pass that changes the index.
                        next = self.store.object_of(other, Prop::nextController);
                        indexed = visited < MAX_CONTROLLERS && next.is_some()
                            && self.sight_head().is_some_and(|head| self.sight_refresh95(head));
                    } else {
                        next = self.store.objects.sight95.nodes.get(index + 1).copied();
                    }
                    continue;
                }
                indexed = false;
            }

            visited += 1;
            if !player {
                if let Some(link) = self.store.object(current).nonplayer_link48 {
                    next = Some(ObjectId(u32::from(link.get() - 1)));
                    continue;
                }
                if !self.store.flag_of(current, Prop::bIsPlayer) {
                    next = self.store.object_of(current, Prop::nextController);
                    self.store.objects[current.0 as usize].nonplayer_link48 = next
                        .and_then(|id| u16::try_from(id.0).ok())
                        .and_then(|id| id.checked_add(1))
                        .and_then(std::num::NonZeroU16::new);
                    continue;
                }
            }
            if current != controller && self.store.float_of(current, Prop::SightCounter) < 0.0
                && notify(self, controller, current, player)?
            {
                player = self.store.flag_of(controller, Prop::bIsPlayer);
            }
            next = self.store.object_of(current, Prop::nextController);
        }
        Ok(())
    }

    fn notify_sight_observer(
        &mut self, controller: ObjectId, other: ObjectId, player: bool,
    ) -> Result<bool, Error> {
        let (probe, event) = if player { (EProbe::SeePlayer, crate::states::Event::SeePlayer) }
            else { (EProbe::SeeMonster, crate::states::Event::SeeMonster) };
        if self.is_probing(other, probe as u32)?
            && let Some(pawn) = self.store.object_of(controller, Prop::Pawn)
            && self.see_pawn(other, pawn, SightCheck::Periodic)
        {
            self.event(other, event, [Value::Object(Some(pawn))])?;
            return Ok(true);
        }
        Ok(false)
    }

    pub(crate) fn is_player(&self, pawn: ObjectId) -> bool {
        self.store.object_of(pawn, Prop::Controller).is_some_and(|controller| self.store.flag_of(controller, Prop::bIsPlayer))
    }

    fn collect_controllers90(&self, list: &mut Vec<ObjectId>) {
        std::thread_local! { static SEEN80:std::cell::Cell<FxHashSet<ObjectId>>=std::cell::Cell::new(FxHashSet::default()); }
        let mut seen=SEEN80.take();
        list.clear();
        list.reserve(seen.len().min(1024));
        seen.clear();
        let mut next = self.level.and_then(|level| self.store.object_of(level, Prop::ControllerList));
        while let Some(controller) = next {
            if !seen.insert(controller) {
                break;
            }
            list.push(controller);
            next = self.store.object_of(controller, Prop::nextController);
        }
        SEEN80.set(seen);
    }

    pub(crate) fn any_controller(&self, test: impl FnMut(ObjectId) -> bool) -> bool {
        let first = self.level.and_then(|level| self.store.object_of(level, Prop::ControllerList));
        std::iter::successors(first, |&controller| self.store.object_of(controller, Prop::nextController)).take(MAX_CONTROLLERS).any(test)
    }
}

fn watched(trigger: Vector, reach: f32, eye: Vector, look: Vector, seen: Vector, cone: f32) -> bool {
    (eye - trigger).size_squared() < reach * reach && (seen - eye).safe_normal().dot(look) > cone
}

impl<L: LoaderRef> Vm<L> {
    pub(crate) fn line_of_sight_trigger_tick42(&mut self, trigger: ObjectId) -> Result<(), Error> {
        if let Some(player) = self.player_seeing42(trigger) {
            self.event(trigger, "PlayerSeesMe", [Value::Object(Some(player))])?;
        }
        let now = self.level.map_or(0.0, |level| self.store.float_of(level, Prop::TimeSeconds));
        self.store.set(trigger, "OldTickTime", Value::Float(now));
        Ok(())
    }

    fn player_seeing42(&mut self, trigger: ObjectId) -> Option<ObjectId> {
        let seen = self.store.object_of(trigger, "SeenActor").filter(|&seen| !self.store.is_deleted(seen))?;
        if !self.store.flag_of(trigger, "bEnabled") || self.store.flag_of(trigger, "bTriggered")
            || self.store.float_of(seen, Prop::LastRenderTime) < self.store.float_of(trigger, "OldTickTime") {
            return None;
        }
        let player = self.player()?;
        let viewer = self.store.object_of(player, Prop::ViewTarget)
            .or_else(|| self.store.object_of(player, Prop::Pawn)).unwrap_or(player);
        let eye = self.store.vector(viewer, Prop::Location);
        let seen_at = self.store.vector(seen, Prop::Location);
        let in_view = watched(self.store.vector(trigger, Prop::Location), self.store.float_of(trigger, "MaxViewDist"),
            eye, self.store.rotator_of(player, Prop::Rotation).vector(), seen_at, self.store.float_of(trigger, "RequiredViewDir"));
        (in_view && !self.any_hit(eye, seen_at, Vector::ZERO, Some(trigger), trace::WORLD)).then_some(player)
    }
}
#[test]
fn sound90_refreshes_points_after_callback_and_rechecks_ears() {
    let mut sound = Sound84::default();
    let mut probes = 0;
    let mut ears = 0;
    for (i, x) in [0.0, 0.0, -0.0, 1.0, 1.0].into_iter().enumerate() {
        let point = Vector::new(x, 0.0, 0.0);
        let maker = Vector::new(i as f32, 0.0, 0.0);
        sound.prepare(maker, std::iter::once(point));
        sound.rank(Vector::ZERO, 100.0);
        assert_eq!(sound.ranked[0].0, ((x-i as f32).powi(2) + x*x) as i32);
        assert_eq!(sound.audible(|v| { probes += 1; v.x == 0.0 },
            |_| { ears += 1; i != 1 }), i == 0 || i == 2);
    }
    assert_eq!((probes, ears), (3, 3));
    sound.prepare(Vector::ZERO, std::iter::empty());
    assert!(sound.points.is_empty());
}
