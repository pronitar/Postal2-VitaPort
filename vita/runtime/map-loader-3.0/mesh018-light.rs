// StaticMeshInstance stores light references and one visibility bit per vertex.
// Rebuild missing colors once, while compiling the normal scene stream.
struct MeshLamp018 {
    position: Vector,
    direction: Vector,
    radius: f32,
    cone: f32,
    effect: u8,
    rgb: [f32; 3],
}

fn mesh_hsv_value018(value: f32) -> f32 {
    let value = value * 1.4 / 255.;
    (value * 0.7 / (0.01 + value.sqrt())).clamp(0., 1.)
}

impl MeshLamp018 {
    fn read(props: &p2_script::ObjectProperties<'_>, brightness: f32) -> Option<Self> {
        if props.bool("bDeleteMe") || props.bool("bDynamicLight") || props.byte("LightType") == 0 {
            return None;
        }
        let value = |name| match props.get(name, 0).map(|(_, v)| v) {
            Some(p2_script::StoredValue::Float(v)) => *v,
            Some(p2_script::StoredValue::Byte(v)) => f32::from(*v),
            _ => 0.,
        };
        let power = value("LightBrightness");
        let radius = (value("LightRadius").trunc() + 1.) * 25.;
        let position = props.vector("Location");
        let effect = props.byte("LightEffect");
        if !power.is_finite() || power <= 0. || !radius.is_finite() || radius <= 0.
            || !position.into_iter().all(f32::is_finite)
        {
            return None;
        }
        let direction = if matches!(effect, 8 | 12 | 20) {
            p2_math::Rotator::from(props.rotator("Rotation")).vector()
        } else {
            Vector::ZERO
        };
        let cone = 1. - f32::from(props.byte("LightCone")) / 256.;
        let rgb = crate::light_chroma016::light_chroma(props.byte("LightHue"), props.byte("LightSaturation"))
            .map(|c| c * mesh_hsv_value018(255.) * power * brightness * 0.5);
        Some(Self { position: position.into(), direction, radius, cone, effect, rgb })
    }

    fn sample(&self, point: Vector, normal: Vector) -> f32 {
        if self.effect == 20 {
            return 2. * (-self.direction.dot(normal)).max(0.);
        }
        let to_light = self.position - point;
        let d2 = to_light.size_squared();
        if !d2.is_finite() || d2 >= self.radius * self.radius {
            return 0.;
        }
        if self.effect == 17 {
            return 2. * (1. - (to_light.x * to_light.x + to_light.y * to_light.y) / (self.radius * self.radius)).max(0.);
        }
        let facing = to_light.dot(normal);
        if facing <= 0. || d2 <= f32::EPSILON {
            return 0.;
        }
        let distance = d2.sqrt();
        let t = distance / self.radius;
        if self.effect == 13 {
            return 2. * (1.02 - t).sqrt();
        }
        let base = 2. * (1. - t) * (1. - t) * (1. + 2. * t) * (facing / distance);
        if matches!(self.effect, 8 | 12) {
            let cosine = -to_light.dot(self.direction) / distance;
            if cosine <= self.cone || self.cone >= 1. {
                return 0.;
            }
            let spot = (cosine - self.cone) / (1. - self.cone);
            return base * spot * spot;
        }
        base
    }
}

struct MeshLighting018 {
    lamps: HashMap<i32, Option<MeshLamp018>>,
    ambient: Vec<[f32; 3]>,
    default_ambient: [f32; 3],
    actor_zones: Vec<(u32, u8)>,
    brightness: f32,
    samples_left: usize,
}

fn mesh_zone_ambient018(props: &p2_script::ObjectProperties<'_>) -> [f32; 3] {
    let brightness = mesh_hsv_value018(f32::from(props.byte("AmbientBrightness")));
    crate::light_chroma016::light_chroma(props.byte("AmbientHue"), props.byte("AmbientSaturation"))
        .map(|c| c * brightness)
}

