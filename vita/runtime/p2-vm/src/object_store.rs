use p2_math::{Rotator, Vector};
use p2_package::PackageId;
use p2_script::Type;
use rustc_hash::FxHashMap;

use std::sync::atomic::{AtomicBool, Ordering};

use crate::enums::EPhysics;
use crate::interp::{float, int};
use crate::object::{Span, Stamp};
use crate::props::DRAWN;
use crate::{Class, ClassId, ClassName, NameId, Object, ObjectId, Prop, PropertyName, Value, actors, lower_lookup, memory, profiling};

#[derive(Default)]
pub struct ObjectStore {
    pub(crate) names: Names78,
    pub(crate) name_ids: FxHashMap<String, NameId>,
    pub(crate) objects: ObjectSlots600,
    pub(crate) object_ids: FxHashMap<String, ObjectId>,
    pub(crate) by_type72: FxHashMap<NameId, Vec<ObjectId>>,
    pub(crate) actor_ids: std::collections::BTreeSet<ObjectId>,
    pub(crate) dynamic_ids: actors::DynamicActors,
    pub(crate) classes: Vec<Shared78<Class>>,
    pub(crate) class_ids: FxHashMap<(PackageId, usize), ClassId>,
    pub(crate) class_by_name: FxHashMap<NameId, ClassId>,
    pub(crate) class_exports: FxHashMap<PackageId, FxHashMap<String, usize>>,
    pub(crate) name_counters: FxHashMap<ClassId, u32>,
    pub(crate) class_redirects: Vec<(ClassId, ClassId)>,
    pub(crate) memory: memory::MemLayouts,
    pub(crate) work: profiling::Counters,
    pub(crate) count_work: bool,
    pub(crate) stamp: u64,
    drawn_reads: AtomicBool,
}

impl ObjectStore {
    // Match actor_ids' iterator order even when exports are materialized out of order.
    pub(crate) fn track72(&mut self, id:ObjectId, add:bool) {
        if !(if add {self.actor_ids.insert(id)} else {self.actor_ids.remove(&id)}) {return}
        self.objects.karma92.track(id.0 as usize,add);
        let mut current=self.object(id).class;
        while let Some(c)=current {
            let name=self.class(c).name;
            current=self.class(c).super_class;
            let ids=self.by_type72.entry(name).or_default();
            if add && ids.last().is_none_or(|&last| last<id) { ids.push(id);continue }
            match ids.binary_search(&id) {
                Err(i) if add=>ids.insert(i,id),
                Ok(i) if !add=>{ids.remove(i);},
                _=>{}
            }
        }
    }

    pub fn stamp(&self) -> u64 {
        self.stamp
    }

    pub fn next_stamp(&mut self) {
        self.stamp += 1;
    }

    pub fn reading_drawn<T>(&self, read: impl FnOnce() -> T) -> T {
        self.drawn_reads.store(true, Ordering::Relaxed);
        let result = read();
        self.drawn_reads.store(false, Ordering::Relaxed);
        result
    }

    #[inline]
    fn check_drawn_read(&self, property: impl PropertyName) {
        if cfg!(debug_assertions) && self.drawn_reads.load(Ordering::Relaxed) {
            let prop = property.prop();
            assert!(prop.is_some_and(|prop| DRAWN.contains(&prop)), "the host draws from {prop:?}, which is not on the drawn list");
        }
    }

    pub(crate) fn stamp_at(&self, object: ObjectId, span: Span) -> Stamp {
        match self.objects.get(object.0 as usize).and_then(|object| object.class) {
            Some(class) if !self.class(class).resolved.drawn(span) => Stamp::Written,
            _ => Stamp::Drawn,
        }
    }

    fn write_span(&mut self, object: ObjectId, span: Span, most: Stamp, apply: impl FnOnce(&memory::MemLayouts, &mut memory::Mem)) {
        let kind = match most {
            Stamp::Drawn => self.stamp_at(object, span),
            Stamp::Written => Stamp::Written,
        };
        let memory = &self.memory;
        self.objects[object.0 as usize].write(self.stamp, kind, span, |mem| apply(memory, mem));
    }

    #[inline]
    pub fn name(&self, id: NameId) -> &str {
        &self.names[id.0 as usize]
    }

    #[inline]
    pub fn object(&self, id: ObjectId) -> &Object {
        &self.objects[id.0 as usize]
    }

    #[inline]
    pub fn class(&self, id: ClassId) -> &Class {
        &self.classes[id.0 as usize]
    }

    pub fn property_index(&self, class: ClassId, name: &str) -> Option<usize> {
        self.count_property(name);
        let class = self.class(class);
        class.index.get(name).copied().or_else(|| {
            self.count(profiling::Work::PropertyScan);
            lower_lookup(&class.lower_index, name)
        })
    }

    pub(crate) fn field(&self, object: ObjectId, property: impl PropertyName) -> Option<memory::Field> {
        self.check_drawn_read(property);
        property.field_in(self, self.object(object).class?)
    }

    pub fn get(&self, object: ObjectId, property: impl PropertyName) -> Option<Value> {
        if property.is_resolved()
            && let Some((word, shape)) = self.word(object, property)
        {
            return Some(memory::scalar(word, shape));
        }
        let field = self.field(object, property)?;
        Some(self.memory.read_field(&field, self.object(object).mem()))
    }

    #[inline]
    pub(crate) fn word(&self, object: ObjectId, property: impl PropertyName) -> Option<(u32, memory::Shape)> {
        self.check_drawn_read(property);
        let object_ref = self.object(object);
        let (word, shape) = property.word_in(self, object_ref.class?)?;
        match shape {
            memory::Shape::Byte | memory::Shape::Int | memory::Shape::Bool | memory::Shape::Float | memory::Shape::Object | memory::Shape::Name => {
                Some((*object_ref.mem().words.get(word as usize)?, shape))
            }
            _ => None,
        }
    }

