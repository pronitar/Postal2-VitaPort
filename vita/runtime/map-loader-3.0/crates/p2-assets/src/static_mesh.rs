use std::sync::{Arc, LazyLock};

use p2_package::{Export, Package, Reader};
use p2_script::{FieldLayout, StoredValue, StructLayout, Type, read_properties};

use crate::Error;
use crate::read::{array, count, invalid, skip_array, skip_box, skip_lazy_array, skip_primitive, vec3};
use crate::terrain::member;

const MATERIAL: &str = "Material";
const MATERIALS: &str = "Materials";
const USE_SIMPLE_LINE_COLLISION: &str = "UseSimpleLineCollision";
const USE_SIMPLE_BOX_COLLISION: &str = "UseSimpleBoxCollision";
const USE_SIMPLE_KARMA_COLLISION: &str = "UseSimpleKarmaCollision";
const USE_VERTEX_COLOR: &str = "UseVertexColor";

static STATIC_MESH_LAYOUT: LazyLock<StructLayout> = LazyLock::new(|| {
    let field = |name: &str, ty| FieldLayout { name: Arc::from(name), array_dim: 1, flags: 0, ty };
    let material = StructLayout::new("StaticMeshMaterial".to_owned(), vec![field(MATERIAL, Type::Object), field("EnableCollision", Type::Bool)], 0, None);
    let properties = vec![
        field(USE_SIMPLE_LINE_COLLISION, Type::Bool),
        field(USE_SIMPLE_BOX_COLLISION, Type::Bool),
        field(USE_SIMPLE_KARMA_COLLISION, Type::Bool),
        field(USE_VERTEX_COLOR, Type::Bool),
        field(MATERIALS, Type::Array(Box::new(Type::Struct(Arc::new(material))))),
    ];
    StructLayout::new("StaticMesh".to_owned(), properties, 0, None)
});

#[derive(Debug, Clone, Default)]
#[expect(clippy::struct_excessive_bools, reason = "mirrors the mesh's saved collision flags")]
pub struct StaticMesh {
    pub sections: Vec<MeshSection>,
    pub positions: Vec<[f32; 3]>,
    pub normals: Vec<[f32; 3]>,
    pub colors: Vec<[u8; 4]>,
    pub use_vertex_color: bool,
    pub uvs: Vec<Vec<[f32; 2]>>,
    pub indices: Vec<u16>,
    pub collision_model: i32,
    pub collision_triangles: Vec<[u32; 3]>,
    pub collision_materials: Vec<u32>,
    pub collision_nodes: usize,
    pub use_simple_box_collision: bool,
    pub use_simple_line_collision: bool,
    pub use_simple_karma_collision: bool,
    pub physics_props: i32,
}

#[derive(Debug, Clone, Copy)]
pub struct MeshSection {
    pub is_strip: bool,
    pub first_index: u16,
    pub min_vertex_index: u16,
    pub max_vertex_index: u16,
    pub num_triangles: u16,
    pub num_primitives: u16,
}

