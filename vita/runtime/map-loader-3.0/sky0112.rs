use p2_math::Vector;
use p2_package::{Reader, TagValue};
use p2_script::class_name;
use std::collections::{HashMap, HashSet};

const SIZE: usize = 256;
const CAP_FACES: usize = 3072;
const CAP_TEXELS: usize = 3 * 1024 * 1024;
type Export = (PackageId, usize);

#[derive(Clone, Copy, PartialEq, Eq)]
enum Blend { Solid, Alpha, Mask, Screen, Add }

struct Image {
    picture: Pic57,
    domain: [u32;2],
    blend: Blend,
    scale: [f32; 2],
    offset: [f32; 2],
}

impl Image {
    fn sample(&self, uv: [f32; 2], pixels: bool) -> [u8; 4] {
        let (w,h,ref data) = self.picture;
        let size = [w,h];
        let p = std::array::from_fn::<_,2,_>(|i| {
            let v = (uv[i] / if pixels { self.domain[i] as f32 } else { 1. }) * self.scale[i] + self.offset[i];
            v.rem_euclid(1.) * size[i] as f32 - 0.5
        });
        let (x,y) = (p[0].floor() as i32,p[1].floor() as i32);
        let at = |i:i32,j:i32| data[(j.rem_euclid(h as i32) as u32*w+i.rem_euclid(w as i32) as u32) as usize];
        let c = [at(x,y),at(x+1,y),at(x,y+1),at(x+1,y+1)];
        let a = p[0] - x as f32;
        let b = p[1] - y as f32;
        std::array::from_fn(|i| {
            let top = c[0][i] as f32 * (1.-a) + c[1][i] as f32 * a;
            let bottom = c[2][i] as f32 * (1.-a) + c[3][i] as f32 * a;
            (top*(1.-b)+bottom*b).round() as u8
        })
    }
}

struct Face {
    a: Vector,
    plane: Vector,
    plane_dist: f32,
    sides: [Vector; 3],
    edge1: Vector,
    edge2: Vector,
    uv: [[f32;2];3],
    mat: usize,
    pixels: bool,
    poly_blend: Option<Blend>,
    octants: u8,
}

impl Face {
    fn new(pos: [Vector;3], uv: [[f32;2];3], mat:usize, pixels:bool, poly_blend:Option<Blend>) -> Option<Self> {
        let [a,b,c] = pos;
        let plane = (b-a).cross(c-a);
        let plane_dist = plane.dot(a);
        if !plane_dist.is_finite() || plane_dist.abs() < 0.001 ||
            !uv.iter().flatten().all(|v|v.is_finite()) { return None }
        let sign = plane_dist.signum();
        let sides = [a.cross(b)*sign,b.cross(c)*sign,c.cross(a)*sign];
        let nn = plane.size_squared();
        // Keep triangles touching/crossing an axis plane on both sides.
        // Leave an epsilon for the edge predicate in distance().
        let mut octants = 0u8;
        let positions = pos.map(<[f32;3]>::from);
        for octant in 0..8 {
            let outside = (0..3).any(|axis| {
                let sign = if octant & (1<<axis)==0 { 1. } else { -1. };
                positions.iter().all(|v|sign*v[axis]< -0.01)
            });
            if !outside { octants |= 1<<octant; }
        }
        Some(Self { a,plane,plane_dist,sides,
            edge1:(c-a).cross(plane)*(1./nn),edge2:plane.cross(b-a)*(1./nn),
            uv,mat,pixels,poly_blend,octants })
    }

    fn distance(&self, direction:Vector) -> Option<f32> {
        let d = self.plane_dist / self.plane.dot(direction);
        (d.is_finite() && d>0. && self.sides.iter().all(|s|s.dot(direction)>=-0.01)).then_some(d)
    }

    fn color(&self, direction:Vector, d:f32, image:&Image) -> [u8;4] {
        let p = direction*d-self.a;
        let u = p.dot(self.edge1);
        let v = p.dot(self.edge2);
        image.sample(std::array::from_fn(|i| (1.-u-v)*self.uv[0][i]+u*self.uv[1][i]+v*self.uv[2][i]), self.pixels)
    }
}