    #[inline]
    pub(crate) fn member_words<const N: usize>(&self, object: ObjectId, property: impl PropertyName) -> Option<[(u32, memory::Shape); N]> {
        const { assert!(N <= 3, "member_words reaches a struct's first three members (`MemLayout::head`)") };
        self.check_drawn_read(property);
        let object_ref = self.object(object);
        let (base, memory::Shape::Struct(id)) = property.word_in(self, object_ref.class?)? else { return None };
        let head = &self.memory.get(id).head;
        let words = &object_ref.mem().words;
        Some(std::array::from_fn(|i| match head.get(i) {
            Some(&(word, shape)) if shape != memory::Shape::Map => (words.get((base + word) as usize).copied().unwrap_or(0), shape),
            _ => (0, memory::Shape::Map),
        }))
    }

    pub fn color_of(&self, object: ObjectId, property: impl PropertyName) -> Option<[u8; 4]> {
        let field = self.field(object, property)?;
        let (memory::Shape::Struct(id), 1) = (field.shape, field.dim) else { return None };
        let (members, words) = (&self.memory.get(id).fields, &self.object(object).mem().words);
        let byte = |i: usize| members.get(i).and_then(|m| words.get((field.word + m.word) as usize)).map(|&word| word as u8);
        Some([byte(2)?, byte(1)?, byte(0)?, byte(3)?])
    }

    pub(crate) fn members<const N: usize>(&self, object: ObjectId, property: impl PropertyName) -> Option<[Value; N]> {
        Some(self.member_words::<N>(object, property)?.map(|(word, shape)| memory::scalar(word, shape)))
    }

    pub(crate) fn set_members<const N: usize>(&mut self, object: ObjectId, property: impl PropertyName, values: [Value; N]) -> bool {
        let Some(field) = self.field(object, property) else { return false };
        let (memory::Shape::Struct(id), 1) = (field.shape, field.dim) else { return false };
        self.write_span(object, Span::of(&field), Stamp::Drawn, |memory, mem| {
            for (m, value) in memory.get(id).fields.iter().zip(values) {
                memory.write(m.shape, m.dim, mem, (field.word + m.word) as usize, (field.heap + m.heap) as usize, value);
            }
        });
        true
    }

    pub(crate) fn array_words(&self, object: ObjectId, property: impl PropertyName) -> Option<&[u32]> {
        let field = self.field(object, property)?;
        let (memory::Shape::Array(elem), 1) = (field.shape, field.dim) else { return None };
        if self.memory.element_size(elem) != (1, 0) {
            return None;
        }
        match self.object(object).mem().heap.get(field.heap as usize)? {
            memory::Heap::Array(array) => array.mem.words.get(..array.len as usize),
            memory::Heap::Str(_) => None,
        }
    }

