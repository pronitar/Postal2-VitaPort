// Vita 4.2 VM verify=0
use std::sync::{Arc, OnceLock, atomic::{AtomicU64, AtomicUsize, Ordering}};
use super::{SITE_FUNCTION_BITS, SITE_FUNCTION_MASK, SITE_STATE_BITS, UNLINKED, site_key};

use p2_math::{Rotator, Vector};
use p2_script::{Callee, Expr, Statement};

use super::{
    Flow, Frame, Function, Place, PrimCast, Target, case_matches, cast, int, is_place, linked, member_of_link,
    statement_at, truthy, unlink,
};
use crate::memory::Field;
use crate::profiling::Work;

type LocalField<'a> = &'a dyn Fn(i32) -> Option<Field>;
use crate::native_id::Native;
use crate::{ClassId, Error, LoaderRef, ObjectId, Value, Vm};

type ExprFn<L> = Box<dyn Fn(&Code<L>, &mut Vm<L>, &mut Frame, Option<ObjectId>) -> Result<Value, Error> + Send + Sync>;
type PlaceFn<L> = Box<dyn Fn(&Code<L>, &mut Vm<L>, &mut Frame, Option<ObjectId>) -> Result<Target, Error> + Send + Sync>;
type StmtFn<L> = Box<dyn Fn(&Code<L>, &mut Vm<L>, &mut Frame) -> Result<Flow, Error> + Send + Sync>;

pub(crate) struct Code<L> {
    // Present only while compiling a script in the optional warm-up window.
    prime78: Option<Vec<(u32,Callee)>>,
    prefix49: Option<Box<Prefix49>>,
    exprs: Vec<ExprFn<L>>,
    places: Vec<PlaceFn<L>>,
    statements: Vec<StmtFn<L>>,
}

fn expr_fn<L, F>(f: F) -> ExprFn<L>
where
    F: Fn(&Code<L>, &mut Vm<L>, &mut Frame, Option<ObjectId>) -> Result<Value, Error> + Send + Sync + 'static,
{
    Box::new(f)
}

fn place_fn<L, F>(f: F) -> PlaceFn<L>
where
    F: Fn(&Code<L>, &mut Vm<L>, &mut Frame, Option<ObjectId>) -> Result<Target, Error> + Send + Sync + 'static,
{
    Box::new(f)
}

fn stmt_fn<L, F>(f: F) -> StmtFn<L>
where
    F: Fn(&Code<L>, &mut Vm<L>, &mut Frame) -> Result<Flow, Error> + Send + Sync + 'static,
{
    Box::new(f)
}

fn constant<L: LoaderRef>(value: Value) -> ExprFn<L> {
    expr_fn(move |_, _, _, _| Ok(value.clone()))
}

fn eval_fallback<L: LoaderRef>(whole: &Expr) -> ExprFn<L> {
    let whole = whole.clone();
    expr_fn(move |_, vm, frame, context| vm.eval(frame, &whole, context))
}

fn place_fallback<L: LoaderRef>(whole: &Expr) -> PlaceFn<L> {
    let whole = whole.clone();
    place_fn(move |_, vm, frame, context| vm.place(frame, &whole, context))
}

struct Arg {
    value: Option<usize>,
    place: Option<usize>,
}

struct Binding90 {
    key: u64,
    function: Arc<Function>,
    first_out: bool,
    input_only: bool,
}

impl Binding90 {
    fn new(key: u64, f: &Arc<Function>) -> Self {
        Self {
            key,
            function: Arc::clone(f),
            first_out: first_is_out(f),
            input_only: !f.is_native() && f.params.iter().all(|&i| !f.is_out(i)),
        }
    }
}

struct Site {
    callee: Callee,
    link: Option<u32>,
    args: Vec<Arg>,
    whole: Option<Box<Expr>>,
    operator: bool,
    right_none84: bool,
    logical: bool,
    script: bool,
    resolved: OnceLock<Binding90>,
    ways: OnceLock<Box<Ways>>,
}

// P2Reimplemented, p2HookedDev, GPL-3.0, 6c3d38584ab0e6106b3fe227c3396921df6b0bab
const WAYS: usize = 4;

// Only sites with repeated evictions expand. At most 64 such tables can
// hold 128 entries each (64 KiB of entries across live code in the process).
const EXPANSION_THRESHOLD: usize = WAYS + 12;
const EXPANDED_SETS: usize = 32;
const EXPANDED_LIMIT: usize = 64;
static EXPANDED_LIVE: AtomicUsize = AtomicUsize::new(0);

struct Ways {
    entries: [AtomicU64; WAYS],
    next: AtomicUsize,
    expanded: OnceLock<Option<Box<ExpandedWays>>>,
}

impl Ways {
    fn new() -> Self {
        Self {
            entries: std::array::from_fn(|_| AtomicU64::new(UNLINKED)),
            next: AtomicUsize::new(0),
            expanded: OnceLock::new(),
        }
    }

    fn get(&self, key: u64) -> Option<usize> {
        let entries = self.expanded.get().and_then(Option::as_deref)
            .map_or(&self.entries, |expanded| expanded.bucket(key));
        let held = entries.iter().map(|entry| entry.load(Ordering::Relaxed))
            .find(|held| held & !SITE_FUNCTION_MASK == key)?;
        usize::try_from(held & SITE_FUNCTION_MASK).ok()
    }

    fn put(&self, key: u64, function: &Function) {
        let index = u64::from(function.index);
        if index >= SITE_FUNCTION_MASK {
            return;
        }
        self.store(key | index);
    }

    fn store(&self, packed: u64) {
        let next = self.next.fetch_add(1, Ordering::Relaxed);
        if next >= EXPANSION_THRESHOLD
            && let Some(expanded) = self.expanded.get_or_init(|| ExpandedWays::new(&self.entries))
        {
            expanded.put(packed, next);
        } else {
            self.entries[next % WAYS].store(packed, Ordering::Relaxed);
        }
    }
}

struct ExpandedWays {
    sets: [[AtomicU64; WAYS]; EXPANDED_SETS],
}

impl ExpandedWays {
    fn new(previous: &[AtomicU64; WAYS]) -> Option<Box<Self>> {
        EXPANDED_LIVE.fetch_update(Ordering::Relaxed, Ordering::Relaxed, |count| {
            (count < EXPANDED_LIMIT).then_some(count + 1)
        }).ok()?;
        let cache = Box::new(Self {
            sets: std::array::from_fn(|_| std::array::from_fn(|_| AtomicU64::new(UNLINKED))),
        });
        for (next, entry) in previous.iter().enumerate() {
            cache.put(entry.load(Ordering::Relaxed), next);
        }
        Some(cache)
    }

