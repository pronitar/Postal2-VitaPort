fn icons57(root:&Path)->Result500<Vec<u8>>{
 use std::fs;
 let mut loader=loader(root)?;
 let mut ids=Vec::new();
 for name in ["HUDPack","AW_Textures","EDHud","AW7EDTex","AW7Tex","xPatchTex","P2R_Tex_D","Mp_Misc","ReopeningJune2016TEX","PLHud","MrD_PL_Tex","PL_PlaceholderTex","RevolverTex","HammerTex"] {
    if let Ok(id)=loader.load(name){ids.push((name,id))}
 }
 let mut sprites=Vec::new();
 for (name,id) in ids{
  let src=source(&loader,id);

  for (i,e) in src.package.exports.iter().enumerate(){
    if p2_script::class_name(src.package,e)!="Texture"{continue}
    let key=src.package.object_name(i as i32+1).unwrap_or_default().to_ascii_lowercase();
    let wanted=if name=="HUDPack"{key=="rocket_cam_icon"}else{key.contains("icon")||key.starts_with("hud_")||key.ends_with("hud")&&key!="chud"};
    if !wanted||key.len()>=48||sprites.iter().any(|(s,_,_,_):&(String,u32,u32,Vec<[u8;4]>)|*s==key){continue}
    let Ok((w,h,pix))=pixels(&loader,id,i)else{continue};
    sprites.push((key,w,h,pix));
  }
 }


 // Take the glyphs from the current install, including any installed localization.
 let fid=loader.load("P2Fonts")?;
 let src=source(&loader,fid);
 for size in [19,24] {
    let fontname=format!("Fancy{size}");
    let exp=src.package.exports.iter().position(|e|src.package.name(e.object_name).eq_ignore_ascii_case(&fontname)
        &&p2_script::class_name(src.package,e)=="Font").ok_or_else(||format!("missing font {fontname}"))?;
    let font=loader.package(fid).with_export30(exp,read_font).ok_or("font metadata")?;
    let mut pages=std::collections::HashMap::new();
    for letter in "%/".chars(){
        let g=font.glyph(letter).ok_or_else(||format!("missing {letter} in {fontname}"))?;
        if !pages.contains_key(&g.texture){
            let t_ref=*font.textures.get(g.texture as usize).ok_or("missing glyph page")?;
            let (pid,j)=loader.loaded_export(fid,t_ref).ok_or("font page not available")?;
            let pix=pixels(&loader,pid,j)?;
            pages.insert(g.texture,pix);
        }
        let (w,h,pix)=&pages[&g.texture];
        let (u,v,gw,gh)=(g.start_u as u32,g.start_v as u32,g.u_size as u32,g.v_size as u32);
        if u>=*w || v>=*h || gw>*w-u || gh>*h-v || gw>48 || gh>48 {return Err("bad glyph bounds".into())}
        let mut tile=Vec::new();
        for row in v..v+gh{let k=(row*w+u) as usize;tile.extend_from_slice(&pix[k..k+gw as usize]);}
        sprites.push((format!("f{size}_{}",letter as u32),gw,gh,tile));
    }
 }
 let mut index=Vec::new();
 let mut atlas=vec![[0u8;4];1024*512];
 sprites.sort_by_key(|(_,w,h,_)|std::cmp::Reverse((*h,*w)));
 let (mut x,mut y,mut line)=(0u32,0u32,0u32);
 for (key,w,h,pix) in sprites{
    let mut name=[0u8;48];name[..key.len()].copy_from_slice(key.as_bytes());

    let (a,b)=(w.min(80),h.min(56));
    if x+a>1024{x=0;y+=line;line=0} if y+b>512{return Err("HUD atlas overflow".into())}
    line=line.max(b);
    for v in 0..b{for u in 0..a{
       let mut rgba=[0u32;4];let mut n=0;
       for ry in v*h/b..(v+1)*h/b{for rx in u*w/a..(u+1)*w/a{
          let p=pix[(ry*w+rx) as usize];let alpha=u32::from(p[3]);
          for i in 0..3{rgba[i]+=u32::from(p[i])*alpha;}
          rgba[3]+=alpha;n+=1;
       }}
       let alpha=rgba[3].max(1);for c in &mut rgba[..3]{*c/=alpha}
       rgba[3]/=n;
       atlas[((v+y)*1024+u+x) as usize]=rgba.map(|v|v as u8);
    }}
    index.push((name,[x,y,a,b,w,h]));x+=a;
 }
 let mut msgs=std::collections::BTreeMap::new();

 for dir in ["System","Paradise Lost/System"] {
    let Ok(files)=fs::read_dir(root.join(dir)) else{continue};
    let mut files=files.flatten().map(|f|f.path()).collect::<Vec<_>>();files.sort();
    for file in files {
        if !file.extension().is_some_and(|s|s.eq_ignore_ascii_case("int")||s.eq_ignore_ascii_case("rut")){continue}
        if fs::metadata(&file).map_or(true,|m|m.len()>4*1024*1024){continue}
        let Ok(bytes)=fs::read(file)else{continue};
        let text=if bytes.starts_with(&[254,255]){
            String::from_utf16_lossy(&bytes[2..].chunks_exact(2).map(|p|u16::from_be_bytes([p[0],p[1]])).collect::<Vec<_>>())
        }else if bytes.starts_with(&[255,254]){
            String::from_utf16_lossy(&bytes[2..].chunks_exact(2).map(|p|u16::from_le_bytes([p[0],p[1]])).collect::<Vec<_>>())
        }else if let Ok(utf8)=std::str::from_utf8(&bytes){utf8.to_owned()}else{
            bytes.iter().map(|&b|match b{0xc0..=0xff=>char::from_u32(b as u32+0x350).unwrap(),0xa8=>'Ё',0xb8=>'ё',_=>char::from(b)}).collect()
        };
        let mut class="";
        for l in text.lines().map(str::trim){
            if let Some(name)=l.strip_prefix('[').and_then(|n|n.strip_suffix(']')){class=name;continue}
            let Some((key,value))=l.split_once('=') else{continue};
            if key.trim().eq_ignore_ascii_case("FireModeStrings"){
                for (i,s) in value.trim().trim_matches(['(',')']).split(',').enumerate(){
                    let name=format!("{class}.mode{i}").to_lowercase();
                    let text=s.trim().trim_matches('"');
                    if name.len()<48 && text.len()<96 && text.chars().any(|c|('А'..='я').contains(&c)){
                        msgs.insert(name,text.to_owned());
                    }
                }
            }
            let suffix=match key.trim().to_ascii_lowercase().as_str(){
               "toomuchammohint"=>".full","toomanyofthesehint"=>".owned",
               "pickupmessage"=>"","dropweaponhint1"=>".1","dropweaponhint2"=>".2","standstillhint"=>".3",
               "hint1" if class.to_ascii_lowercase().ends_with("inv")=>".offer",_=>continue};
            if !value.chars().any(|c|('А'..='я').contains(&c)){continue}
            let name=format!("{class}{suffix}").to_lowercase();
            if name.len()<48 && value.len()<256 {msgs.insert(name,value.trim_matches('"').to_owned());}
        }
    }
 }
 if index.len()>128||msgs.len()>512{return Err("hud42 index overflow".into())}
 let mut out=Vec::with_capacity(16+index.len()*60+msgs.len()*304+2097152);
 out.write_all(b"P2HUD420")?;
 for n in [index.len(),msgs.len()]{out.write_all(&(n as u32).to_le_bytes())?}
 report_line!("HUD57 sprites={} localized={} used={}",index.len(),msgs.len(),y+line);
 for (name,coords) in index{out.write_all(&name)?;for x in coords{out.write_all(&(x as u16).to_le_bytes())?}}
 for (key,value) in msgs{let mut buf=[0u8;304];buf[..key.len()].copy_from_slice(key.as_bytes());buf[48..48+value.len()].copy_from_slice(value.as_bytes());out.write_all(&buf)?}
 out.write_all(atlas.as_flattened())?;
 Ok(out)
}