    pub fn boltons92(&self, owner:ObjectId)->Option<impl Iterator<Item=(NameId,bool,bool,ObjectId)>+'_>{
        self.memory.bolt_rows92(self.field(owner,"Boltons")?,self.object(owner).mem())
    }

    pub fn objects_of(&self, object: ObjectId, property: impl PropertyName) -> impl Iterator<Item = Option<ObjectId>> + '_ {
        self.array_words(object, property).unwrap_or_default().iter().map(|&word| memory::object(word))
    }

    pub(crate) fn element_of(&self, object: ObjectId, property: impl PropertyName, index: usize) -> Option<Value> {
        let field = self.field(object, property)?;
        let mem = self.object(object).mem();
        if field.dim > 1 {
            if index >= field.dim as usize {
                return None;
            }
            let (word, heap) = (field.word as usize + index * field.words as usize, field.heap as usize + index * field.heaps as usize);
            return Some(self.memory.read(field.shape, 1, mem, word, heap));
        }
        let memory::Shape::Array(elem) = field.shape else { return None };
        let memory::Heap::Array(array) = mem.heap.get(field.heap as usize)? else { return None };
        if index >= array.len as usize {
            return None;
        }
        let f = self.memory.get(elem).fields[0];
        let (w, h) = self.memory.element_size(elem);
        Some(self.memory.read(f.shape, f.dim, &array.mem, index * w as usize, index * h as usize))
    }

    pub(crate) fn set_element(&mut self, object: ObjectId, property: impl PropertyName, index: usize, value: Value) -> bool {
        let Some(field) = self.field(object, property) else { return false };
        if index >= field.dim as usize {
            return false;
        }
        let (word, heap) = (field.word + index as u32 * field.words, field.heap + index as u32 * field.heaps);
        let span = Span::place(word, heap, (field.words, field.heaps), 1);
        self.write_span(object, span, Stamp::Drawn, |memory, mem| memory.write(field.shape, 1, mem, word as usize, heap as usize, value));
        true
    }

    pub(crate) fn object_list(&self, object: ObjectId, property: impl PropertyName) -> Vec<ObjectId> {
        self.array_words(object, property).map_or_else(Vec::new, |words| words.iter().filter_map(|&w| memory::object(w)).collect())
    }

    pub fn properties(&self, object: ObjectId) -> Vec<Value> {
        let object = self.object(object);
        let Some(class) = object.class else { return Vec::new() };
        self.memory.get(self.class(class).mem).fields.iter().map(|field| self.memory.read_field(field, object.mem())).collect()
    }

    pub fn property_at(&self, object: ObjectId, index: usize) -> Option<Value> {
        let object_ref = self.object(object);
        let field = *self.memory.get(self.class(object_ref.class?).mem).fields.get(index)?;
        Some(self.memory.read_field(&field, object_ref.mem()))
    }

    pub(crate) fn set_property_at(&mut self, object: ObjectId, index: usize, value: Value) -> bool {
        let Some(class) = self.object(object).class else { return false };
        let Some(&field) = self.memory.get(self.class(class).mem).fields.get(index) else { return false };
        self.write_span(object, Span::of(&field), Stamp::Drawn, |memory, mem| memory.write_field(&field, mem, value));
        true
    }

    fn member_place(&self, class: ClassId, first: &str, members: &[&str]) -> Option<(memory::Shape, u32, usize, usize)> {
        let index = self.property_index(class, first)?;
        let field = *self.memory.get(self.class(class).mem).fields.get(index)?;
        let mut ty = &self.class(class).layout.properties[index].ty;
        let (mut shape, mut dim, mut word, mut heap) = (field.shape, field.dim, field.word as usize, field.heap as usize);
        for member in members {
            let (Type::Struct(layout), memory::Shape::Struct(id), 1) = (ty, shape, dim) else { return None };
            let index = layout.properties.iter().position(|p| p.name.eq_ignore_ascii_case(member))?;
            let f = *self.memory.get(id).fields.get(index)?;
            ty = &layout.properties[index].ty;
            (shape, dim, word, heap) = (f.shape, f.dim, word + f.word as usize, heap + f.heap as usize);
        }
        Some((shape, dim, word, heap))
    }

    pub fn get_path(&self, object: ObjectId, path: &[&str]) -> Option<Value> {
        let (first, members) = path.split_first()?;
        let (shape, dim, word, heap) = self.member_place(self.object(object).class?, first, members)?;
        Some(self.memory.read(shape, dim, self.object(object).mem(), word, heap))
    }

    pub fn set_path(&mut self, object: ObjectId, path: &[&str], value: Value) -> bool {
        let Some((first, members)) = path.split_first() else { return false };
        let Some(class) = self.object(object).class else { return false };
        let Some((shape, dim, word, heap)) = self.member_place(class, first, members) else { return false };
        let span = Span::place(word as u32, heap as u32, self.memory.size(shape), dim);
        self.write_span(object, span, Stamp::Drawn, |memory, mem| memory.write(shape, dim, mem, word, heap, value));
        true
    }

    pub(crate) fn set_unstamped(&mut self, object: ObjectId, property: impl PropertyName, value: Value) -> bool {
        let Some(field) = self.field(object, property) else { return false };
        self.memory.write_field(&field, self.objects[object.0 as usize].mem_mut_unstamped(), value);
        true
    }

    #[inline]
    pub fn set(&mut self, object: ObjectId, property: impl PropertyName, value: Value) -> bool {
        if let Some(key)=property.prop() {
            use memory::Shape;
            let bits=match &value {
                Value::Float(x)=>Some((Shape::Float,x.to_bits())),
                Value::Bool(x)=>Some((Shape::Bool,u32::from(*x))),
                Value::Int(x)=>Some((Shape::Int,*x as u32)),
                Value::Byte(x)=>Some((Shape::Byte,u32::from(*x))),
                Value::Name(x)=>Some((Shape::Name,x.0)),
                Value::Object(x) if *x!=Some(ObjectId(u32::MAX))=>Some((Shape::Object,memory::object_word(*x))),
                _=>None,
            };
            if let Some((shape,bits))=bits && self.scalar020(object,key,shape,bits) {return true;}
        }
        self.set_general020(object,property,value)
    }

    fn scalar020(&mut self, id:ObjectId, key:Prop, expected:memory::Shape, bits:u32)->bool {
        self.check_drawn_read(key);
        let Some(class)=self.object(id).class else{return false};
        let Some((word,shape))=key.word_in(self,class) else{return false};
        if shape!=expected {return false;}
        let span=Span{word,heap:0,words:1,heaps:0};
        let drawn=self.class(class).resolved.drawn(span);
        let obj=&mut self.objects[id.0 as usize];
        let stamp=if drawn && obj.mem().words.get(word as usize)!=Some(&bits){Stamp::Drawn}else{Stamp::Written};
        if let Some(v)=obj.mem_mut(self.stamp,stamp).words.get_mut(word as usize) {*v=bits;}
        true
    }

    fn set_general020(&mut self, object: ObjectId, property: impl PropertyName, value: Value) -> bool {
        let Some(field) = self.field(object, property) else { return false };
        self.write_span(object, Span::of(&field), Stamp::Drawn, |memory, mem| memory.write_field(&field, mem, value));
        true
    }

    pub(crate) fn set_undrawn(&mut self, object: ObjectId, property: impl PropertyName, value: Value) -> bool {
        let Some(field) = self.field(object, property) else { return false };
        self.write_span(object, Span::of(&field), Stamp::Written, |memory, mem| memory.write_field(&field, mem, value));
        true
    }

    pub fn default_value(&self, class: ClassId, property: impl PropertyName) -> Option<Value> {
        let field = property.field_in(self, class)?;
        Some(self.memory.read_field(&field, &self.class(class).defaults))
    }

    pub fn default_flag(&self, class: ClassId, property: impl PropertyName) -> bool {
        matches!(self.default_value(class, property), Some(Value::Bool(true)))
    }

    pub fn float_of(&self, object: ObjectId, property: impl PropertyName) -> f32 {
        match self.word(object, property) {
            Some((word, memory::Shape::Float)) => f32::from_bits(word),
            Some((word, memory::Shape::Int)) => word as i32 as f32,
            Some((word, memory::Shape::Byte | memory::Shape::Bool)) => word as f32,
            _ => 0.0,
        }
    }

    pub fn int_of(&self, object: ObjectId, property: impl PropertyName) -> i32 {
        match self.word(object, property) {
            Some((word, memory::Shape::Int)) => word as i32,
            Some((word, memory::Shape::Byte)) => i32::from(word as u8),
            Some((word, memory::Shape::Bool)) => i32::from(word != 0),
            Some((word, memory::Shape::Float)) => f32::from_bits(word) as i32,
            _ => 0,
        }
    }

    pub fn name_of(&self, object: ObjectId, property: impl PropertyName) -> NameId {
        match self.word(object, property) {
            Some((word, memory::Shape::Name)) => NameId(word),
            _ => NameId::NONE,
        }
    }

    pub fn collision_size(&self, object: ObjectId) -> (f32, f32) {
        (self.float_of(object, Prop::CollisionRadius), self.float_of(object, Prop::CollisionHeight))
    }

    pub fn flag_of(&self, object: ObjectId, property: impl PropertyName) -> bool {
        matches!(self.word(object, property), Some((word, memory::Shape::Bool)) if word != 0)
    }

    pub fn object_of(&self, object: ObjectId, property: impl PropertyName) -> Option<ObjectId> {
        match self.word(object, property) {
            Some((word, memory::Shape::Object)) => memory::object(word),
            _ => None,
        }
    }

    pub fn byte_of(&self, object: ObjectId, property: impl PropertyName) -> u8 {
        match self.word(object, property) {
            Some((word, memory::Shape::Byte | memory::Shape::Bool | memory::Shape::Int)) => word as u8,
            Some((word, memory::Shape::Float)) => f32::from_bits(word) as i32 as u8,
            _ => 0,
        }
    }

    #[inline]
    fn triple95(&self, id: ObjectId, key: impl PropertyName, kind: memory::StructKind) -> Option<[u32;3]> {
        // Only the pre-resolved properties. Named lookups retain profiling semantics.
        if !key.is_resolved() { return None }
        self.check_drawn_read(key);
        let object = self.object(id);
        let (base, memory::Shape::Struct(layout)) = key.word_in(self, object.class?)? else { return None };
        if self.memory.get(layout).packed95 != kind { return None }
        object.mem().words.get(base as usize..)?.first_chunk::<3>().copied()
    }

    pub fn rotator_of(&self, object: ObjectId, property: impl PropertyName) -> Rotator {
        if let Some(words) = self.triple95(object,property,memory::StructKind::Rotator) {
            return words.map(|w|w as i32).into()
        }
        // Rotators normally contain three Int words. Preserve the interpreter's
        // scalar conversion for other member types and incomplete layouts.
        self.member_words::<3>(object, property).map_or(Rotator::ZERO, |members| {
            members.map(|(word, shape)| match shape {
                memory::Shape::Int => word as i32,
                _ => int(&memory::scalar(word, shape)),
            }).into()
        })
    }

    pub(crate) fn set_vector(&mut self, object: ObjectId, property: impl PropertyName, value: Vector) {
        if property.is_resolved() && let Some(field) = self.field(object,property)
            && let (memory::Shape::Struct(layout),1) = (field.shape,field.dim)
            && self.memory.get(layout).packed95 == memory::StructKind::Vector
            && self.object(object).mem().words.get(field.word as usize..).is_some_and(|s|s.len()>=3) {
            // Retain original span tracking, write stamps and dirty observers.
            self.write_span(object, Span::of(&field), Stamp::Drawn, |_,mem|{
                let i=field.word as usize;
                mem.words[i..i+3].copy_from_slice(&<[f32;3]>::from(value).map(f32::to_bits));
            });
            return
        }
        self.set_members(object, property, <[f32; 3]>::from(value).map(Value::Float));
    }

    pub fn vector(&self, object: ObjectId, property: impl PropertyName) -> Vector {
        if let Some(words) = self.triple95(object,property,memory::StructKind::Vector) {
            return words.map(f32::from_bits).into()
        }
        self.member_words::<3>(object, property).map_or(Vector::ZERO, |members| {
            members.map(|m| match m {
                (word, memory::Shape::Float) => f32::from_bits(word),
                _ => 0.0,
            }).into()
        })
    }

    pub(crate) fn vec3_of(&self, object: ObjectId, property: impl PropertyName) -> Vector {
        self.members::<3>(object, property).map_or(Vector::ZERO, |members| members.map(|m| float(&m)).into())
    }

    #[inline]
    pub fn location(&self, actor: ObjectId) -> Vector {
        self.vector(actor, Prop::Location)
    }

    #[inline]
    pub fn rotation(&self, actor: ObjectId) -> Rotator {
        if let Some(words) = self.triple95(actor,Prop::Rotation,memory::StructKind::Rotator) {
            return words.map(|w|w as i32).into()
        }
        self.member_words::<3>(actor, Prop::Rotation).map_or(Rotator::ZERO, |members| {
            members.map(|m| match m {
                (word, memory::Shape::Int) => word as i32,
                _ => 0,
            }).into()
        })
    }

    pub fn is_a(&self, object: ObjectId, class_name: impl ClassName) -> bool {
        self.object(object).class.is_some_and(|class| class_name.is_base_of(self, class))
    }

    pub(crate) fn class_has_name(&self, class: ClassId, name: NameId) -> bool {
        let lineage = &self.class(class).ancestry020[..];
        if !self.count_work { return lineage.contains(&name); }
        for &id in lineage {
            self.count(profiling::Work::ClassTestStep);
            if id == name { return true; }
        }
        false
    }

    pub(crate) fn class_is_named(&self, class: ClassId, class_name: &str) -> bool {
        self.count(profiling::Work::ClassTestByName);
        if class_name.eq_ignore_ascii_case("Actor") {
            return self.class(class).is_actor();
        }
        let lineage = &self.class(class).ancestry020[..];
        for &id in lineage {
            self.count(profiling::Work::ClassTestStep);
            if self.name(id).eq_ignore_ascii_case(class_name) { return true; }
        }
        false
    }

    #[inline]
    pub(crate) fn physics_of(&self, actor: ObjectId) -> Option<EPhysics> {
        EPhysics::from_byte(self.byte_of(actor, Prop::Physics))
    }

    #[inline]
    pub fn is_deleted(&self, actor: ObjectId) -> bool {
        let item=self.object(actor);
        (item.class.is_none() && item.path.is_empty() && item.name==crate::NameId::NONE) || self.flag_of(actor, Prop::bDeleteMe)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::Arc;

    use p2_package::Loader;
    use p2_test_package::{PackageBuilder, PropertyType};

    use crate::{ObjectId, Prop, Value, Vm};

    #[test]
    fn exact_ancestry_matches_links020() {
        let mut package=PackageBuilder::new("Chain020");
        let mut base=None;
        for i in 0..21 { base=Some(package.class(&format!("Kind{i}"),base)); }
        let dir=package.write_to_temp("classes020").unwrap();
        let mut loader=Loader::new(&dir, &["*.u".into()]).unwrap();
        loader.load_scripts().unwrap();
        let mut vm=Vm::new(Arc::new(loader));
        let leaf=vm.find_class("Chain020","Kind20").unwrap();
        for profiled in [true,false] {
            vm.store.count_work=profiled;
            for i in 0..23 {
                let name=vm.intern(&format!("Kind{i}"));
                assert_eq!(vm.store.class_has_name(leaf,name),i<=20);
                assert_eq!(vm.store.class_is_named(leaf,&format!("kINd{i}")),i<=20);
            }
            assert!(!vm.store.class_has_name(leaf,crate::NameId::NONE));
        }
    }

    pub(crate) fn actor_vm(dir: &str) -> (Vm<Arc<Loader>>, ObjectId) {
        let mut package = PackageBuilder::new("Fixture");
        let vector = package.struct_type("Vector");
        for member in ["X", "Y", "Z"] {
            package.property(vector, member, PropertyType::Float, 0);
        }
        let actor = package.class("Actor", None);
        for name in ["Location", "Acceleration"] {
            package.property(actor, name, PropertyType::Struct(vector), 0);
        }
        for name in ["TimerCounter", "MoveTimer", "OldZ"] {
            package.property(actor, name, PropertyType::Float, 0);
        }
        package.array_property(actor, "Skins", PropertyType::Object, 0);
        let dir = package.write_to_temp(dir).unwrap();
        let mut loader = Loader::new(&dir, &["*.u".into()]).unwrap();
        loader.load_scripts().unwrap();
        let mut vm = Vm::new(Arc::new(loader));
        let class = vm.find_class("Fixture", "Actor").unwrap();
        let object = vm.new_object(class, None);
        vm.store.next_stamp();
        (vm, object)
    }

    #[test]
    fn triple95_word_and_stamp_parity() {
        let (mut fast, a) = actor_vm("triple95-fast");
        let (mut slow, b) = actor_vm("triple95-reference");
        let mut x=0x9a95_u32;
        for i in 0..8192 {
            let bits:[u32;3]=std::array::from_fn(|_|{x=x.wrapping_mul(1664525).wrapping_add(1013904223); x});
            let v=bits.map(f32::from_bits);
            let k=if i%2==0 {Prop::Location} else {Prop::Acceleration};
            for _ in 0..2 {
                fast.store.next_stamp();slow.store.next_stamp();
                fast.store.set_vector(a,k,v.into());
                assert!(slow.store.set_members(b,k,v.map(Value::Float)));
                let expected=slow.store.member_words::<3>(b,k).unwrap().map(|(w,_)|w);
                assert_eq!(fast.store.triple95(a,k,crate::memory::StructKind::Vector),Some(expected));
                assert_eq!(<[f32;3]>::from(fast.store.vector(a,k)).map(f32::to_bits),expected);
                assert_eq!(stamps(&fast,a),stamps(&slow,b));
            }
        }
        assert!(fast.store.triple95(a,Prop::TimerCounter,crate::memory::StructKind::Vector).is_none());
        assert_eq!(<[f32;3]>::from(fast.store.vector(a,Prop::Location)).map(f32::to_bits),<[f32;3]>::from(fast.store.vector(a,"Location")).map(f32::to_bits));
    }

    fn stamps(vm: &Vm<Arc<Loader>>, object: ObjectId) -> (u64, u64) {
        let object = vm.store.object(object);
        (object.written(), object.drawn())
    }

    #[test]
    fn only_a_changed_drawn_property_moves_drawn() {
        let (mut vm, actor) = actor_vm("drawn-stamp-store");
        for name in [Prop::TimerCounter, Prop::MoveTimer, Prop::OldZ] {
            assert!(vm.store.set(actor, name, Value::Float(2.0)));
        }
        vm.store.set_vector(actor, Prop::Acceleration, [1.0, 2.0, 3.0].into());
        vm.store.set_vector(actor, Prop::Location, [0.0; 3].into());
        assert_eq!(stamps(&vm, actor), (1, 0));
        vm.store.next_stamp();
        vm.store.set_vector(actor, Prop::Location, [0.0, 5.0, 0.0].into());
        assert_eq!(stamps(&vm, actor), (2, 2));
        vm.store.next_stamp();
        assert!(vm.store.set_path(actor, &["Location", "Z"], Value::Float(1.0)));
        assert_eq!(stamps(&vm, actor), (3, 3));
        vm.store.next_stamp();
        assert!(vm.store.set_undrawn(actor, Prop::Location, Value::Vector([7.0; 3].into())));
        assert_eq!(stamps(&vm, actor), (4, 3));
    }

    #[test]
    #[cfg(debug_assertions)]
    #[should_panic(expected = "not on the drawn list")]
    fn a_host_read_off_the_drawn_list_fails_in_debug_builds() {
        let (vm, actor) = actor_vm("drawn-stamp-guard");
        vm.store.reading_drawn(|| vm.store.location(actor));
        vm.store.reading_drawn(|| vm.store.float_of(actor, Prop::TimerCounter));
    }
}