    fn bucket(&self, packed: u64) -> &[AtomicU64; WAYS] {
        let class = (packed >> (SITE_FUNCTION_BITS + SITE_STATE_BITS)) as u32;
        let state = ((packed >> SITE_FUNCTION_BITS) as u32) & ((1 << SITE_STATE_BITS) - 1);
        let mixed = (class.wrapping_mul(37) ^ state).wrapping_mul(0x9e3779b9);
        &self.sets[(mixed >> (u32::BITS - EXPANDED_SETS.ilog2())) as usize]
    }

    fn put(&self, packed: u64, next: usize) {
        if packed == UNLINKED {
            return;
        }
        let key = packed & !SITE_FUNCTION_MASK;
        let entries = self.bucket(packed);
        let mut empty = None;
        for entry in entries {
            let old = entry.load(Ordering::Relaxed);
            if old & !SITE_FUNCTION_MASK == key {
                entry.store(packed, Ordering::Relaxed);
                return;
            }
            if old == UNLINKED {
                empty = Some(entry);
            }
        }
        empty.unwrap_or(&entries[next % WAYS]).store(packed, Ordering::Relaxed);
    }
}

impl Drop for ExpandedWays {
    fn drop(&mut self) {
        EXPANDED_LIVE.fetch_sub(1, Ordering::Relaxed);
    }
}

impl Site {
    fn target<L: LoaderRef>(&self, vm: &Vm<L>, frame: &Frame) -> Option<&Binding90> {
        if !matches!(self.callee, Callee::Native(_) | Callee::Final(_)) {
            return None;
        }
        if let Some(function) = self.resolved.get() {
            return Some(function);
        }
        let function = vm.script.lookups.function_table.get(usize::try_from(linked(frame, self.link)?).ok()?)?;
        Some(self.resolved.get_or_init(|| Binding90::new(0, function)))
    }
}

#[derive(Clone, Copy)]
struct JumpTo {
    offset: u16,
    index: Option<usize>,
}

impl JumpTo {
    fn new(statements: &[Statement], offset: u16) -> Self {
        Self { offset, index: statement_at(statements, offset).ok() }
    }

    fn flow(self) -> Flow {
        self.index.map_or(Flow::Jump(self.offset), Flow::Goto)
    }
}

fn plain<L: LoaderRef>(flow: fn() -> Flow) -> StmtFn<L> {
    stmt_fn(move |_, vm, _| {
        vm.count(Work::Statement);
        Ok(flow())
    })
}

impl<L: LoaderRef> Code<L> {
    #[cfg(test)]
    fn of(statements: &[Statement]) -> Self {
        Self::build78(statements, false, &|_| None)
    }

    fn build78(statements: &[Statement], prime: bool, local_field: LocalField<'_>) -> Self {
        let mut code = Self { prime78:prime.then(Vec::new), prefix49: None, exprs: Vec::new(), places: Vec::new(), statements: Vec::new() };
        let compiled: Vec<StmtFn<L>> = statements.iter().enumerate().map(|(pc, statement)| code.statement(&statement.expr, pc, statements, local_field)).collect();
        code.statements = compiled;
        code.prefix49 = Prefix49::decode(statements).map(Box::new);
        code
    }

    pub(super) fn start49(&self, vm: &mut Vm<L>, frame: &mut Frame) -> (usize,usize) {
        match self.prefix49.as_deref().and_then(|p| p.try_run(vm,frame)) {
            Some(Flow::Next) => (1,1),
            Some(Flow::Goto(index)) => (index,if matches!(self.prefix49.as_deref(),Some(Prefix49::Accumulate{..})) {2} else {1}),
            _ => (0,0),
        }
    }

    pub(super) fn run(&self, vm: &mut Vm<L>, frame: &mut Frame, pc: usize) -> Result<Flow, Error> {
        (self.statements[pc])(self, vm, frame)
    }

    pub(super) fn run_body<const TRACE: bool>(&self, vm: &mut Vm<L>, frame: &mut Frame) -> Result<Option<Value>, Error> {
        let (mut pc, mut steps) = self.start49(vm, frame);
        while let Some(statement) = self.statements.get(pc) {
            steps += 1;
            if steps > super::RUNAWAY {
                return Err(Error::Unsupported(format!("runaway loop in {}", frame.function.object_name)));
            }
            if TRACE && let Some(trace) = &mut vm.diagnostics.trace {
                trace.push(format!("@{:04x}", frame.function.statements[pc].offset));
            }
            match statement(self, vm, frame)? {
                Flow::Next => pc += 1,
                Flow::Goto(index) => pc = index,
                Flow::Jump(offset) => pc = statement_at(&frame.function.statements, offset)?,
                Flow::Return(value) => return Ok(value),
            }
        }
        Ok(None)
    }

    fn eval(&self, index: usize, vm: &mut Vm<L>, frame: &mut Frame, context: Option<ObjectId>) -> Result<Value, Error> {
        (self.exprs[index])(self, vm, frame, context)
    }

    fn place_at(&self, index: usize, vm: &mut Vm<L>, frame: &mut Frame, context: Option<ObjectId>) -> Result<Target, Error> {
        (self.places[index])(self, vm, frame, context)
    }

    fn read_at(&self, index: usize, vm: &mut Vm<L>, frame: &mut Frame, context: Option<ObjectId>) -> Result<Value, Error> {
        Ok(match self.place_at(index, vm, frame, context)? {
            Target::Place(place) => vm.read_place(frame, &place),
            Target::Constant(value) => value,
            Target::Nowhere => Value::Int(0),
        })
    }

