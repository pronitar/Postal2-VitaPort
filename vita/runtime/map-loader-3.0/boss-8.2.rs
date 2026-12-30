use super::{GameVm,ObjectId,Value};
use std::ffi::c_char;
unsafe extern "C"{
    fn scene_goal73(i:i32,n:i32,max:i32,style:i32,title:*const c_char,icon:*const c_char);
}
fn ask(vm:&mut GameVm,p:ObjectId,name:&str,args:Vec<Value>)->bool{
    let Some(cl)=vm.store.object(p).class else{return false};
    let Ok(Some(f))=vm.find_object_function(p,name) else{return false};
    matches!(vm.call(&f,Some(p),cl,args),Ok(Some(Value::Bool(true))))
}
pub fn update(vm:&mut GameVm,p:ObjectId,pawn:ObjectId){
    unsafe {scene_goal73(-1,0,0,0,c"".as_ptr(),c"".as_ptr());}
    if vm.store.is_deleted(pawn)||vm.store.int_of(pawn,p2_vm::Prop::Health)<=0{return}
    let Some(Value::Array(jobs))=vm.store.get(p,"KillJobs") else{return};
    if jobs.is_empty(){return}
    let debug=ask(vm,p,"DebugEnabled",vec![]);
    let mut i=0;
    for job in jobs{
        // P2Player.KillJob in the supplied 5100 packages. Keep index on
        // removal: the following entry slides into its place.
        let Value::Struct(v)=job else{break};
        let [_,Value::Object(icon),Value::Object(boss),Value::Object(trigger),_,_,_,Value::Bool(bar),Value::Str(title),..]=v.as_slice() else{break};
        let Some((n,max,pct))=vm.kill_values73(p,i) else{break};
        if let Some(Value::Array(now))=vm.store.get(p,"KillJobs"){
            if !matches!(now.get(i as usize),Some(Value::Struct(x)) if x.get(2)==v.get(2)&&x.get(3)==v.get(3)){continue}
        }else{break}
        if max>0 && (boss.is_some()||trigger.is_some()){
            let wide=*bar && !ask(vm,p,"ForceOldBossHealthMeter",vec![Value::Int(i)]);
            let style=if wide{1}else if pct{2}else if boss.is_some()&&!debug{3}else{4};
            let text=if wide && debug{format!("{title} ({n}/{max})")}else{title.to_string()};
            let text=std::ffi::CString::new(text).unwrap_or_default();
            let art=icon.map(|o|&*vm.store.object(o).path).unwrap_or("");
            let path=std::ffi::CString::new(art).unwrap_or_default();
            unsafe {scene_goal73(i,n,max,style,text.as_ptr(),path.as_ptr());}
        }
        i+=1;
    }
}