// IDs embedded in script values, travel arrays and PC saves never move or alias.
// Reclaim a page only once ALL its entries have been retired by leave_level517.
// Only the save worker shares mutable pages. Ordinary VM writes hit
// Owned and require no reference-count traffic. A writer never borrows
// live gameplay memory, including arrays and the native class defaults.
use std::sync::Arc;
#[derive(Clone,Debug)]
pub(crate) struct Shared78<T>(Arc<T>);
impl<T> Shared78<T>{pub(crate) fn new(v:T)->Self{Self(Arc::new(v))}}
impl<T> std::ops::Deref for Shared78<T>{type Target=T;fn deref(&self)->&T{&self.0}}
impl<T:Clone> std::ops::DerefMut for Shared78<T>{fn deref_mut(&mut self)->&mut T{Arc::make_mut(&mut self.0)}}
enum Page78 { Owned(Vec<Object>), Frozen(Arc<Vec<Object>>) }
impl Page78 {
    fn freeze(&mut self,spare:&mut Vec<Arc<Vec<Object>>>)->Self{
        if let Self::Owned(v)=self{
            let page=if let Some(mut page)=spare.pop(){
                *Arc::get_mut(&mut page).expect("private unused page")=std::mem::take(v);
                page
            }else{Arc::new(std::mem::take(v))};
            *self=Self::Frozen(page);
        }
        match self{Self::Frozen(a)=>Self::Frozen(a.clone()),_=>unreachable!()}
    }
}
impl std::ops::Deref for Page78{
    type Target=Vec<Object>;
    #[inline] fn deref(&self)->&Self::Target{match self{Self::Owned(v)=>v,Self::Frozen(a)=>a}}
}
impl std::ops::DerefMut for Page78{
    #[inline] fn deref_mut(&mut self)->&mut Self::Target{
        if let Self::Owned(v)=self{return v}
        let Self::Frozen(a)=std::mem::replace(self,Self::Owned(Vec::new())) else{unreachable!()};
        *self=Self::Owned(Arc::unwrap_or_clone(a));
        match self{Self::Owned(v)=>v,_=>unreachable!()}
    }
}
impl ObjectStore{
    pub(crate) fn image78(&mut self)->(Self,Vec<ObjectId>){
        let mut v=Self::default();
        v.objects.length=self.objects.length;
        let spare=&mut self.objects.spare84;
        v.objects.pages=self.objects.pages.iter_mut().map(|p|p.as_mut().map(|p|p.freeze(spare))).collect();
        v.stamp=self.stamp;
        v.names=self.names.clone();
        v.classes=self.classes.clone();
        v.memory=self.memory.for_save78();
        (v,self.actor_ids.iter().copied().collect())
    }
}
const OBJECT_PAGE600:usize=16;
// One membership bit and one work bit per slot. Sleeping objects require no
// reads of their pages. Only gameplay uses this index, not the save worker.
#[derive(Default)]
pub(crate) struct KarmaIndex92(Vec<[u32;4]>, Vec<ObjectId>, bool);
impl KarmaIndex92 {
    // All VM writes, including alias and unstamped writes, pass through wake.
    // The two extra bits per ID share the existing write barrier. Bit plane 2
    // certifies an unmodified, ordinary idle object. Plane 3 watches nav nodes
    // whose EndPoint/Cost have been checked since their last writable access.
    pub(crate) fn reset(&mut self){ self.0.clear(); self.invalidate020(); }
    pub(crate) fn invalidate020(&mut self){
        self.1.clear();
        self.2 = false;
        for mask in &mut self.0 { mask[2]=0; mask[3]=0; }
    }
    #[inline]
    pub(crate) fn idle020(&self, actor:ObjectId)->bool {
        let i=actor.0 as usize;
        self.0.get(i>>5).is_some_and(|p| p[2] & (1u32<<(i&31)) !=0)
    }
    pub(crate) fn mark_idle020(&mut self,actor:ObjectId) {
        let i=actor.0 as usize;
        if let Some(p)=self.0.get_mut(i>>5){p[2]|=1u32<<(i&31)}
    }
    pub(crate) fn watch020(&mut self, actor:ObjectId)->bool {
        let i=actor.0 as usize;
        let Some(p)=self.0.get_mut(i>>5) else{return false};
        p[3]|=1u32<<(i&31);
        true
    }
    pub(crate) fn take_nav020(&mut self)->(bool,Vec<ObjectId>){
        (self.2,std::mem::take(&mut self.1))
    }
    pub(crate) fn finish_nav020(&mut self, mut ids:Vec<ObjectId>, complete:bool){
        ids.clear();
        self.1=ids;
        self.2=complete;
    }
    fn track(&mut self, i:usize, add:bool) {
        let w=i/32;
        let bit=1u32<<(i%32);
        if add {
            if w>=self.0.len(){ self.0.resize(w+1,[0;4]); }
            self.0[w][0]|=bit;
            self.0[w][1]|=bit;
        }else if let Some(pair)=self.0.get_mut(w) {
            pair[0]&=!bit;
            pair[1]&=!bit;
        }
    }
    #[inline] fn wake(&mut self,i:usize){
        if let Some(pair)=self.0.get_mut(i/32){
            let bit=1u32<<(i%32);
            pair[1]|=pair[0] & bit;
            pair[2]&=!bit;
            if pair[3]&bit!=0 {
                pair[3]&=!bit;
                self.1.push(ObjectId(i as u32));
            }
        }
    }
    #[inline] pub(crate) fn words(&self)->usize { self.0.len() }
    #[inline] pub(crate) fn pending(&self,w:usize)->u32 { self.0[w][1] }
    #[inline] pub(crate) fn sleep(&mut self,w:usize,bit:u32){self.0[w][1]&=!bit;}
}