    fn statement(&mut self, expr: &Expr, pc: usize, statements: &[Statement], local_field: LocalField<'_>) -> StmtFn<L> {
        match expr {
            Expr::Let { target, value } | Expr::LetBool { target, value } | Expr::LetDelegate { target, value }
                if !matches!(**target, Expr::DynArrayLength(_)) =>
            {
                self.assignment(target, value, local_field)
            }
            Expr::JumpIfNot { target, condition } => {
                let (target, condition) = (JumpTo::new(statements, *target), self.expr(condition, local_field));
                stmt_fn(move |code, vm, frame| {
                    vm.count(Work::Statement);
                    let this = frame.this;
                    Ok(if truthy(&code.eval(condition, vm, frame, this)?) { Flow::Next } else { target.flow() })
                })
            }
            Expr::Jump(target) => {
                let target = JumpTo::new(statements, *target);
                stmt_fn(move |_, vm, _| {
                    vm.count(Work::Statement);
                    Ok(target.flow())
                })
            }
            Expr::Return(value) if !matches!(**value, Expr::Nothing) => {
                let value = self.expr(value, local_field);
                stmt_fn(move |code, vm, frame| {
                    vm.count(Work::Statement);
                    let this = frame.this;
                    Ok(Flow::Return(Some(code.eval(value, vm, frame, this)?)))
                })
            }
            Expr::Switch { value, .. } => {
                let value = self.expr(value, local_field);
                stmt_fn(move |code, vm, frame| {
                    vm.count(Work::Statement);
                    let this = frame.this;
                    frame.switch = Some(code.eval(value, vm, frame, this)?);
                    Ok(Flow::Next)
                })
            }
            Expr::Case { next, value } => self.case(JumpTo::new(statements, *next), value.as_deref(), local_field),
            Expr::Iterator { iterator, end } => {
                let (iterator, end) = (iterator.clone(), JumpTo::new(statements, *end));
                stmt_fn(move |_, vm, frame| {
                    vm.count(Work::Statement);
                    vm.exec_iterator(frame, &iterator, end.flow(), pc)
                })
            }
            Expr::Return(_) | Expr::Stop => plain(|| Flow::Return(None)),
            Expr::Nothing | Expr::DebugInfo { .. } | Expr::LabelTable(_) => plain(|| Flow::Next),
            Expr::Call { .. } | Expr::Context { .. } | Expr::ClassContext { .. } | Expr::Linked { .. } => {
                let value = self.expr(expr, local_field);
                stmt_fn(move |code, vm, frame| {
                    vm.count(Work::Statement);
                    let this = frame.this;
                    code.eval(value, vm, frame, this)?;
                    Ok(Flow::Next)
                })
            }
            _ => {
                let expr = expr.clone();
                stmt_fn(move |_, vm, frame| vm.exec(frame, &expr, pc))
            }
        }
    }

    fn case(&mut self, next: JumpTo, value: Option<&Expr>, local_field: LocalField<'_>) -> StmtFn<L> {
        let value = value.map(|value| self.expr(value, local_field));
        stmt_fn(move |code, vm, frame| {
            vm.count(Work::Statement);
            Ok(match (frame.switch.take(), value) {
                (Some(switch), Some(value)) => {
                    let this = frame.this;
                    if case_matches(&switch, &code.eval(value, vm, frame, this)?) {
                        Flow::Next
                    } else {
                        frame.switch = Some(switch);
                        next.flow()
                    }
                }
                _ => Flow::Next,
            })
        })
    }

    fn assignment(&mut self, target: &Expr, value: &Expr, local_field: LocalField<'_>) -> StmtFn<L> {
        // A direct local has no owner stamp, index, callback or mutable path.
        // Resolve its immutable layout once. Still evaluate the RHS before writing.
        let mut direct=unlink(target).0;
        while let Expr::BoolVariable(inner)=direct { direct=unlink(inner).0; }
        if let Expr::LocalVariable(reference)=direct && let Some(field)=local_field(*reference) {
            let rhs=self.expr(value,local_field);
            return stmt_fn(move |code,vm,frame| {
                vm.count(Work::Statement);
                let this=frame.this;
                let v=code.eval(rhs,vm,frame,this)?;
                vm.store.memory.write_field(&field,&mut frame.locals,v);
                Ok(Flow::Next)
            });
        }
        let (value, target) = (self.expr(value, local_field), self.place(target, local_field));
        stmt_fn(move |code, vm, frame| {
            vm.count(Work::Statement);
            let this = frame.this;
            let value = code.eval(value, vm, frame, this)?;
            if let Target::Place(place) = code.place_at(target, vm, frame, this)? {
                vm.write_place(frame, &place, value);
            }
            Ok(Flow::Next)
        })
    }

