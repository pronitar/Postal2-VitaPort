// Bounded, read-only UE2 directory and export windows. Never map an entire save or level.
use p2_package::{Package,Reader,Summary,Name,Import,Export,TagValue,import_path};
use std::io::{Read,Seek,SeekFrom};
use std::path::Path;
type Result59<T>=Result<T,Box<dyn std::error::Error>>;
pub struct Directory59 { pub file:std::fs::File,pub pkg:Package, len:usize }
impl Directory59 {
 pub fn open(path:&Path)->Result59<Self>{
  let mut file=std::fs::File::open(path)?;
  let len=usize::try_from(file.metadata()?.len())?;
  if !(64..=256*1024*1024).contains(&len){return Err("invalid package length".into())}
  let mut block=|off:usize,n:usize|->Result59<Vec<u8>>{
   let mut b=vec![0;n.min(len.checked_sub(off).ok_or("offset out of bounds")?)];
   file.seek(SeekFrom::Start(off as u64))?;file.read_exact(&mut b)?; Ok(b)
  };
  let h=block(0,512)?;
  if i32::from_le_bytes(h[52..56].try_into()?)<0 || i32::from_le_bytes(h[52..56].try_into()?)>57{return Err("generation table".into())}
  let summary=Summary::read(&mut Reader::new(&h))?;
  if summary.name_count>65536||summary.export_count>65536||summary.import_count>65536{return Err("directory exceeds budget".into())}
  let names={
   let b=block(summary.name_offset,summary.name_count*48)?;
   let mut r=Reader::new(&b);
   (0..summary.name_count).map(|_|Name::read(&mut r)).collect::<Result<Vec<_>,_>>()?
  };
  let imports={
   let b=block(summary.import_offset,summary.import_count*16)?;
   let mut r=Reader::new(&b);
   (0..summary.import_count).map(|_|Import::read(&mut r,names.len())).collect::<Result<Vec<_>,_>>()?
  };
  let exports={
   let b=block(summary.export_offset,summary.export_count*32)?;
   let mut r=Reader::new(&b);
   (0..summary.export_count).map(|_|Export::read(&mut r,names.len())).collect::<Result<Vec<_>,_>>()?
  };
  Ok(Self{file,pkg:Package{summary,names,imports,exports},len})
 }
 pub fn data(&mut self,i:usize)->Result59<Vec<u8>>{
  let e=self.pkg.exports.get(i).ok_or("export index")?;
  if e.serial_size>2*1024*1024 || e.serial_offset.checked_add(e.serial_size).is_none_or(|x|x>self.len){return Err("bad export range".into())}
  let mut buf=vec![0;e.serial_size];
  self.file.seek(SeekFrom::Start(e.serial_offset as u64))?;
  self.file.read_exact(&mut buf)?;Ok(buf)
 }
 pub fn vehicles(&mut self,paths:&mut std::collections::BTreeMap<String,String>)->Result59<usize>{
  let mut n=0;
  for i in 0..self.pkg.exports.len(){
   let e=&self.pkg.exports[i];
   if !self.pkg.object_name(e.class_index).is_some_and(is_car59){continue}
   let bytes=self.data(i)?;
   let p=&self.pkg;
   let obj=p.read_object(&bytes,&p.exports[i])?;
   for field in ["StaticMesh","BrokenStaticMesh"] { if let Some(TagValue::Object(r))=obj.property(p,field) && *r<0 && (r.unsigned_abs() as usize)<=p.imports.len(){
    let path=import_path(p,r.unsigned_abs() as usize-1);
    paths.insert(path.to_ascii_lowercase(),path);n+=1;}
   }
  }
  Ok(n)
 }
}
pub fn is_car59(s:&str)->bool{["CarExplodable","CarPolice","CarExplodable_CC","CarExplodable_Taxi"].iter().any(|c|c.eq_ignore_ascii_case(s))}
