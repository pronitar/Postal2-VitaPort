// Bit 16 in a texture's length prefix selects A4R4G4B4. Bits 17..18
// distinguish ordinary cutouts from vegetation for the existing C sorter.
// PVS geometry, byte counts and the opaque RGB565 path are unchanged.
fn kind54(name:&str)->u32 {
    match name.to_ascii_lowercase().as_str(){
        "leaves3"=>5,
        "leaves666"|"pine_timb"|"palm_branch_new"|"palmfranz_timb"|"bush_manicured_new"|
        "bush_timb"|"bush-chunk-a"|"shrub"|"shrub_branches"|"vines-alpha"=>3,
        _=>1
    }
}
// Average visible colors, not the black filler under transparent pixels.
// Keep fractional coverage at lower resolutions, including thin branches.
fn sample54(src:&[[u8;4]],w:usize,h:usize,edge:usize)->Vec<[u8;4]>{
    let mut result=Vec::with_capacity(edge*edge);
    for y in 0..edge{
        let y0=y*h/edge;
        for x in 0..edge{
            let x0=x*w/edge;
            let mut sum=[0u64;3];
            let mut alpha=0u64;
            let mut n=0u64;
            for j in y0..((y+1)*h/edge).max(y0+1){
                for i in x0..((x+1)*w/edge).max(x0+1){
                    let p=src[j*w+i];
                    let a=p[3] as u64;
                    for k in 0..3{sum[k]+=p[k] as u64*a}
                    alpha+=a;n+=1;
                }
            }
            let [r,g,b]=sum.map(|c|((c+alpha/2)/alpha.max(1)) as u8);
            result.push([r,g,b,((alpha+n/2)/n) as u8]);
        }
    }
    result
}
fn write4444_54(src:&[[u8;4]],edge:usize,out:&mut Vec<u8>){
    // Fill RGB of fully transparent edge pixels from their visible neighbours
    // without changing coverage. This prevents a halo under linear filtering.
    for (i,&p) in src.iter().enumerate(){
        let mut color=p;
        if p[3]<9{
            let (x,y)=(i%edge,i/edge);
            let mut best=8;
            for v in [edge-1,0,1]{
                for u in [edge-1,0,1]{
                    let q=src[(y+v)%edge*edge+(x+u)%edge];
                    if q[3]>best{color=q;best=q[3];}
                }
            }
        }
        let c=|v:u8| (v as u16+8)/17;
        let word=(c(p[3])<<12)|(c(color[0])<<8)|(c(color[1])<<4)|c(color[2]);
        out.extend_from_slice(&word.to_le_bytes());
    }
}
fn pack_cutout54(tile:&mut Vec<u8>){
    if tile.len()!=TEXTURE_BYTES{return}
    let flat=tile.as_chunks::<4>().0;
    let mut packed=Vec::with_capacity(40960);
    write4444_54(flat,128,&mut packed);
    write4444_54(&sample54(flat,128,128,64),64,&mut packed);
    *tile=packed;
}