struct Sky {
    faces: Vec<Face>,
    images: Vec<Image>,
    resolved: HashMap<Export, Option<usize>>,
    triggered: HashSet<Export>,
    day: usize,
    texels: usize,
    yaw: i32,
}

impl Sky {
    fn texture(&mut self, loader: &mut Loader, id: PackageId, reference: i32) -> Option<usize> {
        let resolved = resolve(loader,id,reference)?;
        if let Some(&known) = self.resolved.get(&resolved) { return known }
        let found = self.read_material(loader,resolved);
        self.resolved.insert(resolved,found);
        found
    }

    fn read_material(&mut self, loader: &mut Loader, initial: Export) -> Option<usize> {
        let mut current = initial;
        let mut blend = None;
        let mut scale = [1.,1.];
        let mut offset = [0.,0.];
        for _ in 0..12 {
            let (id,index) = current;
            let pkg = loader.package(id);
            let name = class_name(&pkg.package, pkg.package.exports.get(index)?);
            if matches!(name,"Texture"|"ConstantColor") {
                let ((w,h,data),domain) = if name=="ConstantColor" {
                    let obj=read_object(loader,id,index)?;
                    let color=match obj.property(&pkg.package,"Color") {
                        Some(TagValue::Struct{data,..}) if data.len()==4=>[data[2],data[1],data[0],data[3]],
                        _=>[255;4],
                    };
                    ((1,1,vec![color]),[1,1])
                }else{sky_pixels0112(loader,id,index,512).ok()?};
                if !w.is_power_of_two() || !h.is_power_of_two() || (w as usize).checked_mul(h as usize)? != data.len()
                    || data.len()>CAP_TEXELS-self.texels { return None }
                self.texels += data.len();
                let blend=blend.unwrap_or_else(|| {
                    if name!="Texture" {return Blend::Solid}
                    let object=read_object(loader,id,index);
                    let flag=|key| object.as_ref().is_some_and(|o|
                        matches!(o.property(&pkg.package,key),Some(TagValue::Bool(true))));
                    if flag("bAlphaTexture") {Blend::Alpha}
                    else if flag("bMasked") {Blend::Mask}
                    else {Blend::Solid}
                });
                let index = self.images.len();
                self.images.push(Image{picture:(w,h,data),domain,blend,scale,offset});
                return Some(index)
            }
            let props = pkg.with_export30(index, |p,b,e| p.read_object(b,e))?;
            let prop = |k| props.property(&pkg.package,k);
            let object = |k| match prop(k) { Some(TagValue::Object(i)) => Some(*i), _ => None };
            let number = |k,default| match prop(k) { Some(TagValue::Float(v)) if v.is_finite() => *v, _ => default };
            let r = match name {
                "MaterialSwitch" => {
                    let Some(TagValue::Other{kind:9,data}) = prop("Materials") else { return None };
                    let mut reader = Reader::new(data);
                    let count = reader.count().ok()?;
                    if !(1..=64).contains(&count) { return None }
                    let saved = match prop("Current") {Some(TagValue::Int(i))=>usize::try_from(*i).unwrap_or_default(),_=>0};
                    let select = if self.triggered.contains(&current) {self.day} else {saved};
                    for _ in 0..select.min(count-1) { reader.compact().ok()?; }
                    reader.compact().ok()?
                }
                "FinalBlend" => {
                    if blend.is_none() {
                        let mask=matches!(prop("AlphaTest"),Some(TagValue::Bool(true)));
                        blend = match prop("FrameBufferBlending") {
                            Some(TagValue::Byte(0)) => Some(if mask {Blend::Mask} else {Blend::Solid}),
                            Some(TagValue::Byte(2|3)) => Some(Blend::Alpha),
                            Some(TagValue::Byte(4)) => Some(Blend::Screen),
                            Some(TagValue::Byte(6)) => Some(Blend::Add),
                            Some(TagValue::Byte(7)) => return None,
                            _ => None,
                        };
                        if mask && blend.is_none() { blend=Some(Blend::Mask); }
                    }
                    object("Material")?
                }
                "Shader" => {
                    let diffuse = object("Diffuse")?;
                    if object("Opacity").is_some_and(|v| v==diffuse) && blend.is_none() { blend=Some(Blend::Alpha); }
                    diffuse
                }
                "TexScaler" => {
                    let s = [number("UScale",1.),number("VScale",1.)];
                    if s.iter().any(|k|k.abs()<0.0001) { return None }
                    for i in 0..2 {
                        scale[i] /= s[i];
                        offset[i] /= s[i];
                    }
                    object("Material")?
                }
                "TexPanner" | "TexOscillator" | "TexRotator" => object("Material")?,
                _ => return None,
            };
            current = resolve(loader,id,r)?;
        }
        None
    }

