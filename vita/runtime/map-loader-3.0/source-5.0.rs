//! Direct scene producer for the simulation host and the Vita graphics bridge. Keep the policy and the content namespaces separate.
use std::path::Path;
type Result500<T> = Result<T,Box<dyn std::error::Error>>;

fn limited(_: &Path) -> Result500<bool> {
    Ok(cfg!(target_os="vita"))
}

use super::window500::Packet53d;
fn get32(bytes:&[u8],pos:usize)->Result500<u32>{
    Ok(u32::from_le_bytes(bytes.get(pos..pos+4).ok_or("short scene")?.try_into()?))
}
fn scene_light_end017(stream:&Packet53d,mut pos:usize,solid:usize)->Result500<usize>{
    let mut header=[0u8;12];
    if !stream.read_at(pos,&mut header) || &header[..4]!=b"LM17" { return Err("missing lightmap data".into()); }
    let faces=get32(&header,4)? as usize;
    let pages=get32(&header,8)? as usize;
    if faces>solid || faces>49150 || pages>31 || (faces!=0 && pages==0) { return Err("invalid lightmap counts".into()); }
    pos+=12+12*faces;
    let mut payload=0;
    for _ in 0..pages {
        let mut size=[0u8;8];
        if !stream.read_at(pos,&mut size) { return Err("short lightmap atlas".into()); }
        let [w,h]=[get32(&size,0)?,get32(&size,4)?];
        if ![w,h].into_iter().all(|side|(8..=1024).contains(&side) && side.is_power_of_two()) {
            return Err("invalid lightmap atlas size".into());
        }
        let bytes=(w*h/2) as usize;
        payload+=bytes;
        pos+=8+bytes;
    }
    if payload>5<<19 { return Err("lightmap atlas budget exceeded".into()); }
    Ok(pos)
}
// The PVS stream still accepts older files. Only profiles whose source
// map names the affected material package and color wrapper need a new key.
fn panned_cache_names020(path: &Path) -> bool {
    use std::io::{BufReader, Read, Seek, SeekFrom};
    fn scan(path: &Path) -> std::io::Result<bool> {
        let mut reader = BufReader::new(std::fs::File::open(path)?);
        let mut header = [0; 20];
        reader.read_exact(&mut header)?;
        let field = |at| u32::from_le_bytes(header[at..at + 4].try_into().unwrap());
        let names = field(12);
        let start = field(16);
        if field(0) != 0x9e2a83c1 || names > 50_000 || start < 36 { return Ok(false); }
        reader.seek(SeekFrom::Start(u64::from(start)))?;
        let mut found_package = false;
        let mut found_material = false;
        let mut byte = [0; 1];
        let mut name = [0; 64];
        for _ in 0..names {
            reader.read_exact(&mut byte)?;
            let first = byte[0];
            let mut size = u32::from(first & 63);
            if first & 64 != 0 {
                for shift in [6, 13, 20, 27] {
                    reader.read_exact(&mut byte)?;
                    size |= u32::from(byte[0] & 127) << shift;
                    if byte[0] & 128 == 0 { break; }
                }
            }
            let wide = first & 128 != 0;
            let bytes = u64::from(size) * if wide { 2 } else { 1 };
            if bytes > name.len() as u64 || size == 0 {
                reader.seek_relative(bytes as i64 + 4)?;
                continue;
            }
            let entry = &mut name[..bytes as usize];
            reader.read_exact(entry)?;
            reader.seek_relative(4)?;
            if wide {
                if entry.chunks_exact(2).any(|unit| unit[1] != 0) { continue; }
                for i in 0..size as usize { entry[i] = entry[i * 2]; }
            }
            let entry = &entry[..size as usize];
            let ascii = entry.strip_suffix(&[0]).unwrap_or(entry);
            found_package |= ascii.eq_ignore_ascii_case(b"ReopeningJune2016TEX");
            found_material |= ascii.len() == 16 && ascii[..12].eq_ignore_ascii_case(b"LightColor01")
                && matches!(ascii[12].to_ascii_lowercase(), b'a'..=b'd') && ascii[13..].eq_ignore_ascii_case(b"COL");
            if found_package && found_material { return Ok(true); }
        }
        Ok(false)
    }
    scan(path).unwrap_or(false)
}

