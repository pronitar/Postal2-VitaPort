use std::{io::Write, path::Path};
type Result500<T> = Result<T, Box<dyn std::error::Error>>;
use p2_assets::*;
use p2_package::{Loader, PackageId};
use p2_script::{Objects, Source};
fn source(loader: &Loader, id: PackageId) -> Source<'_> {
    let loaded = loader.package(id);
    Source {
        package: &loaded.package,
        data: &loaded.data,
    }
}

fn loader(root: &Path) -> Result500<Loader> {
    let mut l = Loader::new(
        root,
        &[
            "System/*.u".into(),
            "Textures/*.utx".into(),
            "Paradise Lost/System/*.u".into(),
            "Paradise Lost/Textures/*.utx".into(),
        ],
    )?;
    l.graphics500 = true;
    l.load("Core")?;
    l.load("Engine")?;
    Ok(l)
}
// UI, title art and sky share the original package reader. The compressed
// mip is valid until with_export30 returns. Decode it in that window instead
// of retaining a second copy of the complete chain in the gameplay heap.
pub(crate) fn pixels(l:&Loader,id:PackageId,index:usize)->Result500<(u32,u32,Vec<[u8;4]>)>{
    sky_pixels0112(l,id,index,2048).map(|(image,_)|image)
}

fn sky_pixels0112(l:&Loader,id:PackageId,index:usize,max_side:u32)->Result500<(Pic57,[u32;2])>{
    l.package(id).with_export30(index,|pkg,bytes,e|{
        let mut table=pkg.clone();
        table.exports[index]=e.clone();
        let src=Source{package:&table,data:bytes};
        let mut objects=Objects::new(l);let obj=objects.read(src,index)?;
        let fmt=TextureFormat::from_byte(obj.byte("Format"))?;
        let pal=obj.object_in("Palette",&table).and_then(|r|{
            let (pid,i)=l.loaded_export(id,r)?;
            l.package(pid).with_export30(i,read_palette)
        });
        let colors=pal.map(|p|{
            let mut lut:[[u8;4];256]=std::array::from_fn(|i|p.get(i).copied().unwrap_or_default());
            if obj.bool("bMasked"){lut[0]=[0;4];}
            lut
        });
        let mut r=table.export_reader(bytes,e)?;
        r.seek(obj.native_offset)?;
        let count=r.count()?;
        if count>24{return Err::<_,Box<dyn std::error::Error>>("bad UI mip count".into())}
        let mut original=None;
        for _ in 0..count{
            let data=p2_assets::borrow_mip515(&mut r)?;
            let w=r.u32()?;let h=r.u32()?;r.bytes(2)?;
            let base=*original.get_or_insert([w,h]);
            // Keep normal authored mips. Only sky textures whose first mip
            // exceeds the sky budget need the bounded source level.
            let limit=if max_side==512 && base[0]<=1024 && base[1]<=1024 {1024} else {max_side};
            if data.is_empty(){continue}
            if w==0||h==0||w>2048||h>2048||data.len()<fmt.mip_bytes(w,h){
                return Err("invalid size".into())
            }
            if w>limit || h>limit {continue}
            return rgba_pixels(fmt,w,h,data,colors.as_ref()).map(|image|(image,original.unwrap_or([w,h]))).ok_or_else(||"texture pixels".into())
        }
        Err("no resident UI mip".into())
    }).ok_or_else(||format!("bad {} texture {index}",l.package(id).name).into())
}



// Read UI resources directly from the installed game. The C side owns only the final texture.

