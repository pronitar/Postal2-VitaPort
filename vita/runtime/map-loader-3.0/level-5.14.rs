static LAMPS514:std::sync::Mutex<Vec<u8>>=std::sync::Mutex::new(Vec::new());
pub(super) fn record514(lamps:&[[f32;7]],sky:Option<i32>){
    let mut list=LAMPS514.lock().unwrap();list.clear();
    list.extend_from_slice(&(lamps.len() as u32).to_le_bytes());
    list.extend_from_slice(&(sky.is_some() as u32).to_le_bytes());
    list.extend_from_slice(&sky.unwrap_or_default().to_le_bytes());
    for x in lamps.iter().flatten(){list.extend_from_slice(&x.to_le_bytes());}
}
pub(super) fn from_cache514(key:&crate::cache514::Key)->Option<Packet53d>{
    let mut packet=Packet53d::default();let mut first=true;
    let mut lights=Vec::new();let mut sky=0;let mut yaw=0;
    let n=key.read(|mut b,_|{
        if first{
            if b.len()<12{return false}
            let word=|i:usize|u32::from_le_bytes(b[i..i+4].try_into().unwrap());
            let count=word(0) as usize;sky=word(4) as i32;yaw=word(8) as i32;
            if count>1024||!(0..=1).contains(&sky)||b.len()<12+28*count+28{return false}
            for p in b[12..12+28*count].chunks_exact(4){
                let x=f32::from_le_bytes(p.try_into().unwrap());
                if !x.is_finite(){return false}
                lights.push(x);
            }
            b=&b[12+28*count..];first=false;
            if &b[..4]!=b"PVS8"{return false}
        }
        packet.write_all(b).is_ok()
    })?;
    if packet.len()+12+lights.len()*4!=n{return None}
    #[cfg(target_os="vita")]
    unsafe{
        unsafe extern "C"{fn map_lights57(data:*const f32,count:u32,sky:i32,yaw:i32);}
        map_lights57(lights.as_ptr(),(lights.len()/7)as u32,sky,yaw);
    }
    #[cfg(not(target_os="vita"))]let _=yaw;
    packet.terrain0112=TerrainRead0112::open(key.terrain0112());
    Some(packet)
}
pub(super) fn store514(key:&crate::cache514::Key,packet:&Packet53d){
    let header=LAMPS514.lock().unwrap();
    if header.len()<12{return}
    key.store(header.len()+packet.len(),|i,b|{
        let prefix=header.len().saturating_sub(i).min(b.len());
        if prefix!=0{b[..prefix].copy_from_slice(&header[i..i+prefix]);}
        packet.read_at(i+prefix-header.len(),&mut b[prefix..])
    });
}