pub fn read_static_mesh(pkg: &Package, file: &[u8], export: &Export) -> Result<StaticMesh, Error> {
    read_mesh500::<false>(pkg,file,export,false)
}
// Start at the original export offset. Keep the serialized BVH count. Runtime builds its own tree from triangle data.
pub fn read_static_mesh_prefix500(pkg:&Package,file:&[u8],export:&Export)->Result<StaticMesh,Error>{
    if file.len()>export.serial_size{return Err(invalid("USX prefix",file.len()))}
    let mut entry=export.clone();
    entry.serial_size=file.len();
    read_mesh500::<false>(pkg,file,&entry,true)
}
// Same bounds and tail validation. Render-only arrays are not materialized.
pub fn read_collision94(pkg: &Package, file: &[u8], export: &Export) -> Result<StaticMesh, Error> {
    read_mesh500::<true>(pkg,file,export,false)
}
// Start at the original export offset. Keep the serialized BVH count. Runtime builds its own tree from triangle data.
pub fn read_collision94_prefix500(pkg:&Package,file:&[u8],export:&Export)->Result<StaticMesh,Error>{
    if file.len()>export.serial_size{return Err(invalid("USX prefix",file.len()))}
    let mut entry=export.clone();
    entry.serial_size=file.len();
    read_mesh500::<true>(pkg,file,&entry,true)
}
fn read_mesh500<const COLLISION: bool>(pkg:&Package,file:&[u8],export:&Export,prefix:bool)->Result<StaticMesh,Error>{
    let mut r = pkg.export_reader(file, export)?;
    let properties = read_properties(pkg, &mut r, &STATIC_MESH_LAYOUT)?;
    let r = &mut r;
    let flag = |name: &str, default: bool| match member(&properties, name) {
        Some(&StoredValue::Bool(value)) => value,
        _ => default,
    };
    let use_vertex_color = flag(USE_VERTEX_COLOR, false);
    let use_simple_box_collision = flag(USE_SIMPLE_BOX_COLLISION, true);
    let use_simple_line_collision = flag(USE_SIMPLE_LINE_COLLISION, false);
    let use_simple_karma_collision = flag(USE_SIMPLE_KARMA_COLLISION, true);

    skip_primitive(r)?;

    let sections = if COLLISION { skip_array(r, 14)?; Vec::new() } else { array(r, read_mesh_section)? };
    skip_box(r)?;
    let mut normals = Vec::new();
    let positions = array(r, |r| {
        let p = vec3(r)?;
        if COLLISION { r.bytes(12)?; } else { normals.push(vec3(r)?); }
        Ok(p)
    })?;
    r.i32()?;
    let colors = if COLLISION { skip_array(r, 4)?; Vec::new() } else { array(r, |r| Ok(r.array::<4>()?))? };
    r.i32()?;
    skip_array(r, 4)?;
    r.i32()?;
    let uvs = if COLLISION {
        for _ in 0..count(r)? { skip_array(r, 8)?; r.bytes(8)?; }
        Vec::new()
    } else {
        array(r, |r| {
            let uvs = array(r, |r| Ok([r.f32()?, r.f32()?]))?;
            r.bytes(8)?;
            Ok(uvs)
        })?
    };
    let indices = if COLLISION { skip_array(r, 2)?; Vec::new() } else { array(r, |r| Ok(r.u16()?))? };
    r.i32()?;
    skip_array(r, 2)?;
    r.i32()?;

    let collision_model = r.compact()?;
    let (collision_triangles, collision_materials) = array(r, |r| {
        r.bytes(64)?;
        let vertices = [count(r)?, count(r)?, count(r)?].map(|i| i as u32);
        Ok((vertices, count(r)? as u32))
    })?
    .into_iter()
    .unzip();
    let collision_nodes = if prefix { count(r)? } else { array(r, |r| {
        (0..4).try_for_each(|_| r.compact().map(drop))?;
        skip_box(r)
    })?
    .len() };
    let physics_props=if prefix{0}else{
        skip_lazy_array(r)?;
        r.i32()?;
        let props=r.compact()?;
        if !r.at_end(){return Err(invalid("static mesh end",r.pos()))}
        props
    };
    Ok(StaticMesh {
        sections,
        positions,
        normals,
        colors,
        use_vertex_color,
        uvs,
        indices,
        collision_model,
        collision_triangles,
        collision_materials,
        collision_nodes,
        use_simple_box_collision,
        use_simple_line_collision,
        use_simple_karma_collision,
        physics_props,
    })
}

pub fn read_static_mesh_materials(pkg: &Package, file: &[u8], export: &Export) -> Result<Vec<i32>, Error> {
    let mut r = pkg.export_reader(file, export)?;
    let properties = read_properties(pkg, &mut r, &STATIC_MESH_LAYOUT)?;
    let Some(StoredValue::Array(materials)) = member(&properties, MATERIALS) else {
        return Ok(Vec::new());
    };
    let reference = |element: &StoredValue| match element {
        StoredValue::Struct(members) => match member(members, MATERIAL) {
            Some(&StoredValue::Object(index)) => index,
            _ => 0,
        },
        _ => 0,
    };
    Ok(materials.iter().map(reference).collect())
}

#[derive(Debug, Clone, Default)]
pub struct StaticMeshInstance {
    pub colors: Vec<[u8; 4]>,
    pub lights: Vec<StaticMeshLight>,
}

#[derive(Debug, Clone)]
pub struct StaticMeshLight {
    pub actor: i32,
    pub visibility: Vec<u8>,
    pub applied: bool,
}

impl StaticMeshLight {
    pub fn reaches(&self, index: usize) -> bool {
        self.visibility.get(index / 8).is_some_and(|bits| bits & (1 << (index % 8)) != 0)
    }
}