include!("native-5.7.rs");
include!("sky0112.rs");
include!("hud-5.7.rs");
pub(super) fn hud(root: &Path) -> Result500<Vec<u8>> {
    let mut loader = loader(root)?;
    let mut ids = Vec::new();
    for name in ["HUDPack", "Nathans", "p2Misc", "p2Misc_Full", "AWHUD"] {
        if name == "AWHUD" && !root.join("Textures/AWHUD.utx").is_file() {continue;}
        ids.push((name, loader.load(name)?));
    }
    let mut sprites = Vec::new();
    for (name, id) in ids {
        let src = source(&loader, id);

        for (i, e) in src.package.exports.iter().enumerate() {
            if p2_script::class_name(src.package, e) != "Texture" {
                continue;
            }
            let key = src
                .package
                .object_name(i as i32 + 1)
                .unwrap_or_default()
                .to_ascii_lowercase();
            let wanted = match name {
                "HUDPack" | "AWHUD" => key.starts_with("icon_"),
                "Nathans" => matches!(
                    &key[..],
                    "bloodsplat-1"
                        | "bloodsplat-2"
                        | "bloodsplat-3"
                        | "heartinv"
                        | "moneyinv"
                        | "milkinv"
                        | "medkitinv"
                        | "heartpumpinv"
                        | "bookinv"
                        | "treeinv"
                        | "paycheckinv"
                        | "softwhitedot"
                ),
                // P2HUD260 reserves six slots. Some localized packages also contain newspaper_day_5a0.
                _ if key.starts_with("newspaper_day_") => matches!(
                    key.as_str(),
                    "newspaper_day_1"
                        | "newspaper_day_2"
                        | "newspaper_day_3"
                        | "newspaper_day_4"
                        | "newspaper_day_5"
                        | "newspaper_day_5a"
                ),
                _ => {
                    key=="getsignatures"
                        || (key.starts_with("hate_group")&&key.ends_with("pic"))
                        || key.ends_with("_here")
                        || key.ends_with("_text")
                        || key.starts_with("crossout_")
                        || key == "reticle_crosshair_whiteline"
                }
            };
            if !wanted
                || key.len() >= 48
                || sprites
                    .iter()
                    .any(|(s, _, _, _): &(String, u32, u32, Vec<[u8; 4]>)| *s == key)
            {
                continue;
            }
            let (w, h, pix) = if key.starts_with("newspaper_day_") {
                (512, 512, vec![])
            } else {
                pixels(&loader, id, i)?
            };
            sprites.push((key, w, h, pix));
        }
    }
    // Read the serialized MapScreen defaults. This is a UE compact property
    // name, array-with-byte-length tag and seven FVector records on this build.
    // Take the glyphs from the current install, including any installed localization.
    let fid = loader.load("P2Fonts")?;
    let src = source(&loader, fid);
    for size in [19, 24] {
        let fontname = format!("Fancy{size}");
        let exp = src
            .package
            .exports
            .iter()
            .find(|e| {
                src.package
                    .name(e.object_name)
                    .eq_ignore_ascii_case(&fontname)
                    && p2_script::class_name(src.package, e) == "Font"
            })
            .ok_or_else(|| format!("missing font {fontname}"))?;
        let font = read_font(src.package, src.data, exp)?;
        let mut pages = std::collections::HashMap::new();
        for letter in "0123456789$-".chars() {
            let g = font
                .glyph(letter)
                .ok_or_else(|| format!("missing {letter} in {fontname}"))?;
            if !pages.contains_key(&g.texture) {
                let t_ref = *font
                    .textures
                    .get(g.texture as usize)
                    .ok_or("missing glyph page")?;
                let (pid, j) = loader
                    .loaded_export(fid, t_ref)
                    .ok_or("font page not available")?;

                let pix = pixels(&loader, pid, j)?;
                pages.insert(g.texture, pix);
            }
            let (w, h, pix) = &pages[&g.texture];
            let (u, v, gw, gh) = (
                g.start_u as u32,
                g.start_v as u32,
                g.u_size as u32,
                g.v_size as u32,
            );
            if u >= *w || v >= *h || gw > *w - u || gh > *h - v || gw > 48 || gh > 48 {
                return Err("bad glyph bounds".into());
            }
            let mut tile = Vec::new();
            for row in v..v + gh {
                let k = (row * w + u) as usize;
                tile.extend_from_slice(&pix[k..k + gw as usize]);
            }
            sprites.push((format!("f{size}_{}", letter as u32), gw, gh, tile));
        }
    }
    for n in 1..=3 {
        if !sprites
            .iter()
            .any(|(s, w, h, _)| *s == format!("bloodsplat-{n}") && *w == 128 && *h == 128)
        {
            return Err("missing original HUD plate".into());
        }
    }
    let maps = loader.load("Postal2Game")?;
    let src = source(&loader, maps);
    let pkg = src.package;
    let export = pkg
        .exports
        .iter()
        .find(|e| {
            pkg.name(e.object_name) == "MapScreen" && p2_script::class_name(pkg, e) == "Class"
        })
        .ok_or("missing MapScreen")?;
    let data = &src.data[export.serial_offset..export.serial_offset + export.serial_size];
    let id = (0..pkg.names.len())
        .find(|&n| pkg.name(n) == "ErrandPositions")
        .ok_or("MapScreen.ErrandPositions")?;
    if !(64..8192).contains(&id) {
        return Err("unexpected property encoding".into());
    }
    // The retail week provides four labels. Zero entries are skipped by the HUD.
    let mut slots = [0u8; 84];
    let (pos, len) = [7usize,4].into_iter().find_map(|count| {
        let sig = [64 + (id % 64) as u8, (id >> 6) as u8, 0x59, (1+12*count) as u8, count as u8];
        data.windows(5).position(|w| w == sig).map(|p| (p+5, count*12))
    }).ok_or("incompatible ErrandPositions")?;
    slots[..len].copy_from_slice(data.get(pos..pos+len).ok_or("short position array")?);
    let coords = &slots[..];
    let mut papers = Vec::new();
    let mut index = Vec::new();
    let mut atlas = vec![[0u8; 4]; 1024 * 1024];
    sprites.sort_by_key(|(name, w, h, _)| {
        if name.starts_with("f19_") || name.starts_with("f24_") {
            5
        } else if name.starts_with("bloodsplat-") {
            4
        } else if name.starts_with("newspaper_day_") {
            0
        } else if *h == 128 && *w == 256 {
            1
        } else if w > h {
            2
        } else {
            3
        }
    });
    let (mut x, mut y, mut line) = (0u32, 0u32, 0u32);
    for (key, w, h, pix) in sprites {
        let mut name = [0u8; 48];
        name[..key.len()].copy_from_slice(key.as_bytes());
        if key.starts_with("newspaper_day_") {
            if (w, h) != (512, 512) {
                return Err("bad newspaper size".into());
            }
            papers.push((name, pix));
            continue;
        }
        let (a, b) =
            if key.starts_with("bloodsplat-") || key.starts_with("f19_") || key.starts_with("f24_")
            {
                (w, h)
            } else if key.starts_with("hate_group") {
                (w.min(96),h.min(96))
            } else if w == 256 && h == 128 {
                (192u32, 96u32)
            } else if w > h {
                (128, 64)
            } else {
                (w.min(64), h.min(64))
            };
        if x + a > 1024 {
            x = 0;
            y += line;
            line = 0
        }
        if y + b > 1024 {
            return Err("HUD atlas overflow".into());
        }
        line = line.max(b);
        for v in 0..b {
            for u in 0..a {
                let mut rgba = [0u32; 4];
                let mut n = 0;
                for ry in v * h / b..(v + 1) * h / b {
                    for rx in u * w / a..(u + 1) * w / a {
                        let p = pix[(ry * w + rx) as usize];
                        let alpha = u32::from(p[3]);
                        for i in 0..3 {
                            rgba[i] += u32::from(p[i]) * alpha;
                        }
                        rgba[3] += alpha;
                        n += 1;
                    }
                }
                let alpha = rgba[3].max(1);
                for c in &mut rgba[..3] {
                    *c /= alpha
                }
                rgba[3] /= n;
                atlas[((v + y) * 1024 + u + x) as usize] = rgba.map(|v| v as u8);
            }
        }
        index.push((name, [x, y, a, b, w, h]));
        x += a;
    }
    if papers.len() != 6 || index.len() > 160 || index.len() < 97 {
        return Err("Incomplete HUD textures".into());
    }
    let mut out = Vec::with_capacity(4204000);
    out.write_all(b"P2HUD260")?;
    for k in [index.len(), papers.len()] {
        out.write_all(&(k as u32).to_le_bytes())?;
    }
    out.write_all(coords)?;
    for (name, row) in index {
        out.write_all(&name)?;
        for n in row {
            out.write_all(&(n as u16).to_le_bytes())?;
        }
    }
    for (name, _) in &papers {
        out.write_all(name)?
    }
    out.write_all(atlas.as_flattened())?;
    Ok(out)
}

