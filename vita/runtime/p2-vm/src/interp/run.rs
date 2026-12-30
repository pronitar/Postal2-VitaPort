use std::sync::Arc;
use crate::memory::{LayoutId, Mem};
use crate::script_hooks::ScriptHook;
use crate::{ClassId, Error, ObjectId, LoaderRef, Value, Vm, natives, zero_slot};
use p2_script::flags::{FUNC_LATENT, FUNC_SINGULAR};
use super::{
    ARG_POOL, FRAME_POOL, Frame, Function, MAX_SCRIPT_DEPTH, Place,
    RECURSION_CHAIN,
};

impl<L: LoaderRef> Vm<L> {
    pub fn call(
        &mut self,
        function: &Arc<Function>,
        this: Option<ObjectId>,
        class: ClassId,
        args: impl IntoIterator<Item = Value>,
    ) -> Result<Option<Value>, Error> {
        if function.is_native() {
            let mut values = self.take_args();
            values.extend(args);
            let (value, params) = self.run(function, this, class, values)?;
            self.give_args(params);
            return Ok(value);
        }
        let mut locals = self.take_locals(function.mem);
        for (&index, value) in function.params.iter().zip(args) {
            let field = self.store.memory.get(function.mem).fields[index];
            self.store.memory.write_field(&field, &mut locals, value);
        }
        let (value, locals) = self.run_locals(function, this, class, locals)?;
        self.give_locals(locals);
        Ok(value)
    }

    pub(crate) fn run(
        &mut self,
        function: &Arc<Function>,
        this: Option<ObjectId>,
        class: ClassId,
        args: Vec<Value>,
    ) -> Result<(Option<Value>, Vec<Value>), Error> {
        self.run_with(function, this, class, args, |_, values, k, _| values.get(k).cloned().unwrap_or(Value::Object(None)), Self::run_values)
    }

    pub(super) fn take_locals(&mut self, layout: LayoutId) -> Mem {
        let mut mem = self.script.frame_pool.pop().unwrap_or_else(|| {
            self.count(crate::profiling::Work::FrameAlloc);
            Mem::default()
        });
        self.store.memory.reset(layout, &mut mem);
        mem
    }

    pub(crate) fn give_locals(&mut self, mem: Mem) {
        if self.script.frame_pool.len() < FRAME_POOL {
            self.script.frame_pool.push(mem);
        }
    }

    pub(crate) fn take_args(&mut self) -> Vec<Value> {
        self.script.arg_pool.pop().unwrap_or_else(|| {
            self.count(crate::profiling::Work::ArgVector);
            Vec::new()
        })
    }

    pub(crate) fn give_args(&mut self, mut args: Vec<Value>) {
        if self.script.arg_pool.len() < ARG_POOL {
            args.clear();
            self.script.arg_pool.push(args);
        }
    }

    pub(super) fn give_outs(&mut self, mut outs: Vec<(usize, Place)>) {
        if outs.capacity() > 0 && self.script.out_pool.len() < ARG_POOL {
            outs.clear();
            self.script.out_pool.push(outs);
        }
    }

    pub(super) fn run_locals(&mut self, function: &Arc<Function>, this: Option<ObjectId>, class: ClassId, locals: Mem) -> Result<(Option<Value>, Mem), Error> {
        self.run_with(
            function,
            this,
            class,
            locals,
            |vm, locals, _, index| vm.store.memory.read_field(&vm.store.memory.get(function.mem).fields[index], locals),
            |vm, function, this, class, locals| {
                vm.trace_call(function);
                vm.count(crate::profiling::Work::ScriptCall);
                vm.interpret(function, this, class, locals)
            },
        )
    }