fn mesh_point_zone018(model: &Model, position: [f32; 3]) -> u8 {
    if model.zones.is_empty() || !position.into_iter().all(f32::is_finite) {
        return 0;
    }
    let [x, y, z] = position;
    let mut index = 0;
    let mut zone = 0;
    for _ in 0..model.nodes.len().min(2048) {
        let Some(node) = model.nodes.get(index) else { break; };
        let [nx, ny, nz, w] = node.plane;
        let front = nx * x + ny * y + nz * z >= w;
        zone = node.zones[usize::from(front)];
        let Some(child) = (if front { node.front } else { node.back }) else { break; };
        index = child;
    }
    zone
}

impl MeshLighting018 {
    fn new<'a>(objects: &mut Objects<'a, Loader>, src: Source<'a>, model: &Model) -> Self {
        let level = src.package.exports.iter().position(|e| p2_script::class_name(src.package, e) == "LevelInfo")
            .and_then(|i| objects.read(src, i).ok());
        let default = level.as_ref().map_or([0.; 3], mesh_zone_ambient018);
        let brightness = match level.as_ref().and_then(|p| p.get("Brightness", 0)) {
            Some((_, p2_script::StoredValue::Float(v))) if v.is_finite() => v.clamp(0., 16.),
            _ => 1.,
        };
        let ambient = model.zones.iter().take(256).map(|z| {
            let export = z.actor.checked_sub(1).and_then(|i| usize::try_from(i).ok());
            export.and_then(|i| objects.read(src, i).ok()).as_ref().map_or(default, mesh_zone_ambient018)
        }).collect();
        // Keep only the zone byte for eligible placements. The full model is
        // discarded before the terrain textures and the display meshes load.
        let mut actor_zones = Vec::new();
        for (i, export) in src.package.exports.iter().enumerate() {
            if !matches!(p2_script::class_name(src.package, export), "StaticMeshActor" | "UrineBucket") {
                continue;
            }
            let Ok(props) = objects.read(src, i) else { continue; };
            if props.bool("bUnlit") || props.bool("bHidden")
                || !props.object_in("StaticMeshInstance", src.package).is_some_and(|r| r > 0)
            {
                continue;
            }
            let Ok(index) = u32::try_from(i) else { break; };
            if actor_zones.try_reserve(1).is_err() { break; }
            actor_zones.push((index, mesh_point_zone018(model, props.vector("Location"))));
        }
        Self { lamps: HashMap::new(), ambient, default_ambient: default, actor_zones, brightness, samples_left: 8_000_000 }
    }

    fn colors<'a>(
        &mut self, objects: &mut Objects<'a, Loader>, src: Source<'a>, actor_index: usize,
        actor: &MeshActor<'_>, mesh: &DisplayMesh518, positions: &[[f32; 3]],
        data: &StaticMeshInstance, glow: u8,
    ) -> Option<Vec<[u8; 3]>> {
        let n = positions.len();
        if n == 0 || data.lights.is_empty() || data.lights.len() > 1024
            || mesh.normals.len() != n || data.colors.len() != n
            || data.lights.iter().any(|light| light.visibility.len() != n.div_ceil(8))
        {
            return None;
        }
        let samples = n.checked_mul(data.lights.len())?;
        self.samples_left = self.samples_left.checked_sub(samples)?;
        let brightness = self.brightness;
        self.lamps.try_reserve(data.lights.len().min(1024usize.saturating_sub(self.lamps.len()))).ok()?;
        for info in &data.lights {
            if self.lamps.len() >= 1024 {
                break;
            }
            self.lamps.entry(info.actor).or_insert_with(|| {
                let i = usize::try_from(info.actor.checked_sub(1)?).ok()?;
                MeshLamp018::read(&objects.read(src, i).ok()?, brightness)
            });
        }
        let lamps = data.lights.iter().filter_map(|info| {
            self.lamps.get(&info.actor).and_then(Option::as_ref).map(|lamp| (info, lamp))
        }).collect::<Vec<_>>();
        if lamps.is_empty() {
            return None;
        }

        let zone = self.actor_zones.binary_search_by_key(&actor_index, |&(i, _)| i as usize).ok()
            .map_or(0, |i| self.actor_zones[i].1 as usize);
        let ambient = self.ambient.get(zone).copied().unwrap_or(self.default_ambient);
        let glow = if glow == 255 { 0.1 } else { f32::from(glow) / 255. };
        let ambient = ambient.map(|c| ((c + glow) * 255.).floor().clamp(0., 255.) * 0.5);
        let inverse = <[f32; 3]>::from(actor.scale).map(|s| {
            if s.is_finite() && s.abs() > 1e-8 { 1. / s } else { 0. }
        });
        let mut output = Vec::new();
        output.try_reserve_exact(n).ok()?;
        for (i, (&point, local)) in positions.iter().zip(&mesh.normals).enumerate() {
            // Normals transform by the inverse transpose, including reflected scale.
            let world = actor.rotation.rotate(Vector::from([0, 1, 2].map(|j| local[j] * inverse[j])));
            let length = world.size_squared();
            let normal = if length.is_finite() && length > 1e-16 { world / length.sqrt() } else { Vector::ZERO };
            let mut rgb = ambient;
            for (info, lamp) in &lamps {
                if info.reaches(i) {
                    let intensity = lamp.sample(point.into(), normal);
                    for j in 0..3 {
                        rgb[j] += (lamp.rgb[j] * intensity).floor().clamp(0., 255.);
                    }
                }
            }
            let tint = mesh.colors018.get(i).copied().unwrap_or([255; 4]);
            output.push([0, 1, 2].map(|j| (rgb[j].clamp(0., 255.) * f32::from(tint[j]) / 255.) as u8));
        }
        Some(output)
    }
}