fn scene_cache_key020(root: &Path, pl: bool, map: &str) -> Option<super::cache514::Key> {
    if map.is_empty() || map.len() > 48 || !map.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_') {
        return None;
    }
    let filename = format!("{map}.fuk");
    let mut path = root.join(if pl { "Paradise Lost/Maps" } else { "Maps" }).join(&filename);
    if pl && !path.is_file() { path = root.join("Maps").join(filename); }
    let old = if map.to_ascii_lowercase().ends_with("greenbelt1") { "-terrain65" }
        else if matches!(map.to_ascii_lowercase().as_str(), "suburbs-3"|"ngt-suburbs-3") { "-sign84b" }
        else { "" };
    let haze = if panned_cache_names020(&path) { "-haze020b" } else { "" };
    let identity = format!("{pl}-{map}-vita-fluid69-room76-detail85-light018-quad0111-terrain020-projector020-brick0112m-sky0112-fx3{old}{haze}");
    super::cache514::Key::new(root, super::cache514::slot(map, false), &identity, 52 << 20)
}

pub(super) fn build(game:&Path,pl:bool,map:&str)->Result500<Packet53d> {
    let root=game.parent().ok_or("Expected profile under retail root")?;
    let vita=limited(root)?;
    if map.is_empty() || map.len()>48 || !map.bytes().all(|c|c.is_ascii_alphanumeric()|| c==b'-'||c==b'_'){
        return Err("Invalid retail map name".into())
    }
    let timer=std::time::Instant::now();
    let cache=if !vita{None}else{scene_cache_key020(root,pl,map)};
    if let Some(key)=&cache && let Some(data)=super::window500::from_cache514(key){
        report_line!("LEVEL514 {map} warm_ms={} bytes={}",timer.elapsed().as_millis(),data.len());
        return Ok(data)
    }
    let (stream,stats)=super::window500::packet53d(root,pl,map,vita,cache.as_ref())?;
    let mut header=[0u8;28];
    if !stream.read_at(0,&mut header){return Err("short scene".into())}
    let faces=get32(&header,4)? as usize;
    let textures=get32(&header,24)? as usize;
    let solid=get32(&header,20)? as usize;
    let format=&header[..4];
    if format!=b"PVS8"||faces==0||faces!=stats.faces||solid>faces||textures==0||
        textures!=stats.textures||stats.bytes!=stream.len()||(!vita && stats.culled!=0){
        return Err("Invalid direct scene header".into())
    }
    let mut cursor=28+64*faces;
    let mut resident=faces*60;
    let mut small=0usize;
    for _ in 0..textures {
        let mut edge=[0u8;4];
        if !stream.read_at(cursor,&mut edge){return Err("short texture header".into())}
        let tag=u32::from_le_bytes(edge);
        if tag==(66<<16|128) {resident+=16384;cursor+=4+16384+12;continue;}
        if tag==(67<<16|128) {cursor+=4+16;continue;}
        if tag==(16<<16|128) {resident+=65536;cursor+=65536+64;}
        else if !matches!(tag>>16,0|1|3|5|8|9|33|64){return Err("bad cutout flag".into())}
        let side=(tag & 65535) as usize;
        if !(side==128||side==256||side==64){return Err("bad texture width".into())}
        if side==64 {small+=1}
        resident+=side*side*2;
        cursor+=4+side*side*2;
    }
    cursor=scene_light_end017(&stream,cursor,solid)?;
    if cursor!=stream.len() || (vita&&(faces>600000||resident>46*1024*1024||textures>1024||stats.groups>16384)){
        return Err(format!("invalid scene size on {map}: {resident} bytes {} groups",stats.groups).into())
    }
    report_line!("SCENE500 map={map} mode={} faces={faces} solid={solid} meshes={} textures={textures} high={} low={small} fallback={} skipped={} culled={} graphics_bytes={resident} package_payload={}",if vita{"vita"}else{"source"},stats.meshes,stats.high,stats.fallback,stats.skipped,stats.culled,stats.mapped);
    let build_ms=timer.elapsed().as_millis();
    if let Some(key)=&cache{super::window500::store514(key,&stream);}
    report_line!("LEVEL514 {map} cold_ms={build_ms} with_cache_ms={}",timer.elapsed().as_millis());
    Ok(stream)
}