#[test]
fn karma92_order_reactivation_and_retirement(){
    let mut store=ObjectStore::default();
    for _ in 0..100 {store.objects.push(retired600());}
    for i in [68,31,32,1,65]{store.track72(ObjectId(i),true);}
    let pending=|st:&ObjectStore|{
        let index=&st.objects.karma92;
        (0..index.words()*32).filter(|i| index.pending(i/32)&(1u32<<(i%32))!=0).collect::<Vec<_>>()
    };
    assert_eq!(pending(&store),[1,31,32,65,68]);
    store.objects.karma92.sleep(0,1<<31);
    store.objects.karma92.sleep(1,1);
    store.track72(ObjectId(65),false);
    assert_eq!(pending(&store),[1,68]);
    let (_image,_)=store.image78();
    store.objects[31].mem_mut_unstamped();
    store.objects.get_mut(32).unwrap().mem_mut(0,Stamp::Written);
    store.objects[65].mem_mut_unstamped();
    store.objects[99].mem_mut_unstamped();
    assert_eq!(pending(&store),[1,31,32,68]);
    store.objects.karma92.reset();
    store.objects[31].mem_mut_unstamped();
    assert!(pending(&store).is_empty());
}

pub(crate) struct ObjectSlots600{
    pub(crate) sight95:crate::senses::Sight95,
    pub(crate) karma92: KarmaIndex92,
    pages: Vec<Option<Page78>>,
    spare84: Vec<Arc<Vec<Object>>>,
    scan84: usize,
    length: usize,
    retired: Object,
}
fn retired600()->Object{Object::new(NameId::NONE,NameId::NONE,String::new(),None,Default::default())}
impl Default for ObjectSlots600{
    fn default()->Self{Self{sight95:Default::default(),karma92:Default::default(),pages:Vec::new(),spare84:Vec::new(),scan84:0,length:0,retired:retired600()}}
}
impl ObjectSlots600{
    // WARM80 runs before play, then uses budgeted idle slices.
    // No object contents, no Arc clones and no page freezing until submit78.
    pub(crate) fn warm_pages84(&mut self){
        let end=(self.scan84+256).min(self.pages.len());
        let stop=(self.spare84.len()+64).min(4096);
        while self.scan84<end && self.spare84.len()<stop {
            if matches!(&self.pages[self.scan84],Some(Page78::Owned(_))){
                self.spare84.push(Arc::new(Vec::new()));
            }
            self.scan84+=1;
        }
    }
    #[inline] pub(crate) fn len(&self)->usize{self.length}
    #[inline] pub(crate) fn get(&self,i:usize)->Option<&Object>{
        if i>=self.length{return None}
        Some(match &self.pages[i/OBJECT_PAGE600]{
            Some(page)=>&page[i%OBJECT_PAGE600],
            None=>&self.retired
        })
    }
    #[inline] pub(crate) fn get_mut(&mut self,i:usize)->Option<&mut Object>{
        if i>=self.length{return None}
        // Covers direct property writes, unstamped memory and script aliases.
        self.karma92.wake(i);
        self.sight95.wake(i);
        let page=self.pages[i/OBJECT_PAGE600].get_or_insert_with(||{
            let mut page=Vec::with_capacity(OBJECT_PAGE600);
            page.resize_with(OBJECT_PAGE600,retired600);
            Page78::Owned(page)
        });
        Some(&mut page[i%OBJECT_PAGE600])
    }
    pub(crate) fn push(&mut self,object:Object){
        if self.length%OBJECT_PAGE600==0{self.pages.push(Some(Page78::Owned(Vec::with_capacity(OBJECT_PAGE600))))}
        self.pages.last_mut().unwrap().as_mut().unwrap().push(object);
        self.length+=1;
    }
    pub(crate) fn allocated600(&mut self)->impl Iterator<Item=(usize,&mut Object)>{
        self.karma92.invalidate020();
        self.sight95.clear();
        self.pages.iter_mut().enumerate().filter_map(|(i,page)|page.as_mut().map(|p|(i,p)))
            .flat_map(|(i,page)|page.iter_mut().enumerate().map(move |(j,obj)|(i*OBJECT_PAGE600+j,obj)))
    }
    pub(crate) fn reclaim600(&mut self)->usize{
        self.karma92.invalidate020();
        self.sight95.clear();
        let mut bytes=0;
        for page in &mut self.pages{
            if page.as_ref().is_some_and(|p|p.len()==OBJECT_PAGE600 && p.iter().all(|obj|
               obj.name==NameId::NONE && obj.class_name==NameId::NONE && obj.class.is_none()
               && obj.path.is_empty() && obj.mem().words.is_empty() && obj.mem().heap.is_empty())){
                *page=None;
                bytes+=OBJECT_PAGE600*std::mem::size_of::<Object>();
            }
        }
        bytes
    }
}
impl std::ops::Index<usize> for ObjectSlots600{
    type Output=Object;
    #[inline] fn index(&self,i:usize)->&Object{self.get(i).expect("VM object index")}
}
impl std::ops::IndexMut<usize> for ObjectSlots600{
    #[inline] fn index_mut(&mut self,i:usize)->&mut Object{self.get_mut(i).expect("mutable VM object index")}
}


