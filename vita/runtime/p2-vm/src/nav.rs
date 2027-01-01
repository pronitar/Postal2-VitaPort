// NPC42: selected 0.7.0 behaviours on the 4.1 VM.
use std::cmp::Reverse;
use std::collections::BinaryHeap;

use p2_math::Vector;
use rustc_hash::FxHashMap;
use crate::enums::{EPhysics, EProbe};
use crate::native_id::Native;
use crate::Prop;
use crate::interp::float;
use crate::natives::{bool_arg, float_arg, given, object_arg, vec3};
use crate::physics::{MAX_STEP_HEIGHT, MIN_FLOOR_Z, MoveHit, Sweep, SweepAgainst, nearly_zero};
use crate::{ClassNames, Error, Kind, LoaderRef, ObjectId, ObjectStore, Value, Vm};

const LADDER_VOLUME: &str = "LadderVolume";

const UNVISITED: i32 = 10_000_000;
const ANCHOR_DISTANCE_SQUARED: i32 = 1_440_000;
const ANCHOR_CELL: f32 = 1200.0;
const ANCHOR_REACH: f32 = 1201.0;
const ANCHOR_GRID_LIMIT: f32 = 1_048_576.0;
const REACH_DISTANCE_SQUARED: f32 = 1_440_000.0;
const ANCHOR_SHORTCUT_MAX_RADIUS: f32 = 120.0;
const ANCHOR_SHORTCUT_MIN_REACH: f32 = 48.0;
const PICKUP_RESPAWN_WAIT: f32 = 5.0;
const WALK_STEPS: usize = 100;
pub(crate) const WALK_MIN_MOVE: f32 = 4.1;
const WALK_MIN_LAST_MOVE: f32 = 8.0;
const FLY_STEP: f32 = 200.0;
const FLOOR_DROP: f32 = MAX_STEP_HEIGHT + 2.0;
const HAND_OFFS: u32 = 64;
const SWIM_EXIT_HEIGHT: f32 = 78.0 + MAX_STEP_HEIGHT;
const SKIP_ANCHOR_DISTANCE: f32 = 1200.0;
const SKIP_ANCHOR_SHARE: f32 = 0.85;
const R_FORCED: i32 = 256;
const ROUTE_CACHE: usize = 16;
const GOAL_LIST: usize = 4;

#[derive(Debug, Clone)]
struct Spec {
    object: ObjectId,
    end: usize,
    distance: i32,
    radius: i32,
    height: i32,
    flags: i32,
    max_landing: i32,
    forced: bool,
}

#[derive(Debug, Clone, Copy)]
struct NavLayout82 {
    class: crate::ClassId,
    end: u32,
    extra: u32,
    cost: u32,
    blocked: u32,
    door: bool,
}


// Direct index by destination. Never reuse live properties across searches
// or script calls. Locked doors still depend on the approach direction.
#[derive(Debug, Default)]
struct EdgeReads84 {
    epoch: u32,
    slots: Vec<(u32, (bool, i32))>,
}

impl EdgeReads84 {
    #[inline]
    fn invalidate(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        if self.epoch == 0 {
            self.slots.fill((0, (false, 0)));
            self.epoch = 1;
        }
    }

    #[inline]
    fn read(&mut self, end: usize, fetch: impl FnOnce() -> (bool, i32)) -> (bool, i32) {
        let slot = &mut self.slots[end];
        if slot.0 != self.epoch {
            *slot = (self.epoch, fetch());
        }
        slot.1
    }
}

#[test]
fn edge84_matches_live_reads_across_callbacks_and_wrap() {
    let mut cache = EdgeReads84::default();
    cache.slots.resize(128, (0, (false, 0)));
    let mut reads = 0;
    for pass in 0..16 {
        if pass == 1 { cache.epoch = u32::MAX; }
        cache.invalidate();
        for i in 0..1024 {
            let end = (i * 13) % 128;
            let live = ((end + pass) % 7 == 0, end as i32 - pass as i32);
            assert_eq!(cache.read(end, || { reads += 1; live }), live);
        }
    }
    assert_eq!(reads, 16 * 128);
}

impl Node {
    #[inline]
    fn reset_clean020(&self, store:&ObjectStore)->bool {
        if let Some((layout,words))=self.live82(store)
            && let (Some(&0),Some(extra),Some(cost))=(words.get(layout.end as usize),
                words.get(layout.extra as usize),words.get(layout.cost as usize)) {
            return extra==cost
        }
        false
    }

    #[inline]
    fn live82<'a>(&self, store: &'a ObjectStore) -> Option<(NavLayout82, &'a [u32])> {
        let layout = self.layout82?;
        let object = store.object(self.actor);
        if object.class != Some(layout.class) { return None; }
        Some((layout, &object.mem().words))
    }

    #[inline]
    fn blocked82(&self, store: &ObjectStore) -> bool {
        if let Some((layout, words)) = self.live82(store)
            && let Some(&value) = words.get(layout.blocked as usize) {
            return value != 0;
        }
        store.flag_of(self.actor, Prop::bBlocked)
    }

    #[inline]
    fn endpoint82(&self, store: &ObjectStore) -> (bool, bool) {
        if let Some((layout, words)) = self.live82(store)
            && let (Some(&end), Some(&blocked)) =
                (words.get(layout.end as usize), words.get(layout.blocked as usize)) {
            return (end != 0, blocked != 0);
        }
        (store.flag_of(self.actor, Prop::bEndPoint), store.flag_of(self.actor, Prop::bBlocked))
    }

    #[inline]
    fn edge82(&self, store: &ObjectStore) -> (bool, i32) {
        if let Some((layout, words)) = self.live82(store)
            && let Some(&cost) = words.get(layout.cost as usize) {
            return (layout.door, cost as i32);
        }
        (store.is_a(self.actor, Kind::Door), store.int_of(self.actor, Prop::cost))
    }
}

#[derive(Debug, Clone)]
struct Node {
    actor: ObjectId,
    layout82: Option<NavLayout82>,
    location: Vector,
    radius: f32,
    height: f32,
    specs: Vec<Spec>,
}

#[derive(Debug, Default)]
struct Search {
    weight: Vec<i32>,
    previous: Vec<Option<usize>>,
    touched90: Vec<usize>,
}

impl Search {
    #[inline]
    fn assign90(&mut self, i: usize, value: i32) {
        if self.weight[i] == UNVISITED && self.touched90.len() < self.weight.len() / 8 {
            self.touched90.push(i);
        }
        self.weight[i] = value;
    }

    fn clear(&mut self, count: usize) {
        // Keep searches share this list, including any overwritten start.
        // Dense searches stop recording at the threshold and reset in bulk.
        if self.weight.len() == count && self.touched90.len() < count / 8 {
            for i in self.touched90.drain(..) {
                self.weight[i] = UNVISITED;
                self.previous[i] = None;
            }
            return;
        }
        self.touched90.clear();
        self.weight.clear();
        self.weight.resize(count, UNVISITED);
        self.previous.clear();
        self.previous.resize(count, None);
    }
}

struct Searched {
    best: usize,
    best_weight: f32,
    search: Search,
}

