// Header and texture payload are paged. The geometry lives in its original
// allocation until C has read it. No full-size serialization scratch buffer.
const PAGE53D: usize = 65536;
#[derive(Default)]
pub(super) struct Packet53d {
    pages: Vec<Vec<u8>>,
    payload: usize,
    mesh: Vec<Triangle>,
}
impl Write for Packet53d {
    fn write(&mut self, mut src:&[u8])->std::io::Result<usize>{
        let count=src.len();
        while !src.is_empty() {
            if self.payload%PAGE53D==0 {
                let mut page=Vec::new();
                page.try_reserve_exact(PAGE53D).map_err(|_|std::io::ErrorKind::OutOfMemory)?;
                self.pages.push(page);
            }
            let n=src.len().min(PAGE53D-self.payload%PAGE53D);
            self.pages.last_mut().unwrap().extend_from_slice(&src[..n]);
            self.payload+=n;
            src=&src[n..];
        }
        Ok(count)
    }
    fn flush(&mut self)->std::io::Result<()>{Ok(())}
}
impl Packet53d {
    pub(super) fn len(&self)->usize{self.payload+self.mesh.len()*64}
    pub(super) fn read_at(&self, mut offset:usize,mut dst:&mut [u8])->bool {
        if offset>self.len() || dst.len()>self.len()-offset {return false}
        let end=28+self.mesh.len()*64;
        while !dst.is_empty() {
            let from=if offset<28 {
                &self.pages[0][offset..28]
            }else if offset<end {
                // SAFETY: Triangle is repr(C), comprises only 15 initialized f32
                // plus one u32, with size checked at compile time. interleave53d
                // changes the field order in place before exposing any bytes.
                let raw=unsafe{std::slice::from_raw_parts(self.mesh.as_ptr().cast::<u8>(),self.mesh.len()*64)};
                &raw[offset-28..]
            }else{
                let p=offset-self.mesh.len()*64;
                &self.pages[p/PAGE53D][p%PAGE53D..]
            };
            let n=from.len().min(dst.len());
            if n==0{return false}
            dst[..n].copy_from_slice(&from[..n]);
            offset+=n;dst=&mut dst[n..];
        }
        true
    }
}
const _:()=assert!(std::mem::size_of::<Triangle>()==64 && cfg!(target_endian="little"));
fn interleave53d(t:&mut Triangle){
    let [a,b,c]=t.xyz;
    let [p,q,r]=t.uv;
    // In-memory PVS record is (x,y,z,u,v) x 3 followed by material.
    t.xyz=[a,[p[0],p[1],b[0]],[b[1],b[2],q[0]]];
    t.uv=[[q[1],c[0]],[c[1],c[2]],r];
}
pub(super) fn packet53d(root:&Path,pl:bool,map:&str,vita:bool)->Result500<(Packet53d,SceneStats)>{
    let mut packet=Packet53d::default();
    let mut mesh=Vec::new();
    let stats=build500(root,pl,map,vita,&mut packet,true,None,Some(&mut mesh))?;
    packet.mesh=mesh;
    report_line!("PACK53d map={map} pages={} mesh_capacity={} resident={} page_size={PAGE53D}",
        packet.pages.len(),packet.mesh.capacity(),packet.pages.len()*PAGE53D+packet.mesh.capacity()*64);
    Ok((packet,stats))
}

// All terrain source layers and menu assets retain original RGBA samples.
// Final scene tiles need only the exact RGB565 encodings for 128 and 64.
fn pack_tile53d(tile:&mut Vec<u8>){
    if tile.len()!=TEXTURE_BYTES{return}
    let mut packed=Vec::with_capacity(32768+8192);
    let rgb565=|r:u16,g:u16,b:u16| (((r>>3)<<11)|((g>>2)<<5)|(b>>3)).to_le_bytes();
    for p in tile.chunks_exact(4){packed.extend(rgb565(p[0] as u16,p[1] as u16,p[2] as u16));}
    for y in 0..64 {
        for x in 0..64 {
            let i=(y*256+x*2)*4;
            let [r,g,b]=[0,1,2].map(|c|[0,4,512,516].into_iter().map(|d|tile[i+d+c] as u16).sum::<u16>()/4);
            packed.extend(rgb565(r,g,b));
        }
    }
    *tile=packed;
}
fn push_face53d(tris:&mut Vec<Triangle>, face:Triangle)->Result500<()>{
    if tris.len()==tris.capacity(){
        tris.try_reserve_exact(32768).map_err(|_|format!("geometry memory at {} triangles",tris.len()))?;
    }
    tris.push(face);Ok(())
}
