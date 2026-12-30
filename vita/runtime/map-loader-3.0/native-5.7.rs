// Read UI resources directly from the installed game. The C side owns only the final texture.
type Pic57=(u32,u32,Vec<[u8;4]>);
fn image57(l:&mut Loader,package:&str,name:&str)->Result500<Pic57>{
    let id=l.load(package)?;
    let p=&l.package(id).package;
    let i=p.exports.iter().position(|e|p.name(e.object_name).eq_ignore_ascii_case(name)&&p2_script::class_name(p,e)=="Texture").ok_or_else(||format!("{package}.{name}"))?;
    pixels(l,id,i)
}
fn at57(p:&Pic57,u:f32,v:f32)->[u8;4]{
    let x=(u.rem_euclid(1.)*p.0 as f32) as u32;
    let y=(v.rem_euclid(1.)*p.1 as f32) as u32;
    p.2[(y.min(p.1-1)*p.0+x.min(p.0-1))as usize]
}
fn rgb57(out:&mut Vec<u8>,[r,g,b,_]:[u8;4]){
    out.extend_from_slice(&(((r as u16>>3)<<11)|((g as u16>>2)<<5)|(b as u16>>3)).to_le_bytes());
}
fn scaled57(out:&mut Vec<u8>,p:&Pic57,w:u32,h:u32,packed:bool){
    for y in 0..h {for x in 0..w{
        let pixel=p.2[(y*p.1/h*p.0+x*p.0/w) as usize];
        if packed{rgb57(out,pixel)}else{out.extend_from_slice(&pixel)}
    }}
}
fn blend57(mut a:[u8;4],b:[u8;4],t:f32)->[u8;4]{
    let t=t.clamp(0.,1.);
    for i in 0..3{a[i]=(a[i]as f32*(1.-t)+b[i]as f32*t) as u8}
    a[3]=a[3].max(b[3]);a
}
fn switch57(l:&Loader,id:PackageId,name:&str,day:usize)->Option<Pic57>{
    use p2_package::{Reader,TagValue};
    let p=&l.package(id).package;
    let n=p.exports.iter().position(|e|p.name(e.object_name).eq_ignore_ascii_case(name))?;
    let mut r=l.package(id).with_export30(n,|p,b,e|Ok::<_,()>((||{
        let mut r=p.export_reader(b,e).ok()?;
        let props=p.read_properties(&mut r).ok()?;
        let TagValue::Other{kind:9,data}=&props.iter().find(|f|p.name(f.name)=="Materials")?.value else{return None};
        let mut a=Reader::new(data);
        if a.count().ok()?<=day{return None}
        for _ in 0..day{a.compact().ok()?;}
        a.compact().ok()
    })()))??;
    let mut owner=id;
    for _ in 0..8{
        let (pid,j)=l.loaded_export(owner,r)?;
        owner=pid;
        let p=&l.package(pid).package;
        if p2_script::class_name(p,&p.exports[j])=="Texture"{return pixels(l,pid,j).ok()}
        r=l.package(pid).with_export30(j,|p,b,e|Ok::<_,()>((||{
            let mut r=p.export_reader(b,e).ok()?;
            p.read_properties(&mut r).ok()?.iter().find_map(|f|match f.value{
                TagValue::Object(i) if matches!(p.name(f.name),"Material"|"Diffuse")=>Some(i),_=>None})
        })()))??;
    }
    None
}
fn sky57(l:&mut Loader,day:usize)->Result500<Vec<u8>>{
    let id=l.load("Zo_Skies")?;
    let _=l.load("STV2");
    let upper=switch57(l,id,"zo_upperlevel_switch",day).ok_or("upper sky material")?;
    let lower=switch57(l,id,"zo_lowerlevel_switch",day).ok_or("lower sky material")?;
    let haze=image57(l,"Zo_Skies","zo_dusk2")?;
    let mut out=Vec::with_capacity(131072);
    for j in 0..256{for i in 0..256{
        let (u,v)=((i as f32-127.5)/100.,(j as f32-127.5)/100.);
        let r=u.hypot(v);let q=r.min(1.26);let z=(1.-q*q)/(1.+q*q);
        let k=2.*q/((1.+q*q)*r*(0.065+z*z).sqrt());
        let a=at57(&upper,0.5+u*k*0.22,0.5+v*k*0.22);
        let b=at57(&lower,0.5+u*k*0.37,0.5+v*k*0.37);
        let h=at57(&haze,0.5+v.atan2(u)/std::f32::consts::TAU,(0.78-1.22*z.max(0.)).max(0.));
        rgb57(&mut out,blend57(blend57(a,b,b[3]as f32/400.),h,(h[3]as f32/255.).max(1.-z*5.)));
    }}
    Ok(out)
}
// The game stores the loading strip inside a full transparent canvas.
// Keep the full horizontal UV range, including the fill colour at u=0.
fn progress_strip57(out:&mut Vec<u8>,p:&Pic57)->Result500<()>{
    let (w,h)=(p.0 as usize,p.1 as usize);
    if w==0 || h==0 || w.checked_mul(h)!=Some(p.2.len()){return Err("invalid ProgressBar".into())}
    let first=p.2.iter().position(|v|v[3]!=0).ok_or("empty ProgressBar")?/w;
    let last=p.2.iter().rposition(|v|v[3]!=0).ok_or("empty ProgressBar")?/w;
    for y in 0..11 {
        let row=(first+(2*y+1)*(last+1-first)/22)*w;
        for x in 0..512 {out.extend_from_slice(&p.2[row+x*w/512]);}
    }
    Ok(())
}