    fn expr(&mut self, whole: &Expr, local_field: LocalField<'_>) -> usize {
        let (expr, link) = unlink(whole);
        let compiled = match expr {
            Expr::IntConst(v) => constant(Value::Int(*v)),
            Expr::FloatConst(v) => constant(Value::Float(*v)),
            Expr::ByteConst(v) => constant(Value::Byte(*v)),
            Expr::IntConstByte(v) => constant(Value::Int(i32::from(*v))),
            Expr::IntZero => constant(Value::Int(0)),
            Expr::IntOne => constant(Value::Int(1)),
            Expr::True => constant(Value::Bool(true)),
            Expr::False => constant(Value::Bool(false)),
            Expr::StringConst(v) | Expr::UnicodeStringConst(v) => constant(Value::Str(v.as_str().into())),
            Expr::VectorConst(v) => constant(Value::Vector(Vector::new(v[0], v[1], v[2]))),
            Expr::RotationConst(v) => constant(Value::Rotator(Rotator::new(v[0], v[1], v[2]))),
            Expr::NoObject => constant(Value::Object(None)),
            Expr::SelfObject => expr_fn(|_, _, frame, _| Ok(Value::Object(frame.this))),
            Expr::BoolVariable(inner) | Expr::Skip { value: inner, .. } | Expr::EatString(inner) => return self.expr(inner, local_field),
            Expr::StructMember { value, .. } if !is_place(value) => eval_fallback(whole),
            Expr::NameConst(name) => {
                let name = *name;
                expr_fn(move |_, vm, frame, _| Ok(Value::Name(vm.name_const(frame, link, name))))
            }
            Expr::ObjectConst(reference) => {
                let reference = *reference;
                expr_fn(move |_, vm, frame, _| Ok(vm.object_const(frame.function.package, reference)))
            }
            Expr::LocalVariable(reference) if let Some(field) = local_field(*reference) => {
                // Calls also reuse the final place entry for out arguments.
                self.place(whole, local_field);
                expr_fn(move |_, vm, frame, _| Ok(vm.store.memory.read_field(&field, &frame.locals)))
            }
            Expr::LocalVariable(_) => {
                let place = self.place(whole, local_field);
                expr_fn(move |code, vm, frame, context| match linked(frame, link) {
                    Some(index) => Ok(vm.read_local(frame, index as usize)),
                    None => code.read_at(place, vm, frame, context),
                })
            }
            Expr::InstanceVariable(_) => {
                let place = self.place(whole, local_field);
                expr_fn(move |code, vm, frame, context| {
                    if let Some(object) = context
                        && let Some(class) = vm.store.object(object).class
                        && let Some(Some(index)) = linked(frame, link).and_then(|value| member_of_link(value, class))
                    {
                        return Ok(vm.read_instance(object, class, index));
                    }
                    code.read_at(place, vm, frame, context)
                })
            }
            Expr::DefaultVariable(_) | Expr::ArrayElement { .. } | Expr::DynArrayElement { .. } | Expr::StructMember { .. } => {
                let place = self.place(whole, local_field);
                expr_fn(move |code, vm, frame, context| code.read_at(place, vm, frame, context))
            }
            Expr::DynArrayLength(array) if is_place(array) => {
                let array = self.place(array, local_field);
                expr_fn(move |code, vm, frame, context| {
                    Ok(match code.place_at(array, vm, frame, context)? {
                        Target::Place(place) => Value::Int(vm.array_len(frame, &place) as i32),
                        Target::Constant(Value::Array(elements)) => Value::Int(elements.len() as i32),
                        _ => Value::Int(0),
                    })
                })
            }
            Expr::StructCmpEq { left, right, .. } | Expr::StructCmpNe { left, right, .. } => {
                let (left, right, equal) = (self.expr(left, local_field), self.expr(right, local_field), matches!(expr, Expr::StructCmpEq { .. }));
                expr_fn(move |code, vm, frame, context| {
                    Ok(Value::Bool(super::same_value(&code.eval(left, vm, frame, context)?, &code.eval(right, vm, frame, context)?) == equal))
                })
            }
            Expr::Context { object, member, .. } | Expr::ClassContext { object, member, .. } => {
                let (object, member) = (self.expr(object, local_field), self.expr(member, local_field));
                expr_fn(move |code, vm, frame, context| match code.eval(object, vm, frame, context)? {
                    Value::Object(Some(object)) => code.eval(member, vm, frame, Some(object)),
                    _ => Ok(Value::Int(0)),
                })
            }
            Expr::PrimitiveCast { .. } | Expr::MetaCast { .. } | Expr::DynamicCast { .. } => self.cast_expr(whole, local_field),
            Expr::Call { callee, args } => self.call(whole, *callee, args, link, local_field),
            _ => eval_fallback(whole),
        };
        self.exprs.push(compiled);
        self.exprs.len() - 1
    }

    fn cast_expr(&mut self, whole: &Expr, local_field: LocalField<'_>) -> ExprFn<L> {
        let (expr, link) = unlink(whole);
        match expr {
            Expr::PrimitiveCast { kind, value } => {
                let (to, value) = (PrimCast::of(*kind), self.expr(value, local_field));
                expr_fn(move |code, vm, frame, context| {
                    let value = code.eval(value, vm, frame, context)?;
                    cast(vm, to, value)
                })
            }
            Expr::MetaCast { class, value } => {
                let (class, value) = (*class, self.expr(value, local_field));
                expr_fn(move |code, vm, frame, context| {
                    let value = code.eval(value, vm, frame, context)?;
                    vm.meta_cast(frame, link, class, value)
                })
            }
            Expr::DynamicCast { class, value } => {
                let (class, value) = (*class, self.expr(value, local_field));
                expr_fn(move |code, vm, frame, context| {
                    let value = code.eval(value, vm, frame, context)?;
                    Ok(vm.dynamic_cast(frame, link, class, value))
                })
            }
            _ => eval_fallback(whole),
        }
    }

    fn place(&mut self, whole: &Expr, local_field: LocalField<'_>) -> usize {
        let (expr, link) = unlink(whole);
        let compiled = match expr {
            Expr::BoolVariable(inner) => return self.place(inner, local_field),
            Expr::LocalVariable(reference) if let Some(field) = local_field(*reference) => {
                place_fn(move |_, _, _, _| Ok(Target::Place(Place::new(super::Root::Local, &field))))
            }
            Expr::LocalVariable(_) => {
                let whole = whole.clone();
                place_fn(move |_, vm, frame, context| match linked(frame, link) {
                    Some(index) => Ok(vm.local_target(frame, index as usize)),
                    None => vm.place(frame, &whole, context),
                })
            }
            Expr::InstanceVariable(_) => {
                let whole = whole.clone();
                place_fn(move |_, vm, frame, context| {
                    if let Some(object) = context
                        && let Some(class) = vm.store.object(object).class
                        && let Some(Some(index)) = linked(frame, link).and_then(|value| member_of_link(value, class))
                    {
                        return Ok(vm.instance_target(object, class, index));
                    }
                    vm.place(frame, &whole, context)
                })
            }
            Expr::ArrayElement { index, array } | Expr::DynArrayElement { index, array } => {
                let (index, array) = (self.expr(index, local_field), self.place(array, local_field));
                place_fn(move |code, vm, frame, context| {
                    let this = frame.this;
                    let element = int(&code.eval(index, vm, frame, this)?);
                    Ok(match code.place_at(array, vm, frame, context)? {
                        Target::Place(place) => vm.element(place, element),
                        _ => Target::Nowhere,
                    })
                })
            }
            Expr::StructMember { member, value } => {
                let (member, value) = (*member, self.place(value, local_field));
                place_fn(move |code, vm, frame, context| {
                    let index = vm.linked_member_index(frame, link, member)?;
                    let target = code.place_at(value, vm, frame, context)?;
                    Ok(vm.struct_member_target(target, index))
                })
            }
            Expr::Context { object, member, .. } | Expr::ClassContext { object, member, .. } => {
                let (object, member) = (self.expr(object, local_field), self.place(member, local_field));
                place_fn(move |code, vm, frame, context| match code.eval(object, vm, frame, context)? {
                    Value::Object(Some(object)) => code.place_at(member, vm, frame, Some(object)),
                    _ => Ok(Target::Nowhere),
                })
            }
            _ => place_fallback(whole),
        };
        self.places.push(compiled);
        self.places.len() - 1
    }