fn weapons(root: &Path, nip: bool) -> Result500<Vec<u8>> {
    let mut loader = loader(root)?;
    let mut ids = Vec::new();
    for &name in if nip {
        &["Zo_Smeg"][..]
    } else {
        &["Patch1_skins", "AW7Tex", "AWHUD", "xPatchTex", "MrD_PL_Tex"][..]
    } {
        if let Ok(id) = loader.load(name) {
            ids.push((name, id))
        }
    }
    let mut sprites = Vec::new();
    for (_name, id) in ids {
        let src = source(&loader, id);

        for (i, e) in src.package.exports.iter().enumerate() {
            if p2_script::class_name(src.package, e) != "Texture" {
                continue;
            }
            let key = src
                .package
                .object_name(i as i32 + 1)
                .unwrap_or_default()
                .to_ascii_lowercase();
            let wanted = if nip {
                matches!(key.as_str(), "zo_gravel" | "zo_wash2_opaque")
            } else {
                matches!(
                    key.as_str(),
                    "wmd_inv"
                        | "bluebox"
                        | "redbox"
                        | "sledge_icon"
                        | "machete_icon"
                        | "scythe_icon"
                        | "nukesymbol"
                        | "chud"
                )
            };

            if !wanted
                || key.len() >= 48
                || sprites
                    .iter()
                    .any(|(s, _, _, _): &(String, u32, u32, Vec<[u8; 4]>)| *s == key)
            {
                continue;
            }
            let (w, h, pix) = pixels(&loader, id, i)?;
            sprites.push((key, w, h, pix));
        }
    }

    if nip {
        if sprites.len() != 2 {
            return Err("Missing 5100 catnip layers".into());
        }
        sprites.sort_by(|a, b| a.0.cmp(&b.0));
        let mut out = Vec::new();
        out.write_all(b"P2NIP416")?;
        for (_key, w, h, pix) in sprites {
            let mut rgba = vec![[0u8; 4]; 256 * 256];
            for y in 0..256 {
                for x in 0..256 {
                    rgba[(y * 256 + x) as usize] = pix[((y * h / 256) * w + x * w / 256) as usize];
                }
            }
            out.write_all(rgba.as_flattened())?;
        }
        out.flush()?;
        return Ok(out);
    }
    let mut index = Vec::new();
    let mut atlas = vec![[0u8; 4]; 320 * 128];
    sprites.sort_by_key(|(_, w, h, _)| std::cmp::Reverse((*h, *w)));
    let (mut x, mut y, mut line) = (0u32, 0u32, 0u32);
    for (key, w, h, pix) in sprites {
        let mut name = [0u8; 48];
        name[..key.len()].copy_from_slice(key.as_bytes());

        let (a, b) = (w.min(80), h.min(56));
        if x + a > 320 {
            x = 0;
            y += line;
            line = 0
        }
        if y + b > 128 {
            return Err("HUD atlas overflow".into());
        }
        line = line.max(b);
        for v in 0..b {
            for u in 0..a {
                let mut rgba = [0u32; 4];
                let mut n = 0;
                for ry in v * h / b..(v + 1) * h / b {
                    for rx in u * w / a..(u + 1) * w / a {
                        let p = pix[(ry * w + rx) as usize];
                        let alpha = u32::from(p[3]);
                        for i in 0..3 {
                            rgba[i] += u32::from(p[i]) * alpha;
                        }
                        rgba[3] += alpha;
                        n += 1;
                    }
                }
                let alpha = rgba[3].max(1);
                for c in &mut rgba[..3] {
                    *c /= alpha
                }
                rgba[3] /= n;
                atlas[((v + y) * 320 + u + x) as usize] = rgba.map(|v| v as u8);
            }
        }
        index.push((name, [x, y, a, b, w, h]));
        x += a;
    }
    let mut out = Vec::new();
    if !(1..=8).contains(&index.len()) {
        return Err("weapon icon missing".into());
    }
    out.write_all(b"P2HUD415")?;
    for n in [index.len(), atlas.len()] {
        out.write_all(&(n as u32).to_le_bytes())?
    }
    for (name, coords) in index {
        out.write_all(&name)?;
        for x in coords {
            out.write_all(&(x as u16).to_le_bytes())?
        }
    }
    out.write_all(atlas.as_flattened())?;
    out.flush()?;
    Ok(out)
}