    fn render(&self) -> Result500<Vec<u8>> {
        if self.faces.is_empty() || self.faces.len()>CAP_FACES { return Err("unsupported sky geometry".into()) }
        let mut out = Vec::with_capacity(SIZE*SIZE*2);
        let mut miss = 0;
        let mut upper = 0;
        let mut hits = Vec::with_capacity(self.faces.len());
        let bins:[Vec<_>;8]=std::array::from_fn(|i|
            self.faces.iter().filter(|f| f.octants & (1<<i)!=0).collect()
        );
        for j in 0..SIZE {
            for i in 0..SIZE {
                let (mut x,mut y) = ((i as f32-127.5)/100.,(j as f32-127.5)/100.);
                let len = x.hypot(y);
                if len>1.25 { x*=1.25/len; y*=1.25/len; }
                let radius = x*x+y*y;
                let ray = Vector::new(2.*x,2.*y,1.-radius);
                hits.clear();
                let octant=usize::from(ray.x<0.)|(usize::from(ray.y<0.)<<1)|(usize::from(ray.z<0.)<<2);
                hits.extend(bins[octant].iter().copied().filter_map(|f| f.distance(ray).map(|d|(d,f))));
                hits.sort_unstable_by(|a,b| b.0.total_cmp(&a.0));
                let mut color = [0,0,0,255];
                let mut last = (f32::INFINITY,usize::MAX);
                for &(d,f) in &hits {
                    if f.mat==last.1 && (last.0-d).abs()<=d*0.00001 { continue }
                    last=(d,f.mat);
                    let image = &self.images[f.mat];
                    let sample = f.color(ray,d,image);
                    let op = image.blend;
                    color = match f.poly_blend.unwrap_or(op) {
                        Blend::Solid => sample,
                        Blend::Alpha => blend57(color,sample,sample[3] as f32/255.),
                        Blend::Mask => if sample[3]>=128 {sample} else {color},
                        Blend::Screen => std::array::from_fn(|c| match c {
                            3 => 255, _=>255-(((255-color[c] as u16)*(255-sample[c] as u16)+127)/255) as u8,
                        }),
                        Blend::Add => std::array::from_fn(|c| match c {
                            3 => 255, _=>color[c].saturating_add(sample[c]),
                        }),
                    };
                }
                if radius<1. {
                    upper+=1;
                    miss+=usize::from(hits.is_empty());
                }
                rgb57(&mut out,color);
            }
        }
        if miss*20>upper { return Err(format!("sky coverage {}/{}",upper-miss,upper).into()) }
        Ok(out)
    }
}

fn resolve(loader:&mut Loader, id:PackageId, reference:i32) -> Option<Export> {
    let x = loader.resolve(id, reference).ok()??;
    Some((x.package,x.export?))
}

fn read_object(loader:&Loader,id:PackageId,i:usize)->Option<p2_package::ObjectData>{
    loader.package(id).with_export30(i, |p,b,e|p.read_object(b,e))
}

fn vector(props:&p2_package::ObjectData, pkg:&p2_package::Package,key:&str) -> Option<Vector> {
    let Some(TagValue::Struct{data,..})=props.property(pkg,key) else {return None};
    let mut r=Reader::new(data);
    let v=[r.f32().ok()?,r.f32().ok()?,r.f32().ok()?];
    v.iter().all(|x|x.is_finite()).then_some(v.into())
}