// Name ids only grow. Sealed pages are immutable, so the main thread does
// not reallocate thousands of small strings for every autosave.
#[derive(Clone,Default)]
pub(crate) struct Names78{blocks:Vec<Arc<Vec<String>>>,len:usize}
impl Names78{
    pub(crate) fn len(&self)->usize{self.len}
    pub(crate) fn push(&mut self,s:String){
        if self.len%256==0{self.blocks.push(Arc::new(Vec::with_capacity(256)))}
        Arc::make_mut(self.blocks.last_mut().unwrap()).push(s);self.len+=1;
    }
}
impl std::ops::Index<usize> for Names78{
    type Output=String;
    #[inline] fn index(&self,i:usize)->&String{&self.blocks[i>>8][i&255]}
}

impl ObjectStore {
    // Restrict the single borrow to normal scalar fields outside the draw set.
    // All three original writes invalidate the same caches and stamp the same tick.
    pub(crate) fn anim_slots90(&self,cl:ClassId)->Option<[u32;3]>{
        use memory::Shape;
        if let (Some((a,Shape::Name)),Some((f,Shape::Float)),Some((r,Shape::Float)))=(
            Prop::SaveAnim.word_in(self,cl),Prop::SaveFrame.word_in(self,cl),Prop::SaveRate.word_in(self,cl))
            && [a,f,r].into_iter().all(|word| !self.class(cl).resolved.drawn(Span::place(word,0,(1,0),1)))
        { Some([a,f,r]) } else { None }
    }
    #[inline]
    pub(crate) fn save_anim84(&mut self,actor:ObjectId,slots:Option<[u32;3]>,anim:NameId,frame:f32,rate:f32){
        if let Some([a,f,r])=slots
            && (a.max(f).max(r) as usize)<self.object(actor).mem().words.len() {
            let words=&mut self.objects[actor.0 as usize].mem_mut(self.stamp,Stamp::Written).words;
            for (i,bits) in [(a,anim.0),(f,frame.to_bits()),(r,rate.to_bits())]{
                let dst=&mut words[i as usize];
                if *dst!=bits{*dst=bits}
            }
            return
        }
        self.set(actor,Prop::SaveAnim,Value::Name(anim));
        self.set(actor,Prop::SaveFrame,Value::Float(frame));
        self.set(actor,Prop::SaveRate,Value::Float(rate));
    }
}

