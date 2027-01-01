// Decode secondary materials in the level's package namespace. Re-enter through
// loaded_export for every link. A material that loops or is absent stays unresolved.
struct Surface57 { pix:Vec<[u8;4]>, w:u32, h:u32, env:bool, alpha:bool }
fn cube57(faces:&[Vec<[u8;4]>],edge:usize)->Vec<[u8;4]>{
    let mut dst=Vec::with_capacity(edge*edge);
    for y in 0..edge {
        let v=((y as f32+0.5)/edge as f32-0.5)*std::f32::consts::PI;
        let (z,r)=v.sin_cos();
        for x in 0..edge{
            let u=((x as f32+0.5)/edge as f32-0.5)*std::f32::consts::TAU;
            let (sy,cx)=u.sin_cos();
            let (a,b)=(cx*r,sy*r);
            let (i,s,t,d)=if a.abs()>=b.abs().max(z.abs()){
                if a>0.{(0,-b,-z,a)}else{(1,b,-z,-a)}
            }else if b.abs()>z.abs(){
                if b>0.{(2,a,-z,b)}else{(3,-a,-z,-b)}
            }else if z>0.{(4,a,b,z)}else{(5,a,-b,-z)};
            let at=|q:f32|(((q/d*0.5+0.5)*edge as f32) as usize).min(edge-1);
            dst.push(faces[i][at(t)*edge+at(s)]);
        }
    }
    dst
}
fn evaluate57(l:&Loader,owner:PackageId,reference:i32,depth:u8)->Option<Surface57>{
    let mut remaining=64;
    evaluate_nodes016(l,owner,reference,depth,&mut remaining)
}
fn evaluate_nodes016(l:&Loader,owner:PackageId,reference:i32,depth:u8,remaining:&mut usize)->Option<Surface57>{
    if depth>10||reference==0||*remaining==0{return None}
    *remaining-=1;
    let (id,index)=l.loaded_export(owner,reference)?;
    let obj=source(l,id);
    let p=obj.package;
    let e=&p.exports[index];
    let kind=p2_script::class_name(p,e);
    let mut sub=|r|evaluate_nodes016(l,id,r,depth+1,remaining);
    let mut objects=Objects::new(l);
    if kind.eq_ignore_ascii_case("Combiner"){
        let c=read_combiner(&mut objects,obj,index).ok()?;
        let mut a=sub(c.material1)?;
        let b=sub(c.material2)?;
        let other_mask;
        let mask = match c.mask {
            0 => None,
            r if r == c.material1 || r == c.material2 => None,
            r => {
                other_mask = sub(r)?;
                Some(&other_mask.pix)
            }
        };
        let mask_a = c.mask != 0 && c.mask == c.material1;
        let mask_b = c.mask != 0 && c.mask == c.material2;
        for (i, dst) in a.pix.iter_mut().enumerate() {
            let other = b.pix[i];
            let mask_texel = if mask_a { Some(*dst) } else if mask_b { Some(other) } else { mask.map(|m| m[i]) };
            *dst = c.ops.texel(*dst, other, mask_texel);
        }
        a.alpha=a.pix.iter().any(|d|d[3]!=255)&&a.pix.iter().any(|d|d[3]>0);
        a.env|=b.env;
        return Some(a)
    }
    if kind.eq_ignore_ascii_case("FinalBlend"){
        let o=objects.read(obj,index).ok()?;
        let mut a=sub(o.object_in("Material",p)?)?;
        a.alpha|=o.bool("AlphaTest") || o.byte("FrameBufferBlending")==1;
        return Some(a)
    }
    if kind.eq_ignore_ascii_case("Shader"){
        let o=objects.read(obj,index).ok()?;
        let r=|k:&str|o.object_in(k,p).unwrap_or(0);
        let mut a=sub(r("Diffuse")).or_else(||sub(r("SelfIllumination")))?;
        if let Some(op)=sub(r("Opacity")){
            for (dst,m) in a.pix.iter_mut().zip(op.pix){dst[3]=m[3];}
            a.alpha=true;
        }
        return Some(a)
    }
    match kind.to_ascii_lowercase().as_str() {
        "texpanner" | "texrotator" | "texoscillator" | "texscaler" | "texcoordsource" |
        "texmodifier" | "texmatrix" | "modifier" | "mattypemodifier" => {
            let o = objects.read(obj, index).ok()?;
            return sub(o.object_in("Material", p)?);
        }
        "colormodifier" => {
            let o = objects.read(obj, index).ok()?;
            let color = o.color("Color");
            let mut input = sub(o.object_in("Material", p)?)?;
            for px in &mut input.pix {
                for (component, tint) in px.iter_mut().zip(color) {
                    *component = ((u16::from(*component) * u16::from(tint) + 127) / 255) as u8;
                }
            }
            input.alpha |= o.bool("AlphaBlend");
            return Some(input);
        }
        _ => {}
    }
    let mut state=RenderState::default();
    match base_texture(&mut objects,obj,index as i32+1,&mut state).ok()?{
        BaseTexture::Color=>Some(Surface57{pix:vec![state.color?;128*128],w:128,h:128,env:false,alpha:false}),
        BaseTexture::Import(r)=>sub(r),
        BaseTexture::Texture(r)=>{
            let (w,h,pix)=super::ui500::pixels(l,id,usize::try_from(r-1).ok()?).ok()?;
            Some(Surface57{pix:sample54(&pix,w as usize,h as usize,128),w,h,env:false,alpha:matches!(state.blending,Some(Blending::Masked|Blending::Alpha))})
        }
        BaseTexture::Cubemap(r)=>{
            let j=usize::try_from(r-1).ok()?;
            let dirs=l.package(id).with_export30(j,|p,b,e|{
                let mut table=p.clone();table.exports[j]=e.clone();
                read_cubemap_faces(&mut Objects::new(l),Source{package:&table,data:b},j)
            })?;
            let mut sides=Vec::with_capacity(6);
            for r in dirs {sides.push(sub(r)?.pix);}
            Some(Surface57{pix:cube57(&sides,128),w:128,h:128,env:true,alpha:false})
        }
        BaseTexture::None=>None
    }
}
// The supported one-input combiner adds no second alpha. Resolve its
// original texture and UV motion without flattening its ColorModifier.
struct PannedAlpha020 {
    image: (PackageId, usize),
    alpha: Vec<u8>,
    color: [u8; 4],
    speed: [f32; 2],
}