    #[inline(never)]
    fn entry_hook84<A>(
        &mut self,
        function: &Function,
        this: Option<ObjectId>,
        args: &A,
        hit_arg: &impl Fn(&Self, &A, usize, usize) -> Value,
    ) -> Result<bool, Error> {
        if function.params.len()>=6 && function.entry84 == super::Entry84::LocalizedMessage
            && let Value::Str(msg)=hit_arg(self,args,5,function.params[5])
            && !msg.trim().is_empty()
            && let Value::Object(Some(msg_class))=hit_arg(self,args,0,function.params[0])
            && self.store.name(self.store.object(msg_class).name).eq_ignore_ascii_case("PickupMessagePlus"){
                self.notice63=Some(msg.to_string());
        }
        if function.params.len()>=6 && function.entry84 == super::Entry84::AddSubtitles
            && let Value::Str(text)=hit_arg(self,args,1,function.params[1]) && !text.trim().is_empty(){
            let name=match hit_arg(self,args,0,function.params[0]){Value::Str(v)=>v.to_string(),_=>String::new()};
            let time=match hit_arg(self,args,2,function.params[2]){Value::Float(v) if v.is_finite()&&v>0.=>v,_=>3.};
            let priority=match hit_arg(self,args,5,function.params[5]){Value::Int(v)=>v,_=>0};
            if self.sub63.len()<12 {let rgb=|v:Value,default:u32|match v{
                Value::Struct(xs) if xs.len()>=3=> {
                    let b=|i:usize|match xs[i]{Value::Byte(n)=>n as u32,_=>0};
                    b(2)|(b(1)<<8)|(b(0)<<16)
                },_=>default
            };
            let nc=rgb(hit_arg(self,args,3,function.params[3]),0x1973ff);
            let tc=rgb(hit_arg(self,args,4,function.params[4]),0xb9b9b9);
            self.sub63.push((name,text.to_string(),time,priority,nc,tc,None));}
        }
        if function.entry84 == super::Entry84::PlayFireEffects && let Some(w)=this
            && self.store.is_a(w,"MachineGunWeapon") && let Some(level)=self.level(){
            self.flash63=Some((w,self.store.float_of(level,crate::Prop::TimeSeconds)));
        }
        // FPSPawn forwards Touch to its controller as a direct UScript call.
        // Match event_function's probe check on this dispatch route as well.
        if function.entry84 == super::Entry84::Touch && let Some(id)=this &&
            self.store.is_a(id,crate::Kind::Controller) &&
            !self.is_probing(id,crate::states::probe_bit("Touch").unwrap())? {
            return Ok(true);
        }
        // Attached attackers are inside the foot trace's starting cylinder.
        // At the real kick notify, submit the contact to the equipped foot's
        // ProcessTraceHit. Its retail damage and AI code decide the outcome.
        if function.entry84 == super::Entry84::DoHit && let Some(foot)=this
            && self.store.is_a(foot,"FootWeapon") && let Some(pc)=self.player()
            && let Some(cat)=self.store.object_of(pc,"AttachedCat") && !self.store.is_deleted(cat)
            && let Some(pawn)=self.store.object_of(pc,crate::Prop::Pawn)
            && self.store.object_of(pawn,"MyFoot")==Some(foot)
            && let Some(ctrl)=self.store.object_of(cat,crate::Prop::Controller)
            && self.store.object_of(ctrl,"AttachPawn")==Some(pawn)
            && let Some(ammo)=self.store.object_of(foot,"AmmoType"){
            let [x,y,z]=self.store.rotator_of(pc,crate::Prop::Rotation).axes().map(p2_math::Vector::from);
            if let Some(level)=self.level(){
                self.store.set(foot,"LastKickTime",Value::Float(self.store.float_of(level,crate::Prop::TimeSeconds)));
            }
            self.event(ammo,"ProcessTraceHit",[Value::Object(Some(foot)),Value::Object(Some(cat)),
                Value::Vector(self.store.location(cat)),Value::Vector(x*(-1.)),Value::Vector(x),Value::Vector(y),Value::Vector(z)])?;
            return Ok(true);
        }
        // Forward hint events in any language. TriggeredHint owns relevance, difficulty and repetition.
        if function.params.len()>=2 && function.entry84 == super::Entry84::SendHintText
            && let Some(receiver)=this
            && let Value::Str(text)=hit_arg(self,args,0,function.params[0])
            && !text.trim().is_empty()
            && let Value::Float(life)=hit_arg(self,args,1,function.params[1])
            && life.is_finite() && life>0.0
        {
            self.transition_hint45=Some((receiver,text.to_string(),life));
        }
        if function.params.len() >= 5 && function.entry84 == super::Entry84::ReceiveLocalizedMessage
            && let Some(receiver) = this
            && let Value::Object(Some(item)) = hit_arg(self,args,4,function.params[4])
            && self.store.name(self.store.object(item).name).to_ascii_lowercase().contains("pickup")
        {
            self.hud_pickup42=Some((receiver,item));
        }
        Ok(false)
    }

