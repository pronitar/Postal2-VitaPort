// P2Player populates RadarPawns at its own script cadence. Never walk the level.
use super::{GameVm,ObjectId,Value};
use std::sync::Mutex;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Dot { x:f32, y:f32, flags:u32 }
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Frame {
    pub state:i32, pub target:i32, pub kills:i32, pub count:i32,
    pub x:f32, pub y:f32, pub seconds:f32, pub anim:f32, dots:[Dot;48],
}
const NONE:Frame=Frame{state:0,target:0,kills:0,count:0,x:0.,y:0.,seconds:0.,anim:0.,dots:[Dot{x:0.,y:0.,flags:0};48]};
const _:()=assert!(std::mem::size_of::<Frame>()==608);
static OUTPUT:Mutex<Frame>=Mutex::new(NONE);
pub fn reset(){*OUTPUT.lock().unwrap()=NONE;}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn radar_read30(out:*mut Frame)->i32{
    if out.is_null(){return 0}
    let frame=OUTPUT.lock().unwrap();
    if frame.state==0{return 0}
    unsafe{out.write(*frame);}
    1
}
fn byte(vm:&GameVm,p:ObjectId,name:&str)->i32{
    match vm.store.get(p,name){Some(Value::Byte(v))=>v.into(),Some(Value::Int(v))=>v,_=>0}
}
pub fn update(vm:&mut GameVm,p:ObjectId,pawn:ObjectId,_view:[f32;3],yaw:f32){
    let st=&vm.store;
    let state=byte(vm,p,"RadarState");
    if !(1..=5).contains(&state)||st.is_deleted(pawn)||st.int_of(pawn,p2_vm::Prop::Health)<=0{reset();return}
    let mut frame=Frame{state,..NONE};
    if state!=3{*OUTPUT.lock().unwrap()=frame;return}
    let target=byte(vm,p,"RadarTargetState");
    frame.target=target;
    frame.kills=st.int_of(p,"RadarTargetKills");
    frame.seconds=st.float_of(p,"RadarTargetTimer");
    frame.anim=st.float_of(p,"RadarTargetAnimTime");
    frame.x=st.float_of(p,"RadarTargetX")/0.074162;
    frame.y=st.float_of(p,"RadarTargetY")/0.074162;
    let active=target==3 && frame.seconds>0. && st.object_of(p,p2_vm::Prop::ViewTarget)==Some(pawn)
        && st.name(vm.state_name(p)).eq_ignore_ascii_case("PlayerRadarTargetting");
    let scale=st.float_of(p,"RadarScale")/st.float_of(p,"RadarShowRadius").max(1.);
    let height=st.float_of(p,"RadarMaxZ");
    let inside=byte(vm,p,"RadarInDoors")!=0;
    let cops=st.flag_of(p,"bRadarShowCops");
    let guns=st.flag_of(p,"bRadarShowGuns");
    let pos=st.location(pawn);
    let (sin,cos)=yaw.sin_cos();
    let mut nearest=None;
    let mut best=0.13f32.powi(2);
    if let Some(Value::Array(entries))=st.get(p,"RadarPawns"){
        for entry in entries.into_iter().take(128){
            let Value::Object(Some(o))=entry else{continue};
            if o==pawn||st.is_deleted(o)||st.int_of(o,p2_vm::Prop::Health)<=0||st.flag_of(o,"bNoRadar"){continue}
            let v=st.location(o);
            if inside && (v.z-pos.z).abs()>height{continue}
            let dx=(v.x-pos.x)*scale;
            let dy=(v.y-pos.y)*scale;
            let x=dy*cos-dx*sin;
            let y=-(dx*cos+dy*sin);
            if !(x*x+y*y<=1.){continue}
            let cop=cops&&(st.flag_of(o,"bIsCop")||st.flag_of(o,"bAuthorityFigure"));
            let gun=guns&&st.flag_of(o,"bHasViolentWeapon");
            frame.dots[frame.count as usize]=Dot{x,y,flags:cop as u32|((gun as u32)<<1)};
            frame.count+=1;
            let d=(frame.x-x).powi(2)+(frame.y-y).powi(2);
            if active&&d<best&&!st.flag_of(o,"bNoRadarTarget")&&st.is_a(o,p2_vm::Kind::FPSPawn){
                nearest=Some(o);best=d;
            }
            if frame.count==48{break}
        }
    }
    *OUTPUT.lock().unwrap()=frame;
    if let Some(o)=nearest
        && let Some(class)=vm.store.object(p).class
        && let Ok(Some(f))=vm.find_object_function(p,"TargetKillsPawn"){
        if let Err(e)=vm.call(&f,Some(p),class,[Value::Object(Some(o))]){
            report_line!("Chompy script: {e}");
        }
    }
}
