// Match level exports by their case-insensitive Unreal object name, independent of VM slot reuse.
use p2_vm::{LoaderRef, ObjectId, Prop, Vm};

#[derive(Default)]
pub(super) struct Tracker {
    missing412: Vec<u32>,
    objects: Vec<(ObjectId,u32)>,
    poses: Vec<Pose>,
    barrels: Vec<(ObjectId, [u32; 2])>,
    boards: Vec<ObjectId>,
    planks: Vec<Pose>,
    photos415: Vec<(ObjectId,ObjectId,WallCard415)>,
    cards415: Vec<WallCard415>,
    cars415: Vec<(usize,Option<([f32;3],[i32;3],Option<ObjectId>,bool)>)>,
    generation415: u32,
}

#[repr(C)]
#[derive(Clone,Copy)]
struct WallCard415 { xyz:[[f32;3];4], tile:u32 }

#[repr(C)]
struct Pose {
    id:u32, hidden:u32, position:[f32;3], angles:[i32;3],
}

impl Tracker {
    pub(super) fn refresh(&mut self, vm:&Vm<impl LoaderRef>) {
        self.cars415.clear();
        self.objects.clear();
        self.barrels.clear();
        self.boards.clear();
        self.photos415.clear();
        let store=&vm.store;
        for obj in vm.actors() {
            if store.is_deleted(obj) {continue;}
            let actor=store.object(obj);
            let cls=store.name(actor.class_name);
            if cls.eq_ignore_ascii_case("UrineBucket"){
                let Some(mat)=store.objects_of(obj,"Skins").flatten().next() else {continue};
                let path=&store.object(mat).path;
                let Some(name)=path.strip_prefix("JW_textures.Headblow.").and_then(|s|s.strip_suffix("_MatSwitch")) else {continue};
                let tile=if name=="Mike" {22} else if let Some(i)=name.strip_prefix("FP_").and_then(|s|s.parse::<u32>().ok()).filter(|&i|(1..=22).contains(&i)) {i-1}else{continue};
                if self.photos415.len()>=23 {continue}
                let [x,y,z]=store.rotation(obj).axes();
                let scale=store.vector(obj,Prop::DrawScale3D)*store.float_of(obj,Prop::DrawScale);
                let pivot=store.vector(obj,Prop::PrePivot);
                let (x,y,z)=(x*scale.x,y*scale.y,z*scale.z);
                let o=store.location(obj)-(x*pivot.x+y*pivot.y+z*pivot.z);
                // Local corners of the flat Timb_mesh.signs.butcher1 surface (5100).
                let mut xyz=[[0.;3];4];
                for (p,(u,v)) in xyz.iter_mut().zip([(18.1477,-25.6829),(-17.4106,-25.6829),(-17.4106,11.2883),(18.1477,11.2883)]){
                    *p=(o+x*u-y*2.2982+z*v).into();
                    // This wall's baked plane is at -6076. Layer the photo below
                    // its tape (-6076.34) but above the wall, even for small cards.
                    if (p[0]+6076.0_f32).abs()<6.0 {p[0]=-6076.16+(p[0]+6076.0)*0.012;}
                }
                if xyz.iter().flatten().all(|v|v.is_finite()&&v.abs()<1e6){
                    self.photos415.push((obj,mat,WallCard415{xyz,tile}));
                }
                continue
            }
            if cls.eq_ignore_ascii_case("DoorBoard"){self.boards.push(obj);continue;}
            if cls.eq_ignore_ascii_case("BarrelExplodable") {
                self.barrels.push((obj, crate::world500::barrel_keys(store.name(actor.name))));
                continue;
            }
            let dynamic=["CarExplodable","CarPolice","DayBlocker","PropBreakable"].iter().any(|k|cls.eq_ignore_ascii_case(k));
            if cls.eq_ignore_ascii_case("AutoDoor") || cls.eq_ignore_ascii_case("Door") || !dynamic && !cls.eq_ignore_ascii_case("KActor") && !["mover","window","door","glass"].iter().any(|k|cls.as_bytes().windows(k.len()).any(|p|p.eq_ignore_ascii_case(k.as_bytes()))) {continue;}
            let id=store.name(actor.name).bytes().fold(2166136261u32,|h,b|(h ^ b.to_ascii_lowercase() as u32).wrapping_mul(16777619));
            if cls.eq_ignore_ascii_case("CarExplodable") || cls.eq_ignore_ascii_case("CarPolice") {
                self.cars415.push((self.objects.len(),None));
            }
            self.objects.push((obj,id));
        }
        // P2W2 legacy records default to visible even without a VM pose.
        // Match only the Greenbelt1 load and obsolete office movers. Day
        // filtering remains entirely in the original campaign scripts.
        self.missing412.clear();
        if vm.level().is_some_and(|a|store.object(a).path.split_once('.').is_some_and(|(m,_)|
            m.eq_ignore_ascii_case("Greenbelt1")||m.eq_ignore_ascii_case("PL-Greenbelt1"))) {
            for name in ["KActor111","KActor99","KActor103","KActor104","KActor105","KActor106","KActor107","KActor108"] {
                let key=name.bytes().fold(2166136261u32,|h,b|(h ^ b.to_ascii_lowercase() as u32).wrapping_mul(16777619));
                if !self.objects.iter().any(|&(_,id)|id==key){self.missing412.push(key);}
            }
        }
    }