#[test]
fn dirty020_tracks_exact_ids_through_aliases_bulk_cow_and_retirement() {
    let mut store=ObjectStore::default();
    for _ in 0..103 {store.objects.push(retired600());}
    for i in [31,32,63,64,98]{store.track72(ObjectId(i),true);}
    let ids=[31,32,63,64,98].map(ObjectId);
    for id in ids {
        assert!(store.objects.karma92.watch020(id));
        store.objects.karma92.mark_idle020(id);
    }
    store.objects.karma92.finish_nav020(vec![],true);
    let (_image,_)=store.image78();
    store.objects[64].mem_mut_unstamped();
    store.objects[32].mem_mut(0,Stamp::Written);
    store.objects[32].mem_mut_unstamped();
    store.objects[65].mem_mut_unstamped();
    let (ok,v)=store.objects.karma92.take_nav020();
    assert!(ok);
    assert_eq!(v,[ObjectId(64),ObjectId(32)]);
    assert_eq!(ids.map(|id|store.objects.karma92.idle020(id)),[true,false,true,false,true]);
    store.objects.karma92.finish_nav020(v,true);
    let _=store.objects.allocated600().count();
    assert!(!store.objects.karma92.take_nav020().0);
    assert!(ids.iter().all(|id|!store.objects.karma92.idle020(*id)));
    store.objects.karma92.mark_idle020(ObjectId(31));
    store.objects.reclaim600();
    assert!(!store.objects.karma92.idle020(ObjectId(31)));
    store.objects.karma92.reset();
    assert!(!store.objects.karma92.watch020(ObjectId(31)));
}

