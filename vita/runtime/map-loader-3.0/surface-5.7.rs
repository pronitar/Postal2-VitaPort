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
    if depth>10||reference==0{return None}
    let (id,index)=l.loaded_export(owner,reference)?;
    let obj=source(l,id);
    let p=obj.package;
    let e=&p.exports[index];
    let kind=p2_script::class_name(p,e);
    let sub=|r|evaluate57(l,id,r,depth+1);
    let mut objects=Objects::new(l);
    if kind.eq_ignore_ascii_case("Combiner"){
        let c=read_combiner(&mut objects,obj,index).ok()?;
        let mut a=sub(c.material1)?;
        let b=sub(c.material2)?;
        let mask=if c.mask==0{None}else{Some(sub(c.mask)?)};
        for (i,d) in a.pix.iter_mut().enumerate(){ *d=c.ops.texel(*d,b.pix[i],mask.as_ref().map(|m|m.pix[i])); }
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
impl Atlas{
    fn special57(&mut self,l:&Loader,id:PackageId,r:i32)->Option<Material>{
        if !self.scene54||r==0{return None}
        let (o,i)=l.loaded_export(id,r)?;
        if let Some(&m)=self.unique.get(&(o,i as i32+1)){return Some(m)}
        let s=evaluate57(l,id,r,0)?;
        let pos=self.pixels.len();
        let mut tile=s.pix.into_flattened();
        if self.compact{if s.alpha{pack_cutout54(&mut tile)}else{pack_tile53d(&mut tile)}}
        self.pixels.push(tile);
        self.surface57.insert(pos,(s.alpha,s.env));
        let m=Material{id:pos as u32,width:s.w as f32,height:s.h as f32};
        self.unique.insert((o,i as i32+1),m);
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