    fn call(&mut self, whole: &Expr, callee: Callee, args: &[Expr], link: Option<u32>, local_field: LocalField<'_>) -> ExprFn<L> {
        let skip = matches!(args, [_, Expr::Skip { .. }]);
        let direct = matches!(callee, Callee::Native(_) | Callee::Final(_)) && link.is_some();
        let operator = direct && args.len() <= 3 && !args.iter().any(|arg| matches!(arg, Expr::Nothing)) && !skip;
        let logical = direct && skip && !matches!(args[0], Expr::Nothing);
        let script = !skip
            && match callee {
                Callee::Virtual(_) | Callee::Global(_) | Callee::Final(_) => true,
                Callee::Native(_) => link.is_some(),
                Callee::Delegate { .. } => false,
            };
        if !operator && !logical && !script {
            return eval_fallback(whole);
        }
        let args_compiled = args
            .iter()
            .map(|arg| {
                let value = (!matches!(arg, Expr::Nothing)).then(|| self.expr(arg, local_field));
                let place = (script && is_place(arg)).then(|| match unlink(arg).0 {
                    Expr::LocalVariable(_) | Expr::InstanceVariable(_) | Expr::DefaultVariable(_)
                    | Expr::ArrayElement { .. } | Expr::DynArrayElement { .. }
                    | Expr::StructMember { .. } => self.places.len() - 1,
                    _ => self.place(arg, local_field),
                });
                Arg { value, place }
            })
            .collect();
        if direct && let Some(edges)=self.prime78.as_mut() && let Some(slot)=link{
            edges.push((slot,callee));
        }
        let site = Site {
            callee,
            link,
            args: args_compiled,
            whole: (!script).then(||Box::new(whole.clone())),
            operator,
            right_none84: matches!(args, [_, Expr::NoObject]),
            logical,
            script,
            resolved: OnceLock::new(),
            ways: OnceLock::new(),
        };
        expr_fn(move |code, vm, frame, context| code.run_call(&site, vm, frame, context))
    }

    fn run_call(&self, site: &Site, vm: &mut Vm<L>, frame: &mut Frame, context: Option<ObjectId>) -> Result<Value, Error> {
        if let Some(function) = site.target(vm, frame) {
            return self.run_direct(site, function, vm, frame, context);
        }
        if !site.script {
            return vm.eval(frame, site.whole.as_deref().expect("non-script fallback"), context);
        }
        // A live instance already has a class. Resolve it once for the
        // dispatch key; an unresolved object can still load as a stub/class.
        let (class, key) = if let Some(target) = context
            && let Some(class) = vm.store.object(target).class
        {
            let key = match site.callee {
                Callee::Virtual(_) => site_key(class, vm.object_state_key(target)),
                Callee::Global(_) => site_key(class, 0),
                _ => None,
            };
            (class, key)
        } else {
            if vm.call_on_stub(frame, site.callee, context) {
                return Ok(Value::Int(0));
            }
            let class = vm.context_class(context)?.unwrap_or(frame.class);
            let key = match site.callee {
                Callee::Virtual(_) | Callee::Global(_) => vm.dispatch_key(site.callee, context, class).1,
                _ => None,
            };
            (class, key)
        };
        if let Some(key) = key
            && let Some(held) = site.resolved.get()
            && held.key == key
        {

            return self.invoke_bound90(site, held, vm, frame, context, class);
        }
        if let Some(function) = key.and_then(|key| vm.script.lookups.function_table.get(site.ways.get()?.get(key)?).cloned()) {
            return self.invoke(site, &function, vm, frame, context, class);
        }
        let function = vm.call_target(frame, site.callee, context, class, site.link)?;
        if let Some(key) = key
            && site.resolved.get_or_init(|| Binding90::new(key, &function)).key != key
        {
            site.ways.get_or_init(|| Box::new(Ways::new())).put(key, &function);
        }
        self.invoke(site, &function, vm, frame, context, class)
    }

    fn run_direct(&self, site: &Site, binding: &Binding90, vm: &mut Vm<L>, frame: &mut Frame, context: Option<ObjectId>) -> Result<Value, Error> {
        let function = &binding.function;
        if vm.in_place_ok() {
            if site.logical
                && let Some(op) = function.native_id.filter(|_| function.is_logical())
            {
                return self.run_logical(site, op, vm, frame, context);
            }
            if site.operator
                && let Some(op) = function.fast
                && function.params.len() == site.args.len()
            {
                vm.context_class(context)?;
                return self.run_in_place(site, op, binding.first_out, vm, frame);
            }
        }
        if !site.script {
            return vm.eval(frame, site.whole.as_deref().expect("non-script fallback"), context);
        }
        let class = vm.context_class(context)?.unwrap_or(frame.class);
        self.invoke_bound90(site, binding, vm, frame, context, class)
    }

    // NPC94: virtual dispatch has already selected the live state/class.
    // Nothing is written here. Any matching reference goes to the interpreter.
    fn unchanged94(vm:&Vm<L>,frame:&Frame,f:&Function,context:Option<ObjectId>)->bool {
        if frame.function.idle66!=95 || frame.function.package!=f.package
            || !vm.in_place_ok() || vm.diagnostics.count_work || vm.diagnostics.function_profile.is_some()
            || f.entry84!=super::Entry84::Plain || f.hook.is_some() {return false;}
        let Some(receiver)=context else{return false};
        let field=&vm.store.memory.get(frame.function.mem).fields[frame.function.params[2]];
        let Value::Object(Some(other))=vm.store.memory.read_field(field,&frame.locals) else{return false};
        if vm.store.is_deleted(receiver) || vm.store.is_deleted(other){return false;}
        use crate::Prop;
        [Prop::Enemy,Prop::Focus,Prop::Target].into_iter().all(|p|
            matches!(vm.store.get(receiver,p),Some(Value::Object(value)) if value!=Some(other)))
    }

    fn invoke_bound90(
        &self,
        site: &Site,
        binding: &Binding90,
        vm: &mut Vm<L>,
        frame: &mut Frame,
        context: Option<ObjectId>,
        class: ClassId,
    ) -> Result<Value, Error> {
        let f = &binding.function;
        if f.idle66==94 && Self::unchanged94(vm,frame,f,context){return Ok(Value::Int(0));}
        if !binding.input_only {
            return self.invoke(site, f, vm, frame, context, class);
        }
        let this = frame.this;
        let mut locals = vm.take_locals(f.mem);
        for (arg, &param) in site.args.iter().zip(&f.params) {
            if let Some(index) = arg.value {
                let value = self.eval(index, vm, frame, this)?;
                // Argument evaluation can load layouts. Reborrow after it.
                let field = vm.store.memory.get(f.mem).fields[param];
                vm.store.memory.write_field(&field, &mut locals, value);
            }
        }
        let (value, locals) = vm.run_locals(f, context, class, locals)?;
        vm.give_locals(locals);
        Ok(value.unwrap_or(Value::Int(0)))
    }