    fn run_with<A>(
        &mut self,
        function: &Arc<Function>,
        this: Option<ObjectId>,
        class: ClassId,
        args: A,
        hit_arg: impl Fn(&Self, &A, usize, usize) -> Value,
        run: impl FnOnce(&mut Self, &Arc<Function>, Option<ObjectId>, ClassId, A) -> Result<(Option<Value>, A), Error>,
    ) -> Result<(Option<Value>, A), Error> {
        // Reject only a recursive branch approaching the real thread guard.
        // Leave room for interpreter unwinding, logging and the next tick.
        #[cfg(target_os="vita")]
        if self.script.script_depth>=16 && self.script.script_depth%4==0{
            if self.room63.is_some_and(|room|!room(self.script.script_depth)) {
                return Ok((None,args));
            }
        }
        if function.entry84 != super::Entry84::Plain
            && self.entry_hook84(function, this, &args, &hit_arg)?
        {
            return Ok((None, args));
        }
        if self.script.script_depth >= MAX_SCRIPT_DEPTH {
            return Err(Error::Recursion { calls: MAX_SCRIPT_DEPTH, chain: vec![function.object_name.clone()] });
        }
        // The argument was already evaluated. Consult the live type index on
        // every call, so spawning a subclass immediately restores normal checks.
        if function.idle66==96 && self.in_place_ok() && !self.diagnostics.count_work
            && self.diagnostics.function_profile.is_none() && function.hook.is_none()
            && let Some(pawn)=this && !self.store.is_deleted(pawn)
            && self.store.array_words(pawn,"PatrolTags").is_some_and(|tags| tags.is_empty()) {
            return Ok((None,args));
        }
        if function.idle66==85 && function.hook.is_none() && function.flags & FUNC_SINGULAR==0
            && this.is_some() && self.diagnostics.trace.is_none() && !self.diagnostics.count_work
            && !self.diagnostics.detailed_functions91
            && function.params.iter().all(|&i| !function.is_out(i))
            && let Value::Object(mut node)=hit_arg(self,&args,0,function.params[0])
            && let Value::Int(max)=hit_arg(self,&args,1,function.params[1])
            && let Value::Bool(full)=hit_arg(self,&args,2,function.params[2])
            && (full || max<=4096) {
            let max=if full {max.min(32)} else {max};
            // Commit the RNG only after the whole walk has succeeded. On
            // malformed data the original interpreter must see the old seed.
            let mut rng=self.rng.clone();
            let hops=if max>0 {rng.rand()%max} else {0};
            let mut valid=true;
            for _ in 0..hops {
                let Some(cur)=node else {valid=false;break};
                if self.store.is_deleted(cur){valid=false;break}
                let Some(Value::Object(next))=self.store.get(cur,crate::Prop::NextNode)
                   else {valid=false;break};
                node=next;
            }
            if valid {
                self.rng=rng;
                #[cfg(not(target_os="vita"))]
                if std::env::var_os("VERIFY_LAYOUT82").is_some(){println!("NODE82 {hops}");}
                return Ok((Some(Value::Object(node)),args));
            }
        }
        if function.idle66==82 && function.hook.is_none() && function.flags & FUNC_SINGULAR==0
            && this.is_some() && self.diagnostics.trace.is_none() && !self.diagnostics.count_work
            && !self.diagnostics.detailed_functions91
            && crate::lower_lookup(&self.store.name_ids,"AWZombie")
                .and_then(|id|self.store.by_type72.get(&id)).is_none_or(Vec::is_empty) {
            return Ok((Some(Value::Bool(false)),args));
        }
        let mut result = if function.hook.is_none() && function.flags & FUNC_SINGULAR == 0 {
            self.script.script_depth += 1;
            let started = self.function_enter();
            let result = run(self, function, this, class, args);
            self.function_exit(function, started);
            self.script.script_depth -= 1;
            result
        } else {
            return self.run_with_hooks(function, this, class, args, hit_arg, run);
        };
        if let Err(Error::Recursion { chain, .. }) = &mut result
            && chain.len() <= RECURSION_CHAIN
        {
            chain.push(format!("{}.{}", self.store.name(self.store.class(class).name), function.object_name));
        }
        result
    }