fn mesh_face_tint018(colors: &[[u8; 3]], indices: [usize; 3]) -> u32 {
    let channels = [0, 1, 2].map(|channel| {
        let sum = indices.into_iter().map(|i| u32::from(colors[i][channel])).sum::<u32>();
        ((sum as f32 / (3. * 127.5)).clamp(0., 1.).sqrt() * 7.).round() as u32
    });
    (0xa000 | channels[0] | (channels[1] << 3) | (channels[2] << 6)) << 16
}

// Preserve the two original faces but shade a planar parallelogram with the
// mean of its four real corners. A per-triangle mean gives the diagonal twice
// the weight of the other corners and exposes it on tall, smooth columns.
fn mesh_quad0111(points: &[[f32;3]], colors: &[[u8;3]], a: [usize;3], b: [usize;3]) -> Option<u32> {
    let extra = *b.iter().find(|i| !a.contains(i))?;
    let opposite = a.iter().position(|i| !b.contains(i))?;
    let (p,q) = (a[(opposite+1)%3],a[(opposite+2)%3]);
    if p == q || !b.contains(&p) || !b.contains(&q) || a[opposite] == p || a[opposite] == q {return None;}
    let c = a[opposite];
    // Match only the common diagonal. Drop folds, corners and seams.
    let mut cross = [0.;3];
    for axis in 0..3 {
        let d = points[p][axis]-points[c][axis] - (points[extra][axis]-points[q][axis]);
        if !d.is_finite() || d.abs()>0.015625 {return None;}
        let j=(axis+1)%3;
        let k=(axis+2)%3;
        cross[axis]=(points[p][j]-points[c][j])*(points[q][k]-points[c][k])
            -(points[p][k]-points[c][k])*(points[q][j]-points[c][j]);
    }
    if cross.iter().map(|x| x*x).sum::<f32>()<0.01 {return None;}
    let channels=[0,1,2].map(|channel| {
        let sum=[p,q,c,extra].into_iter().map(|i|u32::from(colors[i][channel])).sum::<u32>();
        ((sum as f32 / (4. * 127.5)).clamp(0.,1.).sqrt()*7.).round() as u32
    });
    Some((0xa000 | channels[0] | (channels[1]<<3) | (channels[2]<<6))<<16)
}
