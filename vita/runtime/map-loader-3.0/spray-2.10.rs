// Render state only. The level script controls enabling and disabling each system.
use p2_vm::{LoaderRef, ObjectId, Vm};
#[derive(Default)]
pub(super) struct Spray {
    scanned: bool,
    sources: Vec<(ObjectId, Point)>,
}
#[repr(C)]
#[derive(Default,Clone,Copy)]
struct Point { x:f32, y:f32, z:f32, floor:i32 }
impl Spray {
    pub(super) fn sync(&mut self, vm:&Vm<impl LoaderRef>) -> usize {
        let st=&vm.store;
        if !self.scanned {
            self.scanned=true;
            for a in vm.actors() {
                if st.is_deleted(a) || !st.name(st.object(a).class_name).eq_ignore_ascii_case("Emitter")
                    || !st.name(st.name_of(a,p2_vm::Prop::Tag)).eq_ignore_ascii_case("sprinkler") {continue;}
                let pos=st.location(a);
                for e in st.objects_of(a,"Emitters").flatten(){
                    let Some(tex)=st.object_of(e,p2_vm::Prop::Texture) else{continue};
                    let texture=st.name(st.object(tex).name);
                    let floor=if texture.eq_ignore_ascii_case("drip1") {0}
                        else if texture.eq_ignore_ascii_case("fluidripple"){1}
                        else{continue};
                    self.sources.push((e,Point{x:pos.x,y:pos.y,z:pos.z,floor}));
                    break;
                }
            }
        }
        let mut points=[Point::default();64];
        let mut n=0;
        for &(e,pos) in &self.sources {
            if !st.is_deleted(e) && !st.flag_of(e,p2_vm::Prop::Disabled) {
                points[n]=pos;
                n+=1;
                if n==points.len(){break;}
            }
        }
        #[cfg(target_os="vita")]
        unsafe {
            unsafe extern "C" {fn scene_spray210(pts:*const Point,n:u32);}
            scene_spray210(points.as_ptr(),n as u32);
        }
        #[cfg(not(target_os="vita"))]
        {std::hint::black_box(&points[..n]);}
        n
    }
}