fn panned_alpha020(l: &Loader, owner: PackageId, reference: i32) -> Option<PannedAlpha020> {
    let node = |owner, reference, kind: &str| {
        let (id, index) = l.loaded_export(owner, reference)?;
        let src = source(l, id);
        p2_script::class_name(src.package, &src.package.exports[index])
            .eq_ignore_ascii_case(kind).then_some((id, index, src))
    };
    let (id, index, tint_src) = node(owner, reference, "ColorModifier")?;
    let mut objects = Objects::new(l);
    let tint = objects.read(tint_src, index).ok()?;
    let color = tint.color("Color");
    let (id, index, shader_src) = node(id, tint.object_in("Material", tint_src.package)?, "Shader")?;
    let shader = objects.read(shader_src, index).ok()?;
    let diffuse = shader.object_in("Diffuse", shader_src.package)?;
    if shader.byte("OutputBlending") != 0 || shader.object_in("Opacity", shader_src.package) != Some(diffuse)
        || ["SelfIllumination", "Specular", "Detail"].into_iter()
            .any(|property| shader.object_in(property, shader_src.package).unwrap_or(0) != 0) {
        return None;
    }
    let (id, index, combiner_src) = node(id, diffuse, "Combiner")?;
    let c = read_combiner(&mut objects, combiner_src, index).ok()?;
    if c.material2 != 0 || c.mask != 0 || c.ops.color != ColorOperation::Material1
        || c.ops.alpha != AlphaOperation::Add || c.ops.invert_mask || c.ops.modulate != 1 {
        return None;
    }
    let (id, index, pan_src) = node(id, c.material1, "TexPanner")?;
    let pan = objects.read(pan_src, index).ok()?;
    let (texture, export, _) = node(id, pan.object_in("Material", pan_src.package)?, "Texture")?;
    let mut state = RenderState::default();
    base_texture(&mut objects, pan_src, index as i32 + 1, &mut state).ok()?;
    let [UvModifier::Panner { direction, rate }] = state.uv.as_slice() else { return None };
    let speed = direction.map(|d| d * *rate);
    if state.uv_stream.is_some_and(|stream| stream != 0) || speed == [0., 0.]
        || speed.iter().any(|v| !v.is_finite() || v.abs() > 1024.) {
        return None;
    }
    let (w, h, rgba) = super::ui500::pixels(l, texture, export).ok()?;
    if (w, h) != (128, 128) || rgba.len() != 128 * 128
        || rgba.iter().any(|p| p[..3] != [255; 3])
        || !rgba.iter().any(|p| p[3] > 0) || !rgba.iter().any(|p| p[3] < 255) {
        return None;
    }
    let alpha = rgba.into_iter().map(|p| p[3]).collect();
    Some(PannedAlpha020 { image: (texture, export), alpha, color, speed })
}