// Preserve DXT3 expansion and integer rounding from the 2.1 / 2.7 UI converters.
fn dxt(
    l: &mut Loader,
    package: &str,
    name: &str,
    w: usize,
    h: usize,
    rgba: bool,
) -> Result500<Vec<u8>> {
    let id = l.load(package)?;
    let p = l.package(id);
    let i = p
        .package
        .exports
        .iter()
        .position(|e| {
            p.package.name(e.object_name).eq_ignore_ascii_case(name)
                && p2_script::class_name(&p.package, e) == "Texture"
                && (!name.starts_with("hint_cross_")
                    || p.package
                        .object_name(e.package_index)
                        .is_some_and(|s| s.eq_ignore_ascii_case("Map")))
        })
        .ok_or_else(|| format!("missing {package}.{name}"))?;
    p.with_export30(i, |_, b, e| {
        let n = w * h;
        if b.len() != e.serial_size || b.len() < n + 14 {
            return Err(());
        }
        let end = b.len() - 10;
        if b[end..end + 4] != (w as u32).to_le_bytes()
            || b[end + 4..end + 8] != (h as u32).to_le_bytes()
        {
            return Err(());
        }
        let mut out = vec![0; n * if rgba { 4 } else { 2 }];
        for (block, src) in b[end - n..end].chunks_exact(16).enumerate() {
            let mut c = [[0u32; 3]; 4];
            for i in 0..2 {
                let t = u16::from_le_bytes([src[8 + 2 * i], src[9 + 2 * i]]) as u32;
                c[i] = [
                    (t >> 11) * 255 / 31,
                    ((t >> 5) & 63) * 255 / 63,
                    (t & 31) * 255 / 31,
                ];
            }
            for k in 0..3 {
                c[2][k] = (2 * c[0][k] + c[1][k]) / 3;
                c[3][k] = (c[0][k] + 2 * c[1][k]) / 3;
            }
            for j in 0..16 {
                let t = (block / (w / 4) * 4 + j / 4) * w + block % (w / 4) * 4 + j % 4;
                let [r, g, b] = c[((src[12 + j / 4] >> (2 * (j % 4))) & 3) as usize];
                if rgba {
                    out[4 * t..4 * t + 4].copy_from_slice(&[
                        r as u8,
                        g as u8,
                        b as u8,
                        ((src[j / 2] >> (4 * (j % 2))) & 15) * 17,
                    ]);
                } else {
                    let v = (((r >> 3) << 11) | ((g >> 2) << 5) | (b >> 3)) as u16;
                    out[2 * t..2 * t + 2].copy_from_slice(&v.to_le_bytes());
                }
            }
        }
        Ok(out)
    })
    .ok_or_else(|| format!("bad DXT3 {package}.{name}").into())
}
fn source75b(root:&Path)->Result500<(u32,u32,Vec<[u8;4]>)>{
    let mut l=loader(root)?;
    let id=l.load("P2Misc")?;
    let p=&l.package(id).package;
    let i=p.exports.iter().position(|e|p.name(e.object_name).eq_ignore_ascii_case("Vital_Keys")
        && p2_script::class_name(p,e)=="Texture").ok_or("missing Vital_Keys")?;
    pixels(&l,id,i)
}
// P2Misc.Vital_Keys belongs to the installation. Use its localized heading,
// parchment and HUD. The bilingual foreground contains only Vita artwork.
fn sheet75b(src:&[[u8;4]], n:usize, en:bool, keep_title:bool) -> Option<Vec<u8>> {
    const W:usize=960;
    const H:usize=544;
    let art=!src.is_empty();
    if art && (!matches!(n,256|512|1024|2048)||src.len()!=n*n) {return None}
    let mut dst=Vec::new();
    dst.try_reserve_exact(W*H).ok()?;
    dst.resize(W*H,[29u8,12,10,255]);
    if art {
        let sample=|x:usize,y:usize| src[((y*n)>>10)*n+((x*n)>>10)];
        let mix=|a:[u8;4],b:[u8;4],p:usize|{
            let f=|i:usize| ((usize::from(a[i])*(256-p)+usize::from(b[i])*p+128)>>8)as u8;
            [f(0),f(1),f(2),255]
        };
        // Keep the 5100 title and inked edge at the top. Stretch only
        // unprinted rows between the PC controller and the keyboard.
        for y in 0..H {
            let v=503+y*24/H;
            let top=(88usize.saturating_sub(y)*32).min(256);
            let fire=(y.saturating_sub(428)*3).min(256);
            for x in 0..W {
                let u=x*1024/W;
                let mut color=sample(u,v);
                let grain=sample(503+((x+y/6)%46).abs_diff(23),425+(y%144).abs_diff(72));
                color=mix(color,grain,55);
                if top>0 && keep_title {color=mix(color,sample(u,y*149/88),top);}
                if fire>0 && x>=810 {
                    let p=fire.min((x-810)*3);
                    color=mix(color,sample(893+(x-810)*130/150,895+(y-428)*129/116),p);
                }
                dst[y*W+x]=color;
            }
        }
        // Keep the icon order and centers from the 3.4 Vita layout.
        for (center,sy,sh,sw) in [(138usize,190usize,78usize,65usize),(194,273,66,60),(246,341,76,66),(294,416,58,50)]{
            let height=if center==294 {36} else {52};
            let width=if center==294 {39} else {55};
            for j in 0..height {
                for i in 0..width {
                    let x=908+i-width/2;
                    let k=(center+j-height/2)*W+x;
                    let p=(i.min(width-1-i).min(j).min(height-1-j)*45).min(256);
                    let c=sample(955+i*sw/width-sw/2,sy+j*sh/height);
                    dst[k]=mix(dst[k],c,p);
                }
            }
        }
    }
    let layer:&[u8]=if en {include_bytes!("guide-en-75b.raw")}else{include_bytes!("guide-ru-75b.raw")};
    let mut pos=0;
    let word=|off:usize|->Option<usize>{Some(u16::from_le_bytes(layer.get(off..off+2)?.try_into().ok()?)as usize)};
    for row in dst.chunks_exact_mut(W) {
        let mut next=0;
        loop {
            let x=word(pos)?;pos+=2;
            if x==W {break}
            let len=word(pos)?;pos+=2;
            if x<next || len==0 || x+len>W{return None}
            next=x+len;
            let end=pos+len*4;
            for (p,s) in row[x..next].iter_mut().zip(layer.get(pos..end)?.chunks_exact(4)) {
                let a=u16::from(s[3]);
                for i in 0..3{p[i]=((u16::from(s[i])*a+u16::from(p[i])*(255-a)+127)/255)as u8;}
                p[3]=255;
            }
            pos=end;
        }
    }
    (pos==layer.len()).then(||dst.into_flattened())
}


