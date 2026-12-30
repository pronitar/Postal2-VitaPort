use std::{
    collections::HashMap,
    fs::File,
    io::Read,
    path::Path,
    sync::Arc,
};

use p2_package::{Ini, Loader};
use p2_vm::Vm;

use super::{GameVm, ResidentLoader, RunResult, awards_catalog, retail422, ui500};

pub(super) const ATLAS_WIDTH: usize = 512;
pub(super) const ATLAS_HEIGHT: usize = 1024;
pub(super) const TILE: usize = 48;
const COLUMNS: usize = ATLAS_WIDTH / TILE;
const MAX_TILES: usize = COLUMNS * (ATLAS_HEIGHT / TILE);
const MAX_SCRIPT: u64 = 8 * 1024 * 1024;
const MAX_ICON_PACKAGE: u64 = 32 * 1024 * 1024;
const MAX_LOCALIZATION: u64 = 512 * 1024;
const BASE_ICONS: &str = "AchievementIcons";
const PL_ICONS: &str = "PLAchievementIcons";

#[derive(Default)]
pub(super) struct Catalog {
    pub rows: [Vec<Row>; 2],
    pub tiles: Vec<Box<[u8]>>,
}

pub(super) struct Row {
    pub data: awards_catalog::Entry,
    pub localized: [Option<String>; 2],
    pub slots: [i32; 2],
}

impl Catalog {
    pub fn copy_atlas(tiles: &[Box<[u8]>], rgba: &mut [u8]) {
        rgba.fill(0);
        for (index, tile) in tiles.iter().enumerate() {
            let first_x = index % COLUMNS * TILE;
            let first_y = index / COLUMNS * TILE;
            for (row, pixels) in tile.chunks_exact(TILE * 4).enumerate() {
                let offset = ((first_y + row) * ATLAS_WIDTH + first_x) * 4;
                rgba[offset..offset + TILE * 4].copy_from_slice(pixels);
            }
        }
    }
}

fn load_package(loader: &mut Loader, package: &str, max_bytes: u64) -> RunResult<()> {
    let path = loader.find(package).ok_or_else(|| format!("Missing package {package}"))?;
    let metadata = path.metadata()?;
    if !metadata.is_file() || !(1..=max_bytes).contains(&metadata.len()) {
        return Err(format!("Invalid size of package {package}").into());
    }
    loader.load(package)?;
    Ok(())
}

fn read_localization(root: &Path, file: &str) -> Ini {
    let result = (|| -> RunResult<Ini> {
        let path = root.join("System").join(file);
        let mut bytes = Vec::new();
        File::open(path)?.take(MAX_LOCALIZATION + 1).read_to_end(&mut bytes)?;
        if bytes.len() as u64 > MAX_LOCALIZATION {
            return Err("Oversized achievement localization".into());
        }
        Ok(Ini::from_bytes(&bytes))
    })();
    result.unwrap_or_default()
}

fn label(ini: &Ini, section: &str, field: &str, index: usize) -> Option<String> {
    let text = ini.get(section, &format!("{field}[{index}]"))?.trim().trim_matches('"');
    (!text.is_empty() && !text.contains(['\0', '\u{fffd}']))
        .then(|| text.replace(['\r', '\t'], " "))
}

fn class_rows(vm: &mut GameVm, package: &str, class: &str, ini: &Ini) -> RunResult<Vec<Row>> {
    let class_id = vm.find_class(package, class)?;
    let object = vm.new_object(class_id, None);
    let mut rows = Vec::new();
    for (index, mut data) in awards_catalog::entries(vm, object)?.into_iter().enumerate() {
        if data.ignored {
            continue;
        }
        if data.key.len() >= 96 || !data.goal.is_finite() || !(0.0..=i32::MAX as f32).contains(&data.goal)
            || rows.len() >= MAX_TILES
        {
            return Err("Invalid achievement limits".into());
        }
        let localized = [
            label(ini, class, "AchievementsDisplayName", index),
            label(ini, class, "AchievementsDescription", index),
        ];
        data.name = data.name.replace(['\r', '\t', '\0'], " ");
        data.description = data.description.replace(['\r', '\t', '\0'], " ");
        rows.push(Row { data, localized, slots: [-1; 2] });
    }
    if rows.is_empty() {
        return Err("No visible achievements".into());
    }
    Ok(rows)
}