fn actor_rotation(props:&p2_package::ObjectData,pkg:&p2_package::Package) -> p2_math::Rotator {
    if let Some(TagValue::Struct{data,..})=props.property(pkg,"Rotation") {
        let mut r=Reader::new(data);
        return p2_math::Rotator::new(r.i32().unwrap_or_default(),r.i32().unwrap_or_default(),r.i32().unwrap_or_default())
    }
    p2_math::Rotator::new(0,0,0)
}

fn needed(props:&p2_package::ObjectData,pkg:&p2_package::Package,day:i32) -> bool {
    if matches!(props.property(pkg,"bHidden"),Some(TagValue::Bool(true))) {return false}
    let Some(TagValue::Name(group)) = props.property(pkg,"Group") else {return true};
    let group = pkg.name(*group).to_ascii_lowercase();
    let mut days = group.match_indices("day_").filter_map(|(i,_)| group.as_bytes().get(i+4).copied());
    let mut any = false;
    let mut active = false;
    for d in &mut days {
        if d.is_ascii_lowercase() {
            any = true;
            active |= i32::from(d-b'a')==day;
        }
    }
    let destroy = matches!(props.property(pkg,"bDestroyOnDayNeeded"),Some(TagValue::Bool(true)));
    !any || active!=destroy
}

fn zone(model:&Model,pos:Vector) -> u8 {
    let mut index = 0;
    for _ in 0..model.nodes.len() {
        let Some(node) = model.nodes.get(index) else { break };
        let [x,y,z,d] = node.plane;
        let front = Vector::new(x,y,z).dot(pos)>=d;
        let next = if front {node.front} else {node.back};
        if let Some(next)=next { index=next; } else { return node.zones[usize::from(front)] }
    }
    0
}