    fn invoke(
        &self,
        site: &Site,
        function: &Arc<Function>,
        vm: &mut Vm<L>,
        frame: &mut Frame,
        context: Option<ObjectId>,
        class: ClassId,
    ) -> Result<Value, Error> {
        if function.idle66==94 && Self::unchanged94(vm,frame,function,context){return Ok(Value::Int(0));}
        let value = if function.is_native() {
            self.call_native(site, function, vm, frame, context, class)?
        } else {
            let this = frame.this;
            vm.call_script(frame, function, context, class, site.args.len(), |vm, frame, position, out| {
                self.arg(&site.args[position], vm, frame, this, out)
            })?
        };
        Ok(value.unwrap_or(Value::Int(0)))
    }

    fn run_logical(&self, site: &Site, op: Native, vm: &mut Vm<L>, frame: &mut Frame, context: Option<ObjectId>) -> Result<Value, Error> {
        vm.context_class(context)?;
        let this = frame.this;
        let (Some(first), Some(second)) = (site.args[0].value, site.args[1].value) else {
            return vm.eval(frame, site.whole.as_deref().expect("non-script fallback"), context);
        };
        let first = truthy(&self.eval(first, vm, frame, this)?);
        if first == (op == Native::OrOr_BoolBool) {
            return Ok(Value::Bool(first));
        }
        Ok(Value::Bool(truthy(&self.eval(second, vm, frame, this)?)))
    }

    fn run_in_place(&self, site: &Site, op: Native, first_out: bool, vm: &mut Vm<L>, frame: &mut Frame) -> Result<Value, Error> {
        if !first_out && !site.logical {
            let this = frame.this;
            match site.args.as_slice() {
                [Arg { value: Some(a), .. }, Arg { value: Some(b), .. }] => {
                    // Only a literal None can be omitted. Context, profiling,
                    // native identity, arity and out parameters were checked above.
                    if site.right_none84 && matches!(op, Native::EqualEqual_ObjectObject | Native::NotEqual_ObjectObject) {
                        let left = self.eval(*a, vm, frame, this)?;
                        return Ok(compare_none84(op, &left));
                    }
                    let mut values = [self.eval(*a, vm, frame, this)?, self.eval(*b, vm, frame, this)?];
                    return Ok(crate::operators::operate(op, &mut values).unwrap_or(Value::Int(0)));
                }
                [Arg { value: Some(a), .. }] => {
                    let mut values = [self.eval(*a, vm, frame, this)?];
                    return Ok(crate::operators::operate(op, &mut values).unwrap_or(Value::Int(0)));
                }
                _ => {}
            }
        }
        self.run_general_operator(site, op, first_out, vm, frame)
    }

    #[inline(never)]
    fn run_general_operator(&self, site: &Site, op: Native, first_out: bool, vm: &mut Vm<L>, frame: &mut Frame) -> Result<Value, Error> {
        let this = frame.this;
        let mut values = [Value::Map, Value::Map, Value::Map];
        let mut out = None;
        for (position, (value, arg)) in values.iter_mut().zip(&site.args).enumerate() {
            if position == 0
                && first_out
                && let Some(place) = arg.place
            {
                let target = self.place_at(place, vm, frame, this)?;
                (*value, out) = vm.out_arg(frame, target);
            } else if let Some(operand) = arg.value {
                *value = self.eval(operand, vm, frame, this)?;
            }
        }
        let result = crate::operators::operate(op, &mut values[..site.args.len()]).unwrap_or(Value::Int(0));
        if let Some(place) = out {
            vm.write_place(frame, &place, std::mem::replace(&mut values[0], Value::Map));
        }
        Ok(result)
    }

    fn call_native(
        &self,
        site: &Site,
        function: &Arc<Function>,
        vm: &mut Vm<L>,
        frame: &mut Frame,
        context: Option<ObjectId>,
        class: ClassId,
    ) -> Result<Option<Value>, Error> {
        if let Some(op) = function.fast
            && site.args.len() == function.params.len()
            && site.args.len() <= 3
            && vm.in_place_ok()
        {
            return Ok(Some(self.run_in_place(site, op, first_is_out(function), vm, frame)?));
        }
        let this = frame.this;
        let mut values = vm.take_args();
        let mut outs = vm.script.out_pool.pop().unwrap_or_default();
        for (position, (arg, &param)) in site.args.iter().zip(&function.params).enumerate() {
            values.push(match (arg.value, arg.place) {
                (None, _) => Value::Map,
                (Some(_), Some(place)) if function.is_out(param) => {
                    let target = self.place_at(place, vm, frame, this)?;
                    let (value, place) = vm.out_arg(frame, target);
                    if let Some(place) = place {
                        outs.push((position, place));
                    }
                    value
                }
                (Some(value), _) => self.eval(value, vm, frame, this)?,
            });
        }
        vm.run_native(frame, function, context, class, values, outs)
    }

    fn arg(&self, arg: &Arg, vm: &mut Vm<L>, frame: &mut Frame, this: Option<ObjectId>, out: bool) -> Result<Option<(Value, Option<Place>)>, Error> {
        let Some(value) = arg.value else { return Ok(None) };
        if out && let Some(place) = arg.place {
            let target = self.place_at(place, vm, frame, this)?;
            return Ok(Some(vm.out_arg(frame, target)));
        }
        Ok(Some((self.eval(value, vm, frame, this)?, None)))
    }
}

#[inline]
fn compare_none84(op: Native, left: &Value) -> Value {
    let present = matches!(left, Value::Object(Some(_)));
    Value::Bool(present == matches!(op, Native::NotEqual_ObjectObject))
}

#[test]
fn none84_matches_native_even_for_untyped_values() {
    for op in [Native::EqualEqual_ObjectObject, Native::NotEqual_ObjectObject] {
        for left in [Value::Object(None), Value::Object(Some(ObjectId::from_index(0))),
                     Value::Object(Some(ObjectId::from_index(42))), Value::Int(0),
                     Value::Int(1), Value::Bool(true), Value::Map, Value::Str("x".into())] {
            let mut args = [left.clone(), Value::Object(None)];
            assert_eq!(Some(compare_none84(op, &left)), crate::operators::operate(op, &mut args));
        }
    }
}