pub fn read_static_mesh_instance(pkg: &Package, file: &[u8], export: &Export) -> Result<StaticMeshInstance, Error> {
    let mut r = pkg.native_reader(file, export)?;
    let r = &mut r;
    let colors = array(r, |r| Ok(r.array::<4>()?))?;
    r.i32()?;
    let lights = array(r, |r| {
        let actor = r.compact()?;
        let visibility_bytes = count(r)?;
        let visibility = r.bytes(visibility_bytes)?.to_vec();
        let applied = r.i32()? != 0;
        Ok(StaticMeshLight { actor, visibility, applied })
    })?;
    if !r.at_end() {
        return Err(invalid("static mesh instance end", r.pos()));
    }
    Ok(StaticMeshInstance { colors, lights })
}

fn read_mesh_section(r: &mut Reader) -> Result<MeshSection, Error> {
    Ok(MeshSection {
        is_strip: r.i32()? != 0,
        first_index: r.u16()?,
        min_vertex_index: r.u16()?,
        max_vertex_index: r.u16()?,
        num_triangles: r.u16()?,
        num_primitives: r.u16()?,
    })
}

// Static display path only. Physics and visibility still read the complete source
// mesh using the regular reader. One instance may override its own skin.
pub struct DisplayMesh518 {
    pub sections: Vec<MeshSection>,
    pub positions: Vec<[f32;3]>,
    pub normals: Vec<[f32;3]>,
    pub colors018: Vec<[u8;4]>,
    pub uv0: Vec<[f32;2]>,
    pub indices: Vec<u16>,
    pub materials: Vec<i32>,
}
impl DisplayMesh518 {
    pub fn bytes518(&self)->usize{
        self.sections.capacity()*size_of::<MeshSection>() + self.positions.capacity()*12 +
        self.normals.capacity()*12 + self.colors018.capacity()*4 + self.uv0.capacity()*8 + self.indices.capacity()*2 + self.materials.capacity()*4
    }
}
pub fn read_display518(pkg:&Package, file:&[u8], export:&Export, lighting:bool)->Result<DisplayMesh518,Error>{
    let mut r=pkg.export_reader(file,export)?;
    let props=read_properties(pkg,&mut r,&STATIC_MESH_LAYOUT)?;
    let materials=match member(&props,MATERIALS) {
        Some(StoredValue::Array(items))=>items.iter().map(|item|match item {
            StoredValue::Struct(m)=>match member(m,MATERIAL) {
                Some(&StoredValue::Object(i))=>i,_=>0,
            },_=>0,
        }).collect(),
        _=>Vec::new(),
    };
    skip_primitive(&mut r)?;
    let sections=array(&mut r,read_mesh_section)?;
    skip_box(&mut r)?;
    let vertices = count(&mut r)?;
    if vertices > r.remaining() / 24 { return Err(invalid("static mesh display vertices", r.pos())); }
    let lighting = lighting && vertices <= 65_536;
    let mut positions = Vec::new();
    positions.try_reserve_exact(vertices).map_err(|_| invalid("asset memory", r.pos()))?;
    let mut normals = Vec::new();
    if lighting {
        normals.try_reserve_exact(vertices).map_err(|_| invalid("asset memory", r.pos()))?;
    }
    for _ in 0..vertices {
        positions.push(vec3(&mut r)?);
        if lighting { normals.push(vec3(&mut r)?); } else { r.bytes(12)?; }
    }
    r.i32()?;
    let colors018 = if lighting && matches!(member(&props, USE_VERTEX_COLOR), Some(StoredValue::Bool(true))) {
        array(&mut r, |r| Ok(r.array::<4>()?))?
    } else {
        skip_array(&mut r,4)?;
        Vec::new()
    };
    let colors018 = if colors018.len() == vertices { colors018 } else { Vec::new() };
    r.i32()?;
    skip_array(&mut r,4)?;
    r.i32()?;
    let streams=count(&mut r)?;
    let mut uv0=Vec::new();
    for stream in 0..streams {
        if stream==0 {uv0=array(&mut r,|r|Ok([r.f32()?,r.f32()?]))?;}
        else {skip_array(&mut r,8)?;}
        r.bytes(8)?;
    }
    let indices=array(&mut r,|r|Ok(r.u16()?))?;
    Ok(DisplayMesh518{sections,positions,normals,colors018,uv0,indices,materials})
}