    #[inline(never)]
    fn run_with_hooks<A>(
        &mut self,
        function: &Arc<Function>,
        this: Option<ObjectId>,
        class: ClassId,
        args: A,
        hit_arg: impl Fn(&Self, &A, usize, usize) -> Value,
        run: impl FnOnce(&mut Self, &Arc<Function>, Option<ObjectId>, ClassId, A) -> Result<(Option<Value>, A), Error>,
    ) -> Result<(Option<Value>, A), Error> {
        let singular = function.flags & FUNC_SINGULAR != 0 && this.is_some();
        if singular && let Some(object) = this
            && !self.script.in_singular.insert(object)
        {
            let value = function.return_value.map(|index| {
                let field = &function.layout.properties[index];
                zero_slot(&field.ty, field.array_dim)
            });
            return Ok((value, args));
        }
        let bolton = match function.hook {
            Some(ScriptHook::Bolton(hook)) => this.map(|object| (hook, object)),
            _ => None,
        };
        if let Some((hook, object)) = bolton {
            let momentum = function.params.get(1).map(|&index| hit_arg(&*self, &args, 1, index));
            self.bolton_before(hook, object, momentum)?;
        }
        let mut struck = None;
        if function.hook == Some(ScriptHook::TakeDamage) && let Some(victim) = this {
            let mut values = [Value::Map, Value::Map, Value::Map, Value::Map, Value::Map];
            let mut count = 0;
            for (k, &index) in function.params.iter().take(5).enumerate() {
                values[k] = hit_arg(&*self, &args, k, index);
                count = k + 1;
            }
            self.hit_seen(victim, &values[..count]);
            self.bolton_struck(victim, &values[..count])?;
            self.injuries.struck.push(victim);
            struck = Some((victim, values, count));
        }
        if function.hook == Some(ScriptHook::ProcessTraceHit) {
            let hit = std::array::from_fn(|k| hit_arg(&*self, &args, k, function.params[k]));
            self.bullet_hole(function, hit)?;
        }
        if function.hook == Some(ScriptHook::FluidHit) && let Some(feeder) = this {
            let hit: [Value; 6] = std::array::from_fn(|k| hit_arg(&*self, &args, k, function.params[k]));
            self.fluid_hit_seen(feeder, &hit);
        }
        let body_at = (function.hook == Some(ScriptHook::BodyLocation)).then(|| hit_arg(&*self, &args, 2, function.params[2]));
        let surface = (function.hook == Some(ScriptHook::GroundSpeed)).then(|| hit_arg(&*self, &args, 0, function.params[0]));
        self.script.script_depth += 1;
        let started = self.function_enter();
        let mut result = run(self, function, this, class, args);
        self.function_exit(function, started);
        self.script.script_depth -= 1;
        if let (Some(at), Some(victim), Ok((_, after))) = (&body_at, this, &result)
            && crate::interp::truthy(&hit_arg(&*self, after, 5, function.params[5]))
        {
            self.headshot_seen(victim, natives::vec3(Some(at)));
        }
        if singular && let Some(object) = this {
            self.script.in_singular.remove(&object);
        }
        if let Some((hook, object)) = bolton
            && let Err(e) = self.bolton_after(hook, object)
            && result.is_ok()
        {
            result = Err(e);
        }
        if let Some((victim, values, count)) = struck {
            self.injuries.struck.pop();
            if result.is_ok()
                && !self.injuries.struck.contains(&victim)
                && let Err(e) = self.injury_after_hit(victim, &values[..count])
            {
                result = Err(e);
            }
        }
        if let (Some(surface), Some(pawn)) = (&surface, this)
            && result.is_ok()
            && let Err(e) = self.ground_grip(pawn, surface)
        {
            result = Err(e);
        }
        if let Err(Error::Recursion { chain, .. }) = &mut result
            && chain.len() <= RECURSION_CHAIN
        {
            chain.push(format!("{}.{}", self.store.name(self.store.class(class).name), function.object_name));
        }
        result
    }

    fn trace_call(&mut self, function: &Function) {
        if let Some(trace) = &mut self.diagnostics.trace {
            trace.push(function.object_name.clone());
        }
    }

