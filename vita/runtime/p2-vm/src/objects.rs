use std::sync::Arc;
use p2_package::PackageId;
use p2_script::read_properties;
use crate::config::ConfigSection;
use crate::object::Stamp;
use crate::{ClassId, Error, LoaderRef, Object, ObjectId, Value, Vm, class_export_index, editor_only, interp, memory};

impl<L: LoaderRef> Vm<L> {
    pub fn kill_values73(&mut self, player:ObjectId,index:i32)->Option<(i32,i32,bool)>{
        let f=self.find_object_function(player,"GetKillJobValues").ok()??;
        let cl=self.store.object(player).class?;
        let (_,values)=self.run(&f,Some(player),cl,vec![Value::Int(index),Value::Int(0),Value::Int(0),Value::Int(0)]).ok()?;
        match &values[..]{
            [_,Value::Int(n),Value::Int(max),Value::Int(pct),..]=>Some((*n,*max,*pct==1)),
            _=>None,
        }
    }
    pub fn prepare_combat70(&mut self,path:&str)->bool{
        let Some((package,name))=path.split_once('.') else{return false};
        if !name.contains('.') {return self.find_class(package,name).is_ok()}
        let Some((p,i))=self.loader.loaded_export_by_path_of_class(path,"Function") else{
            if let Some(state)=self.loader.loaded_export_by_path_of_class(path,"State"){
                return self.prime_state90(state).is_ok();
            }
            return false;
        };
        let Ok(f)=self.load_function(p,i) else{return false};
        if !f.is_native(){self.prime_direct78(&f);}
        // Populate the normal dispatch cache as well. Loading a function
        // alone does not populate virtual lookups on a loaded subclass.
        if let Some((owner,method))=name.split_once('.')
            && !method.contains('.') && let Ok(cl)=self.find_class(package,owner)
            && let Ok(Some(resolved))=self.find_function(cl,method) && !resolved.is_native(){
            self.prime_direct78(&resolved);
        }
        true
    }
    pub fn find_class(&mut self, package: &str, name: &str) -> Result<ClassId, Error> {
        let id = self.loader.loaded_id(package).ok_or_else(|| Error::PackageNotLoaded(package.to_owned()))?;
        if !self.store.class_exports.contains_key(&id) {
            let phase = self.profile_start();
            let pkg = &self.loader.package(id).package;
            let index = class_export_index(pkg.exports.iter().map(|e| (e.class_index, pkg.name(e.object_name))));
            self.store.class_exports.insert(id, index);
            self.profile_phase("load: class index", phase);
        }
        let export = self
            .store
            .class_exports
            .get(&id)
            .and_then(|index| crate::lower_lookup(index, name))
            .ok_or_else(|| Error::ClassNotFound(format!("{package}.{name}")))?;
        self.load_class(id, export)
    }

    pub fn redirect_class(&mut self, from: (&str, &str), to: (&str, &str)) -> bool {
        let Ok(to) = self.find_class(to.0, to.1) else { return false };
        let Ok(from) = self.find_class(from.0, from.1) else { return false };
        self.store.class_redirects.push((from, to));
        true
    }

    pub(crate) fn redirected(&self, class: ClassId) -> ClassId {
        self.store.class_redirects.iter().find(|(from, _)| *from == class).map_or(class, |&(_, to)| to)
    }

    pub fn new_object(&mut self, class: ClassId, name: Option<&str>) -> ObjectId {
        self.construct82(class, name, None)
    }

