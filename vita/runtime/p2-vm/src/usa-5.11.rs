//! UE2 118.2 save linker. Keep the source package's object indices stable for
//! native serializers (BSP, terrain and texture bulk data). Never embed a VM image.
use super::*;
use p2_package::{Package,PackageId,Export,Import,flags::RF_HAS_STACK};
use p2_script::{Type,StructLayout};
use std::io::{BufWriter,Read,Write,Seek,SeekFrom};
use std::path::Path;
type R<T>=Result<T,Box<dyn std::error::Error>>;
type Ref=(PackageId,usize);
fn ci(b:&mut Vec<u8>,n:i32){
 let mut v=n.unsigned_abs();
 b.push((v&63) as u8 | if n<0{128}else{0} | if v>=64{64}else{0});v>>=6;
 while v>0{b.push((v&127) as u8|if v>=128{128}else{0});v>>=7;}
}
fn int(b:&mut Vec<u8>,v:i32){b.extend(v.to_le_bytes());}
fn string(b:&mut Vec<u8>,s:&str){
 if s.is_empty(){ci(b,0)}
 else if s.is_ascii(){ci(b,s.len() as i32+1);b.extend(s.as_bytes());b.push(0)}
 else{ci(b,-1-s.encode_utf16().count() as i32);for ch in s.encode_utf16().chain([0]){b.extend(ch.to_le_bytes())}}
}
#[path="directory-5.9.rs"]mod directory;
// Reverse layout per class. Indices refer to the original tagged property order.
// Reject ambiguous or oversized layouts and fall back to the full serializer.
struct Plan72 { words:Vec<u16>, heap:Vec<u16>, always:Vec<u16> }
impl Plan72 {
 fn build(c:&crate::Class, fields:&[memory::Field])->Option<Self>{
    if c.layout.properties.len()>=u16::MAX as usize{return None}
    let mut plan=Self{words:vec![u16::MAX;c.defaults.words.len()],heap:vec![u16::MAX;c.defaults.heap.len()],always:Vec::new()};
    for (i,p) in c.layout.properties.iter().enumerate(){
        if !p.is_serialized(){continue}
        let f=fields.get(i)?;
        let w=f.word as usize;let nw=f.words.checked_mul(f.dim)? as usize;
        let h=f.heap as usize;let nh=f.heaps.checked_mul(f.dim)? as usize;
        let ws=plan.words.get_mut(w..w.checked_add(nw)?)?;
        let hs=plan.heap.get_mut(h..h.checked_add(nh)?)?;
        if ws.iter().chain(hs.iter()).any(|&v|v!=u16::MAX){return None}
        ws.fill(i as u16);hs.fill(i as u16);
        // NaN is unequal to itself and a sleep timer lives outside property memory.
        if p.name.as_ref()=="LatentFloat" ||
            (matches!(f.shape,memory::Shape::Float|memory::Shape::Struct(_)|memory::Shape::Fixed(_))
             && c.defaults.words[w..w+nw].iter().any(|&v|f32::from_bits(v).is_nan())) {
            plan.always.push(i as u16)
        }
    }
    Some(plan)
 }
 fn changed(&self,mem:&memory::Mem,d:&memory::Mem,out:&mut Vec<usize>)->bool {
    if mem.words.len()!=self.words.len() || mem.heap.len()!=self.heap.len(){return false}

    for ((a,b),keys) in mem.words.chunks(32).zip(d.words.chunks(32)).zip(self.words.chunks(32)){
        if a==b{continue}
        for ((&x,&y),&k) in a.iter().zip(b).zip(keys){
            if x!=y && k!=u16::MAX && out.last()!=Some(&(k as usize)){out.push(k as usize)}
        }
    }
    for ((a,b),&k) in mem.heap.iter().zip(&d.heap).zip(&self.heap){
        if a!=b && k!=u16::MAX && out.last()!=Some(&(k as usize)){out.push(k as usize)}
    }
    out.extend(self.always.iter().map(|&i|i as usize));
    if !out.is_sorted(){out.sort_unstable();}
    out.dedup();true
 }
}
struct Link<'a>{
 foreign72:FxHashMap<Ref,i32>,prefix72:FxHashMap<PackageId,String>,
 none75:Option<i32>, names75:FxHashMap<u32,i32>,
 plans72:FxHashMap<ClassId,Option<Plan72>>,
 field73:FxHashMap<(usize,usize),i32>, dirty72:Vec<usize>,spare72:Vec<Vec<u8>>,
 fast71:bool,
 lazy73:FxHashMap<String,(String,Package,FxHashMap<String,Vec<usize>>)>,
 masks:FxHashMap<Ref,(u64,u64)>, assets:FxHashMap<String,FxHashMap<String,Vec<(String,String)>>>,
 p:&'a Package,map:PackageId, names:FxHashMap<String,usize>, added:Vec<String>,
 uax_files600:FxHashMap<String,std::path::PathBuf>,
 uax_names600:FxHashMap<String,FxHashSet<String>>,
 imports:Vec<Import>,refs:FxHashMap<(i32,usize,usize),i32>, exports:Vec<Export>,
 transient:FxHashSet<ObjectId>, ids:FxHashMap<ObjectId,i32>, used:FxHashSet<usize>, queue:Vec<(ObjectId,usize)>,
}
impl<'a> Link<'a>{
 fn new(p:&'a Package,map:PackageId)->Self{
  Self{p,map,none75:None,names75:Default::default(),fast71:true,foreign72:Default::default(),prefix72:Default::default(),plans72:Default::default(),field73:Default::default(),dirty72:Vec::new(),spare72:Vec::new(),uax_files600:FxHashMap::default(),uax_names600:FxHashMap::default(),masks:FxHashMap::default(),assets:FxHashMap::default(),lazy73:Default::default(),names:p.names.iter().enumerate().map(|(i,n)|(n.text.to_ascii_lowercase(),i)).collect(),added:vec![],
    refs:p.imports.iter().enumerate().map(|(i,e)|((e.package_index,e.object_name,e.class_name),-1-i as i32)).collect(),
    transient:FxHashSet::default(),imports:p.imports.clone(),exports:p.exports.clone(),ids:FxHashMap::default(),used:p.exports.iter().filter(|e|e.package_index==0).map(|e|e.object_name).collect(),queue:Vec::new()}
 }
 fn name(&mut self,s:&str)->usize{
   // Most field names already exist in the source package.
   if self.fast71 && s.len()<=96 && s.is_ascii(){
       let mut tmp=[0u8;96];let key=&mut tmp[..s.len()];
       key.copy_from_slice(s.as_bytes());key.make_ascii_lowercase();
       if let Ok(k)=std::str::from_utf8(key) && let Some(&v)=self.names.get(k){return v}
   }
   let k=s.to_ascii_lowercase();
   if let Some(&v)=self.names.get(&k){return v}
   let i=self.p.names.len()+self.added.len();self.added.push(s.into());self.names.insert(k,i);i
 }
 fn missing_sound600(&mut self,mut outer:i32,n:&str)->bool{
   // Use actual file names, including the case on the Vita filesystem.
   for _ in 0..32{
      if outer>=0{return false}
      let Some(item)=self.imports.get((-1-outer) as usize) else{return false};
      if item.package_index!=0 {outer=item.package_index;continue}
      let idx=item.object_name;
      let key=if let Some(row)=self.p.names.get(idx){row.text.to_ascii_lowercase()}
        else if let Some(row)=self.added.get(idx-self.p.names.len()){row.to_ascii_lowercase()}
        else{return false};
      let Some(path)=self.uax_files600.get(&key) else{return false};
      if !self.uax_names600.contains_key(&key){
        // Read only the UE2 tables. Never substitute a different sound if
        // a voice is absent. Leave references intact on a directory error.
        let Ok(d)=directory::Directory59::open(path) else{return false};
        let p=d.pkg;
        let mut names=FxHashSet::default();
        for e in &p.exports {
           if p.object_name(e.class_index).is_some_and(|c|c.eq_ignore_ascii_case("Sound")){
              names.insert(p.name(e.object_name).to_ascii_lowercase());
           }
        }
        if names.is_empty(){return false}
        self.uax_names600.insert(key.clone(),names);
      }
      return self.uax_names600.get(&key).is_some_and(|names|!names.contains(&n.to_ascii_lowercase()));
   }
   false
 }
 fn import(&mut self,outer:i32,n:&str,cp:&str,cn:&str)->i32{
   if cn.eq_ignore_ascii_case("Sound") && self.missing_sound600(outer,n){return 0}
   let name=self.name(n);let class=self.name(cn);let key=(outer,name,class);
   if let Some(&v)=self.refs.get(&key){return v}
   let class_package=self.name(cp);
   self.imports.push(Import{class_package,class_name:class,package_index:outer,object_name:name});
   let v=-(self.imports.len() as i32);self.refs.insert(key,v);v
 }
 fn foreign<L:LoaderRef>(&mut self,vm:&Vm<L>,(pkg,i):Ref,depth:usize)->R<i32>{
   if self.map==pkg{return Ok(1+i as i32)}
   if depth>40{return Err("invalid export outer".into())}
   if self.fast71 && let Some(&v)=self.foreign72.get(&(pkg,i)){return Ok(v)}
   let file=vm.loader.package(pkg);let p=&file.package;let e=&p.exports[i];
   let parent=match e.package_index{
    0=>self.import(0,&file.name,"Core","Package"),
    n if n>0=>self.foreign(vm,(pkg,n as usize-1),depth+1)?,
    _=>return Err("unexpected external outer".into())
   };
   let cl=p.object_name(e.class_index).unwrap_or("Class");
   let cp=if e.class_index<0{
      let import=&p.imports[(-e.class_index-1) as usize];
      p.object_name(import.package_index).unwrap_or("Core")
   }else if e.class_index==0{"Core"}else{file.name.as_str()};
   let v=self.import(parent,p.name(e.object_name),cp,cl);
   if self.fast71 && v!=0 {self.foreign72.insert((pkg,i),v);}
   Ok(v)
 }
 fn local<L:LoaderRef>(&mut self,vm:&Vm<L>,o:ObjectId)->R<i32>{
   if let Some(&i)=self.ids.get(&o){return Ok(i)}
   let obj=vm.store.object(o);
   let class=vm.store.class(obj.class.ok_or("local object without class")?);
   let idx=if let Some((_,i))=vm.export_of(o).filter(|v|v.0==self.map){i}else{
      let class_index=self.foreign(vm,(class.package,class.export),0)?;
      let mut name=self.name(vm.store.name(obj.name));
      let mut suffix=self.exports.len();
      while !self.used.insert(name){name=self.name(&format!("{}{suffix}",vm.store.name(class.name)));suffix+=1;}
      self.exports.push(Export{class_index,super_index:0,package_index:0,object_name:name,
        object_flags:if class.is_actor(){0x2070001}else{0x70000},serial_offset:0,serial_size:0});
      self.exports.len()-1
   };
   let v=1+idx as i32;
   self.ids.insert(o,v);self.queue.push((o,idx));Ok(v)
 }
 fn reference<L:LoaderRef>(&mut self,vm:&Vm<L>,o:Option<ObjectId>)->R<i32>{
   let Some(o)=o else{return Ok(0)};
   if let Some(&n)=self.ids.get(&o){return Ok(n)}
   let obj=vm.store.object(o);
   if obj.class.is_some_and(|c|vm.store.class(c).is_actor()){return Ok(0)}
   if obj.path.starts_with(TRANSIENT){
    if obj.class.is_none()||self.transient.contains(&o){return Ok(0)}
    return self.local(vm,o)
   }
   let val=if let Some(r)=vm.export_of(o){self.foreign(vm,r,0)?}else{
     let cl=vm.store.name(obj.class_name);
     let actual=if matches!(cl,"Material"|"Mesh"|"LodMesh"|"Texture"){self.asset_class(vm,&obj.path,cl)}else{None};
     let (path,cl)=actual.as_ref().map_or((obj.path.as_str(),cl),|(path,c)|(path.as_str(),c.as_str()));
     let mut path=path.split('.').peekable();
     let mut outer=0;
     while let Some(n)=path.next(){
       if path.peek().is_some(){outer=self.import(outer,n,"Core","Package");}
       else if outer!=0{
         let cp=if cl.eq_ignore_ascii_case("Class"){"Core"}else{"Engine"};
         outer=self.import(outer,n,cp,cl);
       }
     }
     outer
   };
   self.ids.insert(o,val);Ok(val)
 }
 fn item<L:LoaderRef>(&mut self,vm:&Vm<L>,b:&mut Vec<u8>,t:&Type,v:&Value)->R<()>{
   match (t,v){
    (Type::Byte,Value::Byte(n))=>b.push(*n),
    (Type::Int,Value::Int(n))=>int(b,*n),
    (Type::Float,Value::Float(n))=>b.extend(n.to_le_bytes()),
    (Type::Bool,Value::Bool(n))=>b.push(*n as u8),
    (Type::Object|Type::Class,Value::Object(o))=>ci(b,self.reference(vm,*o)?),
    (Type::Name,Value::Name(n))=>ci(b,self.name(vm.store.name(*n)) as i32),
    (Type::Str,Value::Str(s))=>string(b,s),
    (Type::Array(inner),Value::Array(a))=>{ci(b,a.len() as i32);for v in a{self.item(vm,b,inner,v)?;}},
    (Type::FixedArray(inner,n),Value::Array(a)) if *n as usize==a.len()=>for v in a{self.item(vm,b,inner,v)?;},
    (Type::Struct(_),Value::Vector(v))=>for x in [v.x,v.y,v.z]{b.extend(x.to_le_bytes())},
    (Type::Struct(_),Value::Rotator(v))=>for x in [v.pitch,v.yaw,v.roll]{int(b,x)},
    (Type::Struct(s),Value::Struct(a))=>self.members(vm,b,s,a)?,
    (Type::Delegate,Value::Delegate{object,function})=>{ci(b,self.reference(vm,*object)?);ci(b,self.name(vm.store.name(*function)) as i32)},
    _=>return Err(format!("unsupported UE2 property {:?} {:?}",std::mem::discriminant(t),std::mem::discriminant(v)).into())
   }
   Ok(())
 }
 fn members<L:LoaderRef>(&mut self,vm:&Vm<L>,b:&mut Vec<u8>,s:&StructLayout,v:&[Value])->R<()>{
   let binary=s.name.eq_ignore_ascii_case("Color");
   for (f,item) in s.properties.iter().zip(v){
     if !f.is_serialized(){continue}
     if binary{self.item(vm,b,&f.ty,item)?}else{self.field(vm,b,&f.name,&f.ty,f.array_dim,item,None)?}
   }
   if !binary{ci(b,self.name("None") as i32)} Ok(())
 }
 fn field<L:LoaderRef>(&mut self,vm:&Vm<L>,b:&mut Vec<u8>,name:&str,t:&Type,dim:u32,v:&Value,default:Option<&Value>)->R<()>{
   if Some(v)==default{return Ok(())}
   for i in 0..dim{
    let item=if dim==1{v}else if let Value::Array(a)=v{
     if let Some(Value::Array(d))=default{if d.get(i as usize)==a.get(i as usize){continue}}
     a.get(i as usize).ok_or("short array")?
    }else{return Err(format!("invalid array {name}").into())};
    ci(b,self.name(name) as i32);
    if let Value::Bool(on)=item{b.push(if *on{0x83}else{3});continue}
    let mut body=self.spare72.pop().unwrap_or_default();
    body.clear();
    self.item(vm,&mut body,t,item)?;
    let len=body.len();
    let size=match len{1=>0,2=>1,4=>2,12=>3,16=>4,0..=255=>5,256..=65535=>6,_=>7};
    b.push(t.id().ok_or("unsupported tagged delegate")?|(size<<4)|if i==0{0}else{128});
    if let Type::Struct(s)=t{ci(b,self.name(&s.name) as i32)}
    match size{5=>b.push(len as u8),6=>b.extend((len as u16).to_le_bytes()),7=>int(b,len as i32),_=>()}
    match i{0=>(),1..=127=>b.push(i as u8),128..=16383=>b.extend((i as u16|0x8000).to_be_bytes()),_=>b.extend((i|0xc0000000).to_be_bytes())}
    b.extend_from_slice(&body);
    if body.capacity()<=65536 { self.spare72.push(body) }
   }
   Ok(())
 }
}





