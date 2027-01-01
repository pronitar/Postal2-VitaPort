use p2_assets::*;
use p2_math::Vector;
use p2_package::{Loader, PackageId};
use p2_script::{Objects, Source};
use std::collections::HashMap;

const TEXTURE_SIDE: u32 = 128;
const TEXTURE_BYTES: usize = TEXTURE_SIDE as usize * TEXTURE_SIDE as usize * 4;
const MAX_TEXTURES: usize = 640;

#[derive(Clone, Copy)]
struct Material {
    id: u32,
}
struct Atlas {
    pending: Vec<String>,
    defer: bool,
    pixels: Vec<Vec<u8>>,
    cache: HashMap<(String, i32), Material>,
}

fn source(loader: &Loader, id: PackageId) -> Source<'_> {
    let loaded = loader.package(id);
    Source {
        package: &loaded.package,
        data: &loaded.data,
    }
}

impl Atlas {
    fn lookup(&mut self, loader: &Loader, id: PackageId, reference: i32) -> Material {
        if let Some(&cached) = self
            .cache
            .get(&(loader.package(id).name.to_ascii_lowercase(), reference))
        {
            return cached;
        }
        let material = self
            .decode(loader, id, reference)
            .unwrap_or(Material { id: 0 });
        self.cache.insert(
            (loader.package(id).name.to_ascii_lowercase(), reference),
            material,
        );
        material
    }

    fn decode(
        &mut self,
        loader: &Loader,
        mut id: PackageId,
        mut reference: i32,
    ) -> Option<Material> {
        let mut objects = Objects::new(loader);
        for _ in 0..12 {
            let src = source(loader, id);
            let mut state74=RenderState::default();
            match base_texture(&mut objects, src, reference, &mut state74).ok()? {
                BaseTexture::Import(r) => {
                    if self.defer {
                        let path =
                            p2_package::import_path(src.package, r.unsigned_abs() as usize - 1);
                        if path.contains('.') {
                            self.pending.push(path);
                            return Some(Material {
                                id: (self.pending.len() - 1) as u32 + MAX_TEXTURES as u32,
                            });
                        }
                    }
                    let (next, index) = loader.loaded_export(id, r)?;
                    id = next;
                    reference = index as i32 + 1;
                }
                BaseTexture::Texture(r) => {
                    if let Some(&known) = self
                        .cache
                        .get(&(loader.package(id).name.to_ascii_lowercase(), r))
                    {
                        return Some(known);
                    }
                    let texture = texture500(loader, id, usize::try_from(r - 1).ok()?)?;
                    let palette = texture.palette.and_then(|p| {
                        let (owner, index) = loader.loaded_export(id, p)?;
                        export500(loader, owner, index, read_palette)
                    });
                    let (w, h, pixels) = texture_rgba(&texture, palette.as_deref())?;
                    if w == 0 || h == 0 || self.pixels.len() >= MAX_TEXTURES {
                        return None;
                    }
                    let slot = self.pixels.len() as u32;
                    // Preserve authored smooth opacity, including the two Dervish layers.
                    // RGB-only skins may carry unrelated bytes in the fourth channel.
                    let alpha74=matches!(state74.blending,Some(Blending::Alpha));
                    let mut tile = Vec::with_capacity(TEXTURE_BYTES);
                    for y in 0..TEXTURE_SIDE {
                        for x in 0..TEXTURE_SIDE {
                            let mut rgb = [0u64; 3];let mut a74=0u64;
                            let mut count = 0;
                            let top = y * h / TEXTURE_SIDE;
                            let left = x * w / TEXTURE_SIDE;
                            let bottom = ((y + 1) * h / TEXTURE_SIDE).max(top + 1);
                            let right = ((x + 1) * w / TEXTURE_SIDE).max(left + 1);
                            for row in top..bottom {
                                for col in left..right {
                                    let pixel = pixels[(row * w + col) as usize];
                                    for i in 0..3 {
                                        rgb[i] += pixel[i] as u64;
                                    }
                                    if alpha74{a74+=pixel[3] as u64;}
                                    count += 1;
                                }
                            }
                            tile.extend(rgb.map(|v| (v / count) as u8));
                            tile.push(if alpha74{(a74/count) as u8}else{255});
                        }
                    }
                    self.pixels.push(tile);
                    let material = Material { id: slot };
                    self.cache
                        .insert((loader.package(id).name.to_ascii_lowercase(), r), material);
                    return Some(material);
                }
                _ => return None,
            }
        }
        None
    }
}

fn key(path: &str) -> u32 {
    path.bytes().fold(2166136261u32, |h, b| {
        (h ^ u32::from(b.to_ascii_lowercase())).wrapping_mul(16777619)
    })
}
// PVM4 keeps the GPU geometry layout and appends CPU-only skeletal data.
// Each wedge stores all original influences, in inverse bind coordinates.
// Coordinates are premultiplied by their weight, including the homogeneous w.
fn write_rig(m: &SkeletalMesh, inv: &[pose::Frame], head: Option<usize>) -> Option<Vec<u8>> {
    let mut out = vec![];
    if inv.is_empty() || inv.len() > 1024 {
        return None;
    }
    words(
        &mut out,
        &[inv.len() as u32, head.map_or(u32::MAX, |i| i as u32)],
    );
    if let Some(i) = head {
        let local = inv.get(i)?.then(&frame(m).inverse()?);
        for x in local.axes.into_iter().flatten() {
            if !x.is_finite() {
                return None;
            }
            out.extend(x.to_le_bytes());
        }
    }
    for wedge in &m.wedges {
        let point = wedge.point as usize;
        let pos = *m.positions.get(point)?;
        let influences = m.influences_of(point);
        if influences.is_empty() || influences.len() > 256 {
            return None;
        }
        words(&mut out, &[influences.len() as u32]);
        for w in influences {
            let [x, y, z] = inv.get(w.bone as usize)?.transform_point(pos);
            words(&mut out, &[w.bone as u32]);
            for v in [x * w.weight, y * w.weight, z * w.weight, w.weight] {
                if !v.is_finite() {
                    return None;
                }
                out.extend(v.to_le_bytes());
            }
        }
    }
    Some(out)
}
struct Model {
    rig: Vec<u8>,
    head: u32,
    sockets: Vec<[f32; 3]>,
    poses: Vec<Vec<[f32; 3]>>,
    uv: Vec<[f32; 2]>,
    parts: Vec<(u32, Vec<u16>)>,
    head_sections70: Vec<u16>,
}
fn words(out: &mut Vec<u8>, values: &[u32]) {
    for v in values {
        out.extend(v.to_le_bytes());
    }
}
impl Model {
    fn write(&self, out: &mut Vec<u8>, hash: u32) {
        let n = self.uv.len();
        words(
            out,
            &[
                hash,
                n as u32,
                self.poses.len() as u32 | if self.poses.len() == 1 && !self.rig.is_empty() {
                    1 << 31
                } else {
                    0
                },
                self.parts.len() as u32,
                self.head,
            ],
        );
        assert_eq!(
            self.sockets.len(),
            if self.head != 0 { self.poses.len() } else { 0 }
        );
        for pose in self
            .sockets
            .chunks(1)
            .chain(self.poses.iter().map(Vec::as_slice))
        {
            assert!(pose.len() == n || pose.len() == 1);
            for p in pose.iter().flatten() {
                assert!(p.is_finite());
                out.extend(((p * 32.).round() as i16).to_le_bytes());
            }
        }
        for uv in self.uv.iter().flatten() {
            out.extend(((uv * 1024.).round() as i16).to_le_bytes());
        }
        for (part,(tex, indices)) in self.parts.iter().enumerate() {
            assert!(indices.iter().all(|i| (*i as usize) < n));
            let section=u32::from(self.head_sections70.get(part).copied().unwrap_or(0));
            words(out, &[*tex, indices.len() as u32 | section<<16]);
            for i in indices {
                out.extend(i.to_le_bytes());
            }
        }
    }
}
fn object(loader: &Loader, id: PackageId, index: usize, atlas: &mut Atlas) -> Option<Model> {
    let (mesh, mats) = export500(loader, id, index, |p, b, e| {
        Ok::<_, p2_assets::Error>((
            read_static_mesh(p, b, e)?,
            read_static_mesh_materials(p, b, e)?,
        ))
    })?;
    let mut parts = vec![];
    for (slot, sec) in mesh.sections.iter().enumerate() {
        let mut indices = vec![];
        for f in 0..sec.num_primitives as usize {
            let start = sec.first_index as usize + if sec.is_strip { f } else { 3 * f };
            let mut t: [u16; 3] = mesh.indices.get(start..start + 3)?.try_into().ok()?;
            if sec.is_strip && f % 2 == 1 {
                t.swap(0, 1);
            }
            if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
                indices.extend(t);
            }
        }
        if !indices.is_empty() {
            parts.push((
                atlas.lookup(loader, id, *mats.get(slot).unwrap_or(&0)).id,
                indices,
            ));
        }
    }
    Some(Model {
        rig: vec![],
        head: 0,
        sockets: vec![],
        poses: vec![mesh.positions],
        uv: mesh.uvs.into_iter().next()?,
        head_sections70:vec![],
        parts,
    })
}

