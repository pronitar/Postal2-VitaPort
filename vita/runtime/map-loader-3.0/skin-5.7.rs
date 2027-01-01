// Vertex data is staged in normal RAM until scene_draw has waited for GXM.
// Texture banks survive across frames. No vertices are reused as animation keys.
struct Rig55 {
    inv: Vec<pose::Frame>,
    attachment: Option<Attachment415>,
    model: Model,
    vertex_wedges020: Vec<u16>,
}
struct Batch55 {
    matrices80:Vec<pose::Frame>,
    source:p2_vm::ViewSource57, total:usize,
    mesh:ObjectId,bytes:usize,key:u32, variant:String, rig:Rig55,
    pixels:Vec<u16>, sizes018:[[u16; 2]; VIEW_TEXTURES018], dirty:bool, visible:bool, fov:f32,
    last:Option<p2_vm::NameId>,
    points:Vec<[f32;3]>, wedges:Vec<[f32;3]>, vertices:Vec<[f32;5]>,
}
static BANKS55:[Mutex<Option<Batch55>>;2]=[Mutex::new(None),Mutex::new(None)];

impl Batch55 {
    fn skin(&mut self, m:&SkeletalMesh, frames:&[pose::Frame], camera:&pose::Frame)->Option<()> {
        if self.rig.inv.len()!=frames.len(){return None}
        let matrices=&mut self.matrices80;
        matrices.clear();
        matrices.extend(frames.iter().zip(&self.rig.inv).map(|(f,bind)|camera.then(f).then(bind)));
        // A shorter weight stream is legal. Empty points retain the original zero.
        self.points.resize(m.positions.len(), [0.;3]);
        let weights=m.point_influences().chain(std::iter::repeat(&[][..]));
        for ((out,&pt),ws) in self.points.iter_mut().zip(&m.positions).zip(weights) {
            if let [w]=ws && w.weight==1.0 {
                let v=matrices.get(w.bone as usize)?.transform_point(pt);
                *out=v.map(|x|0.0+x);
            } else {
                let mut xyz=[0.;3];
                for w in ws {
                    let v=matrices.get(w.bone as usize)?.transform_point(pt);
                    for k in 0..3{xyz[k]+=w.weight*v[k];}
                }
                *out=xyz;
            }
        }
        self.wedges.resize(m.wedges.len(),[0.;3]);
        for (out,w) in self.wedges.iter_mut().zip(&m.wedges) {
            *out=*self.points.get(w.point as usize)?;
        }
        if let Some(a)=&self.rig.attachment{
            let mut tr=camera.then(frames.get(a.bone)?).then(&a.socket);
            for axis in &mut tr.axes{
                let len=axis.iter().map(|v|v*v).sum::<f32>().sqrt();
                if len>0.00001{*axis=axis.map(|v|v/len)}
            }
            self.wedges.extend(a.points.iter().map(|&v|tr.transform_point(v)));
        }
        if self.wedges.len()!=self.rig.model.uv.len() ||
           self.wedges.iter().flatten().any(|v|!v.is_finite()){return None}
        // UVs survive consecutive frames of the same rig. park56 clears
        // this workspace on a switch, even when both vertex counts agree.
        let vertex_wedges = &self.rig.vertex_wedges020;
        if self.vertices.len() == vertex_wedges.len() {
            for (vertex, &wedge) in self.vertices.iter_mut().zip(vertex_wedges) {
                vertex[..3].copy_from_slice(&self.wedges[usize::from(wedge)]);
            }
        } else {
            self.vertices.clear();
            self.vertices.extend(vertex_wedges.iter().map(|&wedge| {
                let wedge = usize::from(wedge);
                let [x, y, z] = self.wedges[wedge];
                let [u, v] = self.rig.model.uv[wedge];
                [x, y, z, u, v]
            }));
        }
        Some(())
    }
}