fn assemble(loader:&mut Loader,map:PackageId,day:i32,switch:usize) -> Result500<Sky> {
    let mut sky=Sky{faces:Vec::new(),images:Vec::new(),resolved:HashMap::new(),
        triggered:HashSet::new(),day:switch,texels:0,yaw:0};
    let pkg = loader.package(map);
    let p=&pkg.package;
    let level = p.exports.iter().find(|e|class_name(p,e)=="Level").ok_or("missing Sky Level")?;
    let level = read_level(p,&pkg.data,level)?;
    let model_index = level.model.checked_sub(1).ok_or("sky model index")? as usize;
    let export=p.exports.get(model_index).ok_or("missing sky model")?;
    let model=read_model_sky0112(p,&pkg.data,export)?;
    let mut sky_camera: Option<(Vector,u8,i32,bool)> = None;
    let mut triggers=Vec::new();
    let mut meshes=Vec::new();
    for (i,e) in p.exports.iter().enumerate() {
        let c=class_name(p,e);
        if c=="SkyZoneInfo" {
            let Some(props)=read_object(loader,map,i) else { continue };
            let Some(pos)=vector(&props,p,"Location") else { continue };
            let z=model.zones.iter().position(|v|v.actor==i as i32+1)
                .and_then(|v|u8::try_from(v).ok()).unwrap_or_else(||zone(&model,pos));
            if z!=0 {
                let detail=matches!(props.property(p,"bHighDetail"),Some(TagValue::Bool(true)));
                if sky_camera.is_none_or(|(_,_,_,previous_detail)| detail || !previous_detail) {
                    sky_camera=Some((pos,z,actor_rotation(&props,p).yaw,detail));
                }
            }
        } else if c=="MaterialTrigger" {
            let Some(o)=read_object(loader,map,i) else { continue };
            if !matches!(o.property(p,"Tag"),Some(TagValue::Name(n)) if p.name(*n).eq_ignore_ascii_case("SkyboxTrigger")) {continue}
            if let Some(TagValue::Other{kind:9,data})=o.property(p,"MaterialsToTrigger") {
                let mut r=Reader::new(data);
                if let Ok(n)=r.count() && n<=64 { triggers.extend((0..n).filter_map(|_|r.compact().ok())); }
            }
        } else if matches!(c,"StaticMeshActor"|"DayBlocker") { meshes.push(i); }
    }
    let (camera,number,yaw,_)=sky_camera.ok_or("no sky camera")?;
    sky.yaw=yaw;
    for r in triggers {
        if let Some(target)=resolve(loader,map,r) { sky.triggered.insert(target); }
    }
    let nodes=&model.nodes;
    for (i,n) in nodes.iter().enumerate() {
        if n.num_vertices<3 || !n.zones.contains(&number) { continue }
        let Some(poly)=model.polygon_sky0112(i) else { continue };
        if poly.poly_flags & (poly_flags::FAKE_BACKDROP|poly_flags::INVISIBLE|poly_flags::PORTAL)!=0 { continue }
        let Some(m)=sky.texture(loader,map,poly.material) else { continue };
        let blend=if poly.poly_flags & poly_flags::TRANSLUCENT!=0 && sky.images[m].blend==Blend::Solid {
            Some(Blend::Screen)
        } else if poly.poly_flags & poly_flags::MASKED!=0 { Some(Blend::Mask) } else { None };
        for indices in fan_triangles(poly.positions.len()) {
            let pos=indices.map(|j|Vector::from(poly.positions[j])-camera);
            let uv=indices.map(|j|poly.uvs[j]);
            if let Some(face)=Face::new(pos,uv,m,true,blend) {sky.faces.push(face);}
        }
        if sky.faces.len()>CAP_FACES {return Err("BSP sky face budget".into())}
    }
    for i in meshes {
        let Some(props)=read_object(loader,map,i) else{continue};
        let p=&loader.package(map).package;
        let Some(pos)=vector(&props,p,"Location") else{continue};
        if !needed(&props,p,day) {continue}
        let local=zone(&model,pos)==number;
        if !local && !matches!(props.property(p,"bUnlit"),Some(TagValue::Bool(true))) { continue }
        let Some(TagValue::Object(reference))=props.property(p,"StaticMesh") else{continue};
        let rotation=actor_rotation(&props,p);
        let pivot=vector(&props,p,"PrePivot").unwrap_or_default();
        let uniform=match props.property(p,"DrawScale") {
            Some(TagValue::Float(v)) if v.is_finite()=>*v, _=>1.,
        };
        let scale=vector(&props,p,"DrawScale3D").unwrap_or(Vector::new(1.,1.,1.))*uniform;
        let mut skins=Vec::new();
        if let Some(TagValue::Other{kind:9,data})=props.property(p,"Skins") {
            let mut r=Reader::new(data);
            if let Ok(n)=r.count() && n<=64 {skins.extend((0..n).map_while(|_|r.compact().ok()));}
        }
        // A placed primitive is visible according to its transformed geometry,
        // not its origin. Imported sky meshes can have large off-centre pivots.
        // For actors outside the SkyZone, open only unlit meshes with a skin
        // from a package already referenced by this sky's BSP. This avoids
        // importing ordinary scenery to determine its bounds.
        if !local && !skins.iter().any(|&r| {
            loader.loaded_export(map,r).is_some_and(|(id,_)|sky.resolved.keys().any(|&(owner,_)|id==owner))
        }) {continue}
        let Some((id,idx))=resolve(loader,map,*reference) else {continue};
        let pkg=loader.package(id);
        if pkg.package.exports[idx].serial_size>2*1024*1024 {continue}
        let Some((mesh,materials))=pkg.with_export30(idx, |p,b,e| {
            Ok::<_,p2_assets::Error>((read_static_mesh(p,b,e)?,read_static_mesh_materials(p,b,e)?))
        }) else {continue};
        let Some(uv)=mesh.uvs.first() else {continue};
        if uv.len()!=mesh.positions.len() || uv.is_empty() {continue}
        let positions=mesh.positions.iter().map(|&v| {
            let v=Vector::from(v)-pivot;
            pos+rotation.rotate(Vector::new(v.x*scale.x,v.y*scale.y,v.z*scale.z))
        }).collect::<Vec<_>>();
        if !local {
            let mut min=[f32::INFINITY;3];
            let mut max=[f32::NEG_INFINITY;3];
            for v in positions.iter().copied().map(<[f32;3]>::from) {
                for axis in 0..3 {
                    min[axis]=min[axis].min(v[axis]);
                    max[axis]=max[axis].max(v[axis]);
                }
            }
            let center=Vector::from(std::array::from_fn(|axis|(min[axis]+max[axis])*0.5));
            let bounds_touch=(0..8).any(|corner| {
                let v=std::array::from_fn(|axis| if corner & (1<<axis)==0 {min[axis]} else {max[axis]});
                zone(&model,Vector::from(v))==number
            });
            if zone(&model,center)!=number && !bounds_touch &&
                !positions.iter().any(|&v|zone(&model,v)==number) { continue }
        }
        for (slot,section) in mesh.sections.iter().enumerate() {
            let Some(m)=skins.get(slot).copied().filter(|v|*v!=0).and_then(|r|sky.texture(loader,map,r))
                .or_else(|| materials.get(slot).and_then(|r|sky.texture(loader,id,*r))) else {continue};
            for face in 0..usize::from(section.num_primitives) {
                let start=usize::from(section.first_index)+if section.is_strip {face} else {3*face};
                let Some(tri)=mesh.indices.get(start..start+3) else {break};
                let ids=[tri[0] as usize,tri[1] as usize,tri[2] as usize];
                if ids.iter().any(|&i| i>=uv.len()) {continue}
                let pos=ids.map(|i| positions[i]-camera);
                if let Some(face)=Face::new(pos,ids.map(|i|uv[i]),m,false,None) {sky.faces.push(face);}
                if sky.faces.len()>CAP_FACES {return Err("mesh sky face budget".into())}
            }
        }
    }
    Ok(sky)
}