fn frame(m: &SkeletalMesh) -> pose::Frame {
    pose::mesh_to_world(
        Vector::from([0.; 3]),
        [0; 3].into(),
        [1.; 3].into(),
        [0.; 3].into(),
        m.scale,
        m.origin,
        m.rot_origin,
    )
}
// Keep the independent head's original wedges and material. Its placement comes
// from the body animation, and its identity and skin come from MyHead in the VM.
fn face(l: &Loader, id: PackageId, index: usize, atlas: &mut Atlas) -> Option<Model> {
    let mesh = export500(l, id, index, read_skeletal_mesh)?;
    let f = frame(&mesh);
    let parents: Vec<_> = mesh.bones.iter().map(|b| b.parent).collect();
    let rest: Vec<_> = mesh.bones.iter().map(|b| (b.orientation, b.position)).collect();
    let rig = if (1..=256).contains(&mesh.bones.len()) {
        pose::bone_frames(&parents, &rest, |_| 1., &[])
            .iter().map(pose::Frame::inverse).collect::<Option<Vec<_>>>()
            .and_then(|inverse| write_rig(&mesh, &inverse, None))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let mut head_sections70=Vec::new();
    let mut parts = vec![];
    for sec in &mesh.sections {
        let start = 3 * sec.first_face as usize;
        let mat = atlas
            .lookup(l, id, *mesh.materials.get(sec.material as usize)?)
            .id;
        if sec.num_faces != 0 {
            head_sections70.push(u16::try_from(sec.material).ok()?.checked_add(1)?);
            parts.push((
                mat,
                mesh.indices
                    .get(start..start + 3 * sec.num_faces as usize)?
                    .to_vec(),
            ));
        }
    }
    Some(Model {
        rig,
        head: 0,
        sockets: vec![],
        poses: vec![
            mesh.wedges
                .iter()
                .map(|w| f.transform_point(mesh.positions[w.point as usize]))
                .collect(),
        ],
        uv: mesh.wedges.iter().map(|w| w.uv).collect(),
        head_sections70,
        parts,
    })
}

fn animated(
    l: &Loader,
    id: PackageId,
    index: usize,
    atlas: &mut Atlas,
    name: &str,
) -> Option<Model> {
    let s = source(l, id);
    let p = s.package;
    let m = export500(l, id, index, read_skeletal_mesh)?;
    let large73=matches!(name,"PLCharacters.MonsterBitch"|"PLCharacters.ObeseBitch");
    let standalone = large73 || name.starts_with("PLAnimals.") || name.starts_with("AWAnimals.")
        || name == "AWCharacters.CowBoss"
        || name.starts_with("Animals.");
    let alternate = !standalone
        && (name.starts_with("MP_Characters.")
            || name.starts_with("AW7Characters.")
            || name.starts_with("AWCharacters."));
    let (aid, ai) = (!alternate)
        .then(|| l.loaded_export(id, m.default_animation))
        .flatten()
        .or_else(|| {
            l.loaded_export_by_path(if name.contains("Fem_") {
                "Characters.animFem"
            } else {
                "Characters.animAvg"
            })
        })?;
    let a = source(l, aid);
    let ap = a.package;
    let anim = export500(l, aid, ai, read_mesh_animation)?;
    let find = |names: &[&str]| {
        names.iter().find_map(|name| {
            anim.sequences
                .iter()
                .position(|seq| ap.name(seq.name).eq_ignore_ascii_case(name))
        })
    };
    if large73{
        report_line!("RIG73 {name} vertices={} sections={} bones={} seq={} first={:?}",m.wedges.len(),m.sections.len(),m.bones.len(),anim.sequences.len(),anim.sequences.iter().take(6).map(|s|ap.name(s.name)).collect::<Vec<_>>());
    }
    let rest73=if large73{find(&["Idle2","fatbitch_idle","Idle","Idle1"]).or_else(||(!anim.sequences.is_empty()).then_some(0))}else{None};
    let walk = find(&[
        "s_walk1", "walk", "fatbitch_walk", "sd4_walk", "sf_walk1", "s_walk2", "sb_walk", "cb_walk", "Spin",
    ]).or(rest73)?;
    let idle = find(&[
        "stand",
        "idle",
        "s_idle_survey",
        "s_idle_shiftl",
        "s_base",
        "s_base1",
        "cb_idle",
        "Spin",
    ]).or(rest73)?;
    let parents: Vec<_> = m.bones.iter().map(|b| b.parent).collect();
    let rest: Vec<_> = m
        .bones
        .iter()
        .map(|b| (b.orientation, b.position))
        .collect();
    let bind = pose::bone_frames(&parents, &rest, |_| 1., &[]);
    let map: Vec<_> = m
        .bones
        .iter()
        .map(|b| {
            anim.bones
                .iter()
                .position(|ab| ap.name(ab.name).eq_ignore_ascii_case(p.name(b.name)))
        })
        .collect();
    let inv: Vec<_> = bind.iter().map(|b| b.inverse()).collect::<Option<_>>()?;
    let world = frame(&m);
    let mut result = Model {
        rig: vec![],
        head: 0,
        sockets: vec![],
        poses: vec![],
        uv: m.wedges.iter().map(|w| w.uv).collect(),
        head_sections70:vec![],
        parts: vec![],
    };
    for sec in &m.sections {
        let start = 3 * sec.first_face as usize;
        let mat = atlas
            .lookup(l, id, *m.materials.get(sec.material as usize).unwrap_or(&0))
            .id;
        let mat = if mat == 0 {
            let path = match name {
                "AW7Characters.Avg_Zombie" => "AW_Characters.Zombie_Skins.Zombie_skin_M08",
                "AWCharacters.Fem_LS_Skirt" => "AW_Characters.Special.LAME_fem",
                _ => "",
            };
            if !path.is_empty() {
                atlas.pending.push(path.to_string());
                atlas.pending.len() as u32 + 511
            } else {
                mat
            }
        } else {
            mat
        };
        result.parts.push((
            mat,
            m.indices
                .get(start..start + 3 * sec.num_faces as usize)?
                .to_vec(),
        ));
    }
    let animal = standalone;
    let head_index = if animal {
        None
    } else {
        Some(
            m.bones
                .iter()
                .position(|b| p.name(b.name).to_ascii_lowercase().ends_with(" head"))?,
        )
    };
    result.rig = write_rig(&m, &inv, head_index)?;
    let mut attach = vec![];
    // Poses 0..8 retain the previous layout, 9..11 complete the idle cycle.
    // Keep the 16 MiB geometry budget. Standalone bosses have a full
    // CPU rig. Their fallback only needs one idle cycle and (if mobile)
    // four stride samples. No head sockets index into this reduced set.
    let samples73:&[usize]=match name{
        "PLCharacters.MonsterBitch"=>&[0,9,10,11],
        "PLCharacters.ObeseBitch"=>&[0,10,1,3,5,7],
        _=>&[0,1,2,3,4,5,6,7,8,9,10,11],
    };
    for &i in samples73 {
        let (seq, t) = match i {
            0 => (idle, 0.),
            1..=8 => (walk, (i - 1) as f32 / 8.),
            _ => (idle, (i - 8) as f32 / 4.),
        };
        let at = anim.pose_at(seq, anim.sequences[seq].track_time * t);
        let local: Vec<_> = map
            .iter()
            .zip(&rest)
            .map(|(track, &default)| track.and_then(|t| at.get(t)).unwrap_or(default))
            .collect();
        let bones = pose::bone_frames(&parents, &local, |_| 1., &[]);
        let mats: Vec<_> = bones
            .iter()
            .zip(&inv)
            .map(|(b, inv)| world.then(&b.then(inv)))
            .collect();
        let mut pts = vec![];
        for (j, &pt) in m.positions.iter().enumerate() {
            let mut xyz = [0.; 3];
            for w in m.influences_of(j) {
                let v = mats.get(w.bone as usize)?.transform_point(pt);
                for k in 0..3 {
                    xyz[k] += w.weight * v[k];
                }
            }
            pts.push(xyz);
        }
        result
            .poses
            .push(m.wedges.iter().map(|w| pts[w.point as usize]).collect());
        if let Some(head) = head_index {
            attach.push(world.transform_point(bones[head].origin));
        }
    }
    if !animal {
        result.sockets = attach;
        result.head = key(if name.contains("Fat_F") {
            "heads.FatFem"
        } else if name.contains("Fem") {
            "heads.FemLH"
        } else if name.contains("Fat") {
            "heads.FatMale"
        } else if name.contains("Gary") {
            "heads.Gary"
        } else if name.contains("Dude") {
            "heads.AvgDude"
        } else {
            "heads.AvgMale"
        });
    }
    Some(result)
}
const PATHS1: &str = "AW_Heads.AW_Zombie
MoreHeads.AW_Dude
AW7Characters.Avg_Zombie
AWCharacters.Fem_LS_Skirt
Krotchy_Characters.Krotchy
MP_Characters.Avg_M_SS_Pants
MP_Characters.Avg_M_SS_Shorts
Animals.meshCat
Animals.meshDog
AW7EDMesh.Weapons.PU_Baseballbat
AW7EDMesh.Weapons.PU_Dusters
AW7EDMesh.Weapons.PU_Sawnoff
AW7Mesh.Weapons.PU_Axe
AWWeaponStatic.Weapons.Machete_1
AWWeaponStatic.Weapons.Scythe_1
AWWeaponStatic.Weapons.Sledge_1
Characters.Avg_Dude
Characters.Avg_Gimp
Characters.Avg_M_Jacket_Pants
Characters.Avg_M_SS_Pants
Characters.Avg_M_SS_Pants_D
Characters.Avg_M_SS_Shorts
Characters.Avg_M_SS_Shorts_PB_D
Characters.Big_M_LS_Pants
Characters.Fat_F_SS_Pants
Characters.Fat_M_Jacket_Pants
Characters.Fat_M_SS_Pants
Characters.Fem_LS_Pants
Characters.Fem_LS_Skirt
Characters.Fem_LS_Skirt_D
Characters.Fem_SS_Shorts
Characters.Fem_SS_Shorts_02_D
ED_TPMeshes.AmmoPickup.Glock_Clip
ED_TPMeshes.AmmoPickup.MP5_Clip
ED_TPMeshes.Emitter.dynamite
ED_TPMeshes.WeaponPickups.PU_Bali
ED_TPMeshes.WeaponPickups.PU_Flamethrower
ED_TPMeshes.WeaponPickups.PU_Glock
ED_TPMeshes.WeaponPickups.PU_Hedgeclippers
ED_TPMeshes.WeaponPickups.PU_M79
ED_TPMeshes.WeaponPickups.PU_MP5
ED_TPMeshes.Weapons.TP_Butterfly
ED_TPMeshes.Weapons.TP_Chainsaw
Gary_Characters.Mini_M_Jacket_Pants
Josh_mesh.signs.Bass_Sniffer
Josh_mesh.signs.Fish_Cartridge
stuff.stuff1.Catnip
stuff.stuff1.CowHead
stuff.stuff1.CrackPipe
stuff.stuff1.DogTreat
stuff.stuff1.DogTreatBox
stuff.stuff1.DudeUniform
stuff.stuff1.Food
stuff.stuff1.GaryBook
stuff.stuff1.GasCan
stuff.stuff1.Grenade
stuff.stuff1.KevlarVest
stuff.stuff1.Launcher
stuff.stuff1.LauncherAmmo
stuff.stuff1.machinegun
stuff.stuff1.MachinegunAmmo
stuff.stuff1.MedKit
stuff.stuff1.MilkCarton
stuff.stuff1.molotov
stuff.stuff1.Money
stuff.stuff1.NapalmAmmo
stuff.stuff1.NapalmGun
stuff.stuff1.Newspaper
stuff.stuff1.Pistol
stuff.stuff1.PistolAmmo
stuff.stuff1.RifleAmmo
stuff.stuff1.ScissorsBox
stuff.stuff1.shotgun
stuff.stuff1.ShotgunAmmo
stuff.stuff1.Shovel
stuff.stuff1.Sniper
stuff.stuff1.Tazer
Timb_mesh.bank.money_bag
Timb_mesh.fast_food.donut1_timb
Timb_mesh.Items.paycheck
AW_Meshes.Misc.Nuke
AW7EDMesh.Weapons.Shell_Box
AW7Mesh.AMN.Box
AW7MeshToo.Weapons.PU_Pitchfork
ED_TPMeshes.Emitter.mesh_nadem79
furniture-STV.Misc.PIZZASLICE
MpMeshes.Misc.money_bag_mp
P2R_Meshes_D.Weapons.Protest_PU
Patch1_mesh.Weapons.WMD
Patch1_mesh.Weapons.WMD_Ammo
ReopeningJune2016MOD.Obj.DiscBox01AMod
stuff.stuff1.Alternator
stuff.stuff1.Baton
stuff.stuff1.Catnip_Lid
stuff.stuff1.Citation
stuff.stuff1.Clipboard
stuff.stuff1.CopUniform
stuff.stuff1.Gift
stuff.stuff1.GimpUniform
stuff.stuff1.KrotchyToy
stuff.stuff1.LibraryBook
stuff.stuff1.NapalmSixpack
stuff.stuff1.Package
stuff.stuff1.Penicillin
stuff.stuff1.Steaks
Timb_mesh.Champ.champ_bone_timb
Timb_mesh.fooo.nasty_deli2_timb
Timb_mesh.street.x-mas_tree
ValentineMesh.Bolton.RosesBunch
xPatchMesh.Pickup.CrackColaCan
Timb_mesh.fast_food.donut3_timb
Timb_mesh.fast_food.donut4_timb
Timb_mesh.fast_food.donut2_timb
Timb_mesh.Champ.poo_log
ben_mesh.Misc.bigChineseTakeoutBox_ben
MrD_PL_Mesh.Weapons.Flash_Nade
PLPickupMesh.Weapons.PU_Revolver
ED_TPMeshes.PU_Original_Shotgun
P2R_Meshes_D.Weapons.KrotchyPickup
stuff.stuff1.Scissors
P2R_Meshes_D.cars.PoliceCar_New
P2_Vehicles.cars.PoliceCar_New
AWWeaponStatic.Weapons.Sledge_throw
AWWeaponStatic.Weapons.Machete_throw
AWWeaponStatic.Weapons.Scythe_throw
AW7Mesh.Weapons.TP_Axe
AW7Mesh.Weapons.HolyGrenadeProj
AW7Mesh.Weapons.KatanaProj
AW7MeshToo.Weapons.KatanaProj
AW7MeshToo.Weapons.HolyGrenadeProj
AW7MeshToo.Weapons.TP_Axe
stuff.stuff1.LauncherRocket
stuff.stuff1.NapalmProjectile
Patch1_mesh.Weapons.WMD_Rocket
P2R_Meshes_D.Weapons.Krotchy
P2R_Meshes_D.Weapons.Krotchy3rd
Animals.meshCow
Animals.meshElephant
Animals.meshMonkey
AWAnimals.meshCow
AWAnimals.meshDervish
AWCharacters.CowBoss
AWPeopleStatic.Limbs.Gutling2
AWPeopleStatic.Limbs.Gutling
AWPeopleStatic.Limbs.L_leg_stump
AWPeopleStatic.Limbs.R_leg_stump
AWPeopleStatic.Limbs.L_arm_stump
AWPeopleStatic.Limbs.R_arm_stump
AWPeopleStatic.Limbs.male_upper_torso
AWPeopleStatic.Limbs.male_lower_torso
AWPeopleStatic.Limbs.L_leg_stump_Fem
AWPeopleStatic.Limbs.R_leg_stump_Fem
AWPeopleStatic.Limbs.fem_upper_torso
AWPeopleStatic.Limbs.fem_lower_torso
AWPeopleStatic.Limbs.L_leg_stump_skirt
AWPeopleStatic.Limbs.R_leg_stump_skirt
AWPeopleStatic.Limbs.L_leg_limb
AWPeopleStatic.Limbs.L_leg_calf
AWPeopleStatic.Limbs.L_leg_foot
AWPeopleStatic.Limbs.R_leg_limb
AWPeopleStatic.Limbs.R_leg_calf
AWPeopleStatic.Limbs.R_leg_foot
AWPeopleStatic.Limbs.L_arm_limb
AWPeopleStatic.Limbs.L_arm_forearm
AWPeopleStatic.Limbs.L_hand
AWPeopleStatic.Limbs.R_arm_limb
AWPeopleStatic.Limbs.R_arm_forearm
AWPeopleStatic.Limbs.R_hand
AWPeopleStatic.Limbs.L_leg_limb_pants
AWPeopleStatic.Limbs.L_leg_foot_pants
AWPeopleStatic.Limbs.L_leg_calf_pants
AWPeopleStatic.Limbs.R_leg_limb_pants
AWPeopleStatic.Limbs.R_leg_foot_pants
AWPeopleStatic.Limbs.R_leg_calf_pants
AWPeopleStatic.Limbs.Dog_frontchunk
AWPeopleStatic.Limbs.Dog_rearchunk
AWPeopleStatic.Limbs.Cat_frontchunk
AWPeopleStatic.Limbs.Cat_rearchunk
AWPeopleStatic.Limbs.Cow_head
AWPeopleStatic.Limbs.Guts_Fem
AWPeopleStatic.Limbs.Guts
AWPeopleStatic.Limbs.Cow_neck_2
AWPeopleStatic.Limbs.Cow_neck
AWPeopleStatic.Limbs.L_leg_stump_big
AWPeopleStatic.Limbs.R_leg_stump_big
AWPeopleStatic.Limbs.L_arm_stump_big
AWPeopleStatic.Limbs.R_arm_stump_big
AWPeopleStatic.Limbs.L_leg_limb_big
AWPeopleStatic.Limbs.L_leg_calf_big
AWPeopleStatic.Limbs.L_leg_foot_big
AWPeopleStatic.Limbs.R_leg_limb_big
AWPeopleStatic.Limbs.R_leg_calf_big
AWPeopleStatic.Limbs.R_leg_foot_big
AWPeopleStatic.Limbs.L_arm_limb_big
AWPeopleStatic.Limbs.L_arm_forearm_big
AWPeopleStatic.Limbs.R_arm_limb_big
AWPeopleStatic.Limbs.R_arm_forearm_big
AWPeopleStatic.Limbs.L_leg_limb_Gary
AWPeopleStatic.Limbs.L_leg_calf_gary
AWPeopleStatic.Limbs.L_leg_foot_gary
AWPeopleStatic.Limbs.R_leg_limb_Gary
AWPeopleStatic.Limbs.R_leg_calf_gary
AWPeopleStatic.Limbs.R_leg_foot_gary
AWPeopleStatic.Limbs.L_arm_limb_Gary
AWPeopleStatic.Limbs.L_arm_forearm_Gary
AWPeopleStatic.Limbs.R_arm_limb_Gary
AWPeopleStatic.Limbs.R_arm_forearm_Gary
AWPeopleStatic.Limbs.ZHead_Static
AWPeopleStatic.Limbs.R_leg_stump_Gary
AWPeopleStatic.Limbs.L_arm_hand_big
AWPeopleStatic.Limbs.R_arm_hand_big
AWPeopleStatic.Limbs.L_leg_stump_Gary";
const PATHS3: &str = "slaughterhouse-sw.Details.Cowstatue
AnimalSkins.Cow
AnimalSkins.Elephant
AnimalSkins.Monkey256
AnimalSkins.GrinderCow
AW_Characters.Animals.Dog_Gimp_Mask
AW_Characters.Animals.Dog_Gimp
AW_Characters.Animals.Cat_Gimp_Mask
AW_Characters.Animals.Cat_Gimp
AW_Characters.Special.Cow_Boss_Head
AW_Characters.Special.Cow_Boss_Skin
AW_Characters.Animals.Cat_Dervish_top
AW_Characters.Animals.Cat_Dervish_side
AW_Characters.Animals.UberChamp
AW_Characters.Zombie_Cows.AW_Cow4
AW_Characters.Zombie_Cows.AW_Cow2
AW_Characters.Special.Cow_Control_Boss
AW_Characters.Zombie_Cows.AW_Cow1
AW_Characters.Zombie_Cows.aw_Cow5
AW_Characters.Zombie_Cows.AW_Cow6
AW_Characters.Zombie_Cows.AW_Cow3
AW_Characters.Special.Cow_Control_Dude
AW7_EDZombies.Heads_AW.FWA__200__FemSH
AW7_EDZombies.Heads_AW.FWA__201__FemSH
AW7_EDZombies.Heads_AW.FWA__202__FemSH
AW7_EDZombies.Heads_AW.FWA__203__FemSH
AW7_EDZombies.Heads_AW.FWA__204__FemSHcropped
AW7_EDZombies.Heads_AW.MWA__205__AvgMale
AW7_EDZombies.Heads_AW.MWA__206__AvgMale
AW7_EDZombies.Heads_AW.MWA__207__AvgMale
AW7_EDZombies.Heads_AW.MWA__208__AvgMale
AW7_EDZombies.Heads_AW.MWA__212__AvgMale
AW7_EDZombies.Heads_AW.MWA__214__AvgMale
AW7_EDZombies.Heads_AW.MWA__216__AvgMale
AW7_EDZombies.Heads_Female.FMA__080__FemSHcropped
AW7_EDZombies.Heads_Female.FMA__081__FemLH
AW7_EDZombies.Heads_Female.FMA__082__FemSH
AW7_EDZombies.Heads_Female.FMA__083__FemSH
AW7_EDZombies.Heads_Female.FMA__084__FemSH
AW7_EDZombies.Heads_Female.FMA__085__FemSH
AW7_EDZombies.Heads_Female.FMA__086__FemSHcropped
AW7_EDZombies.Heads_Female.FWA__090__FemSH
AW7_EDZombies.Heads_Female.FWA__091__FemSH
AW7_EDZombies.Heads_Female.FWA__092__FemLH
AW7_EDZombies.Heads_Male.MMA__003__AvgMale
AW7_EDZombies.Heads_Male.MMA__016__AvgMale
AW7_EDZombies.Heads_Male.MMA__054__AvgMale
AW7_EDZombies.Heads_Male.MMA__055__AvgMale
AW7_EDZombies.Heads_Male.MMA__056__AvgMale
AW7_EDZombies.Heads_Male.MMA__057__AvgMale
AW7_EDZombies.Heads_Male.MMA__058__AvgMale
AW7_EDZombies.Heads_Male.MMA__059__AvgMale
AW7_EDZombies.Heads_Male.MWA__066__AvgMale
AW7_EDZombies.Heads_Male.MWA__067__AvgMale
AW7_EDZombies.Heads_Male.MWA__068__AvgMale
AW7_EDZombies.Heads_Male.MWA__069__AvgMale
AW7_EDZombies.Heads_Male.MWA__070__AvgMale
AW7_EDZombies.Heads_Male.MWA__071__AvgMale
AW7_EDZombies.Heads_Male.MWA__072__AvgMale
AW7_EDZombies.Heads_Male.MWA__073__AvgMale
AW7_EDZombies.Heads_Male.MWA__074__AvgMale
AW7_EDZombies.Heads_Male.MWA__075__AvgMale
AW7_EDZombies.Heads_Male.MWA__076__AvgMale
AW7_EDZombies.Heads_Male.MWA__077__AvgMale
AW_Characters.Special.AW_Gary_Battledamage
AW_Characters.Special.Alphatex
AW_Characters.Zombie_Heads.Pygmy_head
AW_Characters.Zombie_Heads.Zombie_Gary_02
AW_Characters.Zombie_Heads.Zombie_head_M03
JW_textures.Seasonal.ValentineGimp
MRT_Stpatricks.Gary_StPatrick2
ReopeningJune2016TEX.PLStuff.MWA__008__MIKEJ
Zo_Tora_Height.Meshes.MFA__019__AvgFanatic_BlackT
Zo_Tora_Height.Meshes.MFA__020__AvgFanatic_BlackT
hospital-sw.othur.insanityfemhead1
hospital-sw.othur.insanityfemhead2
hospital-sw.othur.insanitymanhead1
AW7_EDZombies.Bodies_AW.FW__200__Fem_LS_Pants
AW7_EDZombies.Bodies_AW.FW__201__Fem_LS_Skirt
AW7_EDZombies.Bodies_AW.FW__208__Fem_LS_Pants
AW7_EDZombies.Bodies_AW.MW__202__Avg_M_Jacket_Pants
AW7_EDZombies.Bodies_AW.MW__203__Avg_M_Jacket_Pants
AW7_EDZombies.Bodies_AW.MW__204__Avg_M_SS_Pants
AW7_EDZombies.Bodies_AW.MW__205__Avg_M_SS_Pants
AW7_EDZombies.Bodies_AW.MW__207__Avg_M_SS_Pants
AW7_EDZombies.Bodies_Female.FM__042__Fem_LS_Skirt
AW7_EDZombies.Bodies_Female.FM__043__Fem_LS_Skirt
AW7_EDZombies.Bodies_Female.FM__044__Fem_LS_Skirt
AW7_EDZombies.Bodies_Female.FM__045__Fem_LS_Skirt
AW7_EDZombies.Bodies_Female.FM__046__Fem_LS_Skirt
AW7_EDZombies.Bodies_Female.FM__047__Fem_SS_Shorts
AW7_EDZombies.Bodies_Female.FM__049__Fem_LS_Pants
AW7_EDZombies.Bodies_Female.FW__032__Fem_LS_Pants
AW7_EDZombies.Bodies_Female.FW__033__Fem_LS_Pants
AW7_EDZombies.Bodies_Female.FW__034__Fem_LS_Pants
AW7_EDZombies.Bodies_Female.FW__036__Fem_LS_Skirt
AW7_EDZombies.Bodies_Female.FW__037__Fem_LS_Skirt
AW7_EDZombies.Bodies_Female.FW__038__Fem_LS_Skirt
AW7_EDZombies.Bodies_Female.FW__039__Fem_LS_Skirt
AW7_EDZombies.Bodies_Female.FW__040__Fem_LS_Skirt
AW7_EDZombies.Bodies_Female.FW__041__Fem_LS_Skirt
AW7_EDZombies.Bodies_Male.MM__002__Avg_M_Jacket_Pants
AW7_EDZombies.Bodies_Male.MM__003__Avg_M_Jacket_Pants
AW7_EDZombies.Bodies_Male.MM__004__Avg_M_SS_Pants
AW7_EDZombies.Bodies_Male.MM__005__Avg_M_SS_Pants
AW7_EDZombies.Bodies_Male.MM__006__Avg_M_SS_Pants
AW7_EDZombies.Bodies_Male.MM__007__Avg_M_SS_Pants
AW7_EDZombies.Bodies_Male.MM__008__Avg_M_SS_Pants
AW7_EDZombies.Bodies_Male.MW__018__Avg_M_Jacket_Pants
AW7_EDZombies.Bodies_Male.MW__020__Avg_M_Jacket_Pants
AW7_EDZombies.Bodies_Male.MW__023__Avg_M_SS_Pants
AW7_EDZombies.Bodies_Male.MW__026__Avg_M_SS_Pants
AW7_EDZombies.Bodies_Male.MW__029__Big_M_LS_Pants
AW_Characters.Special.Cow_Control_Boss
AW_Characters.Special.Curio_Guy
AW_Characters.Special.Doctor
AW_Characters.Special.Gary_Patient
AW_Characters.Special.LAME_fem
AW_Characters.Special.LAME_male
AW_Characters.Special.Patient_Female
AW_Characters.Special.Patient_Female2
AW_Characters.Special.Patient_Male
AW_Characters.Zombie_Skins.BattleDamageGary
AW_Characters.Zombie_Skins.Pygmy_skin
AW_Characters.Zombie_Skins.Zombie_skin_M01
AW_Characters.Zombie_Skins.Zombie_skin_M08
ChameleonSkins2.RWS.MW__202__Avg_M_SS_Pants
ReopeningJune2016TEX.PLStuff.MW__203__Avg_M_RWS_2
Zo_Tora_Height.Meshes.MF__Red_Boss_Avg_Dude
Zo_Tora_Height.Meshes.MF__Red__Avg_Dude
hospital-sw.othur.insanitydoc
hospital-sw.othur.insanitynurse
AnimalSkins.Cat_Black
AnimalSkins.Cat_Grey
AnimalSkins.Cat_Orange
AnimalSkins.Cat_Siamese
AnimalSkins.Dog
AnimalSkins.Dog2
AnimalSkins.Dog3
AnimalSkins.Dog4
AW7Tex.AMN.BLauncher
ChameleonSkins.ATFAgent.FW__116__Fem_LS_Pants
ChameleonSkins.Bums.MB__014__Avg_M_Jacket_Pants
ChameleonSkins.BystandersF.FB__094__Fem_SS_Shorts
ChameleonSkins.BystandersF.FM__095__Fem_SS_Shorts
ChameleonSkins.BystandersF.FW__092__Fem_LS_Skirt
ChameleonSkins.BystandersF.FW__093__Fem_LS_Skirt
ChameleonSkins.BystandersF.FW__096__Fem_SS_Shorts
ChameleonSkins.BystandersF.FW__124__Fem_LS_Pants
ChameleonSkins.BystandersM.MB__015__Avg_M_Jacket_Pants
ChameleonSkins.BystandersM.MM__061__Avg_M_SS_Shorts
ChameleonSkins.BystandersM.MM__105__Fat_M_SS_Pants
ChameleonSkins.BystandersM.MW__016__Avg_M_Jacket_Pants
ChameleonSkins.BystandersM.MW__019__Avg_M_Jacket_Pants
ChameleonSkins.BystandersM.MW__021__Avg_M_Jacket_Pants
ChameleonSkins.BystandersM.MW__022__Avg_M_SS_Pants
ChameleonSkins.BystandersM.MW__024__Avg_M_SS_Pants
ChameleonSkins.BystandersM.MW__028__Avg_M_SS_Pants
ChameleonSkins.BystandersM.MW__160__Avg_M_SS_Pants
ChameleonSkins.CopBlue.MB__033__Avg_M_SS_Pants
ChameleonSkins.CopBlue.MW__035__Avg_M_SS_Pants
ChameleonSkins.CopBlue.MW__108__Fat_M_SS_Pants
ChameleonSkins.Fanatic.MF__166__Avg_Dude
ChameleonSkins.FB__094__Fem_SS_Shorts
ChameleonSkins.FB__112__Fat_F_SS_Pants
ChameleonSkins.FB__120__Fem_LS_Pants
ChameleonSkins.FB__126__Fem_LS_Pants
ChameleonSkins.FB__132__Fem_LS_Pants
ChameleonSkins.FM__082__Fem_LS_Skirt
ChameleonSkins.FM__095__Fem_SS_Shorts
ChameleonSkins.FM__118__Fem_LS_Pants
ChameleonSkins.FM__122__Fem_LS_Pants
ChameleonSkins.FM__125__Fem_LS_Pants
ChameleonSkins.FM__131__Fem_LS_Pants
ChameleonSkins.Foodworkers.MW__029__Avg_M_SS_Pants
ChameleonSkins.FW__083__Fem_LS_Skirt
ChameleonSkins.FW__084__Fem_LS_Skirt
ChameleonSkins.FW__085__Fem_LS_Skirt
ChameleonSkins.FW__087__Fem_LS_Skirt
ChameleonSkins.FW__088__Fem_LS_Skirt
ChameleonSkins.FW__089__Fem_LS_Skirt
ChameleonSkins.FW__092__Fem_LS_Skirt
ChameleonSkins.FW__096__Fem_SS_Shorts
ChameleonSkins.FW__097__Fem_SS_Shorts
ChameleonSkins.FW__113__Fat_F_SS_Pants
ChameleonSkins.FW__117__Fem_LS_Pants
ChameleonSkins.FW__119__Fem_LS_Pants
ChameleonSkins.FW__124__Fem_LS_Pants
ChameleonSkins.FW__127__Fem_LS_Pants
ChameleonSkins.FW__130__Fem_LS_Pants
ChameleonSkins.FW__138__Fem_LS_Pants
ChameleonSkins.GangMembers.FM__131__Fem_LS_Pants
ChameleonSkins.MB__014__Avg_M_Jacket_Pants
ChameleonSkins.MB__015__Avg_M_Jacket_Pants
ChameleonSkins.MB__026__Avg_M_SS_Pants
ChameleonSkins.MB__048__Avg_M_SS_Pants
ChameleonSkins.MB__051__Avg_M_SS_Pants
ChameleonSkins.MB__060__Avg_M_SS_Shorts
ChameleonSkins.MB__063__Avg_M_SS_Shorts
ChameleonSkins.MB__104__Fat_M_SS_Pants
ChameleonSkins.MF__009__Avg_Dude
ChameleonSkins.MF__010__Avg_Dude
ChameleonSkins.MF__011__Avg_Dude
ChameleonSkins.MM__018__Avg_M_Jacket_Pants
ChameleonSkins.MM__027__Avg_M_SS_Pants
ChameleonSkins.MM__030__Avg_M_SS_Pants
ChameleonSkins.MM__061__Avg_M_SS_Shorts
ChameleonSkins.MM__074__Big_M_LS_Pants
ChameleonSkins.MM__102__Fat_M_SS_Pants
ChameleonSkins.MM__105__Fat_M_SS_Pants
ChameleonSkins.MM__107__Fat_M_SS_Pants
ChameleonSkins.MW__005__Avg_Dude
ChameleonSkins.MW__006__Avg_Dude
ChameleonSkins.MW__012__Avg_M_Jacket_Pants
ChameleonSkins.MW__013__Avg_M_Jacket_Pants
ChameleonSkins.MW__016__Avg_M_Jacket_Pants
ChameleonSkins.MW__017__Avg_M_Jacket_Pants
ChameleonSkins.MW__019__Avg_M_Jacket_Pants
ChameleonSkins.MW__021__Avg_M_Jacket_Pants
ChameleonSkins.MW__022__Avg_M_SS_Pants
ChameleonSkins.MW__024__Avg_M_SS_Pants
ChameleonSkins.MW__025__Avg_M_SS_Pants
ChameleonSkins.MW__028__Avg_M_SS_Pants
ChameleonSkins.MW__031__Avg_M_SS_Pants
ChameleonSkins.MW__035__Avg_M_SS_Pants
ChameleonSkins.MW__038__Avg_M_SS_Pants
ChameleonSkins.MW__041__Avg_M_SS_Pants
ChameleonSkins.MW__042__Avg_M_SS_Pants
ChameleonSkins.MW__053__Avg_M_SS_Pants
ChameleonSkins.MW__054__Avg_M_SS_Pants
ChameleonSkins.MW__055__Avg_M_SS_Pants
ChameleonSkins.MW__056__Avg_M_SS_Pants
ChameleonSkins.MW__062__Avg_M_SS_Shorts
ChameleonSkins.MW__071__Big_M_LS_Pants
ChameleonSkins.MW__072__Big_M_LS_Pants
ChameleonSkins.MW__076__Big_M_LS_Pants
ChameleonSkins.MW__098__Fat_M_Jacket_Pants
ChameleonSkins.MW__099__Fat_M_Jacket_Pants
ChameleonSkins.MW__103__Fat_M_SS_Pants
ChameleonSkins.MW__106__Fat_M_SS_Pants
ChameleonSkins.MW__108__Fat_M_SS_Pants
ChameleonSkins.MW__160__Avg_M_SS_Pants
ChameleonSkins.Rednecks.MW__055__Avg_M_SS_Pants
ChameleonSkins.Rednecks.MW__103__Fat_M_SS_Pants
ChameleonSkins.Special.BurnVictim
ChameleonSkins.Special.Dude
ChameleonSkins.Special.Gimp
ChameleonSkins.Special.Habib
ChameleonSkins.Special.Kumquat
ChameleonSkins.Special.Priest
ChameleonSkins2.FW__202__Fem_LS_Pants
ChameleonSkins2.MW__201__Fat_M_SS_Pants
ChameleonSkins2.RWS.MW__202__Avg_M_SS_Pants_D
ChameleonSkins2.RWS.MW__203__Avg_M_SS_Pants_D
ChameleonSkins2.RWS.MW__205__Avg_M_SS_Pants
ChameleonSkins2.RWS.MW__206__Avg_M_SS_Shorts
ED_WeaponSkins.Melee.WoodenBat
Josh-textures.Misc.Largemouth_pack
Josh-textures.Skins.Chompy_pack
MRT_Stpatricks.gary_leprechaun
StuffSkins.Items.KevlarHeavy
xPatchTex.Weapons.chainsawskin1";

type Result500<T> = Result<T, Box<dyn std::error::Error>>;
#[derive(Default, Debug)]
pub struct Stats500 {
    pub meshes: u32,
    pub rigged: u32,
    pub vertices: usize,
    pub textures: usize,
    pub overrides: usize,
    pub missing: usize,
    pub bytes: usize,
    pub peak_packages: usize,
    pub gpu: usize,
    pub fallback_parts: usize,
    pub rigs: usize,
}
fn bundle(base: &Loader, name: &str, mesh: bool, stats: &mut Stats500) -> Result500<Loader> {
    let mut l = base.clone();
    let id = l.load(name)?;

    let mut deps = std::collections::BTreeSet::new();
    if mesh {
        if ["AW7Characters", "AWCharacters", "MP_Characters","PLCharacters"].contains(&name) {
            deps.insert("Characters".to_string());
        }
    }
    let mut n = l.package(id).data.len();
    for dep in deps {
        if let Ok(id) = l.load(&dep) {
            n += l.package(id).data.len();
        }
    }
    n += l.package(l.loaded_id("Core").ok_or("Core")?).data.len()
        + l.package(l.loaded_id("Engine").ok_or("Engine")?).data.len();
    stats.peak_packages = stats.peak_packages.max(n);
    Ok(l)
}
fn groups(list: Vec<String>) -> Vec<(String, Vec<String>)> {
    let mut groups = Vec::<(String, Vec<String>)>::new();
    for path in list {
        let Some((name, _)) = path.split_once('.') else {
            continue;
        };
        if let Some((_, v)) = groups
            .iter_mut()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
        {
            v.push(path);
        } else {
            groups.push((name.to_owned(), vec![path]));
        }
    }
    groups
}
pub fn build500(root: &std::path::Path, pl: bool) -> Result500<Models500> {
    let mut stats = Stats500::default();
    let mut patterns = Vec::new();
    for prefix in if pl {
        ["Paradise Lost/", ""]
    } else {
        ["", "Paradise Lost/"]
    } {
        for folder in [
            "Animations/*.ukx",
            "Textures/*.utx",
            "StaticMeshes/*.usx",
            "System/*.u",
        ] {
            patterns.push(format!("{prefix}{folder}"));
        }
    }
    report_line!("MODELS53b index root={} pl={}",root.display(),pl);
    let mut base = Loader::new(root, &patterns).map_err(|e|format!("index: {e}"))?;
    report_line!("MODELS53b packages={} Core={} Engine={} Characters={}",
        base.package_names().count(),base.find("Core").is_some(),base.find("Engine").is_some(),base.find("Characters").is_some());
    configure500(&mut base);
    base.load("Core").map_err(|e|format!("Core.u: {e}"))?;
    base.load("Engine").map_err(|e|format!("Engine.u: {e}"))?;
    report_line!("MODELS53b Core.u and Engine.u loaded");
    let mut atlas = Atlas {
        pending: vec![],
        defer: true,
        pixels: vec![[147, 142, 128, 255].repeat(TEXTURE_BYTES / 4)],
        cache: HashMap::new(),
    };
    let mut data = vec![];
    let mut rigs = vec![];
    let mut count = 0;
    let mut skins = vec![];
    let mut paths: Vec<String> = PATHS1.lines().map(String::from).collect();
    let mut overrides: Vec<String> = PATHS3.lines().map(String::from).collect();
    overrides.extend(["AW_Characters.Special.Dude_AW","AW_Characters.Special.Dude_AW_Bandage"].map(String::from));
    // ProtestSignAttachment.StaticMesh is outside TP_Weapons, and the
    // protestor's material comes from Boltons[0], not the weapon default.
    for path in ["Timb_mesh.Items.picket_timb","Timb_mesh.picket_timb.picket_timb"] {
        paths.push(path.to_owned());
    }
    overrides.extend((1..=64).map(|i|format!("Timb.picket.protest{i}")));
    for path in ["Timb_mesh.instruments.saxophone_dj","ED_TPMeshes.Weapons.TP_MP5","Boltons_Package.Bags.PaperBag01",
        "Boltons_Package.Bags.Briefcase01_side",
        "AW_Meshes.Misc.Cell_Phone",
        "AWWeaponStatic.Weapons.Sledge_2",
        "AWWeaponStatic.Weapons.Scythe_2",
        "AWWeaponStatic.Weapons.Machete_2",
        "AW7EDMesh.Weapons.TP_BaseballBat",
        "AW7EDMesh.Weapons.TP_Sawnoff",
        "ED_TPMeshes.Weapons.TP_Flamethrower",
        "ED_TPMeshes.Weapons.TP_Glock",
        "ED_TPMeshes.Weapons.TP_M79",
        "ED_TPMeshes.TP_Original_Shotgun",
        "MRT_Holidays.Halloween.pitchfork_bolton",
        "Patch1_mesh.Weapons.WMD3"]{
        if base.find(path.split('.').next().unwrap()).is_some(){paths.push(path.to_owned());}
    }
    if base.find("Boltons_Tex").is_some(){overrides.extend(["Boltons_Tex.briefcase_lit02","Boltons_Tex.briefcase2"].map(String::from));}
    if pl{
        // PL uses embedded heads and its own animation sets for large enemies.
        for path in ["PLCharacters.MonsterBitch","PLCharacters.ObeseBitch","PLCharacters.Avg_Bandit","PLAnimals.meshDog_Mutant","PL_tylermesh2.Boltons.ty_umbrella_I","PL_tylermesh2.Boltons.ty_umbrella_U"]{
            if base.find(path.split('.').next().unwrap()).is_some(){paths.push(path.to_string());}
        }
        overrides.extend(["PLAnimalSkins.PLDog.MutantDog_baseCHAMP","PLAnimalSkins.PLDog.teethclaws","PLCharacterSkins.Bandits.MW__410__Avg_Bandit"].map(String::from));
    }
    vehicle_paths59(root,pl,&base,&mut paths)?;
    paths.push("heads.*".into());
    if base.find("TP_Weapons").is_some(){paths.push("TP_Weapons.*".into());}
    for name in [
        "ChamelHeadSkins",
        "ChamelHeadSkins2",
        "ChameleonSkins",
        "ChameleonSkins2",
    ] {
        overrides.push(format!("{name}.*"));
    }
    let mut patches = std::collections::BTreeMap::<String, Vec<(usize, String, bool)>>::new();
    let mut sides = [64u8; MAX_TEXTURES];
    let classic=base.find("MP_Weapons").is_none();
    for (name, mut paths) in groups(paths) {
        if classic && base.find(&name).is_none(){continue}
        let loader = match bundle(&base, &name, true, &mut stats) {
            Ok(loader) => loader,
            Err(e) => {
                report_line!("MODELS53b mesh package {name}: {e}");
                stats.missing += paths.len();
                continue;
            }
        };
        if name.eq_ignore_ascii_case("TP_Weapons") {
            paths.clear();
            let p=&loader.package(loader.loaded_id(&name).ok_or("third person weapons")?).package;
            for e in p.exports.iter().filter(|e|p2_script::class_name(p,e)=="StaticMesh"){
                let mut path=p.name(e.object_name).to_owned();
                let mut outer=e.package_index;
                for _ in 0..16 {
                    if outer<=0 {break}
                    let parent=p.exports.get(outer as usize-1).ok_or("bad weapon mesh group")?;
                    path=format!("{}.{path}",p.name(parent.object_name));
                    outer=parent.package_index;
                }
                if outer==0 {paths.push(format!("{name}.{path}"));}
            }
        }
        if matches!(name.as_str(), "heads" | "MoreHeads" | "AW_Heads") {
            paths.retain(|path| !path.ends_with(".*"));
            let p = &loader
                .package(loader.loaded_id(&name).ok_or("heads")?)
                .package;
            for e in &p.exports {
                if p2_script::class_name(p, e) == "SkeletalMesh" {
                    let path = format!("{name}.{}", p.name(e.object_name));
                    if !paths.iter().any(|known| known.eq_ignore_ascii_case(&path)) {
                        paths.push(path);
                    }
                }
            }
        }
        for path in &paths {
            let Some((id, i)) = loader.loaded_export_by_path(path) else {
                if classic {continue}
                stats.missing += 1;
                continue;
            };
            let p = &loader.package(id).package;
            let model = match p2_script::class_name(p, &p.exports[i]) {
                "StaticMesh" => object(&loader, id, i, &mut atlas),
                "SkeletalMesh"
                    if path.starts_with("heads.")
                        || path.starts_with("MoreHeads.")
                        || path.starts_with("AW_Heads.") =>
                {
                    face(&loader, id, i, &mut atlas)
                }
                "SkeletalMesh" => animated(&loader, id, i, &mut atlas, path),
                _ => None,
            };
            if let Some(mut m) = model {
                if path.eq_ignore_ascii_case("MoreHeads.AW_Dude"){report_line!("HEAD70 {} sections={:?}",path,m.head_sections70);}
                let faces = m.parts.iter().map(|(_, v)| v.len() / 3).sum::<usize>();

                if name.starts_with("PL"){report_line!("MESH73 path={path} faces={faces} vertices={} key={}",m.uv.len(),key(path));}
                if m.uv.len() > 8192 || m.parts.is_empty() || faces > (if path.eq_ignore_ascii_case("PLCharacters.MonsterBitch"){8192}else{6500}) || m.parts.len() > 32 {
                    continue;
                }
                if name.eq_ignore_ascii_case("TP_Weapons")||path.ends_with(".picket_timb")||path.ends_with(".Cell_Phone")||path.ends_with(".Briefcase01_side")||path.ends_with(".TP_Glock"){report_line!("ATTACH58 model={path} id={} faces={faces}",key(path));}
                let large = p2_script::class_name(p, &p.exports[i]) == "SkeletalMesh"
                    && !path.starts_with("Animals.");
                let n = m.uv.len();
                if n == 0
                    || m.poses.iter().any(|pose| {
                        pose.len() != n || pose.iter().flatten().any(|v| !v.is_finite())
                    })
                    || m.parts.iter().any(|(_, v)| {
                        v.is_empty() || v.len() % 3 != 0 || v.iter().any(|&i| i as usize >= n)
                    })
                {
                    stats.missing += 1;
                    continue;
                }
                stats.gpu = (stats.gpu + 15) & !15;
                stats.gpu += 20 * n * m.poses.len();
                for (t, v) in &m.parts {
                    stats.gpu += (v.len() * 2 + 3) & !3;
                    stats.fallback_parts += usize::from(*t == 0);
                }
                stats.vertices += n;
                stats.rigged += u32::from(!m.rig.is_empty());
                for (_,indices) in &mut m.parts { order510(indices,n); }
                m.write(&mut data, key(path));
                let mut at = data.len();
                for (tex, indices) in m.parts.iter().rev() {
                    at -= 8 + indices.len() * 2;
                    if *tex < MAX_TEXTURES as u32 {
                        if large {
                            sides[*tex as usize] = 128;
                        }
                        continue;
                    }
                    let path = atlas.pending[(*tex - MAX_TEXTURES as u32) as usize].clone();
                    let name = path
                        .split('.')
                        .next()
                        .ok_or("package")?
                        .to_ascii_lowercase();
                    patches.entry(name).or_default().push((at, path, large));
                    data[at..at + 4].fill(0);
                }
                if !m.rig.is_empty() {
                    words(&mut rigs, &[key(path), m.uv.len() as u32]);
                    rigs.extend(m.rig);
                }
                count += 1;
            } else {
                if name.starts_with("PL"){report_line!("MESH73 failed path={path}");}
                stats.missing += 1;
            }
        }
    }
    atlas.defer = false;
    for (name, items) in patches {
        let loaded = bundle(&base, &name, false, &mut stats).ok();
        for (at, path, large) in items {
            let slot = loaded
                .as_ref()
                .and_then(|loader| {
                    let (id, i) = loader.loaded_export_by_path(&path)?;
                    Some(atlas.lookup(loader, id, i as i32 + 1).id)
                })
                .unwrap_or(0);
            if slot == 0 {
                stats.fallback_parts += 1;
            }
            if large {
                sides[slot as usize] = 128;
            }
            data[at..at + 4].copy_from_slice(&slot.to_le_bytes());
        }
    }
    let mut seen = std::collections::HashSet::new();
    for (name, mut overrides) in groups(overrides) {
        let Ok(loader) = bundle(&base, &name, false, &mut stats) else {
            continue;
        };
        if overrides.iter().any(|s| s.ends_with(".*")) {
            overrides.retain(|s| !s.ends_with(".*"));
            let p = &loader
                .package(loader.loaded_id(&name).ok_or("skins")?)
                .package;
            for e in &p.exports {
                if p2_script::class_name(p, e) != "Texture" {
                    continue;
                }
                let leaf = p.name(e.object_name);
                if let Some(group) = p.object_name(e.package_index) {
                    overrides.push(format!("{name}.{group}.{leaf}"));
                }
                overrides.push(format!("{name}.{leaf}"));
            }
        }
        for path in &overrides {
            if !seen.insert(key(path)) {
                continue;
            }
            if let Some((id, i)) = loader.loaded_export_by_path(path).or_else(|| {
                let (pkg, rest) = path.split_once('.')?;
                loader.loaded_export_by_path(&format!("{pkg}.{}", rest.rsplit('.').next()?))
            }) {
                let slot = atlas.lookup(&loader, id, i as i32 + 1).id;
                if slot != 0 {
                    if ![
                        "AnimalSkins.",
                        "ED_WeaponSkins.",
                        "StuffSkins.",
                        "AW7Tex.",
                        "Josh-textures.",
                        "xPatchTex.",
                    ]
                    .iter()
                    .any(|prefix| path.starts_with(prefix))
                    {
                        sides[slot as usize] = 128;
                    }
                    if path.starts_with("Timb.picket."){report_line!("PICKET64 {path} id={} slot={slot}",key(path));}
                    if path.starts_with("AW_Characters.Special.Dude_AW"){report_line!("HEAD70 {path} slot={slot}");}
                    words(&mut skins, &[key(path), slot]);
                }
            }
        }
    }
    let nt = atlas.pixels.len();
    let skins_count = skins.len() / 8;
    data.resize((data.len() + 3) & !3, 0);
    stats.rigs = rigs.len();
    data.extend(rigs);
    let mut out = b"PVM4".to_vec();
    words(
        &mut out,
        &[
            count,
            nt as u32,
            (skins.len() / 8) as u32,
            data.len() as u32,
        ],
    );

    // Extra PHYCONT page for the full Paradise Lost scene geometry.
    let max_vertex_bytes96 = 16 * 1024 * 1024 + if pl { 256 * 1024 } else { 0 };
    if stats.gpu > max_vertex_bytes96
        || skins.len() > 1024 * 8
        || count > 320
        || count == 0
        || data.len() > 16 * 1024 * 1024
    {
        return Err(format!("mesh cache: meshes={count} GPU={} skins={} data={} missing={}",stats.gpu,skins.len(),data.len(),stats.missing).into());
    }
    out.reserve_exact(
        skins.len()
            + data.len()
            + nt
            + sides[..nt]
                .iter()
                .map(|&v| 2 * v as usize * v as usize)
                .sum::<usize>(),
    );
    out.extend(skins);
    out.extend(data);
    // bit zero of each even side is spare. ARGB4444 and RGB565 both cost two bytes.
    let flags74:Vec<u8>=atlas.pixels.iter().zip(&sides).map(|(tile,&side)|side|
        u8::from(tile.chunks_exact(4).any(|p|p[3]!=255))).collect();
    out.extend(&flags74);
    for ((&side, tile),&mode74) in sides.iter().zip(atlas.pixels).zip(&flags74) {
        let step = 128 / side as usize;
        for y in (0..128).step_by(step) {
            for x in (0..128).step_by(step) {
                let rgb = [0, 1, 2].map(|c| {
                    let mut sum = 0u16;
                    for row in y..y + step {
                        for col in x..x + step {
                            sum += tile[4 * (128 * row + col) + c] as u16;
                        }
                    }
                    sum / (step * step) as u16
                });
                let px = if mode74&1==0 { ((rgb[0] >> 3) << 11) | ((rgb[1] >> 2) << 5) | (rgb[2] >> 3) }
                else{
                    let mut sum=0u16;
                    for row in y..y+step{for col in x..x+step{sum+=tile[4*(128*row+col)+3] as u16;}}
                    let alpha=(sum/(step*step) as u16+8)/17;
                    (alpha<<12)|((rgb[0]>>4)<<8)|((rgb[1]>>4)<<4)|(rgb[2]>>4)
                };
                out.extend(px.to_le_bytes());
            }
        }
    }

    stats.meshes = count;
    stats.textures = nt;
    stats.bytes = out.len();
    stats.overrides = skins_count;
    Ok(Models500 {
        bytes: out,
        stats,
        cursor: 0,
    })
}
pub struct Models500 {
    pub bytes: Vec<u8>,
    pub stats: Stats500,
    cursor: usize,
}
/// # Safety
/// root points to a NUL-terminated UTF-8 install directory.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn models500_open(root: *const std::ffi::c_char, pl: i32) -> *mut Models500 {
    if root.is_null() {
        report_line!("ERROR: models root missing");
        return std::ptr::null_mut();
    }
    let Ok(path) = unsafe { std::ffi::CStr::from_ptr(root) }.to_str() else {
        report_line!("ERROR: models root not UTF-8");
        return std::ptr::null_mut();
    };
    match cached514(std::path::Path::new(path), pl != 0) {
        Ok(m) => {
            report_line!("MODELS53b ready meshes={} rigged={} textures={} missing={} bytes={}",
                m.stats.meshes,m.stats.rigged,m.stats.textures,m.stats.missing,m.bytes.len());
            Box::into_raw(Box::new(m))
        }
        Err(e) => {
            report_line!("ERROR: models {e}");
            std::ptr::null_mut()
        }
    }
}
/// # Safety
/// handle is live and exclusive, dst is writable for n bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn models500_read(handle: *mut Models500, dst: *mut u8, n: usize) -> usize {
    let Some(m) = (unsafe { handle.as_mut() }) else {
        return 0;
    };
    if dst.is_null() {
        return 0;
    }
    let count = n.min(m.bytes.len() - m.cursor);
    unsafe { std::ptr::copy_nonoverlapping(m.bytes.as_ptr().add(m.cursor), dst, count) };
    m.cursor += count;
    count
}
/// # Safety
/// handle is null or a live exclusive handle from models500_open, closed once.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn models500_close(handle: *mut Models500) {
    if !handle.is_null() {
        drop(unsafe { Box::from_raw(handle) });
    }
}

