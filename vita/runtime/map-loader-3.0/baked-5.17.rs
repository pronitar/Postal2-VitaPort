// Static BSP only. Fetch the exact DXT1 blocks touched by this face instead
// of retaining up to 8 MB of expanded atlases during geometry compilation.
fn bake517(model:&p2_assets::Model,poly:&p2_assets::ModelPolygon,ix:[usize;3],linear75:&mut Option<f32>)->Option<u32>{
    if poly.poly_flags & poly_flags::UNLIT!=0{return None}
    let node=model.nodes.get(poly.node)?;
    if node.section.and_then(|s|model.sections.get(s)).is_some_and(|s|s.poly_flags & poly_flags::UNLIT!=0){return None}
    let lm=model.light_maps.get(node.light_map?)?;
    let atlas=model.light_map_textures.get(usize::try_from(lm.texture).ok()?)?;
    if atlas.format!=3 || !(1..=4096).contains(&atlas.width) || !(1..=4096).contains(&atlas.height){return None}
    let bounds=[atlas.width,atlas.height];
    for k in 0..2{
        if lm.offset[k]<0 || lm.size[k]<=0 || lm.offset[k].checked_add(lm.size[k])?>bounds[k]{return None}
    }
    let coords=ix.map(|i|lm.lumel(poly.positions[i],1.));
    if !coords.iter().flatten().all(|v|v.is_finite()){return None}
    let center:[f32;2]=std::array::from_fn(|k|(coords[0][k]+coords[1][k]+coords[2][k])/3.);
    let mut total=[0u32;3];
    let mut last77=None;
    for p in [center,coords[0],coords[1],coords[2]]{
        let [x,y]=[0,1].map(|k|(lm.offset[k]+(((p[k]+center[k])*0.5).floor() as i32).clamp(0,lm.size[k]-1)) as usize);
        let pos=((y/4)*(atlas.width as usize).div_ceil(4)+x/4)*8;
        if !matches!(last77,Some((offset,_)) if offset==pos){
            last77=Some((pos,p2_assets::baked_block517(atlas.data[0].get(pos..pos+8)?,true)));
        }
        let block=&last77.as_ref()?.1;
        let c=block[4*(y%4)+x%4];
        for k in 0..3{total[k]+=c[k] as u32;}
    }
    // Approximate overbright display response in the Vita fixed tint pass.
    // Quantization allows adjacent faces with similar illumination to merge.
    // A single colour multiplies a complete triangle on Vita. Limit the
    // chroma of the *illumination*, preserving the underlying diffuse colour.
    let lum=(total[0]*54+total[1]*183+total[2]*19+128)>>8;
    *linear75=Some((lum as f32/510.).clamp(0.,1.));
    for c in &mut total{*c=(*c*3+lum+2)/4;}
    let [red,green,blue]=total;
    if red.max(green).max(blue)-red.min(green).min(blue)<=4 {
        total=[(red+green+blue+1)/3;3];
    }
    let mut packed=0x8000;
    for k in 0..3 {
        let v=((total[k] as f32/510.).clamp(0.,1.).sqrt()*7.).round() as u32;
        packed|=v.max(1)<<(3*k);
    }
    Some(packed<<16)
}
fn limit_groups517(tris:&mut Faces56,solid:usize){
    // Respect the original static batch cap even on very large expansions.
    if tris.groups56()<=15700{return}
    for mask in [0x81b6_ffffu32,0x8124_ffff,0xffff]{
        for i in 0..tris.len(){
            let v=&mut tris.at(i).material;
            if *v&0x8000_0000!=0{*v&=mask;}
        }
        if tris.groups56()<=15700{break}
    }
}
