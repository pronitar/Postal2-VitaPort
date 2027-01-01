use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use p2_package::PackageId;
use p2_script::{Expr, ScriptObject, Source, class_name, decode_script_linked, read_export};
use rustc_hash::{FxHashMap, FxHashSet};
use crate::{ClassId, Error, NameId, ObjectId, LoaderRef, Value, Vm};
use p2_script::flags::{CPF_PARM, CPF_RETURN_PARM};
use super::{Function, INTRINSIC_SUPER, UNLINKED, is_native_declaration};

impl<L: LoaderRef> Vm<L> {
    pub fn find_function(&mut self, class: ClassId, name: &str) -> Result<Option<Arc<Function>>, Error> {
        let name = self.intern(name);
        self.find_function_id(class, name)
    }

    pub fn find_function_id(&mut self, class: ClassId, name: NameId) -> Result<Option<Arc<Function>>, Error> {
        if let Some(found) = self.script.lookups.functions.get(&(class, None, name)) {
            return Ok(found.clone());
        }
        let key = (self.store.name(name).to_ascii_lowercase(), false);
        let found = self.search_function(class, &key)?;
        self.script.lookups.functions.insert((class, None, name), found.clone());
        Ok(found)
    }

    fn search_function(&mut self, class: ClassId, key: &(String, bool)) -> Result<Option<Arc<Function>>, Error> {
        self.count(crate::profiling::Work::FunctionSearch);
        let mut current = Some(class);
        while let Some(class) = current {
            let (package, export) = (self.store.class(class).package, self.store.class(class).export);
            if let Some((package, export)) = self.find_child(package, export, key)? {
                return self.load_function(package, export).map(Some);
            }
            current = self.store.class(class).super_class;
        }
        Ok(None)
    }

    pub(crate) fn find_child(
        &mut self,
        package: PackageId,
        export: usize,
        key: &(String, bool),
    ) -> Result<Option<(PackageId, usize)>, Error> {
        Ok(self.children_of(package, export)?.get(key).copied())
    }

    pub(crate) fn children_of(&mut self, package: PackageId, export: usize) -> Result<&FxHashMap<(String, bool), (PackageId, usize)>, Error> {
        if !self.script.children.contains_key(&(package, export)) {
            let phase = self.profile_start();
            let mut children = FxHashMap::default();
            let loaded = self.loader.package(package);
            let definition = read_export(&loaded.package, &loaded.data, export)?;
            let mut child = definition.as_ref().and_then(ScriptObject::as_struct).map_or(0, |s| s.children);
            for _ in 0..=loaded.package.imports.len() + loaded.package.exports.len() {
                let Some((child_package, child_export)) = self.loader.loaded_export(package, child) else { break };
                let child_pkg = self.loader.package(child_package);
                let (next,is_state)=p2_script::child_link72(&child_pkg.package,&child_pkg.data,child_export)?;
                if let Some(is_state) = is_state {
                    let child_name = child_pkg.package.name(child_pkg.package.exports[child_export].object_name);
                    children.entry((child_name.to_ascii_lowercase(), is_state)).or_insert((child_package, child_export));
                }
                child=next;
            }
            self.script.children.insert((package, export), children);
            self.profile_phase("load: functions of a class", phase);
        }
        Ok(&self.script.children[&(package, export)])
    }

