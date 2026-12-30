//! Derived display data only. Always keep saves, actors and scripts on their
//! original loading paths. Rebuild on missing packages, version or checksum.
use std::{path::{Path,PathBuf},io::{Read,Write,Seek},fs::File,sync::OnceLock};
const MAGIC:&[u8;8]=b"P2RAM514";
const SEED:u32=2166136261;
const PAGE:usize=65536;
fn mix(mut h:u32,b:&[u8])->u32{
    let mut parts=b.chunks_exact(4);
    for p in &mut parts{h=(h^u32::from_le_bytes(p.try_into().unwrap())).wrapping_mul(16777619)}
    for &v in parts.remainder(){h=(h^v as u32).wrapping_mul(16777619)}
    h
}
#[cfg(target_os="vita")]
fn signature(root:&Path)->u32{
    unsafe extern "C"{fn signature514(root:*const std::ffi::c_char)->u32;}
    std::ffi::CString::new(root.to_string_lossy().as_bytes()).map_or(0,|p|unsafe{signature514(p.as_ptr())})
}
#[cfg(not(target_os="vita"))]
fn signature(root:&Path)->u32{
    if std::env::var_os("QA_CACHE514").is_none(){return 0}
    let mut h=SEED;
    for dir in ["Maps","StaticMeshes","Textures","System","Animations","Paradise Lost/Maps","Paradise Lost/StaticMeshes","Paradise Lost/Textures","Paradise Lost/Animations","Paradise Lost/System"]{
        let Ok(all)=std::fs::read_dir(root.join(dir)) else{continue};
        for f in all.flatten(){
            if !matches!(f.path().extension().and_then(|s|s.to_str()).map(str::to_ascii_lowercase).as_deref(),Some("fuk"|"usx"|"utx"|"ukx"|"u"|"int")){continue}
            let Ok(m)=f.metadata() else{return 0};
            let t=m.modified().unwrap_or(std::time::UNIX_EPOCH).duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
            h=h.wrapping_add(mix(mix(mix(mix(SEED,dir.as_bytes()),f.file_name().to_string_lossy().as_bytes()),&m.len().to_le_bytes()),&t.as_nanos().to_le_bytes()));
        }
    }
    h
}
pub(crate) struct Key{path:PathBuf,key:u32,max:usize}
impl Key{
    pub(crate) fn new(root:&Path,kind:&str,identity:&str,max:usize)->Option<Self>{
        static ID:OnceLock<(PathBuf,u32)>=OnceLock::new();
        let (first,token)=ID.get_or_init(||(root.to_owned(),signature(root)));
        if first!=root||*token==0{return None}
        let key=mix(mix(*token,kind.as_bytes()),identity.as_bytes());
        let path=root.join("Vita/Cache514").join(format!("{kind}.bin"));
        let path=select_disk_path(path,kind,key);
        Some(Self{path,key,max})
    }
    pub(crate) fn read(&self,mut consume:impl FnMut(&[u8],usize)->bool)->Option<usize>{
        let mut f=File::open(&self.path).ok()?;
        let mut h=[0;20];f.read_exact(&mut h).ok()?;
        let word=|a:usize|u32::from_le_bytes(h[a..a+4].try_into().unwrap());
        let n=word(12) as usize;
        if &h[..8]!=MAGIC||word(8)!=self.key||n<12||n>self.max||f.metadata().ok()?.len()!=20+n as u64{return None}
        let mut chunk=vec![0u8;PAGE];let mut sum=SEED;
        for start in (0..n).step_by(PAGE){
            let b=&mut chunk[..PAGE.min(n-start)];
            f.read_exact(b).ok()?;sum=mix(sum,b);
            if !consume(b,n){return None}
        }
        if sum!=word(16){return None}
        report_line!("CACHE514 hit {} bytes={n}",self.path.display());Some(n)
    }
    pub(crate) fn bytes(&self)->Option<Vec<u8>>{
        let mut data=Vec::new();
        self.read(|b,n|{if data.is_empty() && data.try_reserve_exact(n).is_err(){return false}data.extend_from_slice(b);true})?;
        Some(data)
    }
    pub(crate) fn store(&self,n:usize,mut produce:impl FnMut(usize,&mut [u8])->bool){
        if n>self.max||n<12{return}
        let tmp=self.path.with_extension("tmp");
        let mut commit=||->std::io::Result<()>{
            std::fs::create_dir_all(self.path.parent().unwrap())?;
            let mut f=File::create(&tmp)?;
            f.write_all(MAGIC)?;f.write_all(&self.key.to_le_bytes())?;
            f.write_all(&(n as u32).to_le_bytes())?;f.write_all(&0u32.to_le_bytes())?;
            let mut chunk=vec![0u8;PAGE];let mut sum=SEED;
            for start in (0..n).step_by(PAGE){
                let b=&mut chunk[..PAGE.min(n-start)];
                if !produce(start,b){return Err(std::io::ErrorKind::InvalidData.into())}
                sum=mix(sum,b);f.write_all(b)?;
            }
            f.seek(std::io::SeekFrom::Start(16))?;f.write_all(&sum.to_le_bytes())?;
            f.sync_all()?;drop(f);
            if self.path.is_file(){std::fs::remove_file(&self.path)?;}
            std::fs::rename(&tmp,&self.path)?;
            Ok(())
        };
        match commit(){
            Ok(())=>report_line!("CACHE514 built {} bytes={n}",self.path.display()),
            Err(e)=>{let _=std::fs::remove_file(tmp);report_line!("CACHE514 skipped {e}");}
        }
    }
    pub(crate) fn save(&self,v:&[u8]){
        self.store(v.len(),|i,b|{b.copy_from_slice(&v[i..i+b.len()]);true});
    }
}
pub(crate) fn cached<T>(root:&Path,slot:&str,id:&str,max:usize,generate:impl FnOnce()->Result<Vec<u8>,T>)->Result<Vec<u8>,T>{
    let Some(key)=Key::new(root,slot,id,max)else{return generate()};
    if let Some(data)=key.bytes(){return Ok(data)}
    let bytes=generate()?;key.save(&bytes);Ok(bytes)
}

