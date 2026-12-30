// Read the running Fx emitter instances. Reposition updates the spawn offset,
// never the position of a particle that has already left the nozzle.
use super::{GameVm,Session,actors,field,pick,mix,valid};
use p2_vm::{ObjectId,Value};
#[repr(C)]
#[derive(Clone,Copy,Default)]
struct Sprite {
    pos:[f32;3],normal:[f32;3],width:f32,height:f32,alpha:f32,
    tile:u32,row:u32,rows:u32,direction:u32,
}
const _:()=assert!(std::mem::size_of::<Sprite>()==52);
struct Particle{
    sprite:Sprite,birth:f32,life:f32,velocity:[f32;3],loss:[f32;3],last:f32,
}
fn range(vm:&GameVm,id:ObjectId,name:&str)->[[f32;2];3]{
    ["X","Y","Z"].map(|a|["Min","Max"].map(|b|field(vm,id,&[name,a,b])))
}
fn scale(points:&[(f32,f32)],u:f32)->f32{
    if points.is_empty(){return 1.}
    let (mut t0,mut f)=(0.,0.);
    for &(t,k) in points{
        if t>u && t>t0{return f+(k-f)*(u-t0)/(t-t0)}
        t0=t;f=k;
    }
    f
}
struct Layer{
    owner:ObjectId,id:ObjectId,key:u32,tile:u32,active:bool,visited:bool,
    count:usize,life:[f32;2],period:f32,direction:u32,rows:u32,random:bool,
    size:[[f32;2];3],spread:[[f32;2];3],velocity:[[f32;2];3],loss:[[f32;2];3],
    scale:Vec<(f32,f32)>,fade_in:f32,fade_out:f32,normal:[f32;3],
    seq:u32,next:f32,particles:Vec<Particle>,
}
impl Layer{
    fn new(vm:&GameVm,owner:ObjectId,id:ObjectId,key:u32,tile:u32,now:f32)->Self{
        let st=&vm.store;
        let life=["Min","Max"].map(|k|field(vm,id,&["LifetimeRange",k]).clamp(0.01,10.));
        let count=st.int_of(id,p2_vm::Prop::MaxParticles).clamp(1,64) as usize;
        let mut size=range(vm,id,"StartSizeRange");
        let direction=st.byte_of(id,"UseDirectionAs") as u32;
        // These particle definitions use X for the radius of a regular sprite.
        // PTDU_Up splash textures specify a separate vertical range.
        if direction!=1 || st.flag_of(id,"UniformSize"){size[1]=size[0];}
        let mut scale=Vec::new();
        if st.flag_of(id,"UseSizeScale") && let Some(Value::Array(rows))=st.get(id,"SizeScale"){
            for row in rows.iter().take(12){
                if let Value::Struct(v)=row && let [Value::Float(t),Value::Float(k),..]=v.as_slice()
                    && t.is_finite() && k.is_finite(){scale.push((*t,*k));}
            }
        }
        let mut normal=[0.,0.,1.];
        if tile<8{
            let mut a=st.location(owner);let mut b=a;a.z+=8.;b.z-=64.;
            if let Some(h)=vm.trace_world(a,b,a*0.){
                let n:[f32;3]=h.normal.into();
                if valid(n)&&n[2]>=0.55{normal=n;}
            }
        }
        let rate=st.float_of(id,"ParticlesPerSecond");
        let period=if rate>0.{1./rate}else{(life[0]+life[1])*0.5/count as f32};
        Self{owner,id,key,tile,visited:true,active:false,count,life,period:period.max(0.001),direction,
            rows:st.int_of(id,"TextureVSubdivisions").clamp(1,16) as u32,
            random:st.flag_of(id,"UseRandomSubdivision"),size,spread:range(vm,id,"StartLocationRange"),
            velocity:range(vm,id,"StartVelocityRange"),loss:range(vm,id,"VelocityLossRange"),
            scale,fade_in:if st.flag_of(id,"FadeIn"){st.float_of(id,"FadeInEndTime")}else{0.},
            fade_out:if st.flag_of(id,"FadeOut"){st.float_of(id,"FadeOutStartTime")}else{f32::INFINITY},
            normal,seq:0,next:now,particles:Vec::new()}
    }
    fn update(&mut self,vm:&GameVm,now:f32,out:&mut Vec<Sprite>){
        let st=&vm.store;
        let id=self.id;
        self.visited=true;
        self.particles.retain(|p|now-p.birth<p.life);
        let emit=st.flag_of(id,"RespawnDeadParticles");
        let initial=self.tile>=10 && self.seq<self.count as u32;
        let enabled=!st.is_a(id,"SuperSpriteEmitter") || st.flag_of(id,"AllowParticleSpawn");
        let spawn=!st.flag_of(id,p2_vm::Prop::Disabled) && enabled && (emit||initial);
        if self.tile>=10{
            self.spread=range(vm,id,"StartLocationRange");
            if self.tile==10{self.size=range(vm,id,"StartSizeRange");}
        }
        if spawn && !self.active{self.next=now;}
        self.active=spawn;
        if spawn && self.next<=now{
            let offset=st.vector(id,p2_vm::Prop::StartLocationOffset);
            let origin:[f32;3]=(st.location(self.owner)+offset).into();
            // The original FitToNormal changes these ranges for each new impact.
            if self.tile>=8{self.velocity=range(vm,id,"StartVelocityRange");}
            if now-self.next>self.life[1]{self.next=now;}
            for _ in 0..self.count{
                if self.next>now{break}
                if !emit && self.seq>=self.count as u32{break}
                let rate=if self.tile>=10 && self.seq<self.count as u32{st.float_of(id,"InitialParticlesPerSecond")}else{0.};
                let birth=self.next;self.next+=if rate>0.{1./rate}else{self.period};
                if self.particles.len()>=self.count{break}
                self.seq=self.seq.wrapping_add(1);
                let key=self.key.wrapping_mul(719)^self.seq.wrapping_mul(1949)^self.tile.wrapping_mul(1373);
                let life=pick(key,self.life);
                let mut pos=origin;
                let mut velocity=[0.;3];let mut loss=[0.;3];
                for j in 0..3{
                    pos[j]+=pick(key^(21+j as u32),self.spread[j]);
                    velocity[j]=pick(key^(51+j as u32),self.velocity[j]);
                    loss[j]=pick(key^(81+j as u32),self.loss[j]).clamp(0.,100.);
                }
                let row=((mix(key^121)*self.rows as f32) as u32).min(self.rows-1);
                let width=pick(key^125,self.size[0]);
                let height=if self.direction==1{pick(key^126,self.size[1])}else{width};
                let sprite=Sprite{pos,normal:self.normal,width,height,alpha:1.,tile:self.tile,row,rows:self.rows,direction:self.direction};
                self.particles.push(Particle{sprite,birth,life,velocity,loss,last:birth});
            }
        }
        for p in &mut self.particles{
            let age=now-p.birth;
            if age<0. || age>=p.life{continue}
            // UE2 VelocityLossRange is specified per axis, per second. Advance
            // with bounded substeps if the game drops a frame or changes speed.
            let mut delta=(now-p.last).max(0.);
            p.last=now;
            while delta>0.{
                let dt=delta.min(1./60.);
                for j in 0..3{
                    p.sprite.pos[j]+=p.velocity[j]*dt;
                    p.velocity[j]*=(1.-p.loss[j]*dt).max(0.);
                }
                delta-=dt;
            }
            let mut v=p.sprite;
            let u=age/p.life;
            if !self.random{v.row=((u*v.rows as f32) as u32).min(v.rows-1);}
            if self.fade_in>0.{v.alpha=(age/self.fade_in).min(1.);}
            if self.fade_out<p.life && age>self.fade_out{v.alpha*=(p.life-age)/(p.life-self.fade_out);}
            if self.tile==10 {
                // Both columns of the 2x4 wisp sheet, animated in row order.
                let cell=((u*(v.rows*2) as f32) as u32).min(v.rows*2-1);
                v.row=cell/2;v.tile+=cell&1;
                v.alpha*=1.-u;
            }else if self.tile==12{v.alpha*=1.-u;}
            let k=scale(&self.scale,u);
            v.width*=k;v.height*=k;
            if v.width>0.001 && v.width<=512. && v.height>0.001 && v.height<=512. && v.alpha>0.001
                && v.pos.iter().all(|x|x.is_finite()) && out.len()<256{out.push(v);}
        }
    }
}
#[derive(Default)]
pub(super) struct Foam{layers:Vec<Layer>,out:Vec<Sprite>,last:f32}
impl Foam{
    pub fn frame(&mut self,s:&Session,scan:&actors::ActorScanner,now:f32,eye:[f32;3]){
        let vm=&s.vm;let st=&vm.store;
        if now<self.last{self.layers.clear();}
        self.last=now;self.out.clear();
        for l in &mut self.layers{l.visited=false;}
        for (actor,key,kind) in scan.effects41(){
            if !matches!(kind,15|16|27|28|31) || st.is_deleted(actor){continue}
            let owner=if kind<20{
                let Some(f)=st.object_of(actor,"FSplash") else {continue};
                if st.is_deleted(f){continue}
                f
            }else{actor};
            let pos:[f32;3]=st.location(owner).into();
            if pos.iter().zip(eye).any(|(x,y)|!x.is_finite()||(*x-y).abs()>900.){continue}
            for (slot,e) in st.objects_of(owner,"Emitters").take(3).enumerate(){
                let Some(id)=e else{continue};
                let tile=match (kind,slot){(27,0)=>4,(28,0)=>2,(28,1)=>3,(28,2)=>5,(15,0)=>9,(16,0)=>8,(31,0)=>10,(31,1|2)=>12,_=>continue};
                let idx=if let Some(i)=self.layers.iter().position(|l|l.id==id && l.owner==owner && l.key==key){i}
                    else{
                        if self.layers.len()>=32{continue}
                        self.layers.push(Layer::new(vm,owner,id,key,tile,now));self.layers.len()-1
                    };
                self.layers[idx].update(vm,now,&mut self.out);
            }
        }
        self.layers.retain(|l|l.visited);
        #[cfg(target_os="vita")]
        unsafe{
            unsafe extern "C"{fn scene_foam62(p:*const Sprite,n:u32);}
            scene_foam62(self.out.as_ptr(),self.out.len() as u32);
        }
    }
}


