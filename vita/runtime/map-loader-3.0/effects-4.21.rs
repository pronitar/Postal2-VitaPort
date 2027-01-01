// Frame-local bridge. Use selected actors only, never walk the level again.
use super::{Camera,Session,actors};
const FIRE_LINE419:u32=1<<20;
const SHOCK_SPARK419:u32=1<<21;
#[repr(C)]
#[derive(Clone,Copy,Default)]
pub struct Source { pub position:[f32;3],pub hit:[f32;3],pub height:f32,pub yaw:f32,pub flags:u32,pub id:u32 }
#[repr(C)]
#[derive(Default)]
pub struct Arc414 {pub count:u32,pub p:[[f32;3];10]}
#[repr(C)]
#[derive(Default)]
pub struct Swirl416 { pub x:f32,pub y:f32,pub scale:f32,pub rgba:u32 }
#[repr(C)]
#[derive(Default)]
pub struct Frame {
    pub zoom:f32,pub roll:f32,pub aspect:f32,pub fade:f32,pub fog:[f32;3],
    pub hide:u32,pub injury:u32,pub nip:f32,pub hot:u32,pub count:u32,
    pub ceiling:f32,pub sources:[Source;32],
    pub titles:[[f32;4];4],pub tints:[u32;4],pub intro_logo:u32,pub scope414:u32,pub scope_alpha414:u32,pub arcs:[Arc414;4],pub swirl416:[Swirl416;3],pub zone_start75:f32,pub zone_end75:f32,pub zone_rgb75:u32
}
const _:()=assert!(std::mem::size_of::<Frame>()==1980);
impl Frame {
    #[cfg(target_os="vita")]
    pub fn send(&self) {
        unsafe extern "C" {fn scene_effects30(state:*const Frame);}
        unsafe{scene_effects30(self)};
    }
}
pub(super) fn kind41(name:&str)->Option<u32> {
    // Cached once per class by ActorScanner. Never classify entire Projectile or Emitter families.
    Some(match name.to_ascii_lowercase().as_str(){
        "headtrail"=>32, "headstartblast"=>33,
        "garyheadfire"|"greengaryheadfire"=>25,
        "anthcloud"|"anthball"|"anthpuff"=>31,
        "firematch"|"firematchfps"=>10,
        "gaspuddle"|"fuelpuddle"|"napalmpuddle"=>11,
        "urinepuddle"|"urinepuddlenobubbles"=>12,
        "pukepuddle"=>13,
        "gasrippleemitter"=>27,"urinerippleemitter"=>28,"pukerippleemitter"=>29,
        "bloodpuddle"|"zdissolvepuddle"=>14,
        "gaspourfeeder"|"napalmpourfeeder"=>15,
        "urinepourfeeder"|"urinepourfeedermp"|"bloodyurinepourfeeder"|"gonorrheapourfeeder"=>16,
        "pukepourfeeder"|"pukepourfeederdeathcrawl"=>17,
        "firepuddleburst"=>24,
        "firepuddle"|"firepuddlemolotov"|"firenapalmpuddle"=>18,
        "dynamiteexplosion"|"grenadeexplosion"|"grenadeheadexplosion"|"rocketexplosion"|"miniexplosion"|"p2explosion"|
        "napalmexplosion"|"molotovexplosion"|"mrdknadeexplosion"|"mrdtnadeexplosion"|"fireexplosion"=>19,
        "sizeablewoof"=>19,
        "firesizeableemitter"=>30,
        "trailingfireemitter"=>24,
        "firestreak"|"napalmtrail"|"flameprojectilefire"=>25,
        "shockersparks"|"shockerlightning"|"shockerpawnlightning"=>26,
        "catexplosion"|"meatexplosion"|"bloodexplosionsplat"=>20,
        "gastrail"|"gasflowtrail"|"gasdriptrail"=>21,
        "urinetrail"|"urineflowtrail"|"urinedriptrail"=>22,
        "puketrail"|"pukeflowtrail"|"pukedriptrail"=>23,
        _=>return None,
    })
}
pub(super) fn collect(s:&mut Session,v:Camera,scan:&actors::ActorScanner,snap:&actors::Snapshot)->Frame {
    let vm=&s.vm;
    let st=&vm.store;
    let pc=s.player;
    let hud=st.object_of(pc,p2_vm::Prop::myHUD).filter(|h|!st.is_deleted(*h));
    let live=|id,key:&str| st.object_of(id,key).filter(|o|!st.is_deleted(*o));
    // FireTorsoEmitter remains linked for five seconds after extinguishing.
    let active_fire=|owner,key:&str|live(owner,key).is_some_and(|fire|{
        let state=st.name(vm.state_name(fire));
        st.float_of(fire,p2_vm::Prop::Health)>0. && !state.eq_ignore_ascii_case("Fading")
            && !state.eq_ignore_ascii_case("WaitAfterFade")
    });
    let cinematic=vm.cinematics();
    let mut fx=Frame::default();
    s.wet62.borrow_mut().frame(s,scan,v.position);
    let fov=st.float_of(pc,"FOVAngle");
    fx.zoom=if (5.0..=155.0).contains(&fov){1.0/(0.5*fov.to_radians()).tan()}else{1.0};
    if let Some(w)=live(s.pawn,"Weapon").filter(|&w| st.is_a(w,"RifleWeapon") && st.flag_of(w,"bZoomed")
        && !st.name(vm.state_name(w)).eq_ignore_ascii_case("Zooming")) {
        fx.scope414=1;
        fx.scope_alpha414=st.float_of(w,"FullScreenAlpha").clamp(0.,255.) as u32;
    }
    fx.roll=if v.roll.is_finite(){v.roll}else{0.};
    fx.aspect=cinematic.unwrap_or(0.);
    fx.hide=(v.external||cinematic.is_some()||st.flag_of(pc,"bCinematicMode")||hud.is_some_and(|h|st.flag_of(h,"bHideHUD"))) as u32;
    #[cfg(target_os="vita")]
    if !scan.weather75.is_empty(){
        unsafe extern "C"{fn atm_move75(i:u32,xyz:*const f32,active:i32);}
        for (i, layer) in scan.weather75.iter().enumerate() {
            let id = layer.actor;
            let mut valid = layer.active(st);
            let pos:[f32;3]=if valid{st.location(id).into()}else{[0.;3]};
            if valid&&st.is_a(id,"WeatherEffect"){
                // Check the ceiling above the viewpoint. Prevent rain under
                // low roofs. Per-drop collision/splashes need a separate pass.
                let mut above=v.position;above[2]+=640.;
                if vm.trace_world(v.position.into(),above.into(),[0.;3].into()).is_some(){valid=false;}
            }
            let active=valid&&pos.iter().all(|x|x.is_finite()&&x.abs()<1e6);
            unsafe{atm_move75(i as u32,pos.as_ptr(),i32::from(active));}
        }
    }
    let overlay=vm.screen_overlay(pc);
    fx.fade=(1.0-overlay.flash_scale).clamp(0.,1.);
    fx.fog=overlay.flash_fog;
    // The UE2 scripts update ZoneInfo at run time, including transitions
    // and scope changes. A local head volume overrides the world only
    // when the eye belongs to the player. Keep FlashFog independent.
    let fog_of = |z| {
        if st.is_deleted(z) || !st.flag_of(z,p2_vm::Prop::bDistanceFog) {return None}
        let start=st.float_of(z,p2_vm::Prop::DistanceFogStart);
        let end=st.float_of(z,p2_vm::Prop::DistanceFogEnd);
        if !start.is_finite() || !end.is_finite() || end<=start || end<=0. {return None}
        let [r,g,b,_]=st.color_of(z,"DistanceFogColor")?;
        let clear=u8::from(st.flag_of(z,"bClearToFogColor")) << 7;
        Some((start,end,u32::from_le_bytes([r,g,b,clear])))
    };
    let volume_fog = (!v.external).then(||live(s.pawn,"HeadVolume")).flatten().and_then(fog_of);
    let zone_fog = || vm.zone_at(v.position.into()).or_else(||vm.level()).and_then(fog_of);
    if let Some((start,end,rgb))=volume_fog.or_else(zone_fog) {
        fx.zone_start75=start;
        fx.zone_end75=end;
        fx.zone_rgb75=rgb;
    }
    // ClothesScreen uses BlackBox64 for both the tile and the background.
    // The retail interaction owns changing the outfit, its sound and timing.
    if let Some(screen)=st.object_of(pc,"CurrentScreen") &&
        Some(screen)==st.object_of(pc,"MyClothesScreen") && st.flag_of(screen,p2_vm::Prop::bIsRunning){
        let state=st.name(vm.state_name(screen));
        let opacity=if state.eq_ignore_ascii_case("FadeOutGame")||state.eq_ignore_ascii_case("FadeInGame"){
            // P2Screen.TickFade interpolates *visibility* between 1 and 255.
            ((255.-st.float_of(screen,"FadeAlpha"))/254.).clamp(0.,1.)
        }else{1.};
        fx.fade=fx.fade.max(opacity);
        fx.hide=1;
    }
    #[cfg(target_os="vita")]
    {
        unsafe extern "C"{fn scene_splats68(ids:u32);}
        let mut ids=0;
        if let Some(h)=hud {
            for (i,p) in st.objects_of(h,"SectionBackground").take(3).enumerate(){
                if let Some(t)=p{
                    let leaf=st.object(t).path.rsplit('.').next().unwrap_or("");
                    let k=if leaf.eq_ignore_ascii_case("b_Star_Shield"){1}
                        else if leaf.eq_ignore_ascii_case("b_Spike_Collar"){2}else{0};
                    ids|=k<<(i*2);
                }
            }
        }
        unsafe{scene_splats68(ids);}
    }
    // CameraTitle is scheduled by the script. Never keep a reference to its
    // material across levels. Only forward an asset the local importer knows.
    for title in &overlay.titles {
        let Some(mat)=title.material else{continue};
        let names=["PL_Product.PL_title","PLHud.TwoEarsCutscene.Title_TwoEars","PLHud.TwoEarsCutscene.Title_BeegDeeck"];
        let path=&st.object(mat).path;
        const INTRO:[&str;10]=["P2Misc.Logos.rws","P2Misc.Logos.presents","P2Misc.Logos.postal2_complete",
            "P2Misc.Logos.staring","P2Misc.Logos.thepostaldude","P2Misc.Logos.Champ","P2Misc.Logos.themarchingband",
            "P2Misc.Logos.Habib","P2Misc.Logos.Krotchy","P2Misc.Logos.garycoleman"];
        let i=if let Some(i)=names.iter().position(|name|path.eq_ignore_ascii_case(name)){i}
              else if let Some(i)=INTRO.iter().position(|name|path.eq_ignore_ascii_case(name)){
                  fx.intro_logo=(i+1) as u32;3
              }else{continue};
        if
           !title.x.is_finite() || !title.y.is_finite() || !(0.0..=4.0).contains(&title.size) ||
           !title.alpha.is_finite() {continue}
        fx.titles[i]=[title.x,title.y,title.size,title.alpha.clamp(0.,1.)];
        fx.tints[i]=u32::from_le_bytes(title.color);
    }
    fx.hot=(!v.external && fx.hide==0 && !st.is_deleted(s.pawn)
        && st.int_of(s.pawn,p2_vm::Prop::Health)>0 && active_fire(s.pawn,"MyBodyFire")) as u32;
    // VM HUD.Tick decays the four directional damage indicators independently.
    // Keep hot for diagnostics, without turning an active flame into synthetic hits.
    let mut red=0u32;
    let health=st.float_of(s.pawn,p2_vm::Prop::Health);
    let maximum=st.float_of(s.pawn,"HealthMax");
    let ratio=if maximum>0. {(1.-health/maximum).clamp(0.,1.)}else{0.};
    let hurt_alpha=st.int_of(pc,"HurtBarAlpha").clamp(0,255);
    if fx.hide==0 && health>0. && !st.is_deleted(s.pawn) && hud.is_some()
        && let Some(p2_vm::Value::Array(times))=st.get(pc,"HurtBarTime") {
        for (i,t) in times.iter().take(4).enumerate(){
            if let p2_vm::Value::Float(n)=t && n.is_finite() && *n>0. {
                red|=((n.min(1.)*hurt_alpha as f32) as u32)<<(i*8);
            }
        }
    }
    #[cfg(target_os="vita")]
    unsafe{
        unsafe extern "C"{fn scene_hurt421(red:u32,ratio:f32);}
        scene_hurt421(red,ratio);
    }
    #[cfg(not(target_os="vita"))]
    if (red!=0 || fx.hot!=0) && std::env::var_os("P2_HURT421").is_some(){
        report_line!("HURT421 hp={health}/{maximum} ratio={ratio} hot={} alpha={hurt_alpha} red={red:08x} times={:?}",fx.hot,st.get(pc,"HurtBarTime"));
    }
    // P2HUD.Tick already advances MoveSwirl and handles StopSwirlOnAlpha.
    // 5100 SwirlTexStruct order: inactive=1, Tex=2, X/Y=3/4, Scale=7, RGBA=11..14.
    if let Some(h)=hud && st.byte_of(h,"CatnipActive")!=0
        && let Some(p2_vm::Value::Array(layers))=st.get(h,"catnipeffects") {
        use p2_vm::Value;
        for (i,item) in layers.iter().take(3).enumerate() {
            let Value::Struct(v)=item else {continue};
            if v.len()<15 || !matches!(v[1],Value::Bool(false)) {continue}
            let Value::Object(Some(tex))=v[2] else {continue};
            let names=["Zo_Smeg.Special_Brushes.zo_gravel","Zo_Smeg.Special_Brushes.zo_wash2_opaque","Engine.WhiteSquareTexture"];
            if !st.object(tex).path.eq_ignore_ascii_case(names[i]) {continue}
            let number=|i:usize| match v[i]{Value::Float(n) if n.is_finite()=>n,_=>0.};
            fx.swirl416[i]=Swirl416{x:number(3),y:number(4),scale:number(7).clamp(0.,4.),
                rgba:u32::from_le_bytes([11,12,13,14].map(|j|number(j) as u8))};
            fx.nip=1.;
        }
    }
    if let Some(h)=hud {
        for (i,key) in ["StartActive","WalkActive","StopActive"].iter().enumerate().rev() {
            if st.flag_of(h,*key)||st.byte_of(h,*key)!=0 {fx.injury=1+i as u32; break;}
        }
    }
    let zero=st.location(s.pawn)*0.;
    let start=st.location(s.pawn);
    let mut end=start;
    end.z+=320.;
    if !v.external && fx.hide==0 {
        if let Some(h)=vm.trace_world(start,end,zero) {
            fx.ceiling=((320.-(h.location.z-start.z))/140.).clamp(0.,1.);
        }
    }
    // Preserve foreground streams, matches and blasts when there are many old pools.
    let mut surface_budget=8;
    let mut arcs=0;
    let mut supplemental=0;
    // Keep the scanner traversal bounded even on maps with many actors. Revisit
    // selected effects only, prioritising live feeds and ignition over old stains.
    for pass in 0..5 {
      for (id,key,kind) in scan.effects41() {
        // The native particle pass already owns the wet sprites. Keep fire
        // in the original ignition pass so it can light the surrounding world.
        if matches!(kind,11|12|21|22|27|28|31){continue}
        if fx.count>=24 || (pass==4 && supplemental>=4) {break}
        if !match kind {
            10|15..=17|19|20=>pass==0,
            18=>pass==1,
            11..=14=>pass==2,
            25..=29=>pass==4,
            _=>pass==3,
        } || st.is_deleted(id){continue}
        let position:[f32;3]=st.location(id).into();
        let reach=if pass==4 {900.}else{1800.};
        if position.iter().zip(v.position).any(|(a,b)|!a.is_finite()||(*a-b).abs()>reach){continue;}
        // bOnFire on a spent fuel link is a propagation marker, not a flame.
        // FireStreak and FirePuddle alone own both damage and their animation.
        if matches!(kind,18|24|25|30) && st.is_a(id,p2_vm::Kind::FireEmitter){
            let state=st.name(vm.state_name(id));
            if st.float_of(id,p2_vm::Prop::Health)<=0. || state.eq_ignore_ascii_case("Fading")
                || state.eq_ignore_ascii_case("WaitAfterFade"){continue}
        }
        let mut src=Source{position,id:key,height:5.,..Default::default()};
        match kind {
            10=>{
                if st.flag_of(id,p2_vm::Prop::bHidden){continue}
                src.flags=8;
                // Matches carry their current world velocity in the shared channel.
                // Keep the VM trajectory, including the floor bounce and rest state.
                src.hit=st.vector(id,p2_vm::Prop::Velocity).into();
            },
            11..=14|18=>{
                if kind==18 {
                    // FirePuddle.Expanding.Tick grows the first emitter after DealDamage.
                    // Location is the script's damage centre. CollisionLocation is a
                    // projected point used for expansion, not a second flame source.
                    let state=st.name(vm.state_name(id));
                    if state.eq_ignore_ascii_case("Fading") || state.eq_ignore_ascii_case("WaitAfterFade"){continue}
                    let col=st.float_of(id,p2_vm::Prop::CollisionRadius);
                    let radius=if state.eq_ignore_ascii_case("Burning") && col.is_finite() && col>1. {
                        // StarterAtEnd has frozen the radius and published 2.5x for gas links.
                        col/2.5
                    } else if let Some(layer)=st.objects_of(id,"Emitters").next().flatten()
                        && !st.is_deleted(layer)
                        && let Some(p2_vm::Value::Float(r))=st.get_path(layer,&["SphereRadiusRange","Max"])
                        && r.is_finite() && r>=0. {
                        if r==0. && state.eq_ignore_ascii_case("Expanding"){continue}
                        r
                    } else {0.};
                    src.height=if radius>0. {radius.min(512.)} else {
                        // Fallback for emitters without a readable sphere.
                        let mag=st.float_of(id,"DamageDistMag");
                        if col>1. && col.is_finite(){(col/2.5).clamp(2.,512.)}
                        else if mag>0. && mag.is_finite(){(mag/3.).clamp(2.,512.)}else{19.}
                    };
                    src.flags=256|16;
                }else{
                    // SetAblaze creates FirePuddle synchronously, then the spent
                    // GasPuddle can linger until its last particle is destroyed.
                    if kind==11 && st.flag_of(id,p2_vm::Prop::bOnFire){continue}
                    src.flags=match kind {11=>16,12=>32,13=>64,_=>128};
                    let radius=st.float_of(id,"UseColRadius");
                    // FluidPuddle starts with a broad query volume (up to 600).
                    // Only UseColRadius represents the growing wet surface.
                    src.height=if radius.is_finite() && radius>0. {
                        radius.clamp(2.,if kind==14{100.}else{512.})
                    }else if kind==14 {st.float_of(id,p2_vm::Prop::CollisionRadius).clamp(3.,100.)}
                    else if kind==13 {35.}else{20.};
                }
                // The hit field for pools (never feeders) carries a floor normal.
                if surface_budget>0 {
                    surface_budget-=1;
                    let mut top=st.location(id);
                    if kind==18 {top=src.position.into();}
                    let mut bottom=top;
                    top.z+=8.;
                    bottom.z-=16.;
                    if let Some(h)=vm.trace_world(top,bottom,zero) {
                        if h.normal.z>=0.55 {
                            src.hit=h.normal.into();
                            // A normal may tilt a fuel pool, never move its scripted centre.
                            src.position[2]=h.location.z;
                        }
                    }
                }
                if st.flag_of(id,p2_vm::Prop::bOnFire){src.flags|=256;}
            },
            21..=23=>{
                // LineEnd is the live trail end. The actor origin is its first point.
                let end=st.vector(id,"LastEndPoint");
                src.hit=end.into();
                let d:f32=src.hit.iter().zip(position).map(|(a,b)|(a-b)*(a-b)).sum();
                if end==zero || !(0.25..=2560000.).contains(&d){continue}
                src.flags=32768|match kind {21=>16,22=>32,_=>64};

                src.height=match kind {21=>23.,22=>10.,_=>9.};
            },
            15..=17=>{
                if st.name(vm.state_name(id)).eq_ignore_ascii_case("Dying"){continue}
                src.flags=match kind {15=>512,16=>1024,_=>2048};
                let start=st.vector(id,"CollisionStart");
                if start!=zero {src.position=start.into();}
                let last=st.vector(id,"LastHitLocation");
                let normal=st.vector(id,"LastHitNormal");
                let contact=last!=zero && normal!=zero;
                let end=if contact {last}else{st.vector(id,"LastHitPos")};
                src.hit=end.into();
                let d2:f32=src.hit.iter().zip(src.position).map(|(a,b)|(a-b)*(a-b)).sum();
                if end==zero || !d2.is_finite() || d2<1. {continue;}
                // The last free-fall sample may be several thousand units below
                // the world. Keep the visible arc instead of dropping the stream.
                if d2>2250000. {
                    if contact {continue}
                    let scale=1500./d2.sqrt();
                    for i in 0..3 {src.hit[i]=src.position[i]+(src.hit[i]-src.position[i])*scale;}
                }
                src.height=2.+normal.z.clamp(-1.,1.);
                src.yaw=normal.y.atan2(normal.x);
                if !contact {src.flags|=65536;}
                // FluidPosFeeder updates a ring of five or eight ballistic samples.
                // Keep the travel history when strafing and stop at the hit segment.
                if arcs<4 {
                    if let Some(p2_vm::Value::Array(rows))=st.get(id,"ArcPos") {
                        let m=rows.len();
                        let j=st.int_of(id,"LastArcIndex") as usize;
                        let k=st.int_of(id,"ArcIndexHit") as usize;
                        if m<=8 && j<m && (!contact || k<m) {
                            let arc=&mut fx.arcs[arcs];
                            arc.p[0]=src.position;
                            let mut n=1;
                            for i in 0..m {
                                let idx=(j+i)%m;
                                let p2_vm::Value::Vector(pt)=rows[idx] else {break};
                                let p:[f32;3]=pt.into();
                                let delta:f32=p.iter().zip(arc.p[n-1]).map(|(a,b)|(a-b)*(a-b)).sum();
                                let left:f32=src.hit.iter().zip(arc.p[n-1]).map(|(a,b)|(a-b)*(a-b)).sum();
                                if pt==zero || !delta.is_finite() || delta>left+1. {break}
                                if delta>0.01 {arc.p[n]=p;n+=1;}
                                if contact && idx==k {break}
                            }
                            arc.p[n]=src.hit;arc.count=(n+1) as u32;
                            arcs+=1;src.flags|=(arcs as u32)<<17;
                        }
                    }
                }
            },
            24=>{
                if st.name(st.object(id).class_name)=="FirePuddleBurst" && st.float_of(id,p2_vm::Prop::LifeSpan)<=0.001 {continue}
                src.flags=256;src.height=65.;
            },
            30=>{
                // The placed actor is a container. Its child emitters, not the
                // class name, decide whether any active fire sprites exist.
                let mut smoke=false;let mut flame=false;
                for child in st.objects_of(id,"Emitters").flatten(){
                    if st.is_deleted(child)||st.flag_of(child,p2_vm::Prop::Disabled){continue}
                    let Some(tex)=st.object_of(child,p2_vm::Prop::Texture) else{continue};
                    let texture=st.name(st.object(tex).name);
                    if texture.eq_ignore_ascii_case("smoke5"){smoke=true}
                    else if texture.get(..4).is_some_and(|s|s.eq_ignore_ascii_case("fire")){flame=true;}
                }
                src.flags=if flame{256}else if smoke{1<<26}else{continue};
                src.height=65.;
            },
            25=>{
                src.flags=FIRE_LINE419;
                src.height=st.float_of(id,p2_vm::Prop::CollisionRadius).clamp(7.,24.);
                // A line emitter can be alive before the VM publishes an endpoint.
                src.hit=position;
                let layer=st.objects_of(id,"Emitters").next().flatten();
                let start=layer.map(|e|st.vector(e,p2_vm::Prop::LineStart)).unwrap_or(zero);
                if start!=zero && (start-st.location(id)).size()<1600.{src.position=start.into();}
                for field in ["LineEnd","LastEndPoint"] {
                    let endpoint=layer.map(|e|st.vector(e,field)).filter(|&p|p!=zero).unwrap_or_else(||st.vector(id,field));
                    let point:[f32;3]=endpoint.into();
                    let distance2:f32=point.iter().zip(position).map(|(a,b)|(a-b)*(a-b)).sum();
                    if endpoint!=zero && (0.25..=2560000.).contains(&distance2) {
                        src.hit=point;
                        break
                    }
                }
            },
            27..=29=>{
                src.flags=1<<(kind-4);
                src.height=st.float_of(id,p2_vm::Prop::CollisionHeight).clamp(1.,100.);
                let mut top=st.location(id);let mut bottom=top;top.z+=8.;bottom.z-=64.;
                if let Some(h)=vm.trace_world(top,bottom,zero){src.hit=h.normal.into();src.position=h.location.into();}
            },
            26=>{
                if st.is_a(id,"ShockerLightning") && live(s.pawn,"Weapon").and_then(|w|live(w,"myLightning"))==Some(id){continue}
                src.flags=SHOCK_SPARK419;
                src.height=st.float_of(id,p2_vm::Prop::CollisionHeight).clamp(1.,100.);
                if st.is_a(id,"ShockerPawnLightning"){src.flags|=1<<22;}
            },

            32|33=>{
                let Some(base)=live(id,"Base") else{continue};
                if kind==32 {
                    if !st.is_a(base,"GaryHeadProjectile") || live(base,"SpitTrail")!=Some(id){continue}
                    src.position=st.location(base).into();
                    src.height=9.;
                    src.flags=1<<27;
                }else{
                    if base!=s.pawn || !st.name(vm.state_name(id)).eq_ignore_ascii_case("burning"){continue}
                    src.flags=1<<28;
                    src.height=50.;
                }
                src.yaw=vm.level().map_or(0.,|lv|st.float_of(lv,p2_vm::Prop::TimeSeconds));
            },
            19|20=>{src.flags=if kind==19{4096}else{8192};src.height=if kind==19{96.}else{38.};},
            _=>continue,
        }
        // FSplash now owns the impact. Suppress the old eight procedural streaks.
        if matches!(kind,15|16){src.flags|=65536;}
        fx.sources[fx.count as usize]=src;
        fx.count+=1;
        if pass==4 {supplemental+=1;}
      }
    }
    // Keep the normal projectile mesh selected by ActorScanner. Its trail may
    // only use spare effect slots, never the actor reservation below.
    for (id,a) in scan.selected30().zip(&snap.actors) {
        if fx.count>=24 || supplemental>=4 {break}
        if a.kind!=8 || !st.is_a(id,"NapalmProjectile") || st.is_deleted(id){continue}
        let position:[f32;3]=st.location(id).into();
        if position.iter().zip(v.position).any(|(a,b)|!a.is_finite()||(*a-b).abs()>900.){continue}
        let velocity:[f32;3]=st.vector(id,p2_vm::Prop::Velocity).into();
        let hit=std::array::from_fn(|i|position[i]-
            if velocity[i].is_finite(){(velocity[i]*0.016).clamp(-24.,24.)}else{0.});
        fx.sources[fx.count as usize]=Source{position,hit,height:8.,flags:FIRE_LINE419,id:a.id,..Default::default()};
        fx.count+=1;
        supplemental+=1;
    }
    let mut shadow_checks=0;
    for (id,a) in scan.selected30().zip(&snap.actors) {
        if fx.count>=32 {break}
        if !matches!(a.kind,1|3|4|5|6|7|9) || (a.x-v.position[0]).abs()>1800. || (a.y-v.position[1]).abs()>1800. {continue}
        if shadow_checks<5 && fx.count<30 && matches!(a.kind,1|3|4)
            && (a.x-v.position[0]).hypot(a.y-v.position[1])<620. {
            shadow_checks+=1;
            let top=st.location(id);
            let mut bottom=top;
            bottom.z-=a.height+14.;
            if let Some(floor)=vm.trace_world(top,bottom,zero) {
                if floor.normal.z>=0.55 {
                    fx.sources[fx.count as usize]=Source{position:floor.location.into(),hit:floor.normal.into(),height:a.radius.clamp(8.,34.),
                        flags:16384,id:a.id,..Default::default()};
                    fx.count+=1;
                }
            }
        }
        let mut flags=0;
        if active_fire(id,"MyBodyFire")||active_fire(id,"MyPartFire"){flags|=1;}
        if matches!(a.kind,1|4) {
            if let Some(head)=live(id,"MyHead") {
                if live(head,"PukeStream").is_some_and(|p|!st.name(vm.state_name(p)).eq_ignore_ascii_case("Dying")) && !fx.sources.iter().any(|e|e.flags&2048!=0 && (e.position[0]-a.x).hypot(e.position[1]-a.y)<36.){flags|=2;}
                if active_fire(head,"MyPartFire"){flags|=1;}
            }
            // The original weapon spawns and removes its own pawn discharge.
        }
        if flags==0 {continue}
        fx.sources[fx.count as usize]=Source{hit:[0.;3],position:[a.x,a.y,a.z],height:a.height.clamp(5.,100.),yaw:a.yaw,flags,id:a.id};
        fx.count+=1;
    }
    #[cfg(target_os="vita")]
    {
        use std::ffi::c_void;
        unsafe extern "C" {
            fn atm_probe_halo018(eye: *const [f32; 3], yaw: f32, pitch: f32, roll: f32, zoom: f32,
                vm: *mut c_void, blocked: unsafe extern "C" fn(*mut c_void, *const [f32; 3], *const [f32; 3]) -> i32);
        }

        unsafe extern "C" fn blocked_halo018(
            vm: *mut c_void, eye: *const [f32; 3], lamp: *const [f32; 3],
        ) -> i32 {
            // The C call is synchronous. Its stack arrays and the exclusive
            // VM pointer remain valid for the duration of this callback.
            let (vm, eye, lamp) = unsafe { (&mut *vm.cast::<crate::GameVm>(), *eye, *lamp) };
            i32::from(vm.corona_blocked(eye.into(), lamp.into()))
        }

        unsafe {
            atm_probe_halo018(&v.position, v.yaw, v.pitch, fx.roll, fx.zoom,
                std::ptr::from_mut(&mut s.vm).cast(), blocked_halo018);
        }
    }
    fx
}