fn tile(loader: &Loader, reference: &str) -> RunResult<Box<[u8]>> {
    let (package, _) = reference.split_once('.').ok_or("Missing icon package")?;
    if ![BASE_ICONS, PL_ICONS].iter().any(|name| package.eq_ignore_ascii_case(name)) {
        return Err("Unexpected icon package".into());
    }
    let (id, index) = loader.loaded_export_by_path_of_class(reference, "Texture")
        .ok_or("Missing icon texture")?;
    let (width, height, rgba) = ui500::pixels(loader, id, index)?;
    if rgba.len() != (width * height) as usize {
        return Err("Invalid icon dimensions".into());
    }
    let side = TILE as u32 - 2;
    let mut pixels = Vec::with_capacity(TILE * TILE * 4);
    // Area filtering and one replicated border pixel on each side.
    for y in 0..TILE as u32 {
        let gy = y.clamp(1, side);
        let top = (gy - 1) * height / side;
        let bottom = (gy * height / side).max(top + 1);
        for x in 0..TILE as u32 {
            let gx = x.clamp(1, side);
            let left = (gx - 1) * width / side;
            let right = (gx * width / side).max(left + 1);
            let count = (bottom - top) * (right - left);
            let mut sum = [0; 3];
            for iy in top..bottom {
                for ix in left..right {
                    let pixel = rgba[(iy * width + ix) as usize];
                    for (dst, channel) in sum.iter_mut().zip(pixel) {
                        *dst += u32::from(channel);
                    }
                }
            }
            pixels.extend(sum.map(|value| ((value + count / 2) / count) as u8));
            pixels.push(255);
        }
    }
    Ok(pixels.into_boxed_slice())
}

fn add_art(catalog: &mut Catalog, loader: &Loader) {
    let mut slots = HashMap::new();
    for row in catalog.rows.iter_mut().flatten() {
        for (out, reference) in row.slots.iter_mut().zip([&row.data.locked, &row.data.unlocked]) {
            if reference.is_empty() {
                continue;
            }
            *out = *slots.entry(reference.to_ascii_lowercase()).or_insert_with(|| {
                if catalog.tiles.len() >= MAX_TILES {
                    return -1;
                }
                let Ok(pixels) = tile(loader, reference) else {
                    return -1;
                };
                let slot = catalog.tiles.len() as i32;
                catalog.tiles.push(pixels);
                slot
            });
        }
    }
}

pub(super) fn read(game: &Path) -> RunResult<Catalog> {
    let base = retail422::packages(game, false);
    let expansion = retail422::packages(game, true);
    let base_labels = read_localization(&base, "GameTypes.int");
    let expansion_labels = read_localization(&expansion, "PLGame.int");
    let mut patterns = vec!["System/*.u".to_owned(), "Textures/*.utx".to_owned()];
    let prepare_pl = expansion.join("System/PLGame.u").is_file();
    if prepare_pl {
        let relative = expansion.strip_prefix(&base)?;
        let folder = relative.to_str().ok_or("Invalid expansion folder")?;
        patterns.extend([format!("{folder}/System/*.u"), format!("{folder}/Textures/*.utx")]);
    }
    let mut loader = Loader::new(&base, &patterns)?;
    loader.graphics500 = true;
    for package in ["Core", "Engine", "FPSGame", "Postal2Game", "GameTypes"] {
        load_package(&mut loader, package, MAX_SCRIPT)?;
    }
    let pl = prepare_pl && match load_package(&mut loader, "PLGame", MAX_SCRIPT) {
        Ok(()) => true,
        Err(error) => {
            report_line!("AWARDS013 PL package: {error}");
            false
        }
    };
    for package in [BASE_ICONS, PL_ICONS].into_iter().take(1 + pl as usize) {
        if let Err(error) = load_package(&mut loader, package, MAX_ICON_PACKAGE) {
            report_line!("AWARDS013 icon package: {error}");
        }
    }
    let loader = Arc::new(loader);
    let mut vm = Vm::new(ResidentLoader(Arc::clone(&loader)));
    let mut catalog = Catalog::default();
    catalog.rows[0] = class_rows(&mut vm, "GameTypes", "P2AchievementManager", &base_labels)?;
    if pl {
        match class_rows(&mut vm, "PLGame", "PLAchievementManager", &expansion_labels) {
            Ok(mut rows) => {
                let labels = catalog.rows[0].iter().map(|row| {
                    (row.data.key.to_ascii_lowercase(), &row.localized)
                }).collect::<HashMap<_, _>>();
                for row in &mut rows {
                    if let Some(base) = labels.get(&row.data.key.to_ascii_lowercase()) {
                        for (out, original) in row.localized.iter_mut().zip(*base) {
                            if out.is_none() {
                                out.clone_from(original);
                            }
                        }
                    }
                }
                catalog.rows[1] = rows;
            }
            Err(error) => report_line!("AWARDS013 PL catalog: {error}"),
        }
    }
    drop(vm);
    add_art(&mut catalog, &loader);
    Ok(catalog)
}