pub(crate) fn sky0112(root:&Path, map:&str, day:i32, campaign:i32, apoc:bool) -> Result500<(Vec<u8>,i32)> {
    let paths = ["Maps/*.fuk","Textures/*.utx","StaticMeshes/*.usx","System/*.u"];
    let mut filters=Vec::new();
    if campaign==3 { filters.extend(paths.iter().map(|p|format!("Paradise Lost/{p}"))); }
    filters.extend(paths.iter().map(ToString::to_string));
    let mut loader=Loader::new(root,&filters)?;
    loader.graphics500=true;
    loader.load("Core")?;
    loader.load("Engine")?;
    let id=loader.load(map)?;
    if !loader.package(id).path.extension().is_some_and(|s|s.eq_ignore_ascii_case("fuk")) {return Err("sky map extension".into())}
    let switch = if campaign==2 && day>=7 {day-7} else if campaign==2 && day>=5 {day-5} else {day};
    let switch = (switch+i32::from(apoc)).clamp(0,63) as usize;
    let sky=assemble(&mut loader,id,day,switch)?;
    let result=sky.render();
    report_line!("SKY0112 map={map} day={day} switch={switch} trigger={} faces={} textures={} status={}",
        sky.triggered.len(),sky.faces.len(),sky.images.len(),if result.is_ok() {"ready"} else {"fallback"});
    result.map(|pixels|(pixels,sky.yaw))
}

/// # Safety
/// Both strings must remain readable and NUL-terminated, and yaw must be writable.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ui500_open_sky0112(root:*const std::ffi::c_char,map:*const std::ffi::c_char,
    day:i32,campaign:i32,apoc:i32,yaw:*mut i32) -> *mut Stream500 {
    if root.is_null() || map.is_null() || yaw.is_null() { return std::ptr::null_mut() }
    let ptr = |s| unsafe{std::ffi::CStr::from_ptr(s)}.to_str();
    let (Ok(root),Ok(map))=(ptr(root),ptr(map)) else { return std::ptr::null_mut() };
    match sky0112(Path::new(root),map,day.clamp(0,30),campaign,apoc!=0) {
        Ok((bytes,angle))=>{
            unsafe{*yaw=angle;}
            Box::into_raw(Box::new(Stream500{bytes,cursor:0}))
        }
        Err(error)=>{
            report_line!("SKY0112 unavailable map={map}: {error}");
            std::ptr::null_mut()
        }
    }
}