fn stock_keys53d(root:&Path,en:bool,keep_title:bool)->Result500<Vec<u8>>{
    match source75b(root){
        Ok((w,h,pix)) if w==h && matches!(w,256|512|1024|2048)=>{
            let mut out=sheet75b(&pix,w as usize,en,keep_title).ok_or("guide composition")?;
            out.push(keep_title as u8);
            report_line!("GUIDE75B P2Misc.Vital_Keys {}x{} en={} layer=3.4",w,h,en);
            Ok(out)
        },
        _=>{
            report_line!("GUIDE75B fallback, no compatible Vital_Keys");
            let mut out=sheet75b(&[],0,en,false).ok_or("guide layout")?;
            out.push(0);
            Ok(out)
        }
    }
}
fn paper(root: &Path, day: usize) -> Result500<Vec<u8>> {
    let mut l = loader(root)?;
    let name = format!("newspaper_day_{}", day + 1);
    for pkg in ["p2Misc_Full", "p2Misc"] {
        let id = l.load(pkg)?;
        let p = &l.package(id).package;
        if let Some(i) = p
            .exports
            .iter()
            .position(|e| p.name(e.object_name).eq_ignore_ascii_case(&name))
        {
            let (w, h, pix) = pixels(&l, id, i)?;
            if (w, h) == (512, 512) {
                return Ok(pix.into_flattened());
            }
        }
    }
    Err("newspaper".into())
}
fn crosses(root: &Path) -> Result500<Vec<u8>> {
    let mut l = loader(root)?;
    let mut out = b"P2CROSS7".to_vec();
    for i in 1..=4 {
        out.extend(dxt(
            &mut l,
            "p2Misc",
            &format!("hint_cross_{i}"),
            if i == 3 { 32 } else { 64 },
            32,
            true,
        )?);
    }
    Ok(out)
}
fn logo(root: &Path) -> Result500<Vec<u8>> {
    dxt(
        &mut loader(root)?,
        "p2Misc",
        if root.join("Textures/AWHUD.utx").is_file() {"postal2_complete"} else {"postal2underlined"},
        1024,
        256,
        true,
    )
}

fn idx(bytes: &[u8]) -> Option<usize> {
    usize::try_from(p2_package::Reader::new(bytes).compact().ok()?).ok()
}
fn number(b: &[u8], i: usize) -> f32 {
    f32::from_le_bytes(b[i..i + 4].try_into().unwrap())
}
fn class<'a>(l: &'a Loader, id: PackageId, key: &str) -> Option<&'a [u8]> {
    let s = source(l, id);
    let e = s.package.exports.iter().find(|e| {
        s.package.name(e.object_name).eq_ignore_ascii_case(key)
            && matches!(p2_script::class_name(s.package, e), "Class" | "DayBase")
    })?;
    s.data
        .get(e.serial_offset..e.serial_offset.checked_add(e.serial_size)?)
}
fn pl_texture(l: &mut Loader, day: usize) -> Option<String> {
    let id = l.load("PLGame").ok()?;
    let p = &l.package(id).package;
    let data = class(
        l,
        id,
        *[
            "PLMonday",
            "PLTuesday",
            "PLWednesday",
            "PLThursday",
            "PLFriday",
        ]
        .get(day)?,
    )?;
    for i in 0..data.len() {
        let mut r = p2_package::Reader::new(&data[i..]);
        let Ok(name) = r.compact() else { continue };
        if !(0..p.names.len() as i32).contains(&name)
            || !p.name(name as usize).eq_ignore_ascii_case("MapTex")
            || data.get(i + r.pos()) != Some(&0x16)
        {
            continue;
        }
        if let Some(t) = idx(&data[i + r.pos() + 1..]).filter(|t| *t < p.names.len()) {
            if let Some(s) = p.name(t).strip_prefix("PLHud.Map.") {
                return Some(s.to_owned());
            }
        }
    }
    None
}
fn map_day(root: &Path, pl: bool, day: usize) -> Result500<Vec<u8>> {
    let mut l = loader(root)?;
    if pl {
        let name = pl_texture(&mut l, day).ok_or("PL map day")?;
        dxt(&mut l, "PLHud", &name, 1024, 1024, false)
    } else {
        dxt(
            &mut l,
            "p2Misc_Full",
            &format!("map_day{}", day + 1),
            1024,
            1024,
            false,
        )
    }
}
// Read the FUK directory and the two serialized MapPoint objects only.
fn anchors(root: &Path, pl: bool, level: &str) -> Option<[f32; 8]> {
    use std::io::{Read, Seek, SeekFrom};
    if level.len() > 31 || level.contains(['/', ':', '\\']) {
        return None;
    }
    let mut l = Loader::new(root, &["System/*.u".into()]).ok()?;
    let id = l.load("Postal2Game").ok()?;
    let p = &l.package(id).package;
    let mut refs = std::collections::HashMap::new();
    for b in class(&l, id, "MapScreen")?.windows(20) {
        if b[1] != 0x16 || b[5] != 0x3a || b[19] != 0 || b[2] & 0xc0 != 0x40 || b[3] & 128 != 0 {
            continue;
        }
        let Some(n) = idx(&b[2..4]).filter(|i| *i < p.names.len()) else {
            continue;
        };
        let (u, v) = (number(b, 7), number(b, 11));
        if u > 0. && u < 1024. && v > 0. && v < 1024. {
            refs.insert(p.name(n).to_ascii_lowercase(), [u, v]);
        }
    }
    drop(l);
    let folder = root.join(if pl { "Paradise Lost/Maps" } else { "Maps" });
    let path = std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .find(|f| {
            f.file_name()
                .to_string_lossy()
                .eq_ignore_ascii_case(&format!("{level}.fuk"))
        })?
        .path();
    let mut file = std::fs::File::open(path).ok()?;
    let length = usize::try_from(file.metadata().ok()?.len()).ok()?;
    let mut head = [0; 64];
    file.read_exact(&mut head).ok()?;
    let at = |i: usize| u32::from_le_bytes(head[i..i + 4].try_into().unwrap()) as usize;
    let tail = at(24).min(at(32));
    if tail < 64
        || tail > length
        || length - tail > 1536 * 1024
        || at(12) > 65536
        || at(20) > 65536
        || at(28) > 65536
        || at(16) > 8192
        || at(52) > 1024
    {
        return None;
    }
    let prefix = (at(16) + at(12) * 40).min(tail).min(1536 * 1024);
    if prefix < 64 {
        return None;
    }
    let mut bytes = vec![0; prefix + length - tail];
    file.rewind().ok()?;
    file.read_exact(&mut bytes[..prefix]).ok()?;
    file.seek(SeekFrom::Start(tail as u64)).ok()?;
    file.read_exact(&mut bytes[prefix..]).ok()?;
    for i in [24, 32] {
        if at(i) > length {
            return None;
        }
        bytes[i..i + 4].copy_from_slice(&((prefix + at(i) - tail) as u32).to_le_bytes());
    }
    let pkg = p2_package::Package::parse(&bytes).ok()?;
    drop(bytes);
    let mut result = Vec::new();
    for e in &pkg.exports {
        let name = pkg.name(e.object_name);
        if !name.to_ascii_lowercase().starts_with("mappoint")
            || e.serial_size < 15
            || e.serial_size > 8192
        {
            continue;
        }
        if level.eq_ignore_ascii_case("PL-Church") && !matches!(name, "MapPoint0" | "MapPoint1") {
            continue;
        }
        file.seek(SeekFrom::Start(e.serial_offset as u64)).ok()?;
        let mut data = vec![0; e.serial_size];
        file.read_exact(&mut data).ok()?;
        let (mut uv, mut loc) = (None, None);
        for i in 12..data.len() - 2 {
            let b = &data[i..];
            let k = b[0] as usize;
            if k >= pkg.names.len() {
                continue;
            }
            match (pkg.name(k), b[1]) {
                ("Tag", 0x16) => {
                    if let Some(pair) = idx(&b[2..])
                        .filter(|n| *n < pkg.names.len())
                        .and_then(|n| refs.get(&pkg.name(n).to_ascii_lowercase()))
                    {
                        uv = Some(*pair);
                    }
                }
                ("Location", 0x3a) if b.len() >= 15 => loc = Some([number(b, 3), number(b, 7)]),
                _ => {}
            }
        }
        if let (Some([x, y]), Some([u, v])) = (loc, uv)
            && x.abs() < 1e6
            && y.abs() < 1e6
        {
            result.extend([x, y, u, v]);
        }
    }
    let a: [f32; 8] = result.try_into().ok()?;
    (a[..2] != a[4..6] && a[2..4] != a[6..8]).then_some(a)
}