#[cfg(test)]
mod scalar_checks020 {
    use super::*;
    use p2_test_package::{PackageBuilder, PropertyType};
    use p2_package::Loader;

    #[test]
    fn fast_store_matches_original_values_stamps_and_wakes() {
        let mut package=PackageBuilder::new("Stores");
        let actor=package.class("Actor", None);
        package.property(actor,"TimerCounter",PropertyType::Float,0);
        package.property(actor,"DrawScale",PropertyType::Float,0);
        package.property(actor,"bHidden",PropertyType::Bool,0);
        package.property(actor,"Health",PropertyType::Int,0);
        package.property(actor,"Owner",PropertyType::Object,0);
        package.property(actor,"Tag",PropertyType::Name,0);
        package.property(actor,"Physics",PropertyType::Byte,0);
        let dir=package.write_to_temp("scalar020").unwrap();
        let mut loader=Loader::new(&dir,&["*.u".into()]).unwrap();
        loader.load_scripts().unwrap();
        let mut vm=crate::Vm::new(Arc::new(loader));
        let class=vm.find_class("Stores","Actor").unwrap();
        let a=vm.new_object(class,None);
        let b=vm.new_object(class,None);
        let st=&mut vm.store;
        st.track72(a,true);
        let mut x=0x9a95_u32;
        for i in 0..1024 {
            x=x.wrapping_mul(1664525).wrapping_add(1013904223);
            let f=f32::from_bits(x);
            for (p,value) in [
                (Prop::TimerCounter,Value::Float(f)),(Prop::DrawScale,Value::Float(f)),
                (Prop::Health,Value::Int(x as i32)),(Prop::bHidden,Value::Bool(x&4!=0)),
                (Prop::Owner,Value::Object((i%3==0).then_some(a))), (Prop::Tag,Value::Name(NameId(x))),
                (Prop::Physics,Value::Byte(x as u8)),(Prop::TimerCounter,Value::Int(x as i32)),
                (Prop::Health,Value::Float(f)),(Prop::TimerRate,Value::Float(1.0))
            ] {
                for _ in 0..2 {
                    st.next_stamp();
                    st.objects.karma92.mark_idle020(a);
                    let ok=st.set(a,p,value.clone());
                    assert_eq!(ok,st.set_general020(b,p,value.clone()));
                    assert_eq!(st.objects.karma92.idle020(a),!ok);
                    assert_eq!(st.object(a).mem().words,st.object(b).mem().words);
                    assert_eq!(st.object(a).written(),st.object(b).written());
                    assert_eq!(st.object(a).drawn(),st.object(b).drawn());
                }
            }
        }
        let (frozen,_)=st.image78();
        st.set(a,Prop::Health,Value::Int(123));
        assert_eq!(frozen.object(a).mem().words,st.object(b).mem().words);
    }
}