    pub fn load_function(&mut self, package: PackageId, export: usize) -> Result<Arc<Function>, Error> {
        if let Some(function) = self.script.functions.get(&(package, export)) {
            return Ok(Arc::clone(function));
        }
        let phase = self.profile_start();
        let loaded = self.loader.package(package);
        let pkg = &loaded.package;
        let (base, native, flags) = match read_export(pkg, &loaded.data, export)? {
            Some(ScriptObject::Function(f)) => (f.base, f.native, f.flags),
            Some(ScriptObject::State(s)) => (s.base, 0, 0),
            _ => return Err(Error::BadExport(export)),
        };
        let layout = self.layouts.layout(Source { package: pkg, data: &loaded.data }, export)?;
        let (statements, links) = decode_script_linked(pkg, &base.script, base.script_size)?;
        let mut seen = FxHashSet::default();
        let (mut params, mut return_value) = (Vec::new(), None);
        for (index, field) in layout.properties.iter().enumerate() {
            if !seen.insert(field.name.to_ascii_lowercase()) {
                continue;
            }
            if field.flags & CPF_RETURN_PARM != 0 {
                return_value = Some(index);
            } else if field.flags & CPF_PARM != 0 {
                params.push(index);
            }
        }
        let object_name = pkg.name(pkg.exports[export].object_name).to_owned();
        let native_id = if is_native_declaration(native, flags) { crate::native_id::Native::from_name(&object_name) } else { None };
        let mem = self.store.memory.of(&layout);
        let hook = if object_name.eq_ignore_ascii_case("BlowThisUp") && params.len() == 2
            && loaded.name.eq_ignore_ascii_case("FX")
            && pkg.object_name(pkg.exports[export].package_index)
                .is_some_and(|class| class.eq_ignore_ascii_case("KActorExplodable"))
        {
            Some(crate::script_hooks::ScriptHook::VehicleGroundRecovery020)
        } else {
            crate::script_hooks::ScriptHook::of(&object_name, params.len())
        };
        // Class Tick only. Streaming.Tick, probes and other state overrides
        // are separate exports. Never specialize a state by the pawn's class.
        // NPC94: mark only the stock 5100 caller and callee. The caller has
        // one virtual call whose three arguments are unmodified local parameters.
        // Only the checked retail implementation iterates PathNodes without
        // evaluating any action when PatrolTags is empty. Unknown scripts fall through.
        let idle66=if object_name=="BuildPatrolPath" && export==13332 && native==0 && flags==0x20002
            && params.is_empty() && return_value.is_none() && hook.is_none()
            && pkg.object_name(pkg.exports[export].package_index)==Some("P2Pawn")
            && pkg.object_name(-98)==Some("PathNode") && pkg.object_name(1852)==Some("PatrolTags")
            && pkg.exports[1851].package_index==pkg.exports[export].package_index
            && pkg.object_name(3101)==Some("newnode") && pkg.object_name(1897)==Some("i")
            && [3101usize,1897].iter().all(|&n|pkg.exports[n-1].package_index==13333)
            && base.script.len()==87
            && base.script.iter().fold(14695981039346656037u64,|h,&b|(h^b as u64).wrapping_mul(1099511628211))==3891419217719957740
        {96}else if object_name=="NotifyKilled" && native==0 && params.len()==3
            && return_value.is_none() && !is_native_declaration(native,flags)
            && flags & p2_script::flags::FUNC_SINGULAR == 0 && hook.is_none()
            && params.iter().all(|&i|layout.properties[i].flags & p2_script::flags::CPF_OUT_PARM == 0)
        {
            let body94=base.script.iter().fold(14695981039346656037u64,|h,&b|(h^b as u64).wrapping_mul(1099511628211));
            let names94=|third:&str| params.iter().zip(["Killer","Killed",third])
                .all(|(&i,p)|layout.properties[i].name.eq_ignore_ascii_case(p));
            let refs94=|pairs:&[(i32,&str)]|pairs.iter().all(|&(i,n)|pkg.object_name(i)==Some(n));
            match (export+1,pkg.object_name(pkg.exports[export].package_index),base.script.len(),body94) {
                (4771,Some("Controller"),50,16693031677143273470) if names94("Other")
                    && refs94(&[(254,"Enemy"),(550,"Focus"),(1109,"Target"),(1141,"Other")])
                    && [254usize,550,1109].iter().all(|&n|pkg.exports[n-1].package_index==pkg.exports[export].package_index)
                    && pkg.exports[1140].package_index==4771 => 94,
                (7913,Some("GameInfo"),61,17403682919183399341) if names94("KilledPawn")
                    && refs94(&[(6,"Level"),(101,"ControllerList"),(98,"nextController"),(755,"C"),
                        (2338,"Killer"),(2339,"Killed"),(2340,"KilledPawn")])
                    && [755usize,2338,2339,2340].iter().all(|&n|pkg.exports[n-1].package_index==7913)
                    && pkg.names.get(360).is_some() && pkg.name(360)=="NotifyKilled" => 95,
                _=>0,
            }
        }else if native==0 && params.len()==1 && return_value.is_some()
            && matches!(base.script.as_slice(),
                [47,97,56,32,135,0,a,b,30,0,0,250,68,0,_,_,22,50,0,7,49,0,25,0,c,d,8,0,4,97,47,33,124,1,22,48,4,39,49,48,4,40,4,11]
                if a==c && b==d && matches!((*a,*b),(124,11)|(67,12)))
            && pkg.object_name(-7)==Some("P2Pawn") && pkg.name(124)=="AWZombie"
            && object_name=="ZombiePerimeterCheck" {82}
        else if native==0 && params.len()==3 && return_value.is_some()
            && object_name=="FindRandomNode"
            && pkg.object_name(pkg.exports[export].package_index)==Some("LambController")
            && base.script.as_slice()==[7,29,0,45,0,124,100,7,29,0,151,0,84,52,44,32,22,15,0,84,52,44,32,15,0,66,52,167,0,84,52,22,7,83,0,151,0,66,52,37,22,15,0,87,52,25,0,87,52,5,0,4,1,204,18,166,0,66,52,22,6,42,0,4,0,87,52,4,11]
            && pkg.object_name(-1164).is_some_and(|s|s.eq_ignore_ascii_case("NextNode"))
            && params.iter().zip(["cur","Max","bUseFullList"]).all(|(&i,p)|layout.properties[i].name.eq_ignore_ascii_case(p))
            {85}
        else if native==0 && params.is_empty() && object_name=="PreSaveGame"
            && pkg.object_name(pkg.exports[export].package_index)==Some("Actor")
            && base.script.as_slice()==[28,88,13,37,1,89,18,1,101,10,1,76,34,22,7,51,0,176,1,101,10,30,0,0,0,0,22,15,1,101,10,30,0,0,0,0,6,77,0,7,77,0,177,1,101,10,30,0,0,128,63,22,15,1,101,10,30,0,0,128,63,4,11]
            && pkg.object_name(856)==Some("GetAnimParams") && pkg.object_name(1177)==Some("SaveAnim")
            && pkg.object_name(677)==Some("SaveFrame") && pkg.object_name(2188)==Some("SaveRate") {83}
        else if native==0 && params.is_empty() && object_name=="PostSaveGame" && base.script.as_slice()==[4,11] {84}
        else if object_name=="AnimEnd" && native==0 && params.len()==1
            && pkg.object_name(pkg.exports[export].package_index)==Some("Idle")
            && base.script.as_slice()==[27,94,3,22,4,11] && pkg.name(222)=="PlayIdleAnim" { 80 }
        else if object_name=="PlayIdleAnim" && native==0 && params.is_empty()
            && pkg.object_name(pkg.exports[export].package_index)==Some("P2Weapon")
            && base.script.as_slice()==[97,3,33,110,2,1,126,94,30,0,0,0,0,22,4,11]
            && pkg.name(174)=="Idle" && pkg.object_name(6078)==Some("WeaponSpeedIdle") { 81 }
        else if object_name=="Tick" && params.len()==1 && native==0 {
            let outer=pkg.object_name(pkg.exports[export].package_index).unwrap_or_default();
            // Only dispatch these exact stock 5100 bodies. A different
            // package or override falls through to the interpreter.
            let body=base.script.iter().fold(2166136261u32,|h,&b|(h^b as u32).wrapping_mul(16777619));
            match (outer,body) {("Head",317671491|615478912)=>1,("DoorMover",3276304829|419775963)=>2,("NPCUrethraWeapon",1953512419|517668293)=>3,_=>0}
        }else{0};
        let mut labels = FxHashMap::default();
        for statement in &statements {
            if let Expr::LabelTable(table) = &statement.expr {
                for &(name, offset) in table {
                    if let Ok(offset) = u32::try_from(offset) {
                        labels.entry(self.package_name(package, name)).or_insert(offset);
                    }
                }
            }
        }
        let function = Arc::new(Function {
            idle66,
            entry84: super::Entry84::of(&object_name),
            object_name,
            package,
            export,
            layout,
            mem,
            statements,
            native,
            flags,
            params,
            return_value,
            native_id,
            fast: native_id.filter(|native| native.is_fast()),
            hook,
            links: (0..links).map(|_| AtomicU64::new(UNLINKED)).collect(),
            index: u32::try_from(self.script.lookups.function_table.len()).unwrap_or(u32::MAX),
            labels,
        });
        self.script.functions.insert((package, export), Arc::clone(&function));
        self.script.lookups.function_table.push(Arc::clone(&function));
        self.profile_phase("load: function", phase);
        Ok(function)
    }

