// Shared by the private host converter and the console. UTX memory is released
// between packages. No UTX is pinned in the VM or acquired in a draw call.
use p2_package::{Loader,Package};
use p2_script::{Objects,Source};
type Pixels = Vec<[u8;4]>;

fn open(loader:&Loader,name:&str)->Option<(Package,Vec<u8>)>{
    use std::io::Read;
    let path=loader.find(name)?;
    if !path.extension()?.to_str()?.eq_ignore_ascii_case("utx"){return None}
    let file=std::fs::File::open(path).ok()?;
    let len=file.metadata().ok()?.len();
    if !(64..=6*1024*1024).contains(&len){return None}
    let mut bytes=Vec::new();
    bytes.try_reserve_exact(len as usize).ok()?;
    file.take(len).read_to_end(&mut bytes).ok()?;
    if bytes.len()!=len as usize{return None}
    let p=Package::parse(&bytes).ok()?;
    Some((p,bytes))
}

fn decode<'a>(objects:&mut Objects<'a,Loader>,src:Source<'a>,key:&str)->Option<(u32,u32,Pixels)>{
    let p=src.package;
    let i=p.export_by_path(key)?;
    if p2_script::class_name(p,&p.exports[i])!="Texture"{return None}
    let tex=p2_assets::read_texture(objects,src,i).ok()?;
    let mip=tex.mips.iter().find(|m|!m.data.is_empty())?;
    if !(1..=1024).contains(&mip.width)||!(1..=1024).contains(&mip.height){return None}
    let palette=match tex.palette{
        Some(index) if index>0=>Some(p2_assets::read_palette(p,src.data,p.exports.get(index as usize-1)?).ok()?),
        _=>None,
    };
    // The FFI copies w*h texels without a length parameter.
    let (w,h,pix)=p2_assets::texture_rgba(&tex,palette.as_deref())?;
    if (w,h)!=(mip.width,mip.height)||pix.len()!=w as usize*h as usize{return None}
    Some((w,h,pix))
}

// The existing renderer addresses two 128x128 tiles followed by eight 64x64
// tiles. Average each channel independently; ColorScale is applied by the emitter.
fn atlas<'a>(objects:&mut Objects<'a,Loader>,src:Source<'a>)->Option<Pixels>{
    let mut sheet=vec![[0u8;4];256*256];
    for (slot,key) in ["GasPuddle","UrinePuddle","pukesplat","gassplat1","urinesplat",
                        "pour1","pukepour","drips1","pourcircle1","pour2"].iter().enumerate(){
        let (w,h,pix)=decode(objects,src,&format!("Skins.{key}"))?;
        let (side,ox,oy)=if slot<2 {(128,slot*128,0)}
            else {(64,((slot-2)%4)*64,128+(slot-2)/4*64)};
        for v in 0..side {for u in 0..side {
            let mut sum=[0u32;4];let mut n=0u32;
            for y in v*h/side..((v+1)*h/side).max(v*h/side+1){
                for x in u*w/side..((u+1)*w/side).max(u*w/side+1){
                    let rgba=pix.get((y*w+x) as usize)?;
                    for k in 0..4{sum[k]+=rgba[k] as u32;}
                    n+=1;
                }
            }
            sheet[ox+u as usize+(oy+v as usize)*256]=sum.map(|c|((c+n/2)/n) as u8);
        }}
    }
    Some(sheet)
}

pub fn materials(loader:&Loader,mut upload:impl FnMut(&str,u32,u32,&[[u8;4]])){
    if let Some((package,bytes))=open(loader,"MPfx"){
        let src=Source{package:&package,data:&bytes};
        if let Some((64,64,pix))=decode(&mut Objects::new(loader),src,"softwhitedotbig"){
            upload("hurt421",64,64,&pix);
        }
    }
    if let Some((package,bytes))=open(loader,"nathans"){
        let src=Source{package:&package,data:&bytes};
        let mut objects=Objects::new(loader);
        if let Some((64,256,pix))=decode(&mut objects,src,"Skins.firegroup3"){
            upload("fire421",64,256,&pix);
        }
        if let Some(pix)=atlas(&mut objects,src){upload("fluids421",256,256,&pix);}
    }
}