#[derive(Debug, Default)]
pub(crate) struct Graph {
    nodes: Vec<Node>,
    index: FxHashMap<ObjectId, usize>,
    cells: FxHashMap<(i32, i32), Vec<usize>>,
    wide: Vec<usize>,
    search: Search,
    reads84: EdgeReads84,
    queue82: BinaryHeap<Reverse<(i32, usize)>>,
    route90: Vec<(ObjectId, Vector, usize)>,
    special_paths: [Option<ObjectId>; GOAL_LIST],
    armed020: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum PathGoal {
    Initial,
    Intermediate,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PathReset {
    Clear,
    Keep,
}

fn path_reset(args: &[Value], n: usize) -> PathReset {
    if !given(args, n) || bool_arg(args, n) { PathReset::Clear } else { PathReset::Keep }
}

fn note_goal(goals: &mut [Option<ObjectId>; GOAL_LIST], goal: Option<ObjectId>) {
    if let Some(slot) = goals.iter_mut().find(|slot| **slot == goal || slot.is_none()) {
        *slot = goal;
    }
}

fn first_visit(paths: &mut [Option<ObjectId>; GOAL_LIST], path: Option<ObjectId>) -> bool {
    for slot in paths.iter_mut() {
        if slot.is_none() {
            *slot = path;
            return true;
        }
        if *slot == path {
            return false;
        }
    }
    true
}

fn goal_list(store: &ObjectStore, controller: ObjectId) -> [Option<ObjectId>; GOAL_LIST] {
    let mut goals = [None; GOAL_LIST];
    if let Some(Value::Array(list)) = store.get(controller, Prop::GoalList) {
        for (goal, value) in goals.iter_mut().zip(list) {
            if let Value::Object(object) = value {
                *goal = object;
            }
        }
    }
    goals
}

fn set_goal_list(store: &mut ObjectStore, controller: ObjectId, goals: [Option<ObjectId>; GOAL_LIST]) {
    store.set(controller, Prop::GoalList, Value::Array(goals.map(Value::Object).to_vec()));
}

fn anchor_cell(v: f32) -> i32 {
    (v / ANCHOR_CELL).floor() as i32
}

fn gridded(location: Vector) -> bool {
    location.x.abs() < ANCHOR_GRID_LIMIT && location.y.abs() < ANCHOR_GRID_LIMIT && location.z.is_finite()
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Evaluator {
    EndPoint,
    Random,
    Inventory(f32),
}

#[derive(Clone, Copy)]
struct FoundRoute<'a> {
    best: usize,
    weight: &'a [i32],
    previous: &'a [Option<usize>],
    start_distance: f32,
    end_distance: f32,
}

impl Graph {
    fn nodes_near(&self, store: &ObjectStore, location: Vector) -> Vec<usize> {
        let anchor = |i: usize| {
            let node = &self.nodes[i];
            let offset = location - node.location;
            let squared = offset.dot(offset) as i32;
            (squared < ANCHOR_DISTANCE_SQUARED && !node.blocked82(store)).then_some((squared, i))
        };
        let mut near: Vec<(i32, usize)> = if gridded(location) {
            let span = |v: f32| anchor_cell(v - ANCHOR_REACH)..=anchor_cell(v + ANCHOR_REACH);
            let ys = span(location.y);
            span(location.x)
                .flat_map(|x| ys.clone().map(move |y| (x, y)))
                .filter_map(|cell| self.cells.get(&cell))
                .flatten()
                .chain(&self.wide)
                .filter_map(|&i| anchor(i))
                .collect()
        } else {
            (0..self.nodes.len()).filter_map(anchor).collect()
        };
        rank_anchors44(&mut near);
        near.into_iter().map(|(_, i)| i).collect()
    }

    fn start_route(&mut self, store: &mut ObjectStore, controller: ObjectId, found: &FoundRoute) -> Vec<(ObjectId, Vector, usize)> {
        let FoundRoute { best, weight, previous, end_distance, .. } = *found;
        // Take ownership across reachability checks so a nested search cannot
        // overwrite the snapshot. Only the front 16 plus one skip are consumed.
        let mut nodes = std::mem::take(&mut self.route90);
        nodes.clear();
        let mut n = best;
        loop {
            let node = &self.nodes[n];
            nodes.push((node.actor, node.location, n));
            if nodes.len() > previous.len() { break; }
            let Some(&Some(before)) = previous.get(n) else { break };
            n = before;
        }
        nodes.reverse();
        store.set(controller, Prop::RouteGoal, Value::Object(Some(nodes[nodes.len() - 1].0)));
        store.set(controller, Prop::RouteDist, Value::Float(weight[best] as f32 + end_distance));
        nodes
    }

    fn finish_route(&self, store: &mut ObjectStore, controller: ObjectId, pawn: ObjectId, nodes: &[(ObjectId, Vector, usize)], first: usize) {
        let cache: Vec<Value> = (0..ROUTE_CACHE).map(|i| Value::Object(nodes.get(first + i).map(|n| n.0))).collect();
        store.set(controller, Prop::RouteCache, Value::Array(cache));
        if let (Some(&(_, _, a)), Some(&(_, _, b))) = (nodes.get(first), nodes.get(first + 1))
            && let Some(spec) = self.nodes[a].specs.iter().find(|s| s.end == b)
        {
            let radius = spec.radius as f32;
            store.set(pawn, Prop::NextPathRadius, Value::Float(radius));
        }
    }
}


// An unblocked path node does not imply both sides of a door are unlocked.
// Match SplitMover.PickMoverPathAndCheckLock without changing the lock.
fn locked_door_approach(store: &ObjectStore, node: ObjectId, from: Vector, flags: i32) -> bool {
    let Some(door) = store.object_of(node, Prop::MyDoor) else { return false };
    if !store.is_a(door, "DoorMover") || !store.flag_of(door, "bClosed") {
        return false;
    }
    let front = store.flag_of(door, "LockedFront");
    let back = store.flag_of(door, "LockedBack");
    if !front && !back { return false; }
    if flags & 16 == 0 || (front && back) || store.int_of(door, "BoardNum") != 0
        || store.flag_of(door, "bDamageTriggered") || store.flag_of(door, "bUseTriggered") {
        return true;
    }
    let hinge = (store.vector(door, Prop::Location) - from).dot(store.rotator_of(door, Prop::Rotation).vector());
    if hinge > 0.0 { back } else { front }
}

fn read_graph(store: &ObjectStore, level: Option<ObjectId>) -> Graph {
    let mut graph = Graph::default();
    let mut current = level.and_then(|level| store.object_of(level, Prop::NavigationPointList));
    let mut actors = Vec::new();
    while let Some(nav) = current {
        if graph.index.contains_key(&nav) {
            break;
        }
        graph.index.insert(nav, actors.len());
        actors.push(nav);
        current = store.object_of(nav, Prop::nextNavigationPoint);
    }
    for &actor in &actors {
        let specs = match store.get(actor, Prop::PathList) {
            Some(Value::Array(list)) => list
                .iter()
                .filter_map(|v| if let &Value::Object(Some(spec)) = v { Some(spec) } else { None })
                .filter_map(|spec| {
                    let end = *graph.index.get(&store.object_of(spec, Prop::End)?)?;
                    Some(Spec {
                        object: spec,
                        end,
                        distance: store.int_of(spec, "Distance"),
                        radius: store.int_of(spec, Prop::CollisionRadius),
                        height: store.int_of(spec, Prop::CollisionHeight),
                        flags: store.int_of(spec, Prop::reachFlags),
                        max_landing: store.int_of(spec, Prop::MaxLandingVelocity),
                        forced: store.flag_of(spec, Prop::bForced),
                    })
                })
                .collect(),
            _ => Vec::new(),
        };
        let layout82 = store.object(actor).class.and_then(|cl| {
            use crate::{PropertyName, memory::Shape};
            let (flag,Shape::Bool)=Prop::bEndPoint.word_in(store,cl)? else{return None};
            let (extra,Shape::Int)=Prop::ExtraCost.word_in(store,cl)? else{return None};
            let (cost,Shape::Int)=Prop::cost.word_in(store,cl)? else{return None};
            let (blocked, Shape::Bool) = Prop::bBlocked.word_in(store, cl)? else { return None };
            Some(NavLayout82 {
                class: cl, end: flag, extra, cost, blocked,
                door: store.is_a(actor, Kind::Door),
            })
        });
        graph.nodes.push(Node {
            actor, layout82,
            location: store.vector(actor, Prop::Location),
            radius: store.float_of(actor, Prop::CollisionRadius),
            height: store.float_of(actor, Prop::CollisionHeight),
            specs,
        });
    }
    for (i, node) in graph.nodes.iter().enumerate() {
        if gridded(node.location) {
            graph.cells.entry((anchor_cell(node.location.x), anchor_cell(node.location.y))).or_default().push(i);
        } else {
            graph.wide.push(i);
        }
    }
    graph
}

pub(crate) fn move_flags(store: &ObjectStore, pawn: ObjectId) -> i32 {
    let controller = store.object_of(pawn, Prop::Controller);
    let pawn_flag = |name: Prop| i32::from(store.flag_of(pawn, name));
    let controller_flag = |name: Prop| controller.map_or(0, |c| i32::from(store.flag_of(c, name)));
    pawn_flag(Prop::bCanWalk)
        | pawn_flag(Prop::bCanFly) << 1
        | pawn_flag(Prop::bCanSwim) << 2
        | pawn_flag(Prop::bCanJump) << 3
        | controller_flag(Prop::bCanOpenDoors) << 4
        | controller_flag(Prop::bCanDoSpecial) << 5
        | pawn_flag(Prop::bCanClimbLadders) << 6
        | controller_flag(Prop::bIsPlayer) << 9
        | R_FORCED
}

fn build_node_lists(store: &mut ObjectStore, class_names: &ClassNames, game: ObjectId, homes: bool,
                    path_order45: &FxHashMap<ObjectId, usize>) {
    let (path_node, home_node) = (class_names.path_node, class_names.home_node);
    let mut nodes: Vec<ObjectId> = store
        .actor_ids
        .iter()
        .copied()
        .filter(|&o| store.is_a(o, path_node) && !store.is_deleted(o) && store.is_a(o, home_node) == homes)
        .collect();
    // Windows 5100 links paths in level order. Home nodes preserve that order
    // within each tag. Do this once per list, never when walking or resuming a save.
    if !path_order45.is_empty() {
        nodes.sort_by_key(|id| path_order45.get(id).copied().unwrap_or(usize::MAX));
    }
    let mut lists: Vec<Vec<ObjectId>> = Vec::new();
    for node in nodes {
        let tag = store.get(node, Prop::Tag);
        let found = lists.iter().position(|list| !homes || store.get(list[0], Prop::Tag) == tag);
        match found {
            Some(list) => lists[list].push(node),
            None => lists.push(vec![node]),
        }
    }
    let mut entries = Vec::new();
    for list in &lists {
        for (i, &node) in list.iter().enumerate() {
            store.set(node, Prop::NextNode, Value::Object(Some(list[(i + 1) % list.len()])));
        }
        entries.push(Value::Struct(vec![Value::Object(Some(list[0])), Value::Int(list.len() as i32)]));
    }
    if homes {
        store.set(game, Prop::HomeNodeLists, Value::Array(entries));
    } else if let Some(entry) = entries.pop() {
        store.set(game, Prop::PathNodeList, entry);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum LineOfSight {
    Unknown,
    Known,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum AnchorCheck {
    Checked,
    Skipped,
}

fn hurt_by_volume(store: &ObjectStore, pawn: ObjectId, actor: ObjectId) -> bool {
    let mut spared = None;
    store.objects_of(actor, Prop::Touching).flatten().any(|volume| {
        store.is_a(volume, Kind::PhysicsVolume)
            && store.flag_of(volume, "bPainCausing")
            && store.object_of(volume, "DamageType") != *spared.get_or_insert_with(|| store.object_of(pawn, "ReducedDamageType"))
            && store.float_of(volume, "DamagePerSec") > 0.0
    })
}

impl<L: LoaderRef> Vm<L> {
    fn graph(&mut self) -> &Graph {
        self.nav_graph.get_or_insert_with(|| read_graph(&self.store, self.level))
    }

    pub(crate) fn nav_native(&mut self, native: Native, this: Option<ObjectId>, args: &mut [Value]) -> Result<Option<Value>, Error> {
        let Some(this) = this else { return Ok(None) };
        Ok(Some(match native {
            Native::FindPathToward => {
                let Some(goal) = object_arg(args, 0) else {
                    self.diagnostics.log.push(format!("Warning: No goal for FindPathToward by {}", self.store.object(this).path));
                    return Ok(Some(Value::Object(None)));
                };
                Value::Object(self.find_path(this, Some(goal), Vector::ZERO, path_reset(args, 1))?)
            }
            Native::FindPathTo => Value::Object(self.find_path(this, None, vec3(args.first()), path_reset(args, 1))?),
            Native::FindRandomDest => {
                let Some(pawn) = self.store.object_of(this, Prop::Pawn) else { return Ok(Some(Value::Object(None))) };
                let weight = self.find_path_toward(this, pawn, None, Vector::ZERO, Evaluator::Random, path_reset(args, 0))?;
                let goal = self.store.object_of(this, Prop::RouteGoal).filter(|&g| weight > 0.0 && self.store.is_a(g, Kind::NavigationPoint));
                Value::Object(goal)
            }
            Native::FindBestInventoryPath => {
                let Some(pawn) = self.store.object_of(this, Prop::Pawn) else { return Ok(Some(Value::Object(None))) };
                let weight = self.find_path_toward(this, pawn, None, Vector::ZERO, Evaluator::Inventory(float_arg(args, 0)), PathReset::Clear)?;
                if let Some(min_weight) = args.first_mut() {
                    *min_weight = Value::Float(weight);
                }
                Value::Object(if weight > 0.0 { self.set_path(this, pawn, PathGoal::Initial)? } else { None })
            }
            Native::actorReachable => {
                let reachable = match (self.store.object_of(this, Prop::Pawn), object_arg(args, 0)) {
                    (Some(pawn), Some(target)) => self.actor_reachable(pawn, target, LineOfSight::Unknown, AnchorCheck::Checked),
                    _ => {
                        self.diagnostics.log.push(format!("Warning: No pawn or goal for ActorReachable by {}", self.store.object(this).path));
                        false
                    }
                };
                Value::Bool(reachable)
            }
            Native::pointReachable => {
                let reachable = match self.store.object_of(this, Prop::Pawn) {
                    Some(pawn) => self.point_reachable(pawn, vec3(args.first()), false),
                    None => false,
                };
                Value::Bool(reachable)
            }
            Native::ClearPaths => {
                if self.store.object_of(this, Prop::Pawn).is_some() {
                    self.clear_paths();
                }
                return Ok(None);
            }
            Native::BuildPathNodeLists | Native::BuildHomeNodeLists => {
                build_node_lists(&mut self.store, &self.script.lookups.class_names, this, native == Native::BuildHomeNodeLists, &self.path_order45);
                return Ok(None);
            }
            _ => return Err(Error::UnknownNative(format!("{native:?}"))),
        }))
    }

    pub(crate) fn clear_paths(&mut self) {
        self.graph();
        let Some(graph) = &mut self.nav_graph else { return };
        graph.search.clear(graph.nodes.len());
        let (valid,mut changed)=self.store.objects.karma92.take_nav020();
        let incremental=graph.armed020 && valid && !self.diagnostics.count_work;
        // A node is queued only once on its first writable access. Restore
        // graph order even if scripts edited the nodes in another order.
        if incremental {
            changed.retain(|id|graph.index.contains_key(id));
            changed.sort_unstable_by_key(|id|graph.index[id]);
        }
        let count=if incremental {changed.len()} else {graph.nodes.len()};
        let mut complete=true;
        for i in 0..count {
            let node=if incremental {&graph.nodes[graph.index[&changed[i]]]} else {&graph.nodes[i]};
            let actor=node.actor;
            if !node.reset_clean020(&self.store) {
                if self.store.flag_of(actor, Prop::bEndPoint) {
                    self.store.set(actor, Prop::bEndPoint, Value::Bool(false));
                }
                let extra=self.store.int_of(actor, Prop::ExtraCost);
                if self.store.int_of(actor, Prop::cost)!=extra {
                    self.store.set(actor, Prop::cost, Value::Int(extra));
                }
                // Unexpected packages, substituted classes and missing properties
                // retain the original full pass. No stale value may enter the cache.
                if !node.reset_clean020(&self.store) {complete=false;continue}
            }
            complete &= self.store.objects.karma92.watch020(actor);
        }
        graph.armed020=complete;
        self.store.objects.karma92.finish_nav020(changed,complete);
    }

    pub(crate) fn find_path(&mut self, controller: ObjectId, goal: Option<ObjectId>, location: Vector, reset: PathReset) -> Result<Option<ObjectId>, Error> {
        let Some(pawn) = self.store.object_of(controller, Prop::Pawn) else {
            self.diagnostics.log.push(format!("Warning: No pawn for FindPath by {}", self.store.object(controller).path));
            return Ok(None);
        };
        self.store.set(controller, Prop::PendingMover, Value::Object(None));
        self.store.set(controller, Prop::bPreparingMove, Value::Bool(false));
        let weight = self.find_path_toward(controller, pawn, goal, location, Evaluator::EndPoint, reset)?;
        if weight <= 0.0 {
            return Ok(None);
        }
        self.set_path(controller, pawn, PathGoal::Initial)
    }

    fn set_path(&mut self, controller: ObjectId, pawn: ObjectId, goal: PathGoal) -> Result<Option<ObjectId>, Error> {
        let mut best = match self.store.element_of(controller, Prop::RouteCache, 0) {
            Some(Value::Object(next)) => next,
            _ => None,
        };
        if !self.valid_anchor(pawn) {
            return Ok(best);
        }
        let route_goal = self.store.object_of(controller, Prop::RouteGoal);
        let mut goals = goal_list(&self.store, controller);
        match goal {
            PathGoal::Intermediate => {
                note_goal(&mut goals, route_goal);
                set_goal_list(&mut self.store, controller, goals);
            }
            PathGoal::Initial => {
                self.nav_graph.get_or_insert_with(Graph::default).special_paths = [None; GOAL_LIST];
                if route_goal != goals[0] {
                    set_goal_list(&mut self.store, controller, [route_goal, None, None, None]);
                } else if goals[1].is_some() {
                    let last = goals[1..].iter().take_while(|g| g.is_some()).count();
                    if let Some(detour) = goals[last] {
                        if self.actor_reachable(pawn, detour, LineOfSight::Unknown, AnchorCheck::Checked) {
                            goals[last] = None;
                            set_goal_list(&mut self.store, controller, goals);
                            return Ok(Some(detour));
                        }
                        if self.find_path_toward(controller, pawn, Some(detour), Vector::ZERO, Evaluator::EndPoint, PathReset::Clear)? > 0.0 {
                            best = self.set_path(controller, pawn, PathGoal::Intermediate)?;
                        }
                    }
                }
            }
        }
        if !first_visit(&mut self.nav_graph.get_or_insert_with(Graph::default).special_paths, best) {
            return Ok(best);
        }
        match best {
            Some(path) => self.handle_special(controller, pawn, path),
            None => Ok(None),
        }
    }

    fn handle_special(&mut self, controller: ObjectId, pawn: ObjectId, path: ObjectId) -> Result<Option<ObjectId>, Error> {
        if !self.store.flag_of(controller, Prop::bCanDoSpecial) || goal_list(&self.store, controller)[GOAL_LIST - 1].is_some() {
            return Ok(Some(path));
        }
        let Some(Value::Object(Some(goal))) = self.event_value(path, crate::states::Event::SpecialHandling, [Value::Object(Some(pawn))])? else {
            return Ok(Some(path));
        };
        if goal == path {
            return Ok(Some(path));
        }
        if self.actor_reachable(pawn, goal, LineOfSight::Unknown, AnchorCheck::Checked) {
            return Ok(Some(goal));
        }
        if self.find_path_toward(controller, pawn, Some(goal), Vector::ZERO, Evaluator::EndPoint, PathReset::Clear)? > 0.0 {
            return self.set_path(controller, pawn, PathGoal::Intermediate);
        }
        Ok(Some(path))
    }

    fn breadth_path_to(&mut self, graph: &mut Graph, pawn: ObjectId, start: usize, start_weight: i32, evaluator: Evaluator) -> Result<Searched, Error> {
        let can_crouch = self.store.flag_of(pawn, Prop::bCanCrouch);
        let (radius, height) = match can_crouch {
            true => (self.store.float_of(pawn, Prop::CrouchRadius), self.store.float_of(pawn, Prop::CrouchHeight)),
            false => self.store.collision_size(pawn),
        };
        let (radius, height) = (radius as i32, height as i32);
        let max_fall = self.store.float_of(pawn, Prop::MaxFallSpeed) as i32;
        let crouch_cost = 1.1 / self.store.float_of(pawn, Prop::WalkingPct);
        let default_height = self.store.object(pawn).class.and_then(|c| self.store.default_value(c, Prop::CollisionHeight)).as_ref().map_or(0.0, float);
        let flags = move_flags(&self.store, pawn);
        let mut search = std::mem::take(&mut graph.search);
        if search.weight.len() != graph.nodes.len() {
            search.clear(graph.nodes.len());
        }
        search.assign90(start, start_weight);
        let reads = &mut graph.reads84;
        reads.slots.resize(graph.nodes.len(), (0, (false, 0)));
        reads.invalidate();
        let queue = &mut graph.queue82;
        queue.clear();
        queue.push(Reverse((start_weight, start)));
        let (mut best, mut best_weight) = (start, match evaluator { Evaluator::Inventory(least) => least, _ => 0.0 });
        let mut visits = 0;
        while let Some(Reverse((w, current))) = queue.pop() {
            if w != search.weight[current] {
                continue;
            }
            let actor = graph.nodes[current].actor;
            let node = &graph.nodes[current];
            let (value, blocked) = match evaluator {
                Evaluator::EndPoint => {
                    let (end, blocked) = node.endpoint82(&self.store);
                    (if end { 1.0 } else { 0.0 }, blocked)
                }
                Evaluator::Random => (self.rng.frand(), node.blocked82(&self.store)),
                Evaluator::Inventory(_) => {
                    let value = self.inventory_weight(actor, pawn, search.weight[current], best_weight, reads)?;
                    // The callback can change the node while evaluating it.
                    (value, node.blocked82(&self.store))
                }
            };
            if value > best_weight && !blocked {
                best_weight = value;
                best = current;
            }
            if best_weight >= 1.0 {
                break;
            }
            let over = visits > 250;
            visits += 1;
            if over {
                if best_weight > 0.0 {
                    break;
                }
                visits = 200;
            }
            if blocked || hurt_by_volume(&self.store, pawn, actor) {
                continue;
            }
            for spec in &graph.nodes[current].specs {
                let supported = spec.radius >= radius && spec.height >= height && spec.flags & flags == spec.flags && spec.max_landing <= max_fall;
                if !supported || spec.end == current {
                    continue;
                }
                let end_node = &graph.nodes[spec.end];
                let end_actor = end_node.actor;
                let (door, cost) = reads.read(spec.end, || end_node.edge82(&self.store));
                if door
                    && locked_door_approach(&self.store, end_actor, graph.nodes[current].location, flags) {
                    continue;
                }
                let edge = if spec.forced && self.store.flag_of(end_actor, Prop::bSpecialForced) {
                    let args = [Value::Object(Some(pawn)), Value::Object(Some(spec.object))];
                    reads.invalidate();
                    let special = match self.event_value(end_actor, crate::states::Event::SpecialCost, args)? {
                        Some(Value::Int(cost)) => cost,
                        _ => 0,
                    };
                    special.saturating_add(spec.distance)
                } else if (spec.height as f32) < default_height {
                    (spec.distance as f32 * crouch_cost + cost as f32) as i32
                } else {
                    cost + spec.distance
                };
                let next = search.weight[current].saturating_add(edge);
                if next < search.weight[spec.end] {
                    search.assign90(spec.end, next);
                    search.previous[spec.end] = Some(current);
                    queue.push(Reverse((next, spec.end)));
                }
            }
        }
        Ok(Searched { best, best_weight, search })
    }

    fn inventory_weight(&mut self, spot: ObjectId, pawn: ObjectId, visited: i32, best: f32, reads: &mut EdgeReads84) -> Result<f32, Error> {
        let Some(controller) = self.store.object_of(pawn, Prop::Controller).filter(|_| self.store.is_a(spot, "InventorySpot")) else { return Ok(0.0) };
        let Some(item) = self.store.object_of(spot, Prop::markedItem).filter(|&item| !self.store.is_deleted(item)) else { return Ok(0.0) };
        let ready = self.is_probing(item, EProbe::Touch as u32)? || self.store.float_of(item, Prop::LatentFloat) < PICKUP_RESPAWN_WAIT;
        let visited = visited as f32;
        if ready && best < self.store.float_of(item, Prop::MaxDesireability) / visited {
            // is_probing only reads probe masks. Only the script can change edge costs.
            reads.invalidate();
            let desire = self.event_value(controller, "Desireability", [Value::Object(Some(item))])?;
            return Ok(desire.as_ref().map_or(0.0, float) / visited);
        }
        Ok(0.0)
    }

    fn find_path_toward(&mut self, controller: ObjectId, pawn: ObjectId, goal: Option<ObjectId>, goal_location: Vector, evaluator: Evaluator, reset: PathReset) -> Result<f32, Error> {
        if self.graph().nodes.is_empty() {
            return Ok(0.0);
        }
        self.store.set(pawn, Prop::NextPathRadius, Value::Float(0.0));
        let specified_end = evaluator == Evaluator::EndPoint;
        let mut goal_location = goal_location;
        // A jumping target's last ground anchor may now be on a different floor.
        let goal = match goal {
            Some(target) if self.store.is_a(target, Kind::Pawn)
                && self.store.physics_of(target) == Some(EPhysics::Falling)
                && self.store.physics_of(pawn) != Some(EPhysics::Flying) => {
                    goal_location = self.store.vector(target, Prop::Location);
                    None
                }
            _ => goal,
        };
        let mut end_anchor = None;
        let mut end_distance = 0.0;
        if let Some(goal) = goal {
            goal_location = self.store.vector(goal, Prop::Location);
            if self.store.physics_of(pawn) == Some(EPhysics::Walking) {
                let (radius, height) = self.store.collision_size(pawn);
                let hit = self.sweep(pawn, Sweep { start: goal_location, delta: [0.0, 0.0, -1000.0].into(), radius, height }, SweepAgainst::WORLD, None);
                goal_location[2] -= 1000.0 * hit.time;
            }
            if let Some(&node) = self.graph().index.get(&goal) {
                end_anchor = Some(node);
            } else if self.store.is_a(goal, Kind::Pawn) && self.valid_anchor(goal) {
                let anchor = self.store.object_of(goal, Prop::Anchor).and_then(|a| self.graph().index.get(&a).copied());
                if let Some(anchor) = anchor {
                    end_anchor = Some(anchor);
                    end_distance = (self.graph().nodes[anchor].location - goal_location).size();
                }
            }
        }
        if !self.valid_anchor(pawn) {
            self.store.set(pawn, Prop::Anchor, Value::Object(None));
        }
        let mut anchor = self.store.object_of(pawn, Prop::Anchor).and_then(|a| self.graph().index.get(&a).copied());
        let mut start_distance = 0.0;
        if anchor.is_none() || (end_anchor.is_none() && specified_end) {
            if reset == PathReset::Clear {
                self.clear_paths();
            }
            let location = self.store.vector(pawn, Prop::Location);
            if anchor.is_none() {
                let Some(found) = self.find_start_anchor(pawn, location) else { return Ok(0.0) };
                let node = &self.graph().nodes[found];
                let (actor, node_location, node_radius) = (node.actor, node.location, node.radius);
                self.store.set(pawn, Prop::Anchor, Value::Object(Some(actor)));
                start_distance = (node_location - location).size();
                if start_distance <= node_radius + self.store.float_of(pawn, Prop::CollisionRadius) {
                    start_distance = 0.0;
                }
                anchor = Some(found);
            }
            if end_anchor.is_none() && specified_end {
                let pursue = self.store.is_a(controller, Kind::AIController)
                    && goal.is_some_and(|target| self.store.is_a(target, Kind::Pawn));
                let Some(found) = self.find_end_anchor(pawn, goal, goal_location, pursue) else {
                    if let Some(decoration) = goal.filter(|&goal| self.store.is_a(goal, crate::Kind::Decoration)) {
                        self.event(decoration, "NotReachableBy", [Value::Object(Some(pawn))])?;
                    }
                    return Ok(0.0);
                };
                end_distance = (self.graph().nodes[found].location - goal_location).size();
                end_anchor = Some(found);
            }
            let Some(start) = anchor else { return Ok(0.0) };
            if end_anchor == Some(start) && specified_end {
                return Ok(self.same_anchor_route(controller, pawn, start, goal, goal_location));
            }
        } else if reset == PathReset::Clear {
            self.clear_paths();
        }
        let Some(start) = anchor else { return Ok(0.0) };
        if let Some(end) = end_anchor {
            let end_actor = self.graph().nodes[end].actor;
            self.store.set(end_actor, Prop::bEndPoint, Value::Bool(true));
        }
        let mut graph = self.nav_graph.take().unwrap_or_default();
        let searched = self.breadth_path_to(&mut graph, pawn, start, start_distance as i32, evaluator);
        // A re-entrant SpecialCost or inventory script can build a second
        // graph and consume its own reset queue while the first is borrowed.
        if self.nav_graph.is_some(){graph.armed020=false;}
        self.nav_graph = Some(graph);
        let Searched { best, best_weight, search } = searched?;
        self.set_route_cache(controller, pawn, &FoundRoute { best, weight: &search.weight, previous: &search.previous, start_distance, end_distance });
        if let Some(graph) = &mut self.nav_graph {
            graph.search = search;
        }
        Ok(best_weight)
    }

    fn same_anchor_route(&mut self, controller: ObjectId, pawn: ObjectId, anchor: usize, goal: Option<ObjectId>, goal_location: Vector) -> f32 {
        let (node_actor, node_location) = (self.graph().nodes[anchor].actor, self.graph().nodes[anchor].location);
        let location = self.store.vector(pawn, Prop::Location);
        let first = if self.reached_destination(pawn, node_location - location, goal) {
            if goal.is_none() {
                return 0.0;
            }
            goal
        } else {
            let to_goal = (goal_location - node_location).safe_normal();
            let to_pawn = (location - node_location).safe_normal();
            if to_goal.dot(to_pawn) > 0.9 { goal } else { Some(node_actor) }
        };
        let mut cache = match self.store.get(controller, Prop::RouteCache) {
            Some(Value::Array(cache)) if !cache.is_empty() => cache,
            _ => vec![Value::Object(None); ROUTE_CACHE],
        };
        cache[0] = Value::Object(first);
        self.store.set(controller, Prop::RouteCache, Value::Array(cache));
        (goal_location - location).size()
    }

    fn find_start_anchor(&mut self, pawn: ObjectId, location: Vector) -> Option<usize> {
        let height = self.store.float_of(pawn, Prop::CollisionHeight);
        for candidate in self.nav_graph.as_ref().map_or_else(Vec::new, |graph| graph.nodes_near(&self.store, location)) {
            let node = &self.graph().nodes[candidate];
            let (actor, node_location, node_height) = (node.actor, node.location, node.height);
            let visible = !self.any_hit(location, node_location, Vector::ZERO, Some(pawn), crate::world::trace::WORLD)
                || !self.any_hit(Vector::new(location.x, location.y, location.z + height), Vector::new(node_location.x, node_location.y, node_location.z + node_height), Vector::ZERO, Some(pawn), crate::world::trace::WORLD);
            if visible && self.actor_reachable(pawn, actor, LineOfSight::Known, AnchorCheck::Skipped) {
                return Some(candidate);
            }
        }
        None
    }

    fn find_end_anchor(&mut self, pawn: ObjectId, goal: Option<ObjectId>, goal_location: Vector, pursue: bool) -> Option<usize> {
        let mut nearby = None;
        let height = self.store.float_of(pawn, Prop::CollisionHeight);
        let goal_top = Vector::new(goal_location.x, goal_location.y, goal_location.z + goal.map_or(0.0, |g| self.store.float_of(g, Prop::CollisionHeight)));
        let target = goal.map_or(goal_location, |goal| self.store.vector(goal, Prop::Location));
        for candidate in self.nav_graph.as_ref().map_or_else(Vec::new, |graph| graph.nodes_near(&self.store, goal_location)) {
            let node = &self.graph().nodes[candidate];
            let (node_location, node_height) = (node.location, node.height);
            let visible = !self.any_hit(node_location, goal_location, Vector::ZERO, Some(pawn), crate::world::trace::WORLD)
                || !self.any_hit(Vector::new(node_location.x, node_location.y, node_location.z + node_height), goal_top, Vector::ZERO, Some(pawn), crate::world::trace::WORLD);
            if !visible {
                continue;
            }
            let standing = [node_location.x, node_location.y, node_location.z + height - node_height];
            if self.walk_reachable(pawn, standing.into(), target, goal) {
                return Some(candidate);
            }
            // Only AI tracking a pawn may approach the nearest visible node.
            // This does not bypass collision or satisfy an interaction goal.
            if pursue && nearby.is_none() {
                nearby = Some(candidate);
            }
        }
        nearby
    }

    pub(crate) fn valid_anchor(&self, pawn: ObjectId) -> bool {
        let Some(anchor) = self.store.object_of(pawn, Prop::Anchor) else { return false };
        !self.store.flag_of(anchor, Prop::bBlocked)
            && self.reached_destination(pawn, self.store.vector(anchor, Prop::Location) - self.store.vector(pawn, Prop::Location), Some(anchor))
    }

    fn set_route_cache(&mut self, controller: ObjectId, pawn: ObjectId, found: &FoundRoute) {
        let nodes = self.nav_graph.get_or_insert_with(Graph::default).start_route(&mut self.store, controller, found);
        let mut first = 0;
        if let Some(&(next, next_location, _)) = nodes.get(1) {
            first = 1;
            if found.start_distance > 0.0 {
                let location = self.store.vector(pawn, Prop::Location);
                let to_pawn = (location - next_location).size();
                let along = (nodes[0].1 - next_location).size();
                let skip = to_pawn < SKIP_ANCHOR_DISTANCE
                    && to_pawn < (along + found.start_distance) * SKIP_ANCHOR_SHARE
                    && self.trace_world(next_location, location, Vector::ZERO).is_none()
                    && self.actor_reachable(pawn, next, LineOfSight::Known, AnchorCheck::Skipped);
                first = usize::from(skip);
            }
        }
        let graph = self.nav_graph.get_or_insert_with(Graph::default);
        graph.finish_route(&mut self.store, controller, pawn, &nodes, first);
        if nodes.capacity() <= 1024 { graph.route90 = nodes; }
    }

    pub(crate) fn actor_reachable(&mut self, pawn: ObjectId, target: ObjectId, sight: LineOfSight, anchor: AnchorCheck) -> bool {
        if self.store.is_deleted(target) {
            return false;
        }
        let location = self.store.vector(pawn, Prop::Location);
        let there = self.store.vector(target, Prop::Location);
        let node = self.store.object_of(target, Prop::MyMarker).filter(|_| self.store.is_a(target, crate::Kind::Pickup)).unwrap_or(target);
        let radius = self.store.float_of(pawn, Prop::CollisionRadius);
        if anchor == AnchorCheck::Checked
            && radius <= ANCHOR_SHORTCUT_MAX_RADIUS
            && self.store.is_a(node, Kind::NavigationPoint)
            && self.store.object_of(pawn, Prop::Anchor) == Some(node)
            && self.valid_anchor(pawn)
        {
            let reach = radius.max(ANCHOR_SHORTCUT_MIN_REACH);
            let offset = self.store.vector(node, Prop::Location) - location;
            if offset.x * offset.x + offset.y * offset.y < reach * reach {
                return true;
            }
        }
        let offset = there - location;
        let squared = offset.dot(offset);
        if squared > REACH_DISTANCE_SQUARED || hurt_by_volume(&self.store, pawn, target) {
            return false;
        }
        let in_water = self.store.object_of(target, Prop::PhysicsVolume).is_some_and(|volume| self.store.flag_of(volume, Prop::bWaterVolume));
        let able = if in_water { self.store.flag_of(pawn, crate::Prop::bCanSwim) } else { self.store.flag_of(pawn, Prop::bCanWalk) || self.store.flag_of(pawn, Prop::bCanFly) };
        if !able {
            return false;
        }
        if sight == LineOfSight::Unknown {
            let eyes = [location[0], location[1], location[2] + self.store.float_of(pawn, Prop::EyeHeight)];
            if self.trace_world_actor(eyes.into(), there, Vector::ZERO).is_some_and(|(actor, _)| actor != Some(target)) {
                return false;
            }
        }
        if self.store.is_a(target, Kind::Pawn) {
            let reach = radius + self.store.float_of(pawn, Prop::MeleeRange).min(radius * 1.5) + self.store.float_of(target, Prop::CollisionRadius);
            if squared <= reach * reach {
                return true;
            }
        }
        let to = self.fitted_destination(pawn, there);
        self.reachable(pawn, location, to, Some(target))
    }

    fn fitted_destination(&self, pawn: ObjectId, point: Vector) -> Vector {
        let (radius, height) = self.store.collision_size(pawn);
        let mut spot = point;
        let fits = self.store.flag_of(pawn, Prop::bCollideWorld) && crate::find_spot::find_spot(self, Vector::new(radius, radius, height), &mut spot);
        if fits { spot } else { point }
    }

    pub(crate) fn point_reachable(&mut self, pawn: ObjectId, point: Vector, known_visible: bool) -> bool {
        let location = self.store.vector(pawn, Prop::Location);
        let (dx, dy) = (point[0] - location[0], point[1] - location[1]);
        if dx * dx + dy * dy > REACH_DISTANCE_SQUARED {
            return false;
        }
        if !known_visible {
            let eyes = [location[0], location[1], location[2] + self.store.float_of(pawn, Prop::EyeHeight)];
            if self.trace_world(eyes.into(), point, Vector::ZERO).is_some() {
                return false;
            }
        }
        let to = self.fitted_destination(pawn, point);
        self.reachable(pawn, location, to, None)
    }

    fn reachable(&mut self, pawn: ObjectId, from: Vector, to: Vector, goal: Option<ObjectId>) -> bool {
        let crouches = self.store.flag_of(pawn, Prop::bCanCrouch) && !self.store.flag_of(pawn, Prop::bIsCrouched) && !self.store.is_a(pawn, crate::Kind::FPSPawn);
        let standing = self.store.collision_size(pawn);
        let crouched = (self.store.float_of(pawn, Prop::CrouchRadius), self.store.float_of(pawn, Prop::CrouchHeight));
        if !crouches || standing == crouched {
            return self.physics_reachable(pawn, from, to, goal);
        }
        let resize = |store: &mut ObjectStore, (radius, height): (f32, f32)| {
            store.set(pawn, Prop::CollisionRadius, Value::Float(radius));
            store.set(pawn, Prop::CollisionHeight, Value::Float(height));
        };
        resize(&mut self.store, crouched);
        let reached = self.physics_reachable(pawn, from - Vector::new(0.0, 0.0, standing.1 - crouched.1), to, goal);
        resize(&mut self.store, standing);
        reached
    }

    fn physics_reachable(&mut self, pawn: ObjectId, from: Vector, to: Vector, goal: Option<ObjectId>) -> bool {
        let volume = self.store.object_of(pawn, Prop::PhysicsVolume);
        if volume.is_some_and(|volume| self.store.flag_of(volume, Prop::bWaterVolume)) {
            return self.medium_reachable(pawn, from, to, goal, HAND_OFFS, Medium::Water);
        }
        if volume.is_some_and(|volume| self.store.is_a(volume, LADDER_VOLUME)) {
            return self.ladder_reachable(pawn, from, to, goal);
        }
        match self.store.physics_of(pawn) {
            Some(EPhysics::Walking | EPhysics::Falling | EPhysics::Swimming | EPhysics::Ladder) => self.walk_reachable(pawn, from, to, goal),
            Some(EPhysics::Flying) => self.medium_reachable(pawn, from, to, goal, HAND_OFFS, Medium::Air),
            _ => false,
        }
    }

    fn ladder_reachable(&mut self, pawn: ObjectId, from: Vector, to: Vector, goal: Option<ObjectId>) -> bool {
        if let Some(goal) = goal
            && let Some(ladder) = self.store.object_of(pawn, Prop::OnLadder)
        {
            let goal_ladder = if self.store.is_a(goal, "Ladder") {
                self.store.object_of(goal, "MyLadder")
            } else if self.store.physics_of(goal) == Some(EPhysics::Ladder) && self.store.is_a(goal, Kind::Pawn) {
                self.store.object_of(goal, Prop::OnLadder)
            } else {
                None
            };
            if goal_ladder == Some(ladder) {
                return true;
            }
        }
        self.walk_reachable(pawn, from, to, goal)
    }

    fn medium_reachable(&mut self, pawn: ObjectId, from: Vector, to: Vector, goal: Option<ObjectId>, hand_offs: u32, medium: Medium) -> bool {
        let step_size = self.store.float_of(pawn, Prop::CollisionRadius).max(FLY_STEP);
        let mut location = from;
        let reached = 'reach: {
            for _ in 0..WALK_STEPS {
                let direction = to - location;
                if self.reached_at42(pawn, location, direction, goal) {
                    break 'reach true;
                }
                let (step, threshold) = test_step(direction, step_size);
                let moved;
                (location, moved) = self.fly_move(pawn, location, step, threshold, goal, medium);
                match medium {
                    Medium::Air => match moved {
                        WalkMove::HitGoal => break 'reach true,
                        WalkMove::Moved if self.water_at(location) => {
                            break 'reach self.store.flag_of(pawn, Prop::bCanSwim) && !hurt_by_volume(&self.store, pawn, pawn) && hand_offs > 0 && self.medium_reachable(pawn, location, to, goal, hand_offs - 1, Medium::Water);
                        }
                        WalkMove::Moved => {}
                        WalkMove::Stopped | WalkMove::Fell => break 'reach false,
                    },
                    Medium::Water => {
                        if !self.water_at(location) {
                            let left = if hand_offs > 0 { self.leave_water_reachable(pawn, &mut location, to, goal, hand_offs - 1) } else { None };
                            break 'reach left.unwrap_or(matches!(moved, WalkMove::HitGoal));
                        }
                        if hurt_by_volume(&self.store, pawn, pawn) {
                            break 'reach false;
                        }
                        match moved {
                            WalkMove::HitGoal => break 'reach true,
                            WalkMove::Moved => {}
                            WalkMove::Stopped | WalkMove::Fell => break 'reach false,
                        }
                    }
                }
            }
            false
        };
        reached || self.in_marked_warp_zone(location, goal)
    }

    fn leave_water_reachable(&mut self, pawn: ObjectId, at: &mut Vector, to: Vector, goal: Option<ObjectId>, hand_offs: u32) -> Option<bool> {
        if self.store.flag_of(pawn, Prop::bCanFly) {
            return Some(self.medium_reachable(pawn, *at, to, goal, hand_offs, Medium::Air));
        }
        if !self.store.flag_of(pawn, Prop::bCanWalk) || to.z >= at.z + SWIM_EXIT_HEIGHT {
            return None;
        }
        let rise = (self.store.float_of(pawn, Prop::CollisionHeight) + MAX_STEP_HEIGHT).max(to.z - at.z);
        let risen = self.test_move(pawn, at, [0.0, 0.0, rise].into());
        (risen.time >= 1.0).then(|| self.medium_reachable(pawn, *at, to, goal, hand_offs, Medium::Air))
    }

    fn fly_move(&mut self, pawn: ObjectId, from: Vector, step: Vector, threshold: f32, goal: Option<ObjectId>, medium: Medium) -> (Vector, WalkMove) {
        let mut at = from;
        let hit = self.test_move(pawn, &mut at, step);
        if hit_goal(hit, goal) {
            return (at, WalkMove::HitGoal);
        }
        if medium == Medium::Water && !self.water_at(at) {
            let own = self.physics_volume_at(at, None).ok().flatten();
            let line = self.find_water_line(own, from, at);
            if line != at {
                let back = line - at;
                self.test_move(pawn, &mut at, back);
            }
            return (at, WalkMove::Stopped);
        }
        if hit.time < 1.0 {
            let rest = step * (1.0 - hit.time);
            self.test_move(pawn, &mut at, [0.0, 0.0, MAX_STEP_HEIGHT].into());
            if hit_goal(self.test_move(pawn, &mut at, rest), goal) {
                return (at, WalkMove::HitGoal);
            }
        }
        let moved = at - from;
        (at, if moved.dot(moved) >= threshold * threshold { WalkMove::Moved } else { WalkMove::Stopped })
    }

    fn in_marked_warp_zone(&self, at: Vector, goal: Option<ObjectId>) -> bool {
        goal.filter(|&goal| self.store.is_a(goal, "WarpZoneMarker"))
            .and_then(|goal| self.store.object_of(goal, Prop::markedWarpZone))
            .is_some_and(|zone| self.zone_at(at) == Some(zone))
    }

    pub(crate) fn water_at(&mut self, point: Vector) -> bool {
        self.physics_volume_at(point, None).ok().flatten().is_some_and(|volume| self.store.flag_of(volume, Prop::bWaterVolume))
    }

    pub(crate) fn test_move(&mut self, pawn: ObjectId, at: &mut Vector, delta: Vector) -> MoveHit {
        if nearly_zero(delta) {
            return MoveHit::NONE;
        }
        let (moved, hit) = self.adjusted_sweep(pawn, *at, delta, SweepAgainst::WORLD_AND_ACTORS_BUT_PAWNS, None);
        *at += moved;
        hit
    }

    fn walk_reachable(&mut self, pawn: ObjectId, from: Vector, to: Vector, goal: Option<ObjectId>) -> bool {
        let (radius, height) = self.store.collision_size(pawn);
        let can_jump = self.store.flag_of(pawn, Prop::bCanJump);
        let mut step_size = radius.max(if can_jump { 128.0 } else { 12.0 });
        let jump_target = goal.map_or(to, |goal| Vector::new(to.x, to.y, to.z - self.store.float_of(goal, Prop::CollisionHeight) + height));
        let hurt = hurt_by_volume(&self.store, pawn, pawn);
        let mut location = from;
        let reached = 'walk: {
            for _ in 0..WALK_STEPS {
                let direction = to - location;
                if self.reached_at42(pawn, location, direction, goal) {
                    break 'walk true;
                }
                if hurt {
                    break 'walk false;
                }
                let (step, threshold) = test_step(Vector::new(direction.x, direction.y, 0.0), step_size);
                let ahead = location + step;
                let blocked = self.trace_bsp(location, ahead, [radius * 0.5, radius * 0.5, height * 0.5].into()).is_some()
                    || self.trace_lines(location, ahead).is_some();
                let walked = if blocked {
                    WalkMove::Stopped
                } else {
                    let walked;
                    (location, walked) = self.walk_move(pawn, location, step, threshold, goal);
                    walked
                };
                let mut answer = None;
                let outside = !matches!(walked, WalkMove::Moved) && self.has_zones() && self.zone_number(location) == 0;
                match walked {
                    WalkMove::Moved => {}
                    WalkMove::HitGoal => answer = Some(true),
                    _ if outside => answer = Some(false),
                    _ if self.store.flag_of(pawn, Prop::bCanFly) => answer = Some(self.medium_reachable(pawn, location, to, goal, HAND_OFFS, Medium::Air)),
                    WalkMove::Stopped if can_jump => {
                        let jumped;
                        (location, jumped) = self.find_jump_up(pawn, location, step);
                        answer = (!jumped).then_some(false);
                    }
                    WalkMove::Fell if can_jump => {
                        let jumped;
                        (location, jumped) = self.find_best_jump(pawn, location, jump_target);
                        answer = (!jumped).then_some(false);
                    }
                    WalkMove::Fell if step_size > MAX_STEP_HEIGHT => step_size = MAX_STEP_HEIGHT,
                    WalkMove::Fell | WalkMove::Stopped => answer = Some(false),
                }
                let volume = self.physics_volume_at(location, None).ok().flatten();
                if volume.is_some_and(|volume| self.store.flag_of(volume, Prop::bWaterVolume)) {
                    break 'walk if self.store.flag_of(pawn, Prop::bCanSwim) { self.medium_reachable(pawn, location, to, goal, HAND_OFFS, Medium::Water) } else { answer.unwrap_or(false) };
                }
                if let Some(ladder) = volume.filter(|&volume| self.store.flag_of(pawn, Prop::bCanClimbLadders) && self.store.is_a(volume, LADDER_VOLUME))
                    && let Some(goal) = goal.filter(|&goal| self.store.object_of(goal, Prop::PhysicsVolume) == Some(ladder))
                {
                    let reach = height.max(self.store.float_of(goal, Prop::CollisionHeight));
                    break 'walk self.store.vector(ladder, Prop::ClimbDir).dot(to - location).abs() < reach;
                }
                if let Some(answer) = answer {
                    break 'walk answer;
                }
            }
            false
        };
        reached || self.in_marked_warp_zone(location, goal)
    }

    pub(crate) fn walk_move(&mut self, pawn: ObjectId, from: Vector, step: Vector, threshold: f32, goal: Option<ObjectId>) -> (Vector, WalkMove) {
        let (radius, height) = self.store.collision_size(pawn);
        let mut at = from;
        let step = Vector::new(step.x, step.y, 0.0);
        let volume = self.physics_volume_at(from, None).ok().flatten();
        let down = crate::physics::gravity_direction(volume.map_or(crate::physics::DEFAULT_GRAVITY, |volume| self.store.vector(volume, Prop::Gravity)));
        let hit = self.test_move(pawn, &mut at, step);
        if hit_goal(hit, goal) {
            return (at, WalkMove::HitGoal);
        }
        if hit.time < 1.0 {
            let wall = at;
            let rest = step * (1.0 - hit.time);
            self.test_move(pawn, &mut at, down * -MAX_STEP_HEIGHT);
            if hit_goal(self.test_move(pawn, &mut at, rest), goal) {
                return (at, WalkMove::HitGoal);
            }
            let back = self.test_move(pawn, &mut at, down * MAX_STEP_HEIGHT);
            if back.time < 1.0 && back.normal[2] < MIN_FLOOR_Z {
                return (wall, WalkMove::Stopped);
            }
        }
        let ledge = at;
        let floor = self.test_move(pawn, &mut at, down * FLOOR_DROP);
        let embedded = self.find_floor(pawn, at, radius, height, 0.0).is_some_and(|f| f.distance <= 0.0 && f.normal[2] >= MIN_FLOOR_Z);
        if !embedded && (floor.time >= 1.0 || floor.normal[2] < MIN_FLOOR_Z) {
            return (ledge, WalkMove::Fell);
        }
        if hit_goal(floor, goal) {
            return (at, WalkMove::HitGoal);
        }
        let moved = at - from;
        if moved.dot(moved) < threshold * threshold {
            return (at, WalkMove::Stopped);
        }
        (at, WalkMove::Moved)
    }
}

pub(crate) enum WalkMove {
    Moved,
    Stopped,
    Fell,
    HitGoal,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Medium {
    Air,
    Water,
}

fn hit_goal(hit: MoveHit, goal: Option<ObjectId>) -> bool {
    goal.is_some() && hit.actor == goal
}

fn test_step(direction: Vector, step_size: f32) -> (Vector, f32) {
    if direction.dot(direction) >= step_size * step_size {
        (direction.safe_normal() * step_size, WALK_MIN_MOVE)
    } else {
        (direction, WALK_MIN_LAST_MOVE)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_step_cuts_long_moves_and_keeps_the_last_one() {
        let (step, threshold) = test_step(Vector::new(400.0, 0.0, 0.0), FLY_STEP);
        assert_eq!((step.x, step.y, step.z, threshold), (FLY_STEP, 0.0, 0.0, WALK_MIN_MOVE));
        let (step, threshold) = test_step(Vector::new(0.0, 30.0, 40.0), FLY_STEP);
        assert_eq!((step.x, step.y, step.z, threshold), (0.0, 30.0, 40.0, WALK_MIN_LAST_MOVE));
    }

    #[test]
    fn a_goal_takes_the_first_free_slot_once() {
        let (a, b) = (Some(ObjectId(1)), Some(ObjectId(2)));
        let mut goals = [a, None, None, None];
        note_goal(&mut goals, b);
        note_goal(&mut goals, b);
        note_goal(&mut goals, a);
        assert_eq!(goals, [a, b, None, None]);
    }

    #[test]
    fn a_path_seen_before_in_the_same_search_is_not_visited_again() {
        let mut paths = [None; GOAL_LIST];
        assert!(first_visit(&mut paths, Some(ObjectId(5))));
        assert!(first_visit(&mut paths, Some(ObjectId(6))));
        assert!(!first_visit(&mut paths, Some(ObjectId(5))));
        assert_eq!(paths, [Some(ObjectId(5)), Some(ObjectId(6)), None, None]);
        let mut full = [1, 2, 3, 4].map(|i| Some(ObjectId(i)));
        assert!(first_visit(&mut full, Some(ObjectId(9))));
    }

    #[test]
    fn path_searches_clear_unless_script_passes_false() {
        assert_eq!(path_reset(&[], 0), PathReset::Clear);
        assert_eq!(path_reset(&[Value::Bool(true)], 0), PathReset::Clear);
        assert_eq!(path_reset(&[Value::Bool(false)], 0), PathReset::Keep);
    }

    #[test]
    fn clearing_a_search_forgets_every_weight_and_step() {
        let mut search = Search { weight: vec![5, 7], previous: vec![Some(1), None], ..Search::default() };
        search.clear(3);
        assert_eq!(search.weight, vec![UNVISITED; 3]);
        assert_eq!(search.previous, vec![None; 3]);
    }
}

// The level's later node wins an equal-distance insertion. Only the best
// 32 candidates require ordering and subsequent world queries.
fn rank_anchors44(near: &mut Vec<(i32, usize)>) {
    const LIMIT: usize = 32;
    let key = |&(distance, index): &(i32, usize)| (distance, Reverse(index));
    if near.len() > LIMIT {
        near.select_nth_unstable_by_key(LIMIT, key);
        near.truncate(LIMIT);
    }
    near.sort_unstable_by_key(key);
}

#[cfg(test)]
mod navigation44 {
    use super::*;
    #[test]
    fn later_equal_distance_anchors_are_tried_first() {
        let mut candidates = vec![(11, 3), (10, 7), (11, 8), (10, 6)];
        rank_anchors44(&mut candidates);
        assert_eq!(candidates, [(10, 7), (10, 6), (11, 8), (11, 3)]);
    }

    #[test]
    fn bounded_anchors_match_full_search_on_both_sides_of_limit() {
        for count in [0, 1, 31, 32, 33, 150, 1000] {
            let mut candidates: Vec<_> = (0..count).rev().map(|n| (((n*13)%17) as i32, n)).collect();
            let mut expected = candidates.clone();
            expected.sort_by_key(|&(d, n)| (d, Reverse(n)));
            expected.truncate(32);
            rank_anchors44(&mut candidates);
            assert_eq!(candidates, expected);
        }
    }
}
#[test]
fn search90_mixed_clear_keep_matches_full_reset() {
    let mut search = Search::default();
    for count in [1, 7, 8, 320, 4096, 55] {
        search.clear(count);
        let mut w = vec![UNVISITED; count];
        let mut p = vec![None; count];
        for step in 0..96 {
            if step % 4 == 0 {
                search.clear(count);
                w.fill(UNVISITED);
                p.fill(None);
            }
            let start = step * 31 % count;
            let weight = if step % 3 == 0 { UNVISITED } else { step as i32 };
            search.assign90(start, weight);
            w[start] = weight;
            for k in 0..(if step % 7 == 0 { count } else { 5 }) {
                let j = (k * 17 + start) % count;
                let next = 99 - k as i32;
                if next < w[j] {
                    w[j] = next;
                    p[j] = Some(start);
                    search.assign90(j, next);
                    search.previous[j] = Some(start);
                }
            }
            assert_eq!(search.weight, w);
            assert_eq!(search.previous, p);
        }
    }
}

#[cfg(test)]
mod path_reset020_tests {
    use super::*;
    use std::sync::Arc;
    use p2_test_package::{PackageBuilder, PropertyType};
    use p2_package::Loader;

    #[test]
    fn randomized_node_resets_match_full_walk_after_nested_and_bulk_writes() {
        let mut package=PackageBuilder::new("Routes");
        let actor=package.class("Actor", None);
        package.property(actor,"bEndPoint",PropertyType::Bool,0);
        package.property(actor,"bBlocked",PropertyType::Bool,0);
        package.property(actor,"cost",PropertyType::Int,0);
        package.property(actor,"ExtraCost",PropertyType::Int,0);
        let dir=package.write_to_temp("nav020-reset").unwrap();
        let mut loader=Loader::new(&dir,&["*.u".into()]).unwrap();
        loader.load_scripts().unwrap();
        let mut vm=Vm::new(Arc::new(loader));
        let class=vm.find_class("Routes","Actor").unwrap();
        let mut graph=Graph::default();
        use crate::PropertyName;
        let offset=|p:Prop|p.word_in(&vm.store,class).unwrap().0;
        let layout=NavLayout82{class,end:offset(Prop::bEndPoint),extra:offset(Prop::ExtraCost),
            cost:offset(Prop::cost),blocked:offset(Prop::bBlocked),door:false};
        for n in 0..97 {
            let id=vm.new_object(class,None);
            vm.store.track72(id,true);
            graph.index.insert(id,n);
            graph.nodes.push(Node{actor:id,layout82:Some(layout),location:Vector::ZERO,
                radius:1.,height:1.,specs:Vec::new()});
        }
        let actors:Vec<_>=graph.nodes.iter().map(|n|n.actor).collect();
        vm.nav_graph=Some(graph);
        vm.clear_paths();
        assert!(vm.nav_graph.as_ref().unwrap().armed020);
        let mut expected=[0i32;97];
        for step in 1..129 {
            for j in (0..step%11).rev() {
                let i=(step*7+j*31)%97;
                let id=actors[i];
                expected[i]=step as i32-j as i32;
                vm.store.set(id,Prop::ExtraCost,Value::Int(expected[i]));
                vm.store.set_unstamped(id,Prop::cost,Value::Int(-1));
                vm.store.set(id,Prop::bEndPoint,Value::Bool(true));
            }
            if step%19==0 {let _=vm.store.objects.allocated600().count();}
            if step%13==0 {vm.nav_graph.as_mut().unwrap().armed020=false;}
            if step%17==0 {let (_image,_)=vm.store.image78();}
            vm.clear_paths();
            vm.clear_paths();
            for (i,&id) in actors.iter().enumerate() {
                assert!(!vm.store.flag_of(id,Prop::bEndPoint));
                assert_eq!(vm.store.int_of(id,Prop::cost),expected[i]);
            }
        }
    }
}