    pub(super) fn context_class(&mut self, context: Option<ObjectId>) -> Result<Option<ClassId>, Error> {
        let Some(object) = context else { return Ok(None) };
        if let Some(class) = self.store.object(object).class {
            return Ok(Some(class));
        }
        if self.store.object(object).class_name == self.script.lookups.class_names.class {
            return self.class_of_object(object);
        }
        Ok(None)
    }

    pub fn stub_is_a(&self, object: ObjectId, class_name: &str) -> bool {
        let object = self.store.object(object);
        if object.class.is_some() {
            return false;
        }
        let mut current = self.store.name(object.class_name);
        let mut loaded = self.store.class_by_name.get(&object.class_name).copied();
        for _ in 0..16 {
            if current.eq_ignore_ascii_case(class_name) {
                return true;
            }
            if let Some(class) = loaded {
                return self.class_is_a(class, class_name);
            }
            match INTRINSIC_SUPER.iter().find(|(class, _)| class.eq_ignore_ascii_case(current)) {
                Some(&(_, parent)) => {
                    current = parent;
                    loaded = self.store.name_ids.get(&parent.to_ascii_lowercase()).and_then(|name| self.store.class_by_name.get(name)).copied();
                }
                None => return false,
            }
        }
        false
    }

    pub fn class_is_a(&self, class: ClassId, class_name: impl crate::ClassName) -> bool {
        class_name.is_base_of(&self.store, class)
    }

