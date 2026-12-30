// Fx.u drives deposition, contact, flow, collision and ignition. Only keep
// the sprite births that UE2's native ParticleEmitter would have retained.
use super::{actors, GameVm, Session};
use p2_vm::{ObjectId, ParticleCommand as Cmd, Value};
#[repr(C)]
#[derive(Clone,Copy,Debug,Default)]
struct Draw {
    p:[f32;3], normal:[f32;3], radius:f32, alpha:f32,
    key:u32, slot:u32, row:u32,
}
const _:()=assert!(std::mem::size_of::<Draw>()==44);
struct Drop { data:Draw, born:f32 }
struct Emitter {
    actor:ObjectId, id:ObjectId, key:u32, capacity:usize, life:f32,
    fade_in:f32,fade_out:f32, random:bool, curve:Vec<(f32,f32)>,
    drops:Vec<Drop>, next:f32, seq:u32, visited:bool,
    size:[f32;2], spread:[[f32;2];3], normal:[f32;3],
}
fn field(vm:&GameVm,id:ObjectId,keys:&[&str])->f32{
    match vm.store.get_path(id,keys){Some(Value::Float(x)) if x.is_finite()=>x,_=>0.}
}
fn mix(mut x:u32)->f32{
    x=(x^(x>>16)).wrapping_mul(0x7feb352d);
    x=(x^(x>>15)).wrapping_mul(0x846ca68b);
    (x^(x>>16)) as f32 * (1./4294967296.)
}
fn pick(seed:u32,r:[f32;2])->f32{r[0]+(r[1]-r[0])*mix(seed)}
fn valid(n:[f32;3])->bool{(0.98..1.02).contains(&n.iter().map(|x|x*x).sum::<f32>())}
impl Emitter{
    fn new(vm:&GameVm,actor:ObjectId,id:ObjectId,key:u32,now:f32,trail:bool)->Self{
        let st=&vm.store;
        let capacity=st.int_of(id,p2_vm::Prop::MaxParticles).clamp(1, if trail{64}else{8}) as usize;
        let life=field(vm,id,&["LifetimeRange","Max"]).clamp(0.05,120.);
        let mut curve=Vec::new();
        if st.flag_of(id,"UseSizeScale") && let Some(Value::Array(rows))=st.get(id,"SizeScale"){
            for row in rows.iter().take(12){
                if let Value::Struct(v)=row && let [Value::Float(t),Value::Float(k),..]=v.as_slice()
                    && t.is_finite() && k.is_finite(){curve.push((*t,*k))}
            }
        }
        let range=|key:&str,a:&str|[field(vm,id,&[key,a,"Min"]),field(vm,id,&[key,a,"Max"])];
        let mut normal:[f32;3]=st.vector(id,p2_vm::Prop::RealProjectionNormal).into();
        if !valid(normal){normal=st.vector(id,p2_vm::Prop::ProjectionNormal).into();}
        if !trail || !valid(normal){
            let mut a=st.location(actor);let mut b=a;a.z+=8.;b.z-=16.;
            normal=vm.trace_world(a,b,a*0.).map(|hit|hit.normal.into()).filter(|n:&[f32;3]|valid(*n)&&n[2]>=0.55).unwrap_or([0.,0.,1.]);
        }
        Self{actor,id,key,capacity,life,fade_in:if st.flag_of(id,"FadeIn"){st.float_of(id,"FadeInEndTime")}else{0.},
            fade_out:if st.flag_of(id,"FadeOut"){st.float_of(id,"FadeOutStartTime")}else{life},
            random:st.flag_of(id,"UseRandomSubdivision")&&st.int_of(id,"TextureVSubdivisions")==2,
            curve,drops:Vec::new(),next:now,seq:0,visited:true,size:range("StartSizeRange","X"),
            spread:["X","Y","Z"].map(|a|range("StartLocationRange",a)),normal}
    }
    fn emit(&mut self,mut pos:[f32;3],size:[f32;2],born:f32,slot:u32){
        if self.drops.len()>=self.capacity{return}
        self.seq=self.seq.wrapping_add(1);
        let seed=self.key.wrapping_mul(74537)^self.seq.wrapping_mul(1013);
        if slot>=3{for (j,v) in pos.iter_mut().enumerate(){*v+=pick(seed^(81+j as u32),self.spread[j]);}}
        let data=Draw{p:pos,normal:self.normal,radius:pick(seed,size),alpha:1.,key:seed,slot,row:(self.random&&mix(seed^7459)>0.5) as u32};
        self.drops.push(Drop{data,born});
    }
    fn draw(&self,now:f32,out:&mut Vec<Draw>,eye:[f32;3]){
        for d in &self.drops{
            if out.len()>=512{break}
            let age=now-d.born;
            let mut v=d.data;
            if age<0. || age>=self.life || v.p.iter().zip(eye).any(|(x,y)|!x.is_finite()||(*x-y).abs()>1800.){continue}
            if self.fade_in>0.{v.alpha=(age/self.fade_in).min(1.);}
            if self.fade_out<self.life && age>self.fade_out{v.alpha*=((self.life-age)/(self.life-self.fade_out)).min(1.);}
            if !self.curve.is_empty(){
                let u=age/self.life;
                let (mut t0,mut f)=(0.,0.);
                for &(t,k) in &self.curve{
                    if t>u && t>t0{f+=(k-f)*(u-t0)/(t-t0);break}
                    t0=t;f=k;
                }
                v.radius*=f;
            }
            if v.alpha>0.001 && v.radius>0.01 && v.radius<=512.{out.push(v);}
        }
    }
}
#[path="foam-8.2.rs"] mod foam;
#[derive(Default)]
pub(super) struct Water {
    bubbles:foam::Foam,
    events:Vec<Cmd>, tracks:Vec<Emitter>, visible:Vec<Draw>, last:f32,
}
impl Water{
    pub fn push(&mut self,c:Cmd){
        if matches!(c,Cmd::Spawn{line:Some(_),..}|Cmd::CapTime{..}|Cmd::Reset(..)|Cmd::Kill(_))&&self.events.len()<1024{self.events.push(c);}
    }
    pub fn frame(&mut self,s:&Session,scan:&actors::ActorScanner,eye:[f32;3]){
        let vm=&s.vm;
        let st=&vm.store;
        let now=vm.level().map_or(0.,|l|st.float_of(l,p2_vm::Prop::TimeSeconds));
        if now<self.last{self.tracks.clear();}
        self.last=now;self.visible.clear();
        self.bubbles.frame(s,scan,now,eye);
        for tr in &mut self.tracks{tr.visited=false;}
        for (actor,key,kind) in scan.effects41(){
            if !matches!(kind,11|12|21|22)||st.is_deleted(actor)||st.flag_of(actor,p2_vm::Prop::bOnFire){continue}
            let trail=kind>=21;
            let Some(id)=st.objects_of(actor,"Emitters").flatten().next() else {continue};
            if st.flag_of(id,p2_vm::Prop::Disabled){continue}
            let idx=if let Some(i)=self.tracks.iter().position(|t|t.key==key && t.actor==actor&&t.id==id){i}
                else{
                    if self.tracks.len()>=192 || (trail && !self.events.iter().any(|e|matches!(e,Cmd::Spawn{emitter,..} if *emitter==id))){continue}
                    self.tracks.push(Emitter::new(vm,actor,id,key,now,trail));self.tracks.len()-1
                };
            let tr=&mut self.tracks[idx];
            tr.visited=true;
            tr.drops.retain(|d|now-d.born<tr.life);
            for &ev in &self.events{
                match ev{
                    Cmd::Reset(e,_) if e==id=>{tr.drops.clear();tr.next=now;},
                    Cmd::Kill(e) if e==id||e==actor=>tr.drops.clear(),
                    Cmd::CapTime{emitter,time} if emitter==id=>{
                        for d in &mut tr.drops{d.born=d.born.min(now-time.clamp(0.,tr.life));}
                    }
                    Cmd::Spawn{emitter,line:Some([start,_]),..} if emitter==id && trail=>{
                        // LineStart is already advanced per sample. Adding the batch offset
                        // again would double the step whenever more than one drops per tick.
                        tr.emit(start.into(),tr.size,now,if kind==21{3}else{4});
                    }
                    _=>{}
                }
            }
            if !trail && now>=tr.next && st.flag_of(id,"RespawnDeadParticles"){
                let mut size=["Min","Max"].map(|a|field(vm,id,&["StartSizeRange","X",a]));
                if size[0]<=0. || size[1]<size[0]{size=[st.float_of(actor,"UseColRadius");2];}
                let pos=st.location(actor).into();
                let period=tr.life/tr.capacity as f32;
                if tr.next<now-tr.life{tr.next=now;}
                for _ in 0..tr.capacity{
                    if tr.next>now{break}
                    tr.emit(pos,size,tr.next,kind-11);tr.next+=period;
                }
            }
            tr.draw(now,&mut self.visible,eye);
        }
        self.tracks.retain(|tr|tr.visited);
        self.events.clear();
        #[cfg(target_os="vita")]
        unsafe{
            unsafe extern "C"{fn scene_wet62(p:*const Draw,n:u32);}
            scene_wet62(self.visible.as_ptr(),self.visible.len() as u32);
        }
    }
}