mod directory59{
// Bounded, read-only UE2 directory and export windows. Never map an entire save or level.
use p2_package::{Package,Reader,Summary,Name,Import,Export,TagValue,import_path};
use std::io::{Read,Seek,SeekFrom};
use std::path::Path;
type Result59<T>=Result<T,Box<dyn std::error::Error>>;
pub struct Directory59 { pub file:std::fs::File,pub pkg:Package, len:usize }
impl Directory59 {
 pub fn open(path:&Path)->Result59<Self>{
  let mut file=std::fs::File::open(path)?;
  let len=usize::try_from(file.metadata()?.len())?;
  if !(64..=256*1024*1024).contains(&len){return Err("invalid package length".into())}
  let mut block=|off:usize,n:usize|->Result59<Vec<u8>>{
   let mut b=vec![0;n.min(len.checked_sub(off).ok_or("offset out of bounds")?)];
   file.seek(SeekFrom::Start(off as u64))?;file.read_exact(&mut b)?; Ok(b)
  };
  let h=block(0,512)?;
  if i32::from_le_bytes(h[52..56].try_into()?)<0 || i32::from_le_bytes(h[52..56].try_into()?)>57{return Err("generation table".into())}
  let summary=Summary::read(&mut Reader::new(&h))?;
  if summary.name_count>65536||summary.export_count>65536||summary.import_count>65536{return Err("directory exceeds budget".into())}
  let names={
   let b=block(summary.name_offset,summary.name_count*48)?;
   let mut r=Reader::new(&b);
   (0..summary.name_count).map(|_|Name::read(&mut r)).collect::<Result<Vec<_>,_>>()?
  };
  let imports={
   let b=block(summary.import_offset,summary.import_count*16)?;
   let mut r=Reader::new(&b);
   (0..summary.import_count).map(|_|Import::read(&mut r,names.len())).collect::<Result<Vec<_>,_>>()?
  };
  let exports={
   let b=block(summary.export_offset,summary.export_count*32)?;
   let mut r=Reader::new(&b);
   (0..summary.export_count).map(|_|Export::read(&mut r,names.len())).collect::<Result<Vec<_>,_>>()?
  };
  Ok(Self{file,pkg:Package{summary,names,imports,exports},len})
 }
 pub fn data(&mut self,i:usize)->Result59<Vec<u8>>{
  let e=self.pkg.exports.get(i).ok_or("export index")?;
  if e.serial_size>2*1024*1024 || e.serial_offset.checked_add(e.serial_size).is_none_or(|x|x>self.len){return Err("bad export range".into())}
  let mut buf=vec![0;e.serial_size];
  self.file.seek(SeekFrom::Start(e.serial_offset as u64))?;
  self.file.read_exact(&mut buf)?;Ok(buf)
 }
 pub fn vehicles(&mut self,paths:&mut std::collections::BTreeMap<String,String>)->Result59<usize>{
  let mut n=0;
  for i in 0..self.pkg.exports.len(){
   let e=&self.pkg.exports[i];
   if !self.pkg.object_name(e.class_index).is_some_and(is_car59){continue}
   let bytes=self.data(i)?;
   let p=&self.pkg;
   let obj=p.read_object(&bytes,&p.exports[i])?;
   for field in ["StaticMesh","BrokenStaticMesh"] { if let Some(TagValue::Object(r))=obj.property(p,field) && *r<0 && (r.unsigned_abs() as usize)<=p.imports.len(){
    let path=import_path(p,r.unsigned_abs() as usize-1);
    paths.insert(path.to_ascii_lowercase(),path);n+=1;}
   }
  }
  Ok(n)
 }
}
pub fn is_car59(s:&str)->bool{["CarExplodable","CarPolice","CarExplodable_CC","CarExplodable_Taxi"].iter().any(|c|c.eq_ignore_ascii_case(s))}

}
fn vehicle_paths59(root:&std::path::Path, pl:bool, base:&Loader, paths:&mut Vec<String>)->Result500<()>{
 use directory59::Directory59;
 use p2_package::{Reader,TagValue,import_path};
 let mut found=std::collections::BTreeMap::new();
 let mut actors=0;let mut maps=0;
 for item in std::fs::read_dir(if pl{root.join("Paradise Lost/Maps")}else{root.join("Maps")})?{
  let path=item?.path();
  if !path.extension().is_some_and(|x|x.eq_ignore_ascii_case("fuk")){continue}
  match Directory59::open(&path).and_then(|mut d|d.vehicles(&mut found)){
   Ok(n)=>{maps+=1;actors+=n},
   Err(e)=>report_line!("INDEX59 {} {e}",path.display())
  }
 }
 for name in ["FX","P2R"]{
  let Some(path)=base.find(name) else{continue};
  let mut d=Directory59::open(path)?;
  for i in 0..d.pkg.exports.len(){
   let e=&d.pkg.exports[i];
   if e.class_index!=0 || !directory59::is_car59(d.pkg.name(e.object_name)){continue}
   let bytes=d.data(i)?;
   let p=&d.pkg;
   let Some(p2_script::ScriptObject::Class(c))=p2_script::read_export(p,&bytes,i)? else{continue};
   let mut r=Reader::new(&bytes);r.seek(c.defaults_offset)?;
   for prop in p.read_properties(&mut r)?{
    if let TagValue::Object(n)=prop.value && n<0 && (n.unsigned_abs() as usize)<=p.imports.len() &&
      p.name(prop.name).to_ascii_lowercase().ends_with("staticmesh"){
      let path=import_path(p,n.unsigned_abs() as usize-1);
      found.insert(path.to_ascii_lowercase(),path);
    }
   }
  }
 }
 report_line!("INDEX59 maps={maps} overrides={actors} paths={}",found.len());
 for path in found.into_values(){
  if !paths.iter().any(|s|s.eq_ignore_ascii_case(&path)){
   report_line!("DYNAMIC59 mesh={path} key={}",key(&path));
   paths.push(path)
  }
 }
 Ok(())
}