    fn run_values(&mut self, function: &Arc<Function>, this: Option<ObjectId>, class: ClassId, mut args: Vec<Value>) -> Result<(Option<Value>, Vec<Value>), Error> {
        self.trace_call(function);
        if let Some(op) = function.fast {
            return Ok((Some(crate::operators::operate(op, &mut args).unwrap_or(Value::Int(0))), args));
        }
        if function.is_native() {
            self.count(crate::profiling::Work::NativeCall);
            let value = match natives::call(self, &function.object_name, function.native_id, this, &mut args) {
                Ok(value) => value,
                Err(Error::UnknownNative(name)) => {
                    *self.diagnostics.missing_natives.entry(name).or_insert(0) += 1;
                    if function.flags & FUNC_LATENT != 0 {
                        self.script.latent.sleep = Some(0.0);
                    }
                    function.return_value.map(|index| {
                        let field = &function.layout.properties[index];
                        zero_slot(&field.ty, field.array_dim)
                    })
                }
                Err(e) => return Err(e),
            };
            return Ok((value, args));
        }
        self.count(crate::profiling::Work::ScriptCall);
        let mut locals = self.take_locals(function.mem);
        let fields = &self.store.memory.get(function.mem).fields;
        for (&index, value) in function.params.iter().zip(args.drain(..)) {
            self.store.memory.write_field(&fields[index], &mut locals, value);
        }
        let (value, locals) = self.interpret(function, this, class, locals)?;
        let fields = &self.store.memory.get(function.mem).fields;
        args.extend(function.params.iter().map(|&index| {
            if function.is_out(index) { self.store.memory.read_field(&fields[index], &locals) } else { Value::Map }
        }));
        self.give_locals(locals);
        Ok((value, args))
    }

    fn interpret(
        &mut self,
        function: &Arc<Function>,
        this: Option<ObjectId>,
        class: ClassId,
        locals: Mem,
    ) -> Result<(Option<Value>, Mem), Error> {
        // Empty base events have neither executable statements nor a result.
        // Keep normal call, hooks, argument binding, and diagnostics unchanged.
        if function.return_value.is_none() && self.diagnostics.trace.is_none() && !self.diagnostics.count_work
            && (function.statements.is_empty() || matches!(function.statements.as_slice(),
                [p2_script::Statement { expr: p2_script::Expr::Return(inner), .. }] if matches!(**inner, p2_script::Expr::Nothing)))
        {
            return Ok((None, locals));
        }
        let mut frame =
            Frame { function: Arc::clone(function), this, class, locals, switch: None, iterators: Vec::new() };
        let compiled = self.compiled(function);
        let value = if self.diagnostics.trace.is_some() {
            compiled.run_body::<true>(self, &mut frame)?
        } else {
            compiled.run_body::<false>(self, &mut frame)?
        };
        Ok((value.or_else(|| self.return_slot(&frame)), frame.locals))
    }

    fn return_slot(&self, frame: &Frame) -> Option<Value> {
        let index = frame.function.return_value?;
        let field = self.store.memory.get(frame.function.mem).fields.get(index)?;
        Some(self.store.memory.read_field(field, &frame.locals))
    }

    pub(crate) fn state_frame(&mut self, code: &Arc<Function>, object: ObjectId) -> Result<Frame, Error> {
        let class = self.store.object(object).class.ok_or_else(|| Error::Unsupported("state code of a stub".to_owned()))?;
        let locals = self.take_locals(code.mem);
        Ok(Frame { function: Arc::clone(code), this: Some(object), class, locals, switch: None, iterators: Vec::new() })
    }
}

#[cfg(test)]
mod profile91 {
    use super::*;
    use crate::FunctionProfiling::{Off, On, Detailed};
    use p2_script::{FieldLayout, StructLayout, Type};

    // Minimal package for the actual loader and report formatter. Two names
    // and two exports, no script bytes or dependencies on game data.
    fn fixture(case: &str, check: impl FnOnce(&mut Vm<&p2_package::Loader>, p2_package::PackageId)) {
        use std::io::Write;
        let path = std::env::current_dir().unwrap().join(format!("profile91-{}-{case}.u", std::process::id()));
        let mut bytes = vec![0u8; 56];
        for (at, value) in [(0, p2_package::PACKAGE_TAG), (4, 100), (12, 2), (16, 56), (20, 2), (24, 70)] {
            bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
        }
        bytes.extend_from_slice(&[2, b'A', 0, 0, 0, 0, 0, 2, b'B', 0, 0, 0, 0, 0]);
        bytes.resize(94, 0);
        bytes[88] = 1;
        std::fs::File::create_new(&path).unwrap().write_all(&bytes).unwrap();
        struct Cleanup(std::path::PathBuf);
        impl Drop for Cleanup {
            fn drop(&mut self) { std::fs::remove_file(&self.0).unwrap(); }
        }
        let _cleanup = Cleanup(path.clone());
        let mut loader = p2_package::Loader::new(path.parent().unwrap(), &[]).unwrap();
        let package = loader.pc_slot59(&path).unwrap();
        let mut vm = Vm::new(&loader);
        check(&mut vm, package);
    }

