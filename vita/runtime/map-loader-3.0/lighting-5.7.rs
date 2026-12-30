// Read inherited and per-instance properties together. Units match the map.
fn map_lighting57(l:&Loader,id:PackageId,level:&str,model:&p2_assets::Model){
    let src=source(l,id);
    let mut objects=Objects::new(l);
    let mut lamps:Vec<[f32;7]>=Vec::new();
    let mut sky=None;
    for (i,e) in src.package.exports.iter().enumerate(){
        let name=p2_script::class_name(src.package,e);
        if !matches!(name,"Light"|"Spotlight"|"SkyZoneInfo"|"Sunlight"){continue}
        let Ok(props)=objects.read(src,i)else{continue};
        if name=="SkyZoneInfo"{
            sky.get_or_insert(props.rotator("Rotation")[1]);
            continue
        }
        if name=="Sunlight"||props.bool("bSpecialLit")||props.bool("bDeleteMe")||props.byte("LightType")==0{continue}
        let xyz=props.vector("Location");
        let intensity=props.float("LightBrightness").max(props.byte("LightBrightness")as f32);
        let radius=props.float("LightRadius").max(props.byte("LightRadius")as f32)*25.;
        if intensity<=0.||radius<=0.||!intensity.is_finite()||!radius.is_finite()||!xyz.iter().all(|x|x.is_finite()){continue}
        let h=props.byte("LightHue")as f32*6./256.;
        let s=1.-props.byte("LightSaturation")as f32/255.;
        let rgb=[0.,4.,2.].map(|phase| {
            let v=(h+phase)%6.;
            (1.-s*v.min(4.-v).clamp(0.,1.))*(intensity/255.).min(1.)
        });
        if lamps.len()<1024{lamps.push([xyz[0],xyz[1],xyz[2],radius,rgb[0],rgb[1],rgb[2]])}
    }
    record514(&lamps,sky);
    let usable=model.light_map_textures.iter().filter(|x|x.width>0&&x.width<=4096&&x.height>0&&x.height<=4096&&!x.data[0].is_empty()).count();
    report_line!("LIGHT57 map={level} lights={} sky={sky:?} baked={usable}/{} surfaces={}",lamps.len(),model.light_map_textures.len(),model.light_maps.len());
    #[cfg(target_os="vita")]
    unsafe{
        unsafe extern "C"{fn map_lights57(data:*const f32,count:u32,sky:i32,yaw:i32);}
        map_lights57(lamps.as_ptr().cast(),lamps.len()as u32,i32::from(sky.is_some()),sky.unwrap_or(0));
    }
}