pub struct Stream500 {
    bytes: Vec<u8>,
    cursor: usize,
}
/// # Safety
/// root points to a NUL-terminated UTF-8 install path.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ui500_open(
    root: *const std::ffi::c_char,
    kind: i32,
    day: i32,
) -> *mut Stream500 {
    let null = std::ptr::null_mut();
    if root.is_null() {
        return null;
    }
    let Ok(root) = (unsafe { std::ffi::CStr::from_ptr(root) }).to_str() else {
        return null;
    };
    let path = Path::new(root);
    let bytes = match kind {
        10..=17 | 23 => native57(path,kind,day),
        0 => hud(path),
        9 => stock_keys53d(path,day&1!=0,day&2==0),
        18 => main_help75b(path),
        19 => status_fire79d(path),
        20 => pause_strings79f(path),
        21 => pause_brand79f(path),
        22 => difficulty79h(path,day==3),
        1 => crosses(path),
        2 => logo(path),
        3 => weapons(path, false),
        4 if (0..5).contains(&day) => paper(path, day as usize),
        5 | 6 if (0..5).contains(&day) => map_day(path, kind == 6, day as usize),
        7 => weapons(path, true),
        8 if (0..=2).contains(&day) => crate::window500::menu52(path,day),
        _ => return null,
    };
    if kind==2 {
        match &bytes {
            Ok(b)=>report_line!("LOGO53b bytes={}",b.len()),
            Err(e)=>report_line!("LOGO53b skipped: {e}"),
        }
    }
    bytes
        .map(|bytes| Box::into_raw(Box::new(Stream500 { bytes, cursor: 0 })))
        .unwrap_or(null)
}
/// # Safety
/// s is a live exclusive handle, dst is writable for size*count bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ui500_read(
    dst: *mut u8,
    size: usize,
    count: usize,
    s: *mut Stream500,
) -> usize {
    let Some(s) = (unsafe { s.as_mut() }) else {
        return 0;
    };
    if dst.is_null() || size == 0 {
        return 0;
    }
    let n = count.min((s.bytes.len() - s.cursor) / size);
    let bytes = n * size;
    unsafe {
        std::ptr::copy_nonoverlapping(s.bytes.as_ptr().add(s.cursor), dst, bytes);
    }
    s.cursor += bytes;
    n
}
/// # Safety
/// s is null or an exclusive live handle released exactly once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ui500_close(s: *mut Stream500) {
    if !s.is_null() {
        drop(unsafe { Box::from_raw(s) });
    }
}
/// # Safety
/// root and level are UTF-8 C strings. dst can hold eight floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ui500_ref(
    root: *const std::ffi::c_char,
    pl: i32,
    level: *const std::ffi::c_char,
    dst: *mut f32,
) -> i32 {
    if root.is_null() || level.is_null() || dst.is_null() {
        return 0;
    }
    let Ok(root) = (unsafe { std::ffi::CStr::from_ptr(root) }).to_str() else {
        return 0;
    };
    let Ok(level) = (unsafe { std::ffi::CStr::from_ptr(level) }).to_str() else {
        return 0;
    };
    let Some(pair) = anchors(Path::new(root), pl != 0, level) else {
        return 0;
    };
    unsafe {
        std::ptr::copy_nonoverlapping(pair.as_ptr(), dst, 8);
    }
    1
}