#[cfg(not(target_os="vita"))]
pub(super) fn load(game:&Path,pl:bool,map:&str)->Result500<()> {
    let source=build(game,pl,map)?;
    let base=game.parent().ok_or("no game root")?;
    let world=super::world500::convert(base,pl,map)?;
    if world.len()<12 { return Err("short dynamic world block".into()) }
    report_line!("WORLD500 map={} sections={} vertices={} textures={} bytes={}",map,get32(&world,0)?,get32(&world,4)?,get32(&world,8)?,world.len());
    if std::env::var_os("QA500_REFERENCE").is_some(){
        let root=game.parent().ok_or("bad game root")?;
        let mut reference=Vec::new();
        let prev=postal2_geometry::stream_level500(root,pl,map,limited(root)?,&mut std::io::sink())?;
        let now=super::window500::stream_level500(root,pl,map,limited(root)?,&mut reference)?;
        assert_eq!((prev.faces,prev.meshes),(now.faces,now.meshes),"geometry totals {map}");
        assert!(now.fallback<=prev.fallback);
        report_line!("READ57 {map} old_fallback={} new_fallback={}",prev.fallback,now.fallback);
        let mut check=vec![0u8;65539];
        if reference.len()!=source.len(){return Err("scene length".into())}
        let equal=|start:usize, end:usize, buf:&mut [u8]|->Result500<()>{
            for (i,p) in reference[start..end].chunks(65539).enumerate(){
                if !source.read_at(start+i*65539,&mut buf[..p.len()]) || p!=&buf[..p.len()]{
                    return Err(format!("scene differs for {map}, range {start} chunk {i}").into())
                }
            }
            Ok(())
        };
        let mut pos=28+get32(&reference,4)? as usize*64;
        equal(0,pos,&mut check)?;
        let mut masks=0;let mut plants=0;
        for _ in 0..get32(&reference,24)? {
            let side=(get32(&reference,pos)? & 65535) as usize;
            assert!(source.read_at(pos,&mut check[..4]));
            let tag=get32(&check,0)? as usize;
            assert_eq!(tag&65535,side);
            let payload = match tag >> 16 {
                16 => side*side*2 + 65536 + 64, 66 => side*side + 12, 67 => 16, _ => side*side*2,
            };
            let stop=pos+4+payload;
            if matches!(tag>>16,0|1|8|9|16|33|64|66|67){equal(pos,stop,&mut check)?;}else{
                masks+=1;
                let mut empty=0;let mut opaque=0;let mut filled=0;
                for i in (pos+4..stop).step_by(65536){
                    let size=(stop-i).min(65536);
                    assert!(source.read_at(i,&mut check[..size]));
                    for b in check[..size].chunks_exact(2){
                        let w=u16::from_le_bytes([b[0],b[1]]);
                        if w>>12==0{empty+=1;if w&4095!=0{filled+=1;}}
                        if w>>12>=8{opaque+=1;}
                    }
                }
                if tag>>16>=3{
                    plants+=1;
                    assert!(empty>0 && opaque>0 && filled>0,"invalid plant {map} {pos}");
                }
            }
            pos=stop;
        }
        assert_eq!(pos,reference.len());
        if map=="suburbs-3"||map=="intro"{assert!(plants>=2)}
        report_line!("CHECK57 map={map} paged+flat=exact cutouts={masks} vegetation={plants}");
        if source.read_at(source.len(),&mut [0u8;1]) || source.read_at(usize::MAX,&mut [0u8;1]) {return Err("bounds check".into())}
        report_line!("LENGTH54 map={map} bytes={}",source.len());
    }
    Ok(())
}
#[cfg(target_os="vita")]
mod bridge {
    use std::{ffi::{c_char,CStr},path::Path,ptr};
    #[repr(C)]
    pub struct Buffer {
        len:usize, owner:*mut super::Packet53d
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn direct_prepare61(profile:*const c_char,map:*const c_char,cold:i32,out:*mut Buffer)->i32 {
        if profile.is_null() || map.is_null() || out.is_null(){return 0}
        let (Ok(path),Ok(name))=(unsafe{CStr::from_ptr(profile)}.to_str(),unsafe{CStr::from_ptr(map)}.to_str()) else{return 0};
        let game=Path::new(path);
        let Some(root)=game.parent() else{return 0};
        if super::limited(root).ok()!=Some(true){return 0}
        let begin=std::time::Instant::now();
        let pl=cold&2!=0;
        let data=if cold&1!=0 {
            super::build(game,pl,name).ok()
        }else{
            super::scene_cache_key020(root,pl,name)
                .and_then(|key|super::super::window500::from_cache514(&key))
        };
        let Some(bytes)=data else{return 0};
        let len=bytes.len();
        report_line!("READ61 map={name} elapsed_ms={} bytes={len}",begin.elapsed().as_millis());
        unsafe{out.write(Buffer{len,owner:Box::into_raw(Box::new(bytes))})};
        1
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn direct_open500(profile:*const c_char,pl:i32,map:*const c_char,out:*mut Buffer)->i32{
        if profile.is_null() || map.is_null() || out.is_null(){return 0}
        let (Ok(path),Ok(name))=(unsafe{CStr::from_ptr(profile)}.to_str(),unsafe{CStr::from_ptr(map)}.to_str()) else{return 0};
        match super::build(Path::new(path),pl!=0,name) {
            Ok(bytes)=>{

                let len=bytes.len();
                let owner=Box::into_raw(Box::new(bytes));
                unsafe{out.write(Buffer{len,owner})};
                1
            }
            Err(e)=>{
                report_line!("SCENE500 {}: {}",name,e);
                #[cfg(target_os="vita")]
                {
                    unsafe extern "C" {fn scene_error58(text:*const c_char);}
                    let mut msg=[0u8;101];
                    for (dst,b) in msg[..100].iter_mut().zip(e.to_string().bytes()){
                        *dst=if b.is_ascii_graphic(){b}else{b' '};
                    }
                    unsafe{scene_error58(msg.as_ptr().cast())}
                }
                0
            }
        }
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn direct_read53d(buf:*const Buffer,offset:usize,dst:*mut u8,len:usize)->i32{
        let Some(b)=(unsafe{buf.as_ref()}) else{return 0};
        if dst.is_null() || offset>b.len || len>b.len-offset{return 0}
        let Some(packet)=(unsafe{b.owner.as_ref()}) else{return 0};
        // C supplies a writable, non-aliasing region of len bytes.
        packet.read_at(offset,unsafe{std::slice::from_raw_parts_mut(dst,len)}) as i32
    }
    #[unsafe(no_mangle)]
    pub unsafe extern "C" fn direct_close500(out:*mut Buffer){
        if let Some(b)=unsafe{out.as_mut()} {
            if !b.owner.is_null(){unsafe{drop(Box::from_raw(b.owner))}}
            *b=Buffer{len:0,owner:ptr::null_mut()};
        }
    }
}