    pub(super) fn sync(&mut self, vm:&Vm<impl LoaderRef>) {
        let store=&vm.store;
        self.poses.clear();
        self.poses.extend(self.missing412.iter().map(|&id|Pose{id,hidden:1,position:[0.;3],angles:[0;3]}));
        self.cards415.clear();
        for &(obj,mat,mut card) in &self.photos415{
            if store.is_deleted(obj)||store.flag_of(obj,Prop::bHidden)||store.is_deleted(mat){continue}
            if store.int_of(mat,"Current")==1 {card.tile+=24;}
            self.cards415.push(card);
        }
        #[cfg(target_os="vita")]
        unsafe {
            unsafe extern "C"{fn photo_sync415(cards:*const WallCard415,n:u32);}
            photo_sync415(self.cards415.as_ptr(),self.cards415.len() as u32);
        }
        for &(obj,id) in &self.objects {
            let hidden=store.is_deleted(obj)||store.flag_of(obj,Prop::bHidden);
            let mut pose=Pose{id,hidden:hidden as u32,position:[0.;3],angles:[0;3]};
            if !hidden {
                pose.position=store.location(obj).into();
                let r=store.rotation(obj);
                pose.angles=[r.pitch,r.yaw,r.roll];
            }
            self.poses.push(pose);
        }
        // Reuse positions already captured above, including the leading hidden
        // placeholders from apply-collision. Rebuild the matrix only on change.
        #[cfg(target_os="vita")]
        unsafe extern "C" {
            fn scenery_generation415()->u32;
            fn scenery_vehicle415(id:u32,axes:*const [f32;3],wreck:u32);
        }
        #[cfg(target_os="vita")]
        let generation=unsafe{scenery_generation415()};
        #[cfg(not(target_os="vita"))]
        let generation=1;
        let offset=self.poses.len()-self.objects.len();
        for (index,last) in &mut self.cars415 {
            let pose=&self.poses[offset+*index];
            if pose.hidden!=0 {*last=None;continue}
            let obj=self.objects[*index].0;
            let mesh=store.object_of(obj,Prop::StaticMesh);
            let broken=store.name(vm.state_name(obj)).eq_ignore_ascii_case("Broken");
            let current=(pose.position,pose.angles,mesh,broken);
            if generation==self.generation415 && *last==Some(current){continue}
            *last=Some(current);
            let [x,y,z]=store.rotation(obj).axes();
            let scale=store.vector(obj,Prop::DrawScale3D)*store.float_of(obj,Prop::DrawScale);
            let pivot=store.vector(obj,Prop::PrePivot);
            let (x,y,z)=(x*scale.x,y*scale.y,z*scale.z);
            let origin=store.location(obj)-(x*pivot.x+y*pivot.y+z*pivot.z);
            let axes:[[f32;3];4]=[x.into(),y.into(),z.into(),origin.into()];
            if !axes.iter().flatten().all(|v|v.is_finite()&&v.abs()<=1e6){continue}
            #[cfg(target_os="vita")]
            unsafe{scenery_vehicle415(pose.id,axes.as_ptr(),wreck416(vm,obj));}
        }
        self.generation415=generation;
        for &(obj, keys) in &self.barrels {
            let active = barrel_variant(store, obj);
            let rotation = store.rotation(obj);
            for (variant, id) in keys.into_iter().enumerate() {
                self.poses.push(Pose {
                    id, hidden: u32::from(active != Some(variant)),
                    position: store.location(obj).into(),
                    angles: [rotation.pitch, rotation.yaw, rotation.roll],
                });
            }
        }
        // DoorBoard actors are spawned by DoorMover and destroyed independently when hit.
        self.planks.clear();
        for &obj in &self.boards {
            if store.is_deleted(obj)||store.flag_of(obj,Prop::bHidden){continue}
            let r=store.rotation(obj);
            self.planks.push(Pose{id:0,hidden:0,position:store.location(obj).into(),angles:[r.pitch,r.yaw,r.roll]});
        }
        #[cfg(target_os="vita")]
        unsafe {
            unsafe extern "C" { fn world22_sync(poses:*const Pose,count:u32,boards:*const Pose,n:u32); }
            world22_sync(self.poses.as_ptr(),self.poses.len() as u32,self.planks.as_ptr(),self.planks.len() as u32);
        }
    }
}


// Hash the mesh selected by the original script. An unknown broken model
// still darkens the body on installations without the optional wreck pack.
pub(super) fn wreck416(vm:&Vm<impl LoaderRef>,obj:ObjectId)->u32 {
    let store=&vm.store;
    if !store.name(vm.state_name(obj)).eq_ignore_ascii_case("Broken"){return 0}
    let Some(mesh)=store.object_of(obj,Prop::StaticMesh) else{return 1};
    store.object(mesh).path.rsplit('.').next().unwrap_or_default().bytes()
        .fold(2166136261u32,|h,b|(h ^ b.to_ascii_lowercase() as u32).wrapping_mul(16777619))
}

// The script destroys meshless wrecks or swaps StaticMesh at Broken.BeginState.
fn barrel_variant(store: &p2_vm::ObjectStore, obj: ObjectId) -> Option<usize> {
    if store.is_deleted(obj) || store.flag_of(obj, Prop::bHidden) || store.byte_of(obj, Prop::DrawType) != 8 {
        return None;
    }
    let mesh = store.object_of(obj, Prop::StaticMesh)?;
    if store.flag_of(obj, "bBlownUp") {
        return (store.object_of(obj, "BrokenStaticMesh") == Some(mesh)).then_some(1);
    }
    Some(0)
}