    fn construct82(&mut self, class: ClassId, name: Option<&str>, template: Option<ObjectId>) -> ObjectId {
        use std::fmt::Write as _;
        const PREFIX: &str = "Transient.";
        let (path,key) = match name {
            Some(name) => {
                let path=format!("{PREFIX}{name}");
                let key=path.to_ascii_lowercase();
                (path,key)
            }
            None => {
                let base=&self.store.names[self.store.classes[class.0 as usize].name.0 as usize];
                let counter=self.store.name_counters.entry(class).or_insert(0);
                let mut path=String::with_capacity(PREFIX.len()+base.len()+10);
                path.push_str(PREFIX);
                path.push_str(base);
                let len=path.len();
                loop {
                    path.truncate(len);
                    write!(path,"{counter}").unwrap();
                    *counter+=1;
                    let key=path.to_ascii_lowercase();
                    if !self.store.object_ids.contains_key(&key){break (path,key)}
                }
            }
        };
        let name=&path[PREFIX.len()..];
        let mem=match template {
            Some(source)=>self.store.object(source).mem().clone(),
            None=>{
                let mut mem=self.store.class(class).defaults.clone();
                if let Some(file)=self.store.class(class).per_object_config.clone() {
                    let (layout,mem_layout)=(Arc::clone(&self.store.class(class).layout),self.store.class(class).mem);
                    self.load_config(&file,ConfigSection::Object(name),&layout,mem_layout,&mut mem);
                }
                mem
            }
        };
        // ASCII folding preserves byte offsets. Reuse the canonical path suffix
        // after any per-object config has interned its own names.
        let folded = &key[PREFIX.len()..];
        let name_id = if let Some(&known) = self.store.name_ids.get(folded) {
            known
        } else {
            let id = crate::NameId(self.store.names.len() as u32);
            self.store.names.push(name.to_owned());
            self.store.name_ids.insert(folded.to_owned(), id);
            id
        };
        let mut object=Object::new(name_id,self.store.class(class).name,path,Some(class),mem);
        if template.is_some(){let _=object.mem_mut(self.store.stamp,Stamp::Drawn);}
        let id = ObjectId(self.store.objects.len() as u32);
        self.store.objects.push(object);
        self.store.object_ids.insert(key, id);
        self.set_header(id, class);
        id
    }

    pub(crate) fn duplicate_object(&mut self, template: ObjectId) -> ObjectId {
        let Some(class) = self.store.object(template).class else { return template };
        // Preserve config reads, including name interning, for per-object config.
        if self.store.class(class).per_object_config.is_none() {
            return self.construct82(class,None,Some(template));
        }
        let copy = self.new_object(class, None);
        let mem = self.store.object(template).mem().clone();
        *self.store.objects[copy.0 as usize].mem_mut(self.store.stamp, Stamp::Drawn) = mem;
        self.set_header(copy, class);
        copy
    }

    /// Written at `Object`'s own slots: a subclass may declare its own `Name`, which a lookup by name finds first.
    fn set_header(&mut self, id: ObjectId, class: ClassId) {
        if self.store.class(class).is_actor() {
            self.store.track72(id,true);
            self.store.dynamic_ids.added(id);
        }
        let name = self.store.object(id).name;
        if let Some(slot) = self.store.class(class).name_slot {
            self.store.set_property_at(id, slot, Value::Name(name));
        }
        let class_object = self.class_object(class);
        if let Some(slot) = self.store.class(class).class_slot {
            self.store.set_property_at(id, slot, Value::Object(Some(class_object)));
        }
    }

    pub(crate) fn class_object(&mut self, class: ClassId) -> ObjectId {
        if let Some(class_object) = self.store.class(class).class_object {
            return class_object;
        }
        let class_path = format!("{}.{}", self.loader.package(self.store.class(class).package).name, self.store.name(self.store.class(class).name));
        let class_object = self.stub(&class_path, crate::class_load::CLASS);
        self.store.classes[class.0 as usize].class_object = Some(class_object);
        class_object
    }

    pub(crate) fn object_key(&self, path: &str, class_name: &str) -> String {
        let key = path.to_ascii_lowercase();
        let Some(&existing) = self.store.object_ids.get(&key) else { return key };
        let existing = self.store.name(self.store.object(existing).class_name);
        if class_name.is_empty() || existing.eq_ignore_ascii_case(class_name) {
            return key;
        }
        let ours = self.loader.loaded_export_by_path_of_class(path, class_name);
        let theirs = self.loader.loaded_export_by_path_of_class(path, existing);
        match (ours, theirs) {
            (Some(ours), Some(theirs)) if ours != theirs => format!("{key}|{}", class_name.to_ascii_lowercase()),
            _ => key,
        }
    }

    pub(crate) fn export_of(&self, object: ObjectId) -> Option<(PackageId, usize)> {
        let object = self.store.object(object);
        let class = self.store.name(object.class_name);
        std::iter::once(class)
            .chain(interp::intrinsic_subclasses(class))
            .find_map(|class| self.loader.loaded_export_by_path_of_class(&object.path, class))
            .or_else(|| self.loader.loaded_export_by_path(&object.path))
    }