static LEFT85:Mutex<Vec<[f32;5]>>=Mutex::new(Vec::new());
#[unsafe(no_mangle)]
pub unsafe extern "C" fn view_left85(dst:*mut [f32;5],cap:u32)->u32 {
    if dst.is_null(){return 0}
    let Ok(left)=LEFT85.lock()else{return 0};
    if left.is_empty() || left.len()>cap as usize{return 0}
    unsafe{std::ptr::copy_nonoverlapping(left.as_ptr(),dst,left.len())}
    left.len() as u32
}
fn draw55(s:&mut Session,cam:&pose::Frame,bank:usize,item:&p2_vm::CanvasItem)->Option<()> {
    let p2_vm::CanvasItem::Actor{actor,location,rotation,scale,fov,..}=*item else{return None};
    if !fov.is_finite() || !(0.0<fov && fov<180.){return None}
    let (mesh,hash,variant)=describe56(&s.vm,actor)?;
    let mut slot=BANKS55[bank].lock().ok()?;
    park56(s,bank,&mut slot,mesh,hash,variant)?;
    let b=slot.as_mut()?;
    let frames=s.vm.view_frames55(actor,location,rotation,scale)?;
    let m=s.vm.view_mesh55(bank,mesh)?;
    b.skin(m,&frames,cam)?;
    if bank==0 && let Some(e)=s.vm.store.object_of(actor,"myLightning")
        && !s.vm.store.is_deleted(e) && s.vm.store.is_a(e,"ShockerLightning") {
        let st=&s.vm.store;
        let name=st.name(st.name_of(e,p2_vm::Prop::AttachmentBone));
        if let Some(i)=b.source.bone_index57(name) && let Some(frame)=frames.get(i){
            let mut socket=cam.then(frame);
            // RelativeLocation is in bone-local mesh units, including its import scale.
            socket.origin=socket.transform_point(st.vector(e,p2_vm::Prop::RelativeLocation).into());
            for axis in &mut socket.axes{
                let len=axis.iter().map(|x|x*x).sum::<f32>().sqrt();
                if len>0.00001{*axis=axis.map(|x|x/len)}
            }
            if socket.origin.iter().all(|v|v.is_finite()){
                *SOCKET57.lock().ok()?=Some([socket.origin,socket.axes[0],socket.axes[1],socket.axes[2]]);
            }
        }
    }
    if bank==0 && let Some((w,when))=s.vm.flash63 && w==actor && let Some(level)=s.vm.level(){
        let st=&s.vm.store;
        let age=st.float_of(level,p2_vm::Prop::TimeSeconds)-when;
        let range=|key:&str,default:[f32;2]|{
            let Some(v)=st.get(actor,key)else{return default};
            let v=if let p2_vm::Value::Array(a)=&v{a.first().unwrap_or(&v)}else{&v};
            if let p2_vm::Value::Struct(r)=v && let [p2_vm::Value::Float(a),p2_vm::Value::Float(b),..]=r.as_slice() && *a>0. && *b>=*a{[*a,*b]}else{default}
        };
        let life=range("MFLifetime",[0.05,0.05])[0];
        let name=st.name(st.name_of(actor,"MFBoneName"));
        if age>=0. && age<life && let Some(i)=b.source.bone_index57(name) && let Some(bone)=frames.get(i){
            let mut socket=cam.then(bone);
            let scale=socket.axes[0].iter().map(|x|x*x).sum::<f32>().sqrt();
            socket.origin=socket.transform_point(st.vector(actor,"MFRelativeLocation").into());
            let size=range("MFSizeRange",[20.,25.]);
            let factor=range("MFScale",[1.6,1.6])[0];
            let t=when.to_bits().wrapping_mul(2654435761) as f32/u32::MAX as f32;
            let radius=(size[0]+t*(size[1]-size[0]))*factor*scale;
            if socket.origin[0]>0. && socket.origin.iter().all(|v|v.is_finite()) && radius.is_finite() && radius>0.{
                let [x,y,z]=socket.origin;
                *FLASH63.lock().ok()?=Some([x,y,z,radius,1.-0.6*age/life,t]);
                #[cfg(not(target_os="vita"))]
                report_line!("SHOT63 bone={name} pos={x:.2}/{y:.2}/{z:.2} size={radius:.2} t={age:.3}");
            }
        }
    }
    b.fov=fov;
    b.visible=true;
    #[cfg(not(target_os="vita"))]
    if let Some((ch,_))=s.vm.anim_channel(actor,0) && b.last!=Some(ch.sequence){
        b.last=Some(ch.sequence);
        #[cfg(not(target_os="vita"))]
        report_line!("VIEW55 mesh={} seq={} bones={} vertices={} fov={} scale={:.4}/{:.4}/{:.4}",
            s.vm.store.object(mesh).path,s.vm.store.name(ch.sequence),frames.len(),b.total,fov,scale.x,scale.y,scale.z);
    }
    Some(())
}