    fn function(package: p2_package::PackageId, export: usize, idle66: u8) -> Arc<Function> {
        let properties = [Type::Object, Type::Int, Type::Bool].into_iter()
            .map(|ty| FieldLayout { name: "arg".into(), array_dim: 1, flags: 0, ty }).collect();
        Arc::new(Function {
            entry84: super::super::Entry84::Plain, idle66, package, export,
            object_name: "test".into(), layout: Arc::new(StructLayout::new("test".into(), properties, 0, None)),
            mem: LayoutId::NONE, statements: vec![], native: 0, flags: 0, params: vec![0, 1, 2],
            return_value: None, fast: None, native_id: None, hook: None, links: Box::default(),
            index: 0, labels: Default::default(),
        })
    }

    #[test]
    fn in_place_respects_independent_guards() {
        let loader = p2_package::Loader::new(&std::env::current_dir().unwrap(), &[]).unwrap();
        let mut vm = Vm::new(&loader);
        for mode in [Off, On, Detailed, On, Off] {
            vm.profile_functions(mode);
            assert_eq!(vm.in_place_ok(), mode != Detailed);
            assert_eq!(vm.diagnostics.function_profile.is_some(), mode != Off);
            vm.diagnostics.trace = Some(vec![]);
            assert!(!vm.in_place_ok());
            vm.diagnostics.trace = None;
            vm.script.script_depth = MAX_SCRIPT_DEPTH;
            assert!(!vm.in_place_ok());
            vm.script.script_depth = 0;
        }
    }

    #[test]
    fn absent_zombie_uses_shortcut_in_on() {
        fixture("zombie", |vm, package| {
            let f = function(package, 0, 82);
            for mode in [Off, On, Detailed, On] {
                vm.profile_functions(mode);
                let mut expanded = false;
                let (v, _) = vm.run_with(&f, Some(ObjectId(0)), ClassId(0), (), |_, _, _, _| unreachable!(),
                    |_, _, _, _, args| { expanded = true; Ok((Some(Value::Bool(false)), args)) }).unwrap();
                assert!(matches!(v, Some(Value::Bool(false))));
                assert_eq!(expanded, mode == Detailed);
                assert_eq!(vm.take_function_profile().len(), usize::from(expanded));
            }
        });
    }

    #[test]
    fn node_shortcut_commits_rng_once_and_fallback_preserves_seed() {
        fixture("node", |vm, package| {
            let f = function(package, 0, 85);
            for mode in [Off, On] {
                vm.profile_functions(mode);
                for max in [1, 2] {
                    vm.rng = p2_math::Rng::new(1);
                    let mut expected = vm.rng.clone();
                    let hops = expected.rand() % max;
                    let args = [Value::Object(None), Value::Int(max), Value::Bool(false)];
                    let mut expanded = false;
                    let (v, _) = vm.run_with(&f, Some(ObjectId(0)), ClassId(0), args,
                        |_, a, i, _| a[i].clone(), |vm, _, _, _, args| {
                            expanded = true;
                            assert_eq!(vm.rng.session_state44(), 1);
                            vm.rng.rand();
                            Ok((Some(Value::Object(None)), args))
                        }).unwrap();
                    assert!(matches!(v, Some(Value::Object(None))));
                    assert_eq!(expanded, hops != 0);
                    assert_eq!(vm.rng.session_state44(), expected.session_state44());
                    assert_eq!(vm.take_function_profile().len(), usize::from(mode == On && expanded));
                }
            }
        });
    }

    #[test]
    fn nested_error_balances_stack_and_subtracts_child() {
        fixture("nested", |vm, package| {
            let parent = function(package, 0, 0);
            let child = function(package, 1, 0);
            for mode in [On, Detailed] {
                vm.profile_functions(mode);
                let result = vm.run_with(&parent, None, ClassId(0), (), |_, _, _, _| unreachable!(),
                    |vm, _, _, _, _| vm.run_with(&child, None, ClassId(0), (), |_, _, _, _| unreachable!(),
                        |_, _, _, _, _| Err(Error::BadJump(7))));
                assert!(matches!(result, Err(Error::BadJump(7))));
                assert_eq!(vm.script.script_depth, 0);
                let times = vm.take_function_profile();
                assert_eq!(times.len(), 2);
                let a = times.iter().find(|t| t.0 == ".A").unwrap().1;
                let b = times.iter().find(|t| t.0 == ".B").unwrap().1;
                assert_eq!((a.calls, b.calls), (1, 1));
                assert_eq!(a.total, a.own + b.total);
                assert_eq!(b.total, b.own);
                assert!(vm.take_function_profile().is_empty());
            }
        });
    }
}