// Reorder complete indexed triangles inside one opaque section. Keep original
// winding and material boundaries, and reject regressions in both FIFO models.
fn misses510(idx:&[u16], size:usize)->usize{
 let mut fifo=[u16::MAX;32];let mut n=0;
 for &v in idx{if !fifo[..size].contains(&v){fifo[n%size]=v;n+=1}}
 n
}
fn order510(idx:&mut Vec<u16>,verts:usize)->bool{
 if idx.len()<96||idx.len()>19500||idx.len()%3!=0||verts==0||verts>8192||idx.iter().any(|&v|v as usize>=verts){return false}
 let mut degree=vec![0u16;verts];
 for &v in idx.iter(){degree[v as usize]+=1;}
 let mut starts=Vec::with_capacity(verts+1);starts.push(0usize);
 for &n in &degree{starts.push(starts.last().unwrap()+n as usize)}
 let mut fill=starts.clone();
 let mut adjacent=vec![0u16;idx.len()];
 for (i,&v) in idx.iter().enumerate(){adjacent[fill[v as usize]]=(i/3) as u16;fill[v as usize]+=1}
 let mut seen=vec![false;idx.len()/3];
 let mut fifo=[u16::MAX;16];let mut pos=0;
 let mut out=Vec::with_capacity(idx.len());
 let mut cursor=0;
 while cursor<seen.len(){
  if seen[cursor]{cursor+=1;continue}
  let mut best=cursor;let mut score=0;
  for &v in &fifo{
   if v==u16::MAX||degree[v as usize]==0{continue}
   for &t in &adjacent[starts[v as usize]..starts[v as usize+1]]{
    let t=t as usize;if seen[t]{continue}
    let mut s=0;
    for &w in &idx[3*t..3*t+3]{
     s+=if fifo.contains(&w){64}else{0};
     s+=16/degree[w as usize].max(1);
    }
    if s>score{score=s;best=t}
   }
  }
  seen[best]=true;
  for &v in &idx[3*best..3*best+3]{
   out.push(v);degree[v as usize]-=1;
   if !fifo.contains(&v){fifo[pos%16]=v;pos+=1;}
  }
 }
 if misses510(&out,16)<misses510(idx,16)&&misses510(&out,32)<=misses510(idx,32){*idx=out;true}else{false}
}

pub fn cached514(root:&std::path::Path,pl:bool)->Result500<Models500>{
    let key=crate::cache514::Key::new(root,if pl{"pl-rigs"}else{"base-rigs"},if pl{"pl-heads0112"}else{"pvm-heads0112"},48<<20);
    if let Some(key)=&key && let Some(bytes)=key.bytes()
        && bytes.len()>=20 && &bytes[..4]==b"PVM4"{
        return Ok(Models500{bytes,stats:Stats500::default(),cursor:0})
    }
    let m=build500(root,pl)?;
    if let Some(key)=&key{key.save(&m.bytes);}
    Ok(m)
}
