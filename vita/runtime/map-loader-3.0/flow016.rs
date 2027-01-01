// PVS material flag 16 stores the original baked fallback and two RGB565
// layers. Its small, fixed-extent trailer is authenticated by the scene cache.
struct Flow016 { uv: [[f32;8];2], tiles:[Vec<u8>;2] }
fn flow016(l:&Loader,id:PackageId,r:i32)->Option<Flow016> {
    let (own,ix)=l.loaded_export(id,r)?;
    let src=source(l,own);
    if !p2_script::class_name(src.package,src.package.exports.get(ix)?).eq_ignore_ascii_case("Combiner"){return None}
    let mut objects=Objects::new(l);
    let c=read_combiner(&mut objects,src,ix).ok()?;
    if c.ops.color!=ColorOperation::Multiply || c.ops.modulate!=1 || c.mask!=0 {return None}
    let mut uv=[[0f32;8];2];
    let mut data=[Vec::new(),Vec::new()];
    let mut size=None;
    for (i,link) in [c.material1,c.material2].into_iter().enumerate(){
        let (pid,j)=l.loaded_export(own,link)?;
        let mut st=RenderState::default();
        let base=base_texture(&mut objects,source(l,pid),i32::try_from(j+1).ok()?,&mut st).ok()?;
        if !matches!(base,BaseTexture::Texture(_)) || st.combiner.is_some() || st.wet.is_some() || st.opacity.is_some() || st.env_map.is_some() || st.color.is_some() {return None}
        let mut osc=false;
        for modifier in st.uv {
            match modifier{
                UvModifier::Panner{direction,rate}=>{
                    for k in 0..2 {uv[i][k]+=direction[k]*rate;}
                }
                UvModifier::Oscillator{rate,phase,amplitude,kind,..} if !osc=>{
                    for k in 0..2{
                        if kind[k]!=OscillationType::Pan && amplitude[k]!=0.0 {return None}
                        uv[i][k+2]=rate[k];uv[i][k+4]=phase[k];uv[i][k+6]=amplitude[k];
                    }
                    osc=true;
                }
                _=>return None,
            }
        }
        if !uv[i].iter().all(|n|n.is_finite()&&n.abs()<=1024.){return None}
        let a=evaluate57(l,own,link,0)?;
        if a.alpha || a.env || a.pix.len()!=128*128 || (a.w,a.h)!=*size.get_or_insert((a.w,a.h)) {return None}
        let mut tile=a.pix.into_flattened();
        pack_tile53d(&mut tile);
        if tile.len()!=40960 {return None}
        tile.truncate(32768);
        data[i]=tile;
    }
    if !uv.iter().any(|q|q[0]!=0.||q[1]!=0.||q[6]!=0.||q[7]!=0.) {return None}
    Some(Flow016{uv,tiles:data})
}