fn first_is_out(function: &Function) -> bool {
    function.params.first().is_some_and(|&param| function.is_out(param))
}

impl<L: LoaderRef> Vm<L> {
    // Direct native/final edges always name one export. Virtual methods,
    // delegates and state-dependent calls must still dispatch at runtime.
    pub(crate) fn prime_direct78(&mut self,f:&Function){
        let index=f.index as usize;
        if self.compiled.get(index).is_some_and(Option::is_some){return}
        let mut code = self.compile_function(f, true);
        for (link,callee) in code.prime78.take().into_iter().flatten(){
            let Some(cell)=f.links.get(link as usize) else{continue};
            if cell.load(Ordering::Relaxed)!=UNLINKED{continue}
            let found=match callee{
                Callee::Native(id)=>self.native_function(id),
                Callee::Final(reference)=>self.loader.loaded_export(f.package,reference),
                _=>None,
            };
            if let Some((package,export))=found && let Ok(target)=self.load_function(package,export){
                cell.store(u64::from(target.index),Ordering::Relaxed);
            }
        }
        if self.compiled.len()<=index{self.compiled.resize_with(index+1,||None);}
        self.compiled[index]=Some(Arc::new(code));
    }
    pub(crate) fn compiled(&mut self, function: &Function) -> Arc<Code<L>> {
        let index = function.index as usize;
        if self.compiled.len() <= index {
            self.compiled.resize_with(index + 1, || None);
        }
        if let Some(code) = &self.compiled[index] {
            return Arc::clone(code);
        }
        let code = Arc::new(self.compile_function(function, false));
        self.compiled[index] = Some(Arc::clone(&code));
        code
    }

    fn compile_function(&self, function: &Function, prime: bool) -> Code<L> {
        let fields = &self.store.memory.get(function.mem).fields;
        // A function's local layout is immutable. Use the same first matching
        // property as the interpreter and leave unresolved references to it.
        let local_field = |reference| {
            let package = self.loader.package(function.package);
            let name = package.package.object_name(reference).unwrap_or("");
            let index = function.layout.properties.iter().position(|p| p.name.eq_ignore_ascii_case(name))?;
            fields.get(index).copied()
        };
        Code::build78(&function.statements, prime, &local_field)
    }

    fn read_local(&self, frame: &Frame, index: usize) -> Value {
        let memory = &self.store.memory;
        memory.get(frame.function.mem).fields.get(index).map_or(Value::Int(0), |field| memory.read_field(field, &frame.locals))
    }