impl Link<'_>{
 fn stack<L:LoaderRef>(&mut self,vm:&mut Vm<L>,o:ObjectId,cl:i32,b:&mut Vec<u8>)->R<()>{
   let class=vm.store.class(vm.store.object(o).class.ok_or("no stack class")?);
   let (base,_)=self.probes(vm,(class.package,class.export))?;
   let (probes,ignore)=if let Some(s)=vm.script.states.of(o){self.probes(vm,s.state)?}else{(0,u64::MAX)};
   let mask=(base|probes)&ignore&!vm.script.states.probes_disabled.get(&o).copied().unwrap_or(0);
   let (node,state,latent,pc)=if let Some(s)=vm.script.states.of(o).cloned(){
     let pc=if let Some(i)=s.code{
       vm.load_function(s.code_state.0,s.code_state.1)?.statements.get(i).map_or(-1,|stmt|stmt.offset as i32)
     }else{-1};
     let latent=if s.sleep>0.{384}else if s.finish_anim.is_some(){261}else if s.finish_interpolation.is_some(){302}
      else{match s.latent_move{
        Some(LatentMove::MoveTo)=>501,Some(LatentMove::MoveToward)=>503,Some(LatentMove::FinishRotation)=>509,
        Some(LatentMove::WaitForLanding)=>528,Some(LatentMove::WaitToSeeEnemy)=>511,
        Some(LatentMove::MoveToWithRadius)=>1276,Some(LatentMove::MoveTowardWithRadius)=>1278,None=>0
      }};
     (self.foreign(vm,s.code_state,0)?,self.foreign(vm,s.state,0)?,latent,pc)
   }else{(cl,cl,0,-1)};
   ci(b,node);ci(b,state);b.extend(mask.to_le_bytes());int(b,latent);if node!=0{ci(b,pc)}
   Ok(())
 }
 fn object<L:LoaderRef>(&mut self,vm:&mut Vm<L>,o:ObjectId,i:usize,b:&mut Vec<u8>)->R<usize>{
   let cl=vm.store.object(o).class.ok_or("missing class")?;
   if self.exports[i].object_flags&RF_HAS_STACK!=0{self.stack(vm,o,self.exports[i].class_index,b)?;}
   let c=vm.store.class(cl);let fields=&vm.store.memory.get(c.mem).fields;
   let mem=vm.store.object(o).mem();
   let mut dirty=std::mem::take(&mut self.dirty72);
   dirty.clear();
   if !self.fast71 || !self.plans72.entry(cl).or_insert_with(||Plan72::build(c,fields))
       .as_ref().is_some_and(|p|p.changed(mem,&c.defaults,&mut dirty)){
       dirty.extend(0..c.layout.properties.len());
   }

   for &k in &dirty{
    let f=&c.layout.properties[k];
    if !f.is_serialized(){continue}
    let Some(field)=fields.get(k) else{continue};
    // Encode the common fixed scalar tags without materialising a Value,
    // a default Value and a third temporary Vec. The slow path is the oracle.
    if self.fast71 && field.dim==1 && field.words==1 && field.heaps==0 &&
        f.array_dim==1 && f.name.as_ref()!="LatentFloat" {
        use memory::Shape;
        let w=field.word as usize;
        let (a,d)=(mem.words[w],c.defaults.words[w]);
        let different=match field.shape {
            Shape::Byte=>a as u8!=d as u8,Shape::Bool=>(a==0)!=(d==0),
            Shape::Float=>f32::from_bits(a)!=f32::from_bits(d),
            Shape::Int|Shape::Object|Shape::Name=>a!=d,
            _=>true,
        };
        if !different{continue}
        if matches!(field.shape,Shape::Byte|Shape::Int|Shape::Bool|Shape::Float|Shape::Object|Shape::Name){
            let key=(f.name.as_ptr() as usize,f.name.len());
            let name=if let Some(&v)=self.field73.get(&key){v}else{
                let v=self.name(&f.name) as i32;self.field73.insert(key,v);v
            };
            ci(b,name);
            let ty=f.ty.id().ok_or("scalar type")?;
            match field.shape{
                Shape::Byte=>{b.push(ty);b.push(a as u8)},
                Shape::Int|Shape::Float=>{b.push(ty|32);b.extend(a.to_le_bytes());},
                Shape::Bool=>b.push(if a!=0{0x83}else{3}),
                _=>{
                    let value=if field.shape==Shape::Object{self.reference(vm,memory::object(a))?}
                        else if let Some(&v)=self.names75.get(&a){v}
                        else{let v=self.name(vm.store.name(crate::NameId(a))) as i32;self.names75.insert(a,v);v};
                    let bits=value.unsigned_abs();
                    if bits<64{b.push(ty)}else if bits<8192{b.push(ty|16)}
                    else if bits<1048576{b.push(ty|80);b.push(3)}
                    else if bits<134217728{b.push(ty|32)}
                    else{b.push(ty|80);b.push(5)}
                    ci(b,value);
                }
            }
            continue
        }
    }
    if self.fast71 && field.dim==1 && field.words==3 && field.heaps==0 && f.array_dim==1
       && let Type::Struct(t)=&f.ty && matches!(field.shape,memory::Shape::Struct(_)){
        let vec=matches!(memory::StructKind::of(t),memory::StructKind::Vector);
        if vec || matches!(memory::StructKind::of(t),memory::StructKind::Rotator){
            let start=field.word as usize;
            let xyz=&mem.words[start..start+3];let def=&c.defaults.words[start..start+3];
            if xyz.iter().zip(def).all(|(&x,&y)|if vec{f32::from_bits(x)==f32::from_bits(y)}else{x==y}){continue}
            ci(b,self.name(&f.name) as i32);
            b.push(f.ty.id().ok_or("struct type")?|0x30);
            ci(b,self.name(&t.name) as i32);
            for &x in xyz{b.extend(x.to_le_bytes());}
            continue
        }
    }
    let mut value=vm.store.memory.read_field(field,mem);
    if f.name.as_ref()=="LatentFloat" && let Some(s)=vm.script.states.of(o) && s.sleep>0.0 {value=Value::Float(s.sleep);}
    let default=vm.store.memory.read_field(field,&c.defaults);
    self.field(vm,b,&f.name,&f.ty,f.array_dim,&value,Some(&default)).map_err(|e|format!("{}.{} {e}",vm.store.object(o).path,f.name))?;
   }
   let terminator=if let Some(n)=self.none75{n}else{let n=self.name("None") as i32;self.none75=Some(n);n};
   ci(b,terminator);
   self.dirty72=dirty;
   if let Some(e)=self.p.exports.get(i){
      if self.fast71 && let Some(&(class,n))=vm.tails72.get(&(self.map,i)) && class==cl && n<=e.serial_size {
          return Ok(n)
      }
      let file=vm.loader.package(self.map);
      let mut reader=self.p.export_reader(&file.data,e)?;
      p2_script::read_properties(self.p,&mut reader,&c.layout)?;
      return Ok(reader.rest().len())
   }
   Ok(0)
 }
 fn level<L:LoaderRef>(&mut self,vm:&Vm<L>,info:ObjectId,level:&p2_assets::Level,actors:&[i32],b:&mut Vec<u8>){
   ci(b,self.name("None") as i32);
   int(b,actors.len() as i32);int(b,actors.len() as i32);for &v in actors{ci(b,v)}
   string(b,"postal2");string(b,"");string(b,&vm.map_name);string(b,&level.url.portal);
   // The next ?load uses the current level URL. GameInfo.Login matches
   // OwnerName against its Name field, including immediately after a new game.
   let mut url=crate::TravelUrl{options:vm.url_options.clone(),..Default::default()};
   vm.add_default_player_options(&mut url);
   let mut options=url.options;
   options.retain(|v|!v.to_ascii_lowercase().starts_with("load=")&&!v.starts_with("Vita"));
   if !options.iter().any(|o|o.to_ascii_lowercase().starts_with("game=")){
     if let Some(c)=vm.store.object_of(info,crate::Prop::Game).and_then(|i|vm.store.object(i).class){options.push(format!("Game={}",vm.full_class_name(c)))}
   }
   ci(b,options.len() as i32);for s in options{string(b,&s)}
   int(b,level.url.port);int(b,1);ci(b,level.model);
   b.extend(vm.store.float_of(info,crate::Prop::TimeSeconds).to_le_bytes());ci(b,0);
   for n in level.text_blocks{ci(b,n)}
   ci(b,level.travel_info.len() as i32);for (k,v) in &level.travel_info{string(b,k);string(b,v)}
 }
 fn tables<W:Write+Seek>(&self,out:&mut W,original:&[u8])->R<()>{
   let mut b=Vec::new();let name_pos=out.stream_position()? as i32;
   for n in &self.p.names{string(&mut b,&n.text);int(&mut b,(n.flags|0x70000) as i32)}
   for s in &self.added{string(&mut b,s);int(&mut b,0x70010)}
   out.write_all(&b)?;b.clear();
   let imp_pos=out.stream_position()? as i32;
   for i in &self.imports{ci(&mut b,i.class_package as i32);ci(&mut b,i.class_name as i32);int(&mut b,i.package_index);ci(&mut b,i.object_name as i32)}
   out.write_all(&b)?;b.clear();
   let exp_pos=out.stream_position()? as i32;
   for e in &self.exports{
    ci(&mut b,e.class_index);ci(&mut b,e.super_index);int(&mut b,e.package_index);
    ci(&mut b,e.object_name as i32);int(&mut b,e.object_flags as i32);
    ci(&mut b,e.serial_size as i32);if e.serial_size>0{ci(&mut b,e.serial_offset as i32)}
   }
   out.write_all(&b)?;b.clear();
   let n=(self.p.names.len()+self.added.len()) as i32;let count=self.exports.len() as i32;
   b.extend(&original[..12]);
   for v in [n,name_pos,count,exp_pos,self.imports.len() as i32,imp_pos]{int(&mut b,v)}
   b.extend(self.p.summary.guid);int(&mut b,1);int(&mut b,count);int(&mut b,n);
   out.seek(SeekFrom::Start(0))?;out.write_all(&b)?;out.flush()?;Ok(())
 }
}
fn append<W:Write+Seek>(out:&mut W,e:&mut Export,buf:&[u8],offset:&mut usize)->R<()>{
 e.serial_offset=*offset;e.serial_size=buf.len();out.write_all(buf)?;*offset+=buf.len();Ok(())
}
fn encode<L:LoaderRef>(vm:&mut Vm<L>,path:&Path,fast71:bool)->R<()>{
 let tmbegin=std::time::Instant::now();
 let info=vm.level.ok_or("no current level")?;
 let (map,_)=vm.export_of(info).ok_or("no level export")?;
 let loader=vm.loader.clone();let source=loader.package(map);let p=&source.package;
 if (p.summary.version,p.summary.licensee)!=(118,2){return Err("only original 5100 maps are writable".into())}
 let my=p.exports.iter().position(|e|p.object_name(e.class_index)==Some("Level")&&p.name(e.object_name)=="MyLevel").ok_or("no MyLevel")?;
 let level=p2_assets::read_level(p,&source.data,&p.exports[my])?;
 let tmlayout=std::time::Instant::now();
 let mut link=Link::new(p,map);link.fast71=fast71;link.transient=if fast71{vm.save_roots73()}else{vm.kept_transient()};
 let tmroots=std::time::Instant::now();
 if let Some(base)=path.parent().and_then(Path::parent) {
   let pl=base.file_name().and_then(|s|s.to_str()).is_some_and(|s|s.eq_ignore_ascii_case("Paradise Lost"));
   for dir in [Some(base),if pl{base.parent()}else{None}].into_iter().flatten(){
     if let Ok(entries)=std::fs::read_dir(dir.join("Sounds")){
        for entry in entries.flatten(){
          let file=entry.path();
          if file.extension().is_some_and(|e|e.eq_ignore_ascii_case("uax")) && let Some(n)=file.file_stem().and_then(|s|s.to_str()){
             link.uax_files600.entry(n.to_ascii_lowercase()).or_insert(file);
          }
        }
     }
   }
 }
 let tmfiles=std::time::Instant::now();
 let mut active=FxHashSet::default();
 let sz=level.actors.len();
 active.reserve(sz);link.ids.reserve(sz);link.queue.reserve(sz);
 let mut actors=Vec::with_capacity(sz);
 let mut added=Vec::with_capacity(sz);
 for o in vm.actors(){
   if vm.store.is_deleted(o){continue}
   let n=link.local(vm,o)?;
   if !active.insert(n){return Err("duplicate live actor".into())}
   added.push(n);
 }
 for &n in &level.actors{actors.push(if active.remove(&n){n}else{0});}
 for n in added{if active.contains(&n){actors.push(n);}}
 if actors.first()!=link.ids.get(&info){return Err("invalid LevelInfo order".into())}
 let mut changing=vec![false;p.exports.len()];changing[my]=true;
 for &(_,i) in &link.queue{if i<changing.len(){changing[i]=true}}
 let mut end=64;let mut move_tags=Vec::new();
 for (i,e) in link.exports[..p.exports.len()].iter_mut().enumerate(){
    if changing[i]{continue}
    if e.object_flags&RF_HAS_STACK!=0 && e.object_flags&0x30000!=0{
       e.object_flags=(e.object_flags&!0x30000)|0x340000;
       e.serial_size=0;e.serial_offset=0;
    }
    if e.serial_offset>p.exports[my].serial_offset && p.summary.name_offset>p.exports[my].serial_offset && e.serial_size>0 && e.object_flags&RF_HAS_STACK==0 && p.native_reader(&source.data,e).is_ok_and(|r|r.at_end()){move_tags.push(i);continue}
    end=end.max(e.serial_offset.checked_add(e.serial_size).ok_or("bulk data overflow")?);
 }
 let tmactors=std::time::Instant::now();
 let mut out=BufWriter::with_capacity(64*1024,std::fs::File::create(path)?);
 // Preserve absolute seek positions of native lazy arrays. Repeated saves
 // start from this same boundary, independent of the previous directory size.
 out.write_all(source.data.get(..end).ok_or("truncated bulk data")?)?;
 for i in move_tags{let e=&mut link.exports[i];let slice=&source.data[e.serial_offset..e.serial_offset+e.serial_size];append(&mut out,e,slice,&mut end)?;}
 let mut b=Vec::new();link.level(vm,info,&level,&actors,&mut b);
 append(&mut out,&mut link.exports[my],&b,&mut end)?;
 let tmbulk=std::time::Instant::now();
 let mut next=0;
 while next<link.queue.len(){
   let (o,i)=link.queue[next];next+=1;b.clear();
   // Do not duplicate the original native bulk data on the VM heap.
   let tail=link.object(vm,o,i,&mut b)?;
   append(&mut out,&mut link.exports[i],&b,&mut end)?;
   if tail!=0{
     let e=&p.exports[i];
     let to=e.serial_offset.checked_add(e.serial_size).ok_or("bad native offset")?;
     let start=to.checked_sub(tail).ok_or("bad native tail")?;
     out.write_all(source.data.get(start..to).ok_or("bad native payload")?)?;
     link.exports[i].serial_size+=tail;
     end+=tail;
   }
 }
 let tmobjects=std::time::Instant::now();
 link.tables(&mut out,&source.data)?;
 let tmtables=std::time::Instant::now();
 out.get_ref().sync_all()?;
 #[cfg(target_os="vita")]{
   let ticks=[tmbegin,tmlayout,tmroots,tmfiles,tmactors,tmbulk,tmobjects,tmtables,std::time::Instant::now()];
   let mut dt=[0u32;8];for i in 0..8{dt[i]=ticks[i+1].duration_since(ticks[i]).as_micros() as u32;}
   vm.save_parts75=Some((dt,next,end));
 }
 #[cfg(not(target_os="vita"))]println!("USA511 map={} actors={} written={} imports={} exports={} bytes={}",vm.map_name,actors.len(),next,link.imports.len(),link.exports.len(),out.get_ref().metadata()?.len());
 Ok(())
}
pub(super) fn write<L:LoaderRef>(vm:&mut Vm<L>,dir:&Path,slot:i32)->R<()>{
 if !(0..=21).contains(&slot){return Err("invalid native slot".into())}
 std::fs::create_dir_all(dir)?;
 let path=dir.join(format!("Save{slot}.usa"));let tmp=dir.join(format!("Save{slot}.tmp"));let old=dir.join(format!("Save{slot}.bak"));
 let result=(||->R<()>{
   encode(vm,&tmp,true)?;
   let mut file=std::fs::File::open(&tmp)?;let mut hdr=[0;64];file.read_exact(&mut hdr)?;
   let s=p2_package::Summary::read(&mut p2_package::Reader::new(&hdr))?;
   let len=file.metadata()?.len() as usize;
   if !(s.name_offset<s.import_offset&&s.import_offset<s.export_offset&&s.export_offset<len){return Err("invalid directory".into())}
   file.seek(SeekFrom::Start(s.export_offset as u64))?;let mut b=vec![];file.read_to_end(&mut b)?;
   let mut r=p2_package::Reader::new(&b);
   for _ in 0..s.export_count{let e=Export::read(&mut r,s.name_count)?;if e.serial_offset.saturating_add(e.serial_size)>s.name_offset{return Err("export range".into())}}
   if !r.at_end(){return Err("trailing bytes".into())}drop(file);
   if path.exists(){if old.exists(){std::fs::remove_file(&old)?}std::fs::rename(&path,&old)?}
   if let Err(e)=std::fs::rename(&tmp,&path){if !path.exists()&&old.exists(){let _=std::fs::rename(&old,&path);}return Err(e.into())}
   Ok(())
 })();
 if result.is_err(){let _=std::fs::remove_file(&tmp);}result
}