    pub(super) fn cast_target(&mut self, package: PackageId, class: i32) -> NameId {
        if let Some(&id) = self.script.lookups.cast_targets.get(&(package, class)) {
            return id;
        }
        let loader = self.loader.clone();
        let id = self.intern(loader.package(package).package.object_name(class).unwrap_or(""));
        self.script.lookups.cast_targets.insert((package, class), id);
        id
    }

    pub(crate) fn package_name(&mut self, package: PackageId, index: usize) -> NameId {
        if let Some(&id) = self.script.lookups.names.get(&(package, index)) {
            return id;
        }
        let text = self.loader.package(package).package.name(index).to_owned();
        let id = self.intern(&text);
        self.script.lookups.names.insert((package, index), id);
        id
    }

    pub(super) fn reference_property(&self, class: ClassId, package: PackageId, reference: i32) -> Option<usize> {
        self.store.property_index(class, self.loader.package(package).package.object_name(reference).unwrap_or(""))
    }

    pub(super) fn stub_member(&mut self, object: ObjectId, package: PackageId, reference: i32) -> Value {
        let name = self.loader.package(package).package.object_name(reference).unwrap_or("");
        if name.eq_ignore_ascii_case("Name") {
            return Value::Name(self.store.object(object).name);
        }
        match ["USize", "UClamp", "VSize", "VClamp"].iter().position(|member| name.eq_ignore_ascii_case(member)) {
            Some(member) => Value::Int(self.texture_size(object)[member / 2]),
            None => Value::Int(0),
        }
    }

    pub(super) fn native_function(&mut self, index: u16) -> Option<(PackageId, usize)> {
        if self.script.lookups.native_declarations.is_empty() {
            for id in self.loader.package_names().filter_map(|name| self.loader.loaded_id(name)) {
                let loaded = self.loader.package(id);
                if !loaded.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("u")) {
                    continue;
                }
                for export in 0..loaded.package.exports.len() {
                    if class_name(&loaded.package, &loaded.package.exports[export]) == "Function"
                        && let Ok(Some(ScriptObject::Function(f))) = read_export(&loaded.package, &loaded.data, export)
                        && f.native != 0
                    {
                        self.script.lookups.native_declarations.insert(f.native, (id, export));
                    }
                }
            }
        }
        self.script.lookups.native_declarations.get(&index).copied()
    }
}