// Older installations already have the optimized localized Fancy24 atlas.
// Use its metrics and pixels together only for missing Cyrillic glyphs.
fn complete_locale57(out:&mut [u8],root:&Path){
    use std::io::Read;
    if out[95..161].iter().all(|&a|a!=0){return}
    let Ok(mut f)=std::fs::File::open(root.join("fancy27.bin")) else{return};
    let mut atlas=vec![0u8;192+512*384];
    if f.read_exact(&mut atlas).is_err() || !matches!(f.read(&mut [0u8;1]),Ok(0)){return}
    for i in 95..161 {
        if out[i]!=0 || !(1..=30).contains(&atlas[i]){continue}
        let base=192+i/16*32*512+i%16*32;
        let rows=(0..32).map(|y|base+y*512);
        if !rows.clone().any(|k|atlas[k..k+32].iter().any(|&v|v>32)){continue}
        for k in rows {out[k..k+32].copy_from_slice(&atlas[k..k+32]);}
        out[i]=atlas[i];
    }
}
fn font57(l:&mut Loader,root:&Path,style:i32)->Result500<Vec<u8>>{
    let id=l.load("P2Fonts")?;
    let p=&l.package(id).package;
    let idx=p.exports.iter().position(|e|p.name(e.object_name).eq_ignore_ascii_case(match style{115=>"Plain15",19=>"Plain19",15=>"Fancy15",_=>"Fancy24"})&&p2_script::class_name(p,e)=="Font").ok_or("Fancy24")?;
    let font=l.package(id).with_export30(idx,read_font).ok_or("font metadata")?;
    // Cells are 32x32 including a one-pixel transparent gutter for filtering.
    let em=font.glyph('A').ok_or("Fancy24 metrics")?.v_size.max(30) as f32;
    let metric=|v:usize| ((v as f32*30./em).round_ties_even() as usize).clamp(1,30);
    let mut pages=std::collections::HashMap::new();
    let mut out=vec![0;192+512*384];
    for i in 0..161usize{
        let code=match i{0..=94=>i+32,95..=158=>i-95+1040,159=>1025,_=>1105};
        let Some(g)=font.glyph(char::from_u32(code as u32).unwrap())else{continue};
        if !pages.contains_key(&g.texture){
            let Some(&reference)=font.textures.get(g.texture as usize)else{continue};
            let Some((pid,j))=l.loaded_export(id,reference)else{continue};
            pages.insert(g.texture,pixels(l,pid,j)?);
        }
        let (w,h,pix)=&pages[&g.texture];
        let (u,v,gw,gh)=(g.start_u as usize,g.start_v as usize,g.u_size as usize,g.v_size as usize);
        if u>=*w as usize || v>=*h as usize || gw==0 || gh==0 || gw>*w as usize-u || gh>*h as usize-v {continue}
        let (dw,dh)=(metric(gw),metric(gh));
        if i==0 {out[i]=dw as u8;continue}
        let mut peak=0;
        for y in 0..dh{for x in 0..dw{
            let a=pix[(v+(2*y+1)*gh/(2*dh))*(*w as usize)+u+(2*x+1)*gw/(2*dw)][3];
            peak=peak.max(a);
            out[192+((i/16)*32+y+1)*512+(i%16)*32+x+1]=a;
        }}
        if peak>32{out[i]=dw as u8;}
    }
    if out[..95].iter().filter(|v|**v>0).count()<75{return Err("font page".into())}
    if style!=115&&style!=19&&style!=15{complete_locale57(&mut out,root);}
    Ok(out)
}
fn native57(root:&Path,kind:i32,day:i32)->Result500<Vec<u8>>{
    if kind==17{return icons57(root)}
    let mut l=loader(root)?;
    let mut out=vec![];
    match kind{
        23=>{
            // ShellLookAndFeel.Checkbox_SetupSizes. Stack the complete 16x16
            // images vertically (normal off/on, disabled off/on), without tint.
            out.reserve_exact(5*16*16*4);
            for name in ["b_masked_ChkUnChecked","b_masked_ChkChecked",
                         "b_masked_ChkUnCheckedDisabled","b_masked_ChkCheckedDisabled"] {
                let (w,h,pixels)=image57(&mut l,"P2LookAndFeel",name)?;
                if (w,h,pixels.len())!=(16,16,256) {return Err(format!("invalid checkbox {name} {w}x{h}").into())}
                for pixel in pixels {out.extend_from_slice(&pixel);}
            }
            // ShellLookAndFeel defaultproperties, UWindowHSliderControl.Created.
            // 10x14 thumb plus a 1x2 HLine at (12,0) in a 16x16 tile.
            if let Ok((w,h,pix))=image57(&mut l,"P2LookAndFeel","b_masked_ActiveFrame") {
                if w>=20 && h>=80 && pix.len()>=w as usize*h as usize {
                    let mut tile=[[[0u8;4];16];16];
                    for y in 0..14 {
                        for x in 0..10 {
                            let sx=match x {0|1=>4+x,8|9=>18+x-8,_ if y<2 || y>=12=>10,_=>8};
                            let sy=match y {0|1=>16+y,12|13=>30+y-12,_=>20};
                            tile[y][x]=pix[sy*w as usize+sx];
                        }
                    }
                    for row in 0..2 {tile[row][12]=pix[(78+row)*w as usize+5];}
                    if tile[0][12][3]>0 || tile[1][12][3]>0 {
                        for row in tile {for px in row {out.extend_from_slice(&px);}}
                    }
                }
            }
        }
        10=>{
            let p=match day{
                1..=5=>image57(&mut l,"P2Misc_Full",&format!("loading{day}"))?,
                6|7=>image57(&mut l,"AW_Textures",if day==6{"loading_sat"}else{"loading_sun"})?,
                _=>return Err("loading day".into())
            };
            out.reserve(524288);scaled57(&mut out,&p,512,512,true);
        }
        11=>{
            let names=["CrosshairOpenLg","RedDot","Crosshair_Cross","CrosshairOpen","Crosshair_WhiteLine","Crosshair_Circular","Crosshair_Redline","GreenDot","Red4Dots"];
            out.resize(512*256*4+1,0);
            for i in 0..17{
                let p=if i<9{image57(&mut l,"P2Misc",&format!("Reticle_{}",names[i]))?}else{
                    let Ok(p)=image57(&mut l,"xPatchTex",&format!("Crosshair_{:02}",i-8))else{break};p
                };
                for y in 0..64{for x in 0..64{
                    let at=((y+i/8*64)*512+x+i%8*64)*4;
                    out[at..at+4].copy_from_slice(&p.2[(y*p.1 as usize/64)*p.0 as usize+x*p.0 as usize/64]);
                }}
                out[512*256*4]=(i+1)as u8;
            }
        }
        12=>{
            let c=image57(&mut l,"JakeWS","Rifle_Sight_Corner").or_else(|_|image57(&mut l,"P2Misc","Rifle_Sight_Corner"))?;
            let h=image57(&mut l,"P2Misc","Rifle_Sight_Crosshairs")?;
            out.reserve(960*544*4+8);out.extend_from_slice(b"P2SCP414");
            let w=544.*4./3.;let edge=(960.-w)*0.5;let shift=w*10./1024.;
            for j in 0..544{for i in 0..960{
                let (x,y)=(i as f32+0.5,j as f32+0.5);
                let mut a=if x>=edge&&x<960.-edge{at57(&c,(x-480.).abs()*2./w,(y-272.).abs()/272.)}else{[0,0,0,255]};
                if x>=edge+shift&&x<edge+w+shift&&y>=shift{
                    let b=at57(&h,(x-edge-shift)/w,(y-shift)/544.);
                    if b[3]!=0{let t=b[3]as f32/255.;let alpha=t+(1.-t)*a[3]as f32/255.;a=blend57(a,b,t/alpha);a[3]=(alpha*255.)as u8;}
                }
                out.extend_from_slice(&a);
            }}
        }
        13=>{
            out.extend_from_slice(b"P2UI3400");
            scaled57(&mut out,&image57(&mut l,"nathans","zipper")?,128,256,false);
            progress_strip57(&mut out,&image57(&mut l,"P2Misc","ProgressBar")?)?;
        }
        14 if (0..6).contains(&day)=>return sky57(&mut l,day as usize),
        15=>return font57(&mut l,root,day),
        16=>{
            out.resize(256*256*4,0);
            for (i,key) in ["lightning6","blast1","fluidripple","bubbles","waterblobs","Bubble","pukesplat","softwhitedot","urinepour","gassplash","wispsmoke","wispsmoke","bubbles","machine_gun_corona"].iter().enumerate(){
                let Ok(p)=image57(&mut l,if i==13{"Timb"}else{"nathans"},key)else{continue};
                for y in 0..64{for x in 0..64{
                    let off=4*((y+i/4*64)*256+x+i%4*64);
                    let u=if i==10||i==11{((i-10)*64+x)*p.0 as usize/128}else{x*p.0 as usize/64};
                    out[off..off+4].copy_from_slice(&p.2[(y*p.1 as usize/64)*p.0 as usize+u]);
                }}
            }
            // Keep the 1x4 smoke subdivisions separate from the additive beam atlas.
            if let Ok(p)=image57(&mut l,"nathans","smoke5"){
                for y in 0..256{for x in 0..64{
                    out.extend_from_slice(&p.2[(y*p.1 as usize/256)*p.0 as usize+x*p.0 as usize/64]);
                }}
            }
        }
        _=>return Err("unknown UI resource".into())
    }
    Ok(out)
}

#[cfg(not(target_os="vita"))]
pub(super) fn test57(root:&Path,kind:i32,day:i32)->Result500<Vec<u8>>{
    if kind==7{weapons(root,true)}else{native57(root,kind,day)}
}