impl Atlas{
    fn special57(&mut self,l:&Loader,id:PackageId,r:i32)->Option<Material>{
        self.install_surface57(l, id, r, None)
    }
    fn install_surface57(&mut self,l:&Loader,id:PackageId,r:i32,alpha:Option<bool>)->Option<Material>{
        if !self.scene54 || r==0 || self.pixels.len()>=MAX_TEXTURES{return None}
        let (o,i)=l.loaded_export(id,r)?;
        if let Some(&m)=self.unique.get(&(o,i as i32+1,false)){return Some(m)}
        let mut s=evaluate57(l,id,r,0)?;
        // Combiner output alpha is separate from the render state. An opaque
        // BSP surface must keep its RGB even if its alpha operation is zero.
        if let Some(use_alpha)=alpha{s.alpha=use_alpha;}
        if alpha==Some(false) && !s.env && self.flow016.len()<4
            && let Some(data)=flow016(l,id,r){
            self.flow016.insert(self.pixels.len(),data);
        }
        let pos=self.pixels.len();
        let mut tile=s.pix.into_flattened();
        if self.compact{if s.alpha{pack_cutout54(&mut tile)}else{pack_tile53d(&mut tile)}}
        self.pixels.push(tile);
        self.surface57.insert(pos,(s.alpha,s.env));
        let m=Material{id:pos as u32,width:s.w as f32,height:s.h as f32};
        self.unique.insert((o,i as i32+1,false),m);
        report_line!("SURFACE57 {}.{} alpha={} reflection={}",l.package(o).name,l.package(o).package.object_name(i as i32+1).unwrap_or("?"),s.alpha,s.env);
        Some(m)
    }
}


// Separate opacity must replace the diffuse alpha BEFORE filtering. E.g.
// STV-3.window-house has colour under zero DXT3 alpha on the whole pane.
// Restrict the fast path to reflective shaders with matching texture grids.
// Keep the original fallback for other materials and incomplete packages.
fn pane84b(l:&Loader, owner:PackageId, reference:i32)->Option<Surface57>{
    let (id,index)=l.loaded_export(owner,reference)?;
    let src=source(l,id);
    let p=src.package;
    if !p2_script::class_name(p,&p.exports[index]).eq_ignore_ascii_case("Shader"){return None}
    let mut objects=Objects::new(l);
    let obj=objects.read(src,index).ok()?;
    let link=|name:&str|obj.object_in(name,p).filter(|r|*r!=0);
    let spec=link("Specular")?;
    let filter=link("SpecularityMask")?;
    let diffuse=link("Diffuse")?;
    let opacity=link("Opacity")?;
    if opacity==diffuse || filter==diffuse {return None}
    let read=|r:i32|{
        let (pid,i)=l.loaded_export(id,r)?;
        let pkg=&l.package(pid).package;
        if !p2_script::class_name(pkg,&pkg.exports[i]).eq_ignore_ascii_case("Texture"){return None}
        super::ui500::pixels(l,pid,i).ok()
    };
    let (w,h,mut rgb)=read(diffuse)?;
    let (mw,mh,mask)=read(opacity)?;
    if (w,h)!=(mw,mh) || rgb.len()!=mask.len(){return None}
    for (d,m) in rgb.iter_mut().zip(mask){d[3]=m[3];}
    let mut pix=sample54(&rgb,w as usize,h as usize,128);
    drop(rgb);
    // W22 has no reflection vector. Bake the package's sampled environment
    // and specularity mask into the tile once. Leave the opaque frame alone.
    if let Some(env)=evaluate57(l,id,spec,1).filter(|s|s.env)
        && let Some(scale)=evaluate57(l,id,filter,1){
        for ((d,e),s) in pix.iter_mut().zip(env.pix).zip(scale.pix){
            if d[3]==255 {continue}
            for k in 0..3{
                d[k]=d[k].saturating_add(((e[k] as u16*s[3] as u16+127)/255) as u8);
            }
        }
    }
    Some(Surface57{pix,w,h,env:false,alpha:true})
}

pub(super) fn dynamic69(l:&Loader,o:PackageId,r:i32)->Option<(Vec<[u8;4]>,bool)>{
    let s=pane84b(l,o,r).or_else(||evaluate57(l,o,r,0))?;
    if s.pix.len()!=128*128{return None}
    let pix=sample54(&s.pix,128,128,64);
    let alpha=s.alpha&&pix.iter().any(|c|c[3]!=255)&&pix.iter().any(|c|c[3]>0);
    Some((pix,alpha))
}