static FLASH63:Mutex<Option<[f32;6]>>=Mutex::new(None);
#[cfg(target_os="vita")]
#[unsafe(no_mangle)]
pub unsafe extern "C" fn view_flash63(dst:*mut [f32;6])->u32{
    if dst.is_null(){return 0}
    let Some(q)=*FLASH63.lock().unwrap()else{return 0};
    unsafe{*dst=q;}
    1
}
static SOCKET57:Mutex<Option<[[f32;3];4]>>=Mutex::new(None);
pub(super) fn socket57()->Option<[[f32;3];4]>{*SOCKET57.lock().ok()?}
#[unsafe(no_mangle)]
pub unsafe extern "C" fn view_beam57(dst:*mut [[f32;3];4])->u32{
    if dst.is_null(){return 0}
    let Some(q)=socket57()else{return 0};
    unsafe{*dst=q;}
    1
}
pub(super) fn sync55(s:&mut Session,view:&Camera){
    LEFT85.lock().unwrap().clear();
    *SOCKET57.lock().unwrap()=None;
    *FLASH63.lock().unwrap()=None;
    for lock in &BANKS55{
        if let Ok(mut slot)=lock.lock() && let Some(b)=slot.as_mut(){b.visible=false;}
    }
    if view.external{return}
    pickup56(s);
    let units=|r:f32|(r*(65536./std::f32::consts::TAU)).round() as i32;
    let mut camera=pose::Frame::from_rotator([units(view.pitch),units(view.yaw),units(view.roll)]);
    camera.origin=view.position;
    let Some(to_view)=camera.inverse() else{return};
    let Ok(items)=s.vm.viewmodel_items81(s.player,960.,544.) else{return};
    let actors=["Weapon","MyFoot"].map(|k|s.vm.store.object_of(s.pawn,k));
    for item in &items {
        if let p2_vm::CanvasItem::Actor{actor,..}=*item
            && let Some(bank)=actors.iter().position(|&id|id==Some(actor)){
            let _=draw55(s,&to_view,bank,item);
        }
    }
    if let Some(right)=actors[0] && s.vm.store.flag_of(right,"bDualWielding")
        && let Some(left)=s.vm.store.object_of(right,"LeftWeapon")
        && let Some((mesh,hash,variant))=describe56(&s.vm,left)
        && let Some(p2_vm::CanvasItem::Actor{location,rotation,scale,..})=items.iter().find(|it|
            matches!(it,p2_vm::CanvasItem::Actor{actor,..} if *actor==left))
        && let Ok(mut slot)=BANKS55[0].lock()
        && let Some(b)=slot.as_mut()
        && b.visible && b.total<=21000 && matches56(b,mesh,hash,variant)
        && let Some(frames)=s.vm.view_frames55(left,*location,*rotation,*scale)
        && let Some(m)=s.vm.view_mesh55(0,mesh)
        && let Ok(mut buffer)=LEFT85.lock()
    {
        std::mem::swap(&mut *buffer,&mut b.vertices);
        let valid=b.skin(m,&frames,&to_view).is_some() && b.vertices.len()==buffer.len();
        std::mem::swap(&mut *buffer,&mut b.vertices);
        if !valid {buffer.clear();}
        #[cfg(not(target_os="vita"))]
        if valid {report_line!("DUAL85 left={} vertices={}",s.vm.store.object(mesh).path,b.total);}
    }
    s.vm.recycle_canvas80(items);
}