fn main_help75b(path:&Path)->Result500<Vec<u8>> {
    let raw=std::fs::read(path.join("System/Shell.int"))?;
    let text=if raw.starts_with(&[255,254]){
        String::from_utf16_lossy(&raw[2..].chunks_exact(2).map(|p|u16::from_le_bytes([p[0],p[1]])).collect::<Vec<_>>())
    }else{String::from_utf8_lossy(&raw).into_owned()};
    let mut result=vec![0;5*320];
    let mut active=false;
    for line in text.trim_start_matches('\u{feff}').lines().map(str::trim){
        if line.starts_with('['){active=matches!(line,"[MenuMain]"|"[ShellMenuCW]");continue}
        if !active {continue}
        let Some((key,value))=line.split_once('=') else{continue};
        let Some(i)=["NewGameHelp","LoadGameHelp","LaunchPLHelp","OptionsHelp","ExitGameHelp"].iter()
            .position(|k|key.trim().eq_ignore_ascii_case(k)) else{continue};
        let value=value.trim().trim_matches('"');
        for (j,part) in value.split("\\n").take(2).enumerate(){
            let dest=&mut result[(i*2+j)*160..][..160];
            if part.len()>=160||part.contains('\0'){continue}
            dest.fill(0);
            dest[..part.len()].copy_from_slice(part.as_bytes());
        }
    }
    Ok(result)
}


fn status_fire79d(root:&Path)->Result500<Vec<u8>> {
    let mut l=loader(root)?;
    let id=l.load("p2Misc")?;
    let p=&l.package(id).package;
    let i=p.exports.iter().position(|e| p.name(e.object_name).eq_ignore_ascii_case("flames")
        && p2_script::class_name(p,e)=="Texture").ok_or("no startup flames")?;
    let (w,h,src)=pixels(&l,id,i)?;
    let (w,h)=(w as usize,h as usize);
    if w==0 || h==0 || w>2048 || h>2048 || src.len()!=w*h {return Err("invalid background".into());}
    let mut out=Vec::with_capacity(256*256*4);
    for y in 0..256 {
        for x in 0..256 {
            let [r,g,b,_]=src[(y*h/256)*w+x*w/256];
            out.extend_from_slice(&[r,g,b,255]);
        }
    }
    Ok(out)
}

// Localized Shell classes share some key names, so resolve by section AND key.
fn pause_strings79f(root:&Path)->Result500<Vec<u8>> {
    fn read(path:&Path)->String {
        let v=std::fs::read(path).unwrap_or_default();
        if v.starts_with(&[255,254]){
            String::from_utf16_lossy(&v[2..].chunks_exact(2).map(|p|u16::from_le_bytes([p[0],p[1]])).collect::<Vec<_>>())
        }else{String::from_utf8_lossy(&v).into_owned()}
    }
    let mut out=vec![0u8;16*192];
    let shell=read(&root.join("System/Shell.int"));
    let ini=read(&root.join("System/xPatch.ini"));
    let keys=[
        ("MenuGame","CheatsText"),("MenuGame","SaveText"),("ShellMenuCW","LoadGameText"),
        ("ShellMenuCW","OptionsText"),("MenuGame","AchText"),("MenuGame","QuitText"),
        ("MenuGame","DesktopQuitText"),("MenuGame","ResumeText"),("MenuGame","CheatsHelp"),
        ("MenuGame","AchHelpText"),("MenuGame","DisabledForCinematicHelpText"),("MenuGame","DisabledNowText"),
        ("MenuQuitExitConfirmation","QuitText"),("ShellMenuCW","YesText"),("ShellMenuCW","NoText"),
        ("Postal2Game.xPatchManager","bMoveAchevements")
    ];
    for (is_ini,source) in [(false,shell),(true,ini)]{
        let mut section="";
        for l in source.trim_start_matches('\u{feff}').lines().map(str::trim){
            if let Some(name)=l.strip_prefix('[').and_then(|v|v.split(']').next()){section=name;continue}
            let Some((key,value))=l.split_once('=') else{continue};
            let Some(i)=keys.iter().position(|(cls,k)|section.eq_ignore_ascii_case(cls)&&key.trim().eq_ignore_ascii_case(k)) else{continue};
            if is_ini!=(i==15) {continue}
            let value=value.trim().trim_matches('"');
            if i==15{out[i*192]=u8::from(value.eq_ignore_ascii_case("true")||value=="1");continue}
            if value.len()>=192||value.contains(['\0','\u{fffd}']){continue}
            let dst=&mut out[i*192..][..192];
            dst.fill(0);dst[..value.len()].copy_from_slice(value.as_bytes());
        }
    }
    Ok(out)
}
// Use the same resource as the original front end without keeping its world alive in-game.
fn pause_brand79f(root:&Path)->Result500<Vec<u8>>{
    let mut l=loader(root)?;
    let id=l.load("RWSProductTex")?;
    let p=&l.package(id).package;
    let i=p.exports.iter().position(|e| p.name(e.object_name).eq_ignore_ascii_case("Postal2Complete_durp")
        && p2_script::class_name(p,e)=="Texture").ok_or("no Complete logo")?;
    let (w,h,src)=pixels(&l,id,i)?;
    let (w,h)=(w as usize,h as usize);
    if w==0||h==0||w>2048||h>2048||src.len()!=w*h{return Err("invalid logo".into())}
    let mut out=Vec::with_capacity(256*128*4);
    for y in 0..128 {for x in 0..256 {
        out.extend_from_slice(&src[((2*y+1)*h/256)*w+(2*x+1)*w/512]);
    }}
    Ok(out)
}