    pub fn stub(&mut self, path: &str, class_name: &str) -> ObjectId {
        let key = self.object_key(path, class_name);
        if let Some(&id) = self.store.object_ids.get(&key) {
            return id;
        }
        let name = path.rsplit('.').next().unwrap_or(path);
        let object = Object::new(self.intern(name), self.intern(class_name), path.to_owned(), None, memory::Mem::default());
        let id = ObjectId(self.store.objects.len() as u32);
        self.store.objects.push(object);
        self.store.object_ids.insert(key, id);
        id
    }

    pub(crate) fn load_package(&mut self, package: &str) {
        if self.loader.loaded_id(package).is_some() || self.loader.find(package).is_none() {
            return;
        }
        match self.loader.with_package(package) {
            Some(Ok(loader)) => {
                self.refs72.clear();
                self.loader = loader;
                self.diagnostics.log.push(format!("Loaded package {package} for script"));
            }
            Some(Err(error)) => self.diagnostics.log.push(format!("Could not load package {package}: {error}")),
            None => {}
        }
    }

    pub(crate) fn load_stub(&mut self, object: ObjectId) {
        if self.store.object(object).class.is_none()
            && let Some((package, export)) = self.export_of(object)
            && self.load_object(package, export).is_err()
        {
            self.diagnostics.log.push(format!("Could not load {}", self.store.object(object).path));
        }
    }

    pub fn load_object(&mut self, package: PackageId, export: usize) -> Result<ObjectId, Error> {
        let loader = self.loader.clone();
        let loaded = loader.package(package);
        let pkg = &loaded.package;
        let entry = pkg.exports.get(export).ok_or(Error::BadExport(export))?;
        let id = self.object_ref(pkg, package, export as i32 + 1).ok_or(Error::BadExport(export))?;
        let Some((class_package, class_export)) = self.loader.loaded_export(package, entry.class_index) else {
            return Ok(id);
        };
        if self.store.object(id).class.is_some() || editor_only(pkg, export) {
            return Ok(id);
        }
        let class = self.load_class(class_package, class_export)?;
        let layout = Arc::clone(&self.store.class(class).layout);
        let mut properties = self.store.class(class).defaults.clone();
        let tags=if loaded.motion30() && entry.serial_size==0 && pkg.object_name(entry.class_index).is_some_and(|class|class.eq_ignore_ascii_case("Texture")) {
            loaded.display_window518(export,|p,b,e| -> Result<_,Error>{
                let mut r=p.export_reader(b,e)?;
                Ok(read_properties(p,&mut r,&layout)?)
            }).map_err(|_|Error::BadExport(export))?.0
        }else{
            let mut r=pkg.export_reader(&loaded.data,entry)?;
            let tags=read_properties(pkg,&mut r,&layout)?;
            // Save native tails only after the actual class-aware tag decode.
            // Legacy string sizes make a generic tag skip unsafe.
            if self.tails72.len()<32768{
                self.tails72.insert((package,export),(class,r.rest().len()));
            }
            tags
        };
        self.apply(pkg, package, &layout, self.store.class(class).mem, &mut properties, tags.values);
        let stamp = self.store.stamp;
        let object = &mut self.store.objects[id.0 as usize];
        object.class = Some(class);
        *object.mem_mut(stamp, Stamp::Drawn) = properties;
        self.set_header(id, class);
        Ok(id)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use p2_package::Loader;
    use p2_test_package::PackageBuilder;

    use crate::{Value, Vm};

    #[test]
    fn dynamic_load_object_loads_a_package_the_map_did_not() {
        let mut assets = PackageBuilder::new("LateAssets");
        assets.class("Thing", None);
        let dir = assets.write_to_temp("late-package").unwrap();
        PackageBuilder::new("EarlyScripts").write_to_temp("late-package").unwrap();
        let mut loader = Loader::new(&dir, &["*.u".into()]).unwrap();
        loader.load("EarlyScripts").unwrap();
        let mut vm = Vm::new(Arc::new(loader));
        assert!(vm.loader().loaded_id("LateAssets").is_none());
        let found = vm.call_native("DynamicLoadObject", None, &mut [Value::Str("LateAssets.Thing".into()), Value::Object(None)]).unwrap();
        assert!(vm.loader().loaded_id("LateAssets").is_some());
        assert!(matches!(found, Some(Value::Object(Some(_)))), "{found:?}");
        assert!(vm.loader().loaded_id("EarlyScripts").is_some());
    }
}