    fn read_instance(&self, object: ObjectId, class: ClassId, index: usize) -> Value {
        let memory = &self.store.memory;
        memory.get(self.store.class(class).mem).fields.get(index).map_or(Value::Int(0), |field| memory.read_field(field, self.store.object(object).mem()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn statement(expr: Expr) -> Statement {
        Statement { offset: 0, expr }
    }

    #[test]
    fn direct_local_stores019_keep_unresolved_and_read_paths() {
        use crate::memory::{Field,Shape};
        let resolve=|i| (i==1).then_some(Field{word:0,heap:0,words:1,heaps:0,dim:1,shape:Shape::Bool});
        let assignment=|i|statement(Expr::LetBool{
            target:Box::new(Expr::BoolVariable(Box::new(Expr::LocalVariable(i)))),
            value:Box::new(Expr::True)});
        let fast=Code::<&crate::Loader>::build78(&[assignment(1)],false,&resolve);
        assert!(fast.places.is_empty());
        assert_eq!(fast.exprs.len(),1);
        let slow=Code::<&crate::Loader>::build78(&[assignment(2)],false,&resolve);
        assert_eq!(slow.places.len(),1);
        let read=Code::<&crate::Loader>::build78(&[statement(Expr::Let{
            target:Box::new(Expr::LocalVariable(1)),value:Box::new(Expr::LocalVariable(1))})],false,&resolve);
        assert_eq!(read.places.len(),1);
    }

    #[test]
    fn one_closure_per_statement_and_shared_tables() {
        let statements = [
            statement(Expr::Let { target: Box::new(Expr::LocalVariable(1)), value: Box::new(Expr::IntOne) }),
            statement(Expr::JumpIfNot { target: 0, condition: Box::new(Expr::True) }),
            statement(Expr::Switch { size: 4, value: Box::new(Expr::IntZero) }),
            statement(Expr::Return(Box::new(Expr::Nothing))),
        ];
        let code = Code::<&crate::Loader>::of(&statements);
        assert_eq!(code.statements.len(), statements.len());
        assert_eq!(code.exprs.len(), 3);
        assert_eq!(code.places.len(), 1);
    }

    #[test]
    fn case_compiles_its_value_and_default_none() {
        let statements = [
            statement(Expr::Case { next: 8, value: Some(Box::new(Expr::IntOne)) }),
            statement(Expr::Case { next: 0xFFFF, value: None }),
        ];
        let code = Code::<&crate::Loader>::of(&statements);
        assert_eq!(code.statements.len(), 2);
        assert_eq!(code.exprs.len(), 1);
    }

    #[test]
    fn casts_compile_their_value() {
        let mut code = Code::<&crate::Loader>::of(&[]);
        code.expr(&Expr::DynamicCast { class: 3, value: Box::new(Expr::SelfObject) }, &|_| None);
        code.expr(&Expr::Linked { link: 0, expr: Box::new(Expr::MetaCast { class: 3, value: Box::new(Expr::NoObject) }) }, &|_| None);
        code.expr(&Expr::PrimitiveCast { kind: 0x39, value: Box::new(Expr::IntOne) }, &|_| None);
        assert_eq!(code.exprs.len(), 6, "three casts and their three values");
    }

    #[test]
    fn script_calls_compile_values_and_variable_places() {
        let call = Expr::Call {
            callee: Callee::Virtual(5),
            args: vec![Expr::LocalVariable(0), Expr::Nothing, Expr::IntOne],
        };
        let mut code = Code::<&crate::Loader>::of(&[]);
        code.expr(&Expr::Linked { link: 0, expr: Box::new(call) }, &|_| None);
        assert_eq!(code.exprs.len(), 3);
        assert_eq!(code.places.len(), 1, "read and out share one place");
    }

    #[test]
    fn array_argument_compiles_index_once90() {
        let array = Expr::ArrayElement {
            index: Box::new(Expr::IntZero),
            array: Box::new(Expr::LocalVariable(1)),
        };
        let call = Expr::Call {
            callee: Callee::Virtual(5),
            args: vec![array, Expr::InstanceVariable(2), Expr::DefaultVariable(3)],
        };
        let mut code = Code::<&crate::Loader>::of(&[]);
        code.expr(&call, &|_| None);
        assert_eq!(code.exprs.len(), 5);
        assert_eq!(code.places.len(), 4);
    }

    #[test]
    fn logical_operators_compile_both_operands_and_delegates_run_the_tree_walk() {
        let and = Expr::Call {
            callee: Callee::Final(7),
            args: vec![Expr::True, Expr::Skip { size: 1, value: Box::new(Expr::False) }],
        };
        let delegate = Expr::Call { callee: Callee::Delegate { property: 1, name: 2 }, args: vec![Expr::IntOne] };
        let mut code = Code::<&crate::Loader>::of(&[]);
        code.expr(&Expr::Linked { link: 0, expr: Box::new(and) }, &|_| None);
        code.expr(&delegate, &|_| None);
        assert_eq!(code.exprs.len(), 4);
        assert!(code.places.is_empty());
    }

    #[test]
    fn wrappers_compile_to_their_inner_node() {
        let mut code = Code::<&crate::Loader>::of(&[]);
        let inner = code.expr(&Expr::BoolVariable(Box::new(Expr::IntOne)), &|_| None);
        assert_eq!(inner, 0);
        assert_eq!(code.exprs.len(), 1);
    }

    #[test]
    fn operator_calls_compile_their_operands_only_when_linked() {
        let call = Expr::Call { callee: Callee::Native(0x90), args: vec![Expr::IntOne, Expr::IntZero] };
        let mut code = Code::<&crate::Loader>::of(&[]);
        code.expr(&call, &|_| None);
        assert_eq!(code.exprs.len(), 1, "an unlinked call runs the tree walk");
        code.expr(&Expr::Linked { link: 0, expr: Box::new(call) }, &|_| None);
        assert_eq!(code.exprs.len(), 4, "a linked native call compiles its two operands");
    }
}

// Recognize two pure expression patterns, never function names or package indices.
// Retain the original compiled statements for cold links and diagnostic execution.
enum Prefix49 {
    Present { ne: u32, member: u32, jump: JumpTo },
    Accumulate { add: u32, mul: u32, gt: u32, dst: u32, rate: u32, dt: u32, check: u32, jump: JumpTo },
}

impl Prefix49 {
    fn decode(stmts: &[Statement]) -> Option<Self> {
        fn binary(expr: &Expr, expected: u16) -> Option<(u32, &Expr, &Expr)> {
            let (Expr::Call { callee: Callee::Native(id), args }, Some(link)) = unlink(expr) else {return None};
            let [a,b] = args.as_slice() else { return None };
            (*id == expected).then_some((link,a,b))
        }
        let first = &stmts.first()?.expr;
        if let Expr::JumpIfNot {target,condition} = first {
            let (ne,member,none) = binary(condition,119)?;
            let (Expr::InstanceVariable(_),Some(member)) = unlink(member) else { return None };
            if !matches!(none,Expr::NoObject) { return None; }
            return Some(Self::Present {ne,member,jump:JumpTo::new(stmts,*target)});
        }
        let (add,dst,product) = binary(first,184)?;
        let (mul,rate,dt) = binary(product,171)?;
        let Expr::JumpIfNot {target,condition} = &stmts.get(1)?.expr else {return None};
        let (gt,check,one) = binary(condition,177)?;
        let (Expr::InstanceVariable(a),Some(dst)) = unlink(dst) else {return None};
        let (Expr::InstanceVariable(b),Some(check)) = unlink(check) else {return None};
        let (Expr::InstanceVariable(_),Some(rate)) = unlink(rate) else {return None};
        let (Expr::LocalVariable(_),Some(dt)) = unlink(dt) else {return None};
        let Expr::PrimitiveCast {kind,value} = one else {return None};
        if a != b || !matches!(PrimCast::of(*kind),PrimCast::ToFloat) || !matches!(**value,Expr::IntOne) {return None;}
        Some(Self::Accumulate {add,mul,gt,dst,rate,dt,check,jump:JumpTo::new(stmts,*target)})
    }

    fn try_run<L: LoaderRef>(&self, vm: &mut Vm<L>, frame: &mut Frame) -> Option<Flow> {
        if vm.diagnostics.count_work || !vm.in_place_ok() {return None;}
        let object = frame.this?;
        let class = vm.store.object(object).class?;
        let member_at = |link| member_of_link(linked(frame,Some(link))?,class)?;
        let operator = |link,op,out| -> Option<()> {
            let index = usize::try_from(linked(frame,Some(link))?).ok()?;
            let f = vm.script.lookups.function_table.get(index)?;
            (f.fast == Some(op) && f.params.len()==2 && first_is_out(f)==out).then_some(())
        };
        match *self {
            Self::Present {ne,member,jump} => {
                operator(ne,Native::NotEqual_ObjectObject,false)?;
                let Value::Object(v) = vm.read_instance(object,class,member_at(member)?) else {return None};
                Some(if v.is_some() {Flow::Next} else {jump.flow()})
            }
            Self::Accumulate {add,mul,gt,dst,rate,dt,check,jump} => {
                operator(add,Native::AddEqual_FloatFloat,true)?;
                operator(mul,Native::Multiply_FloatFloat,false)?;
                operator(gt,Native::Greater_FloatFloat,false)?;
                let skip = jump.index?;
                let dest = member_at(dst)?;
                if dest != member_at(check)? {return None;}
                let target = vm.instance_target(object,class,dest);
                let (Value::Float(old),Some(place)) = vm.out_arg(frame,target) else {return None};
                let Value::Float(speed) = vm.read_instance(object,class,member_at(rate)?) else {return None};
                let Value::Float(delta) = vm.read_local(frame,usize::try_from(linked(frame,Some(dt))?).ok()?) else {return None};
                // Two f32 operations, preserving the original intermediate rounding.
                // All fallbacks precede the write. Keep the interpreter's change stamps.
                let amount = old + (speed * delta);
                vm.write_place(frame,&place,Value::Float(amount));
                Some(if amount > 1.0 {Flow::Goto(2)} else {Flow::Goto(skip)})
            }
        }
    }
}