// ShellMenuCW.DiffChanged maps these four entries to MenuTheyHateMe
// and its subclasses. Read the player's localization before consulting
// packaged class defaults. Do not mix the separate AW7MenuNightmare into it.
fn difficulty79h(root:&Path,pl:bool)->Result500<Vec<u8>> {
    use p2_package::{Package,TagValue};
    const CLASSES:[&str;5]=["P2GameInfoSingle","MenuTheyHateMe","MenuNightmare","MenuImpossible","MenuLudicrous"];
    const LABEL:usize=96;
    const TEXT:usize=3072;
    const ROW:usize=3*LABEL+TEXT;
    type Fields=[[Option<String>;16];5];
    fn assign(f:&mut Fields,cls:usize,k:&str,n:usize,v:&str) {
        let i=match k {
            "difficultynames" if cls==0 && n<16=>n,
            "hatetitletext" if cls>0=>0, "starttext" if cls>0=>1, "backtext" if cls>0=>2,
            "msg" if cls>0 && n<7=>3+n,_=>return
        };
        if v.len()>=TEXT || v.contains(['\0','\u{fffd}']) {return}
        let v=v.replace("\\n","\n").replace(['\r','\t']," ");
        f[cls][i]=Some(v);
    }
    fn localized(file:&Path,first:usize,end:usize,f:&mut Fields) {
        let Ok(raw)=std::fs::read(file) else{return};
        let text=if raw.starts_with(&[255,254]){
            let u:Vec<u16>=raw[2..].chunks_exact(2).map(|p|u16::from_le_bytes([p[0],p[1]])).collect();
            String::from_utf16_lossy(&u)
        }else{String::from_utf8_lossy(&raw).into_owned()};
        let mut section=None;
        for l in text.trim_start_matches('\u{feff}').lines().map(str::trim_start) {
            if let Some(h)=l.strip_prefix('['){
                section=h.split_once(']').and_then(|(name,_)|(first..end).find(|&j|CLASSES[j].eq_ignore_ascii_case(name.trim())));
                continue;
            }
            let (Some(cls),Some((k,v)))=(section,l.split_once('=')) else{continue};
            let k=k.trim().to_ascii_lowercase();
            let (name,index)=if let Some((a,b))=k.split_once('['){
                let Some(i)=b.strip_suffix(']').and_then(|i|i.parse().ok()) else{continue};
                (a.trim_end(),i)
            }else{(k.as_str(),0)};
            let v=v.trim().trim_matches('"');
            assign(f,cls,name,index,v);
        }
    }
    fn defaults(file:&Path,first:usize,end:usize,f:&mut Fields) {
        let Ok(data)=std::fs::read(file) else{return};
        let Ok(p)=Package::parse(&data) else{return};
        for (i,e) in p.exports.iter().enumerate(){
            if e.class_index!=0 {continue}
            let Some(j)=(first..end).find(|&j|CLASSES[j].eq_ignore_ascii_case(p.name(e.object_name))) else{continue};
            let Ok(Some(p2_script::ScriptObject::Class(c)))=p2_script::read_export(&p,&data,i) else{continue};
            let Ok(mut r)=p.export_reader(&data,e) else{continue};
            if r.seek(c.defaults_offset).is_err(){continue}
            let Ok(props)=p.read_properties(&mut r) else{continue};
            for prop in props {
                if let TagValue::Str(v)=prop.value {
                    assign(f,j,&p.name(prop.name).to_ascii_lowercase(),prop.array_index as usize,&v);
                }
            }
        }
    }
    fn put(slot:&mut [u8],text:&str){
        if !text.is_empty() && text.len()<slot.len(){slot[..text.len()].copy_from_slice(text.as_bytes());}
    }
    let base=root.join("System");
    let other=root.join("Paradise Lost/System");
    let mut loc:Fields=Default::default();
    let mut def:Fields=Default::default();
    for (name,first,end) in [("Shell",1,5),("Postal2Game",0,1)] {
        let ini=format!("{name}.int");
        localized(&base.join(&ini),first,end,&mut loc);
        if pl {localized(&other.join(&ini),first,end,&mut loc);}
        // Localized child sections omit fields defined by their parent.
        // Look up package defaults for stock installs without translation files.
        let missing=if first==0 {loc[0].iter().any(Option::is_none)} else {
            (1..5).any(|j|(0..10).any(|i|loc[j][i].is_none() && (i==0 || i>=5 || loc[1][i].is_none())))
        };
        if missing {
            let pkg=format!("{name}.u");
            let path=if pl && other.join(&pkg).is_file(){other.join(pkg)}else{base.join(pkg)};
            defaults(&path,first,end,&mut def);
        }
    }
    let mut out=vec![0u8;16*LABEL+4*ROW];
    for j in 0..16 {
        let v=loc[0][j].as_deref().or(def[0][j].as_deref()).unwrap_or_default();
        put(&mut out[j*LABEL..][..LABEL],v.trim());
    }
    for j in 1..5 {
        let field=|i:usize|loc[j][i].as_deref()
            .or_else(|| if i==0 || i>=5 {def[j][i].as_deref()}else{None})
            .or(loc[1][i].as_deref()).or(def[j][i].as_deref()).or(def[1][i].as_deref()).unwrap_or_default();
        let dst=&mut out[16*LABEL+(j-1)*ROW..][..ROW];
        for i in 0..3 {put(&mut dst[i*LABEL..][..LABEL],field(i).trim());}
        let mut body=String::new();
        for k in 3..10 {
            let line=field(k).trim_matches(' ');
            if line.is_empty(){continue}
            if !body.is_empty() && !body.ends_with('\n') && !line.starts_with('\n') && !line.starts_with([',','.','!','?',':']){
                body.push(' ');
            }
            body.push_str(line);
        }
        put(&mut dst[3*LABEL..],body.trim());
    }
    Ok(out)
}