#[unsafe(no_mangle)]
pub extern "C" fn view_refresh55(){
    for lock in &BANKS55 {
        if let Ok(mut slot)=lock.lock() && let Some(b)=slot.as_mut(){b.dirty=true;}
    }
}

// GXM material runs start at a four-byte boundary, as in models-5.0.c.
fn index_span020(count: usize) -> usize {
    count + count % 2
}

#[test]
fn view_index_runs_fit_and_stay_aligned_at_bank_limits() {
    for cap in [1024, 21000] {
        // Check the largest valid triangular stream and the largest
        // stream in which all 32 material runs require one padding word.
        for total in [cap - cap % 3, cap - cap % 6] {
            let mut offset = 0;
            let last = total - 31 * 3;
            for part in 0..32 {
                let count = if part == 31 { last } else { 3 };
                assert_eq!(offset % 2, 0);
                assert!(offset + count <= cap + 32);
                offset += index_span020(count);
            }
            assert_eq!(offset, total + 31 + last % 2);
        }
    }
}

// One draw range per material, with capacities expressed in elements.
// The index buffer has index_cap drawable elements plus at most one u16
// of alignment padding per material.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn view_frame55(bank:u32,dst:*mut [f32;5],cap:u32,indices:*mut u16,index_cap:u32,tex:*mut u16,
    ranges:*mut [u32;2],fov:*mut f32,sizes:*mut [[u16;2];VIEW_TEXTURES018])->u32 {
    if dst.is_null() || indices.is_null() || tex.is_null() || ranges.is_null() || fov.is_null() || sizes.is_null(){return 0}
    let Some(lock)=BANKS55.get(bank as usize) else{return 0};
    let Ok(mut slot)=lock.lock() else{return 0};
    let Some(b)=slot.as_mut() else{return 0};
    if !b.visible || b.total>index_cap as usize || b.vertices.len()>cap as usize || b.pixels.len()>VIEW_PIXELS018 || b.rig.model.parts.len()>VIEW_TEXTURES018{return 0}
    unsafe{
        std::ptr::copy_nonoverlapping(b.vertices.as_ptr(),dst,b.vertices.len());
        if b.dirty {
            std::ptr::copy_nonoverlapping(b.pixels.as_ptr(),tex,b.pixels.len());
            sizes.write(b.sizes018);
            let mut offset = 0;
            for (_, part) in &b.rig.model.parts {
                std::ptr::copy_nonoverlapping(part.as_ptr(), indices.add(offset), part.len());
                offset += index_span020(part.len());
            }
            b.dirty=false;
        }
        for (i,(mat,idx)) in b.rig.model.parts.iter().enumerate(){
            ranges.add(i).write([*mat,idx.len() as u32]);
        }
        *fov=b.fov;
    }
    b.rig.model.parts.len() as u32
}
#[unsafe(no_mangle)]
pub extern "C" fn view_retry018(bank:u32) {
    if let Some(lock)=BANKS55.get(bank as usize) && let Ok(mut slot)=lock.lock()
        && let Some(batch)=slot.as_mut() { batch.dirty=true; }
}
#[cfg(not(target_os="vita"))]
pub(super) fn registered55(path:&str)->bool{
    DICT.get().and_then(|d|d.lock().ok()?.get(&key(path)).map(|(p,_)|p.eq_ignore_ascii_case(path))).unwrap_or(false)
}

include!("cache-5.7.rs");