impl Link<'_>{
 fn probes<L:LoaderRef>(&mut self,vm:&Vm<L>,key:Ref)->R<(u64,u64)>{
   if let Some(&v)=self.masks.get(&key){return Ok(v)}
   let p=vm.loader.package(key.0);
   let state=match p2_script::read_export(&p.package,&p.data,key.1)?{
      Some(p2_script::ScriptObject::Class(class))=>class.base,
      Some(p2_script::ScriptObject::State(state))=>state,
      _=>return Err("invalid stack node".into())
   };
   let result=(state.probe_mask,state.ignore_mask);self.masks.insert(key,result);Ok(result)
 }
 fn compatible72(wanted:&str,c:&str)->bool{c.eq_ignore_ascii_case(wanted)||match wanted{
      "Material"=>matches!(c,"Texture"|"Shader"|"Combiner"|"FinalBlend"|"ConstantColor"|"TexPanner"|"TexRotator"|"TexScaler"|"TexOscillator"|"TexEnvMap"|"MaterialSequence"|"MaterialSwitch"),
      "Mesh"|"LodMesh"=>matches!(c,"SkeletalMesh"|"VertMesh"|"LodMesh"),
      _=>false
    }}
 // Material and mesh handles can be lazy: resolve the export's concrete class
 // from its package directory without faulting the entire texture into RAM.
 fn asset_class<L:LoaderRef>(&mut self,vm:&Vm<L>,path:&str,wanted:&str)->Option<(String,String)>{
    let (pkg,sub)=path.split_once('.')?;
    let key=pkg.to_ascii_lowercase();
    // A loaded UE2 package already has a stable name index. Keep the first
    // spelling of the package as before. Look up only the requested leaf.
    if self.fast71 && let Some(id)=vm.loader.loaded_id(pkg) &&
       let file=vm.loader.package(id) && vm.loader.find(pkg)==Some(file.path.as_path()) {
        let p=&file.package;
        let prefix=self.prefix72.entry(id).or_insert_with(||pkg.to_owned());
        let leaf=sub.rsplit('.').next()?;
        let mut fallback=None;
        for &idx in file.entries72(leaf).iter().rev(){
            let e=p.exports.get(idx)?;
            let Some(class)=p.object_name(e.class_index)else{continue};
            if !Self::compatible72(wanted,class) || !p.name(e.object_name).eq_ignore_ascii_case(leaf){continue}
            let mut outer=e.package_index;
            let mut parts=vec![p.name(e.object_name)];
            while outer>0 && parts.len()<32{
                let parent=p.exports.get(outer as usize-1)?;
                parts.push(p.name(parent.object_name));outer=parent.package_index;
            }
            parts.push(prefix.as_str());parts.reverse();
            let full=parts.join(".");
            if full.eq_ignore_ascii_case(path){return Some((full,class.to_owned()))}
            if !sub.contains('.') && fallback.is_none(){fallback=Some((full,class.to_owned()))}
        }
        return fallback
    }
    if self.fast71{
        // A lazy asset needs only the matching leaf. Keep raw directory data
        // for this save, no strings for unrelated textures and meshes.
        if !self.lazy73.contains_key(&key){
            let d=directory::Directory59::open(vm.loader.find(pkg)?).ok()?;
            let mut by_leaf=FxHashMap::<String,Vec<usize>>::default();
            for (i,e) in d.pkg.exports.iter().enumerate(){by_leaf.entry(d.pkg.name(e.object_name).to_ascii_lowercase()).or_default().push(i);}
            self.lazy73.insert(key.clone(),(pkg.to_owned(),d.pkg,by_leaf));
        }
        let (prefix,p,by_leaf)=self.lazy73.get(&key)?;
        let leaf=sub.rsplit('.').next()?;
        let mut fallback=None;
        for &idx in by_leaf.get(&leaf.to_ascii_lowercase())?.iter().rev(){
            let e=&p.exports[idx];
            if !p.name(e.object_name).eq_ignore_ascii_case(leaf){continue}
            let Some(class)=p.object_name(e.class_index)else{continue};
            if !Self::compatible72(wanted,class){continue}
            let mut outer=e.package_index;let mut parts=vec![p.name(e.object_name)];
            while outer>0 && parts.len()<32{
                let parent=p.exports.get(outer as usize-1)?;
                parts.push(p.name(parent.object_name));outer=parent.package_index;
            }
            parts.push(prefix.as_str());parts.reverse();
            let full=parts.join(".");
            if full.eq_ignore_ascii_case(path){return Some((full,class.to_owned()))}
            if !sub.contains('.') && fallback.is_none(){fallback=Some((full,class.to_owned()))}
        }
        return fallback
    }
    if !self.assets.contains_key(&key){
       let path=vm.loader.find(pkg)?;
       let d=directory::Directory59::open(path).ok()?;
       let p=d.pkg;
       let mut index=FxHashMap::<String,Vec<(String,String)>>::default();
       for e in &p.exports{
          let Some(class)=p.object_name(e.class_index)else{continue};
          let mut outer=e.package_index;let mut path=vec![p.name(e.object_name)];
          while outer>0 && path.len()<32{
             let parent=p.exports.get(outer as usize-1)?;
             path.push(p.name(parent.object_name));outer=parent.package_index;
          }
          path.push(pkg);path.reverse();
          index.entry(p.name(e.object_name).to_ascii_lowercase()).or_default().push((path.join("."),class.to_owned()));
       }
       self.assets.insert(key.clone(),index);
    }
    let list=self.assets.get(&key)?.get(&sub.rsplit('.').next()?.to_ascii_lowercase())?;
    // UE2 permits the same path for different classes (e.g. lowrider_ben).
    let compatible=|c:&str|Self::compatible72(wanted,c);
    // Keep an explicit group intact. For bare package.name script references
    // prefer the root export, then search compatible group exports in reverse
    // linker order. This also handles duplicate skin names in ChameleonSkins.
    let mut candidates=list.iter().rev().filter(|(_,c)|compatible(c));
    if let Some(exact)=candidates.clone().find(|(full,_)|full.eq_ignore_ascii_case(path)){return Some(exact.clone())}
    if sub.contains('.'){return None}
    candidates.next().cloned()
 }
}