pub(crate) fn slot(map:&str,world:bool)->&'static str{
    if map.eq_ignore_ascii_case("intro"){if world{"actors-intro"}else{"map-intro"}}
    else if map.eq_ignore_ascii_case("suburbs-3"){if world{"actors-home"}else{"map-home"}}
    else if world{"actors-last"}else{"map-last"}
}


// No persistent state, no loading the other scene into RAM.
// Keep the package signature and scene identity from Key::new. Keep compatibility with *-last.bin.
// The normal full read still checks the payload length and checksum.
fn select_disk_path(primary: PathBuf, kind: &str, key: u32) -> PathBuf {
    let second = match kind {
        "map-last" => "map-prev.bin",
        "actors-last" => "actors-prev.bin",
        _ => return primary,
    };
    let other = primary.with_file_name(second);
    let inspect = |path: &Path| {
        let mut f = File::open(path).ok()?;
        let mut buf = [0; 12];
        f.read_exact(&mut buf).ok()?;
        if &buf[..8] != MAGIC {return None;}
        let same = buf[8..] == key.to_le_bytes();
        let age = f.metadata().and_then(|s|s.modified()).unwrap_or(std::time::UNIX_EPOCH);
        Some((same, age))
    };
    // Preserve all v6.0b identities. Retain the last six destinations in addition
    // to the dedicated opening/home slots, replacing the oldest build first.
    let mut list=vec![primary.clone(),other];
    for i in 2..6 {list.push(primary.with_file_name(format!("{kind}-{i}.bin")));}
    let mut empty=None;
    let mut oldest=None;
    for path in list {
        match inspect(&path) {
            Some((true,_))=>return path,
            None=>{if empty.is_none(){empty=Some(path)}},
            Some((_,time))=>if oldest.as_ref().is_none_or(|(t,_)|time<*t){oldest=Some((time,path));}
        }
    }
    empty.or_else(||oldest.map(|(_,p)|p)).unwrap_or(primary)
}
