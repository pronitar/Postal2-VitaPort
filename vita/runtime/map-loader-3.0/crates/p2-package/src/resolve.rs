use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use rustc_hash::{FxHashMap, FxHashSet};

use crate::caseless::{Caseless, Text, caseless_cmp};
use crate::flags::RF_PUBLIC;
use crate::{Error, Export, Ini, NAME_CLASS, NAME_CORE, NAME_PACKAGE, Package, split_path};

const MAX_IMPORT_DEPTH: usize = 64;

#[derive(Debug, thiserror::Error)]
pub enum ResolveError {
    #[error("{path}: {source}")]
    Io { path: PathBuf, source: std::io::Error },
    #[error("{path}: {source}")]
    Parse { path: PathBuf, source: Error },
    #[error("package {0} not found in the search paths")]
    PackageNotFound(String),
    #[error("{class} {path} not found")]
    ObjectNotFound { class: String, path: String },
    #[error("{class} {path} is not public")]
    Private { class: String, path: String },
    #[error("malformed import {0}")]
    BadImport(String),
    #[error("object reference {0} out of range")]
    BadReference(i32),
    #[error("package {0} is not loaded, and this loader loads no more")]
    Frozen(String),
}

#[derive(Debug)]
pub struct ExportsByName(Box<[usize]>);

impl ExportsByName {
    pub fn new(package: &Package) -> Self {
        let names: Vec<_> = package.exports.iter().map(|export| package.name(export.object_name)).collect();
        let mut order: Vec<usize> = (0..package.exports.len()).collect();
        order.sort_by(|&a, &b| caseless_cmp(names[a], names[b]));
        Self(order.into_boxed_slice())
    }

    pub fn get(&self, package: &Package, name: &str) -> &[usize] {
        let order_of = |index: &usize| caseless_cmp(package.name(package.exports[*index].object_name), name);
        let start = self.0.partition_point(|index| order_of(index).is_lt());
        let len = self.0[start..].partition_point(|index| order_of(index).is_eq());
        &self.0[start..start + len]
    }

    pub fn export_by_path(&self, package: &Package, path: &str) -> Option<usize> {
        let (outers, name) = split_path(path);
        package.export_among(self.get(package, name).iter().copied(), outers)
    }
}

pub fn map_file(path: &Path) -> std::io::Result<memmap2::Mmap> {
    let file = std::fs::File::open(path)?;
    #[expect(unsafe_code, reason = "package files memory-mapped")]
    // SAFETY: the map is read-only; another process truncating the file during play would fault, which we accept.
    unsafe { memmap2::Mmap::map(&file) }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PackageId(usize);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resolved {
    pub package: PackageId,
    pub export: Option<usize>,
}

#[derive(Debug)]
pub struct LoadedPackage {
    pub name: String,
    pub path: PathBuf,
    pub package: Package,
    pub data: MapBytes,
    exports_by_name: ExportsByName,
}

#[derive(Debug, Default, Clone)]
pub struct Loader {
    files: FxHashMap<Caseless, PathBuf>,
    packages: Vec<Arc<LoadedPackage>>,
    ids: FxHashMap<Caseless, PackageId>,
    ids_by_address: FxHashMap<usize, PackageId>,
    resolved_imports: Vec<Box<[OnceLock<Resolved>]>>,
    frozen: bool,
    pub graphics500: bool,
}

pub fn search_paths(ini: &str) -> Vec<String> {
    Ini::parse(ini).get_all("Core.System", "Paths").map(str::to_owned).collect()
}

impl Loader {
    pub fn open(system_dir: &Path) -> Result<Self, ResolveError> {
        Self::open_with(system_dir, &[])
    }

    pub fn open_with(system_dir: &Path, extra: &[String]) -> Result<Self, ResolveError> {
        let postal2 = system_dir.join("Postal2.ini");
        let ini = if postal2.is_file() { postal2 } else { system_dir.join("Default.ini") };
        let text = std::fs::read(&ini).map_err(|source| ResolveError::Io { path: ini, source })?;
        let mut paths = search_paths(&String::from_utf8_lossy(&text));
        paths.extend_from_slice(extra);
        Self::new(system_dir, &paths)
    }

    pub fn new(system_dir: &Path, search_paths: &[String]) -> Result<Self, ResolveError> {
        let mut files = FxHashMap::default();
        for pattern in search_paths {
            let Some((dir, ext)) = pattern.split_once('*') else { continue };
            let dir = search_dir53b(system_dir,dir);
            // Optional add-on data is often completely absent in 1000/1337.
            // Avoid asking VitaShell's filesystem for parents which do not exist.
            if dir.iter().any(|c|c.eq_ignore_ascii_case("Paradise Lost")) && !dir.is_dir() { continue; }
            let ext = ext.to_ascii_lowercase();
            let entries = match entries53b(&dir) {
                Ok(entries) => entries,
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
                Err(source) => return Err(ResolveError::Io { path: dir, source }),
            };
            for entry in entries {
                
                let Some(file_name) = entry.to_str().map(str::to_ascii_lowercase) else { continue };
                if let Some(name) = file_name.strip_suffix(&ext) {
                    files.entry(Caseless(name.into())).or_insert_with(|| dir.join(&entry));
                }
            }
        }
        Ok(Self { files, ..Self::default() })
    }

    // A TerrainInfo import can live in a mesh package. Do not index all USX files
    // or change the search order for script packages. Only resolve this known
    // heightmap if the regular paths did not supply it.
    pub fn register_terrain96(&mut self, map: PackageId, name: &str) {
        if !name.eq_ignore_ascii_case("Halloween2014") || self.find(name).is_some() { return; }
        let Some(root)=self.package(map).path.parent().and_then(Path::parent) else {return};
        let candidate=root.join("StaticMeshes").join("Halloween2014.usx");
        if candidate.is_file() {
            self.files.entry(Caseless("halloween2014".into())).or_insert(candidate);
        }
    }

    pub fn package_names(&self) -> impl Iterator<Item = &str> {
        self.files.keys().map(|key| &*key.0)
    }

    pub fn find(&self, name: &str) -> Option<&Path> {
        self.files.get(&name as &dyn Text).map(PathBuf::as_path)
    }

    pub fn load(&mut self, name: &str) -> Result<PackageId, ResolveError> {
        if let Some(id) = self.loaded_id(name) {
            self.package(id).data.reload()?;
            return Ok(id);
        }
        if self.frozen {
            return Err(ResolveError::Frozen(name.to_owned()));
        }
        let (key, path) = self.files.get_key_value(&name as &dyn Text).ok_or_else(|| ResolveError::PackageNotFound(name.to_owned()))?;
        let (key, path) = (key.clone(), path.clone());
        if self.graphics500 && let Some(p)=Self::shared58(&path){
            return Ok(self.push(key,p));
        }
        let graphics=self.graphics500 && path.extension().is_some_and(|x|x.eq_ignore_ascii_case("utx")||x.eq_ignore_ascii_case("usx"));
        let (data,package)=if graphics || path.extension().is_some_and(|ext|ext.eq_ignore_ascii_case("ukx")) || Loader::streamed_utx422(&path){ motion_open30(&path,graphics).map_err(|source|ResolveError::Io{path:path.clone(),source})? }else{ let data = MapBytes::open(&path)?;
        let package = Package::parse(&data).map_err(|source| ResolveError::Parse { path: path.clone(), source })?; (data,package)};

        let exports_by_name = ExportsByName::new(&package);
        let name = path.file_stem().map_or_else(|| name.to_owned(), |s| s.to_string_lossy().into_owned());
        Ok(self.push(key, Arc::new(LoadedPackage { name, path, package, data, exports_by_name })))
    }

    pub fn sleep_map(&mut self, id: PackageId) {
        let old = &self.packages[id.0];
        if !old.path.extension().is_some_and(|ext|ext.eq_ignore_ascii_case("fuk")||ext.eq_ignore_ascii_case("usa")||ext.eq_ignore_ascii_case("bak")) { return; }
        let package=old.package.clone();
        let exports_by_name=ExportsByName::new(&package);
        let fresh=Arc::new(LoadedPackage{name:old.name.clone(),path:old.path.clone(),
            data:MapBytes{motion:None,path:old.path.clone(),size:old.data.size,bytes:OnceLock::new()}, package,exports_by_name});
        self.ids_by_address.remove(&(std::ptr::from_ref(&old.package) as usize));
        self.ids_by_address.insert(std::ptr::from_ref(&fresh.package) as usize,id);
        self.packages[id.0]=fresh;
    }

    pub fn freeze(&mut self) {
        self.frozen = true;
    }

    fn push(&mut self, key: Caseless, loaded: Arc<LoadedPackage>) -> PackageId {
        let id = PackageId(self.packages.len());
        self.ids_by_address.insert(std::ptr::from_ref(&loaded.package) as usize, id);
        self.resolved_imports.push(loaded.package.imports.iter().map(|_| OnceLock::new()).collect());
        self.packages.push(loaded);
        self.ids.insert(key, id);
        id
    }

    pub fn load_scripts(&mut self) -> Result<(), ResolveError> {
        let is_script = |path: &PathBuf| path.extension().is_some_and(|e| e.eq_ignore_ascii_case("u"));
        let names: Vec<Caseless> = self.files.iter().filter(|(_, path)| is_script(path)).map(|(n, _)| n.clone()).collect();
        for name in names {
            self.load(&name.0)?;
        }
        Ok(())
    }

    pub fn package(&self, id: PackageId) -> &LoadedPackage {
        &self.packages[id.0]
    }

    pub fn resolve(&mut self, id: PackageId, reference: i32) -> Result<Option<Resolved>, ResolveError> {
        match reference {
            0 => Ok(None),
            ..0 => self.resolve_import(id, reference.unsigned_abs() as usize - 1).map(Some),
            1.. => self.resolve_loaded(id, reference).map(Some).ok_or(ResolveError::BadReference(reference)),
        }
    }

    pub fn resolve_import(&mut self, id: PackageId, index: usize) -> Result<Resolved, ResolveError> {
        if let Some(&resolved) = self.resolved_imports[id.0].get(index).and_then(OnceLock::get) {
            return Ok(resolved);
        }
        let top = self.top_package(id, index)?;
        let loaded = Arc::clone(&self.packages[id.0]);
        self.load(loaded.package.name(top))?;
        self.resolve_loaded_import(id, index, 0)
    }

    pub fn resolve_loaded(&self, id: PackageId, reference: i32) -> Option<Resolved> {
        match reference {
            1.. if (reference as usize) <= self.package(id).package.exports.len() => {
                Some(Resolved { package: id, export: Some(reference as usize - 1) })
            }
            ..=-1 => self.resolve_loaded_import(id, reference.unsigned_abs() as usize - 1, 0).ok(),
            _ => None,
        }
    }

    pub fn export_by_path(&mut self, path: &str) -> Result<Option<(PackageId, usize)>, ResolveError> {
        self.load_path_package(path)?;
        Ok(self.find_loaded_export(path, None))
    }

    pub fn export_by_path_of_class(&mut self, path: &str, class: &str) -> Result<Option<(PackageId, usize)>, ResolveError> {
        self.load_path_package(path)?;
        Ok(self.find_loaded_export(path, Some(class)))
    }

    fn load_path_package(&mut self, path: &str) -> Result<(), ResolveError> {
        if let Some((package, _)) = path.split_once('.') {
            self.load(package)?;
        }
        Ok(())
    }

    pub fn loaded_export_by_path(&self, path: &str) -> Option<(PackageId, usize)> {
        self.find_loaded_export(path, None)
    }

    pub fn loaded_export_by_path_of_class(&self, path: &str, class: &str) -> Option<(PackageId, usize)> {
        self.find_loaded_export(path, Some(class))
    }

    fn find_loaded_export(&self, path: &str, class: Option<&str>) -> Option<(PackageId, usize)> {
        let (package, rest) = path.split_once('.')?;
        let id = self.loaded_id(package)?;
        let loaded = self.package(id);
        let pkg = &loaded.package;
        let (outers, name) = split_path(rest);
        let of_class = |index: &usize| {
            class.is_none_or(|class| pkg.object_name(pkg.exports[*index].class_index).unwrap_or(NAME_CLASS).eq_ignore_ascii_case(class))
        };
        let candidates = loaded.exports_by_name.get(pkg, name).iter().copied().filter(of_class);
        pkg.export_among(candidates, outers).map(|index| (id, index))
    }

    pub fn load_imports(&mut self, id: PackageId) -> Result<(), ResolveError> {
        self.load_imports_with(id, |_, _| {})
    }

    pub fn load_imports_with(&mut self, id: PackageId, mut progress: impl FnMut(usize, usize)) -> Result<(), ResolveError> {
        let mut pending = vec![id];
        let mut reached: FxHashSet<PackageId> = [id].into_iter().collect();
        let mut done = 0;
        while let Some(id) = pending.pop() {
            done += 1;
            progress(done, done + pending.len());
            let pkg = &self.package(id).package;
            let names: Vec<String> = pkg
                .imports
                .iter()
                .filter(|import| import.package_index == 0)
                .map(|import| pkg.name(import.object_name).to_owned())
                .filter(|name| self.find(name).is_some())
                .collect();
            for name in names {
                let next = self.load(&name)?;
                if reached.insert(next) {
                    pending.push(next);
                }
            }
        }
        Ok(())
    }

    pub fn load_imported(&mut self, classes: &[&str]) -> Result<usize, ResolveError> {
        let (mut scanned, mut count) = (0, 0);
        while scanned < self.packages.len() {
            let mut wanted: Vec<String> = Vec::new();
            for index in scanned..self.packages.len() {
                let pkg = &self.packages[index].package;
                for (i, import) in pkg.imports.iter().enumerate() {
                    if classes.iter().any(|c| pkg.name(import.class_name).eq_ignore_ascii_case(c))
                        && let Ok(name) = self.top_package(PackageId(index), i).map(|top| pkg.name(top))
                        && self.loaded_id(name).is_none()
                        && self.find(name).is_some()
                        && !wanted.iter().any(|known| known.eq_ignore_ascii_case(name))
                    {
                        wanted.push(name.to_owned());
                    }
                }
            }
            scanned = self.packages.len();
            for name in wanted {
                self.load(&name)?;
                count += 1;
            }
        }
        Ok(count)
    }

    pub fn adopt(&mut self, other: &Self) {
        let mut added: Vec<(&Caseless, PackageId)> = other.ids.iter().filter(|(key, _)| !self.ids.contains_key(*key)).map(|(k, &id)| (k, id)).collect();
        added.sort_by_key(|(_, id)| id.0);
        for (key, id) in added {
            self.push(key.clone(), Arc::clone(&other.packages[id.0]));
        }
    }

    pub fn loaded_id(&self, name: &str) -> Option<PackageId> {
        self.ids.get(&name as &dyn Text).copied()
    }

    pub fn id_of(&self, package: &Package) -> Option<PackageId> {
        self.ids_by_address.get(&(std::ptr::from_ref(package) as usize)).copied()
    }

    pub fn loaded_export(&self, id: PackageId, reference: i32) -> Option<(PackageId, usize)> {
        let resolved = self.resolve_loaded(id, reference)?;
        Some((resolved.package, resolved.export?))
    }

    fn top_package(&self, id: PackageId, index: usize) -> Result<usize, ResolveError> {
        let pkg = &self.package(id).package;
        let mut current = index;
        for _ in 0..=pkg.imports.len() {
            let import = pkg.imports.get(current).ok_or(ResolveError::BadReference(-(current as i32) - 1))?;
            match import.package_index {
                0 => return Ok(import.object_name),
                n @ ..0 => current = n.unsigned_abs() as usize - 1,
                _ => break,
            }
        }
        Err(ResolveError::BadImport(import_path(pkg, index)))
    }

    fn resolve_loaded_import(&self, id: PackageId, index: usize, depth: usize) -> Result<Resolved, ResolveError> {
        let cached = self.resolved_imports[id.0].get(index).ok_or(ResolveError::BadReference(-(index as i32) - 1))?;
        if let Some(&resolved) = cached.get() {
            return Ok(resolved);
        }
        let resolved = self.resolve_uncached_import(id, index, depth)?;
        Ok(*cached.get_or_init(|| resolved))
    }

    fn resolve_uncached_import(&self, id: PackageId, index: usize, depth: usize) -> Result<Resolved, ResolveError> {
        let pkg = &self.package(id).package;
        let import = &pkg.imports[index];
        if depth > MAX_IMPORT_DEPTH {
            return Err(ResolveError::BadImport(import_path(pkg, index)));
        }
        let object_name = pkg.name(import.object_name);
        let class_name = pkg.name(import.class_name);
        let class_package = pkg.name(import.class_package);

        let outer = match import.package_index {
            0 if class_name.eq_ignore_ascii_case(NAME_PACKAGE) && class_package.eq_ignore_ascii_case(NAME_CORE) => {
                let package = self.loaded_id(object_name).ok_or_else(|| ResolveError::PackageNotFound(object_name.to_owned()))?;
                return Ok(Resolved { package, export: None });
            }
            n @ ..0 => self.resolve_loaded_import(id, n.unsigned_abs() as usize - 1, depth + 1)?,
            _ => return Err(ResolveError::BadImport(import_path(pkg, index))),
        };

        let source = self.package(outer.package);
        let found = source.find_export(object_name, class_name, class_package, outer.export);
        let class = || format!("{class_package}.{class_name}");
        let path = || import_path(pkg, index);
        match found {
            Some(export) if source.package.exports[export].object_flags & RF_PUBLIC != 0 => {
                Ok(Resolved { package: outer.package, export: Some(export) })
            }
            Some(_) => Err(ResolveError::Private { class: class(), path: path() }),
            None => Err(ResolveError::ObjectNotFound { class: class(), path: path() }),
        }
    }
}

impl LoadedPackage {
    pub fn entries72(&self,name:&str)->&[usize] {
        self.exports_by_name.get(&self.package,name)
    }
    fn find_export(&self, name: &str, class_name: &str, class_package: &str, outer: Option<usize>) -> Option<usize> {
        self.exports_by_name.get(&self.package, name).iter().rev().copied().find(|&index| {
            let export = &self.package.exports[index];
            let (export_class, export_class_package) = self.export_class(export);
            let outer_matches = match outer {
                None => export.package_index == 0,
                // The engine also accepts a top-level export for a nested import.
                Some(outer) => export.package_index == 0 || export.package_index == outer as i32 + 1,
            };
            outer_matches
                && export_class.eq_ignore_ascii_case(class_name)
                && export_class_package.eq_ignore_ascii_case(class_package)
        })
    }

    fn export_class(&self, export: &Export) -> (&str, &str) {
        let pkg = &self.package;
        match export.class_index {
            0 => (NAME_CLASS, NAME_CORE),
            1.. => (pkg.object_name(export.class_index).unwrap_or(""), &self.name),
            n => {
                let class_package = pkg
                    .imports
                    .get(n.unsigned_abs() as usize - 1)
                    .and_then(|import| pkg.object_name(import.package_index))
                    .unwrap_or("");
                (pkg.object_name(n).unwrap_or(""), class_package)
            }
        }
    }
}

pub fn import_path(pkg: &Package, index: usize) -> String {
    let mut parts = Vec::new();
    let mut reference = -(index as i32) - 1;
    while reference != 0 && parts.len() <= pkg.imports.len() {
        let Some(name) = pkg.object_name(reference) else { break };
        parts.push(name);
        reference = match reference {
            ..0 => pkg.imports[reference.unsigned_abs() as usize - 1].package_index,
            _ => pkg.exports[reference as usize - 1].package_index,
        };
    }
    parts.reverse();
    parts.join(".")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_paths_from_core_system_only() {
        let ini = "[Engine.Engine]\nPaths=nope\n[Core.System]\nCachePath=..\\Cache\nPaths=..\\System\\*.u\n\
                   paths = ..\\Maps\\*.fuk\n[Other]\nPaths=..\\x\\*.y\n";
        assert_eq!(search_paths(ini), ["..\\System\\*.u", "..\\Maps\\*.fuk"]);
    }

    #[test]
    fn extra_search_dir_found_after_install() {
        let root = std::env::temp_dir().join(format!("p2-loader-extra-{}", std::process::id()));
        let (system, extra) = (root.join("System"), root.join("Packages"));
        for dir in [&system, &extra] {
            std::fs::create_dir_all(dir).unwrap();
        }
        std::fs::write(system.join("Postal2.ini"), "[Core.System]\nPaths=..\\System\\*.u\n").unwrap();
        for file in [system.join("Shell.u"), extra.join("Shell.u"), extra.join("P2Modern.u")] {
            std::fs::write(file, b"").unwrap();
        }
        let loader = Loader::open_with(&system, &[format!("{}/*.u", extra.display())]).unwrap();
        assert!(loader.find("P2Modern").is_some_and(|path| path.starts_with(&extra)));
        assert!(loader.find("Shell").is_some_and(|path| path.starts_with(&system)));
    }

    #[test]
    fn a_frozen_loader_loads_no_new_package() {
        let mut loader = Loader { files: [(Caseless("Engine".into()), PathBuf::from("Engine.u"))].into_iter().collect(), ..Loader::default() };
        loader.freeze();
        assert!(matches!(loader.load("Engine"), Err(ResolveError::Frozen(name)) if name == "Engine"));
    }
}

// Runtime overlay only. Restrict explicit and transitive script loads before opening packages.
impl Loader {
    pub fn retain_scripts422(&mut self, names: &[&str]) {
        self.files.retain(|key,path| {
            !path.extension().is_some_and(|ext|ext.eq_ignore_ascii_case("u"))
                || names.iter().any(|name|name.eq_ignore_ascii_case(&key.0))
        });
    }
}
// UTX package directories stay resident. The VM needs small material objects,
// while TerrainInfo fetches a single texture export using its original file offset.
impl Loader {
    pub fn streamed_utx422(path: &Path) -> bool {
        const TERRAIN: [&str; 8] = ["mex_height.utx","stv-height-1b.utx","Zo_Smeg.utx",
            "Zo_Tora_Height.utx","PB_textures.utx","PL-TerrainHeightMaps.utx","MrD_PL_Tex.utx","Halloween2014.usx"];
        const SWITCHES: [&str; 11] = ["hospital-sw.utx","JW_textures.utx","PB_MaterialSW.utx",
            "Zo_Base.utx","Zo_Skies.utx","PL_DaC.utx","PL_Hart2.utx","PL-IntroTex.utx",
            "PL-KamekTex.utx","PL-MeshSkins.utx","PL-RainyFoliage.utx"];
        let Some(file)=path.file_name() else { return false };
        TERRAIN.iter().any(|s|file.eq_ignore_ascii_case(*s)) ||
            (SWITCHES.iter().any(|s|file.eq_ignore_ascii_case(*s)) &&
             std::fs::metadata(path).is_ok_and(|m|m.len()>512*1024))
    }
}

use std::sync::atomic::{AtomicUsize,Ordering};
static LIVE_MAP_BYTES: AtomicUsize=AtomicUsize::new(0);
const MAX_PACKAGE_BYTES:usize=96*1024*1024;
#[derive(Debug)]
pub struct MapBytes {motion:Option<Motion30>,path:PathBuf,size:usize,bytes:OnceLock<Storage514>}
impl MapBytes {
    fn reserve(size:usize,path:&Path)->Result<(),ResolveError>{
        LIVE_MAP_BYTES.fetch_update(Ordering::SeqCst,Ordering::SeqCst,|used| used.checked_add(size).filter(|n|*n<=MAX_PACKAGE_BYTES))
          .map(|_|()).map_err(|_|ResolveError::Io{path:path.to_owned(),source:std::io::ErrorKind::OutOfMemory.into()})
    }
    fn open(path:&Path)->Result<Self,ResolveError>{
        let length=std::fs::metadata(path).map_err(|source|ResolveError::Io{path:path.to_owned(),source})?.len();
        let size=usize::try_from(length).map_err(|_|ResolveError::Io{path:path.to_owned(),source:std::io::ErrorKind::InvalidData.into()})?;
        let data=Self{motion:None,path:path.to_owned(),size,bytes:OnceLock::new()};
        data.reload()?;
        Ok(data)
    }
    pub fn resident_len(&self)->usize {self.motion.as_ref().map_or_else(||self.bytes.get().map_or(0,|m|m.len()),|m|m.small.len())}

    fn reload(&self)->Result<(),ResolveError>{ if self.motion.is_some(){return Ok(())}
        if self.bytes.get().is_none(){
            Self::reserve(self.size,&self.path)?;
            match storage514(&self.path,self.size){
                Ok(bytes) if bytes.len()==self.size=>{
                    if self.bytes.set(bytes).is_err(){LIVE_MAP_BYTES.fetch_sub(self.size,Ordering::SeqCst);}
                }
                r=>{
                    LIVE_MAP_BYTES.fetch_sub(self.size,Ordering::SeqCst);
                    return Err(ResolveError::Io{path:self.path.clone(),source:r.err().unwrap_or_else(||std::io::ErrorKind::InvalidData.into())});
                }
            }
        }
        Ok(())
    }
}
impl Drop for MapBytes{
    fn drop(&mut self){
        if self.motion.is_some()||self.bytes.get().is_some(){LIVE_MAP_BYTES.fetch_sub(self.size,Ordering::SeqCst);}
    }
}
impl std::ops::Deref for MapBytes{
    type Target=[u8];
    fn deref(&self)->&[u8]{ if let Some(m)=&self.motion{return &m.small}
        if self.bytes.get().is_none(){
            // The old package can still be referenced by preserved game state.
            if self.reload().is_err(){return &[];}
        }
        self.bytes.get().map_or(&[],|m|&m[..])
    }
}

// Keep UObject properties, notify objects and package tables resident. The VM
// asks for each animated export by index. Never map a whole UKX on the handheld.
#[derive(Debug)]
struct Motion30 {small:Vec<u8>, ranges:Vec<Option<(usize,usize)>>}

fn motion_open30(path:&Path,graphics:bool)->std::io::Result<(MapBytes,Package)>{
    use std::io::{Error as Io,ErrorKind,Read,Seek,SeekFrom};
    use crate::{Summary,Name,Reader,Import};
    let invalid=||Io::from(ErrorKind::InvalidData);
    let mut file=std::fs::File::open(path)?;
    let len=usize::try_from(file.metadata()?.len()).map_err(|_|invalid())?;
    let utx422=graphics||Loader::streamed_utx422(path);
    let max422=if graphics{512*1024*1024}else if utx422 {160*1024*1024} else {64*1024*1024};
    if !(64..=max422).contains(&len){return Err(invalid())}
    // A package can be hundreds of MiB. Read only the directory prefix
    // normally required by its declared entry counts. Long names and older
    // package revisions retry with the previous full-size bounds.
    let cap=if graphics{512*1024}else{128*1024};
    let mut window=|offset:usize,estimate:usize|->std::io::Result<Vec<u8>>{
        let n=len.checked_sub(offset).ok_or_else(invalid)?.min(estimate.min(cap));
        let mut buf=Vec::new();
        buf.try_reserve_exact(n).map_err(|_|Io::from(ErrorKind::OutOfMemory))?;
        buf.resize(n,0);
        file.seek(SeekFrom::Start(offset as u64))?;
        file.read_exact(&mut buf)?;
        #[cfg(not(target_os="vita"))]
        if std::env::var_os("QA_IO513").is_some(){
            println!("IO513 {} {}",buf.len(),(len-offset).min(cap));
        }
        Ok(buf)
    };
    let summary=match Summary::read(&mut Reader::new(&window(0,512)?)){
        Ok(s)=>s,Err(_)=>Summary::read(&mut Reader::new(&window(0,cap)?)).map_err(|_|invalid())?
    };
    if summary.name_count>16384||summary.import_count>8192||summary.export_count>8192{return Err(invalid())}
    macro_rules! table513{($offset:expr,$count:expr,$bytes:expr,$read:expr)=>{{
        let estimate=($count as usize*$bytes).min(cap);
        let mut parse=|budget|->std::io::Result<Vec<_>>{
            let buf=window($offset,budget)?;
            let mut reader=Reader::new(&buf);
            (0..$count).map(|_|($read)(&mut reader)).collect::<Result<Vec<_>,_>>().map_err(|_|invalid())
        };
        match parse(estimate){Ok(v)=>v,Err(_) if estimate<cap=>parse(cap)?,Err(e)=>return Err(e)}
    }}}
    let names=table513!(summary.name_offset,summary.name_count,40,Name::read);
    let imports=table513!(summary.import_offset,summary.import_count,20,|r|Import::read(r,names.len()));
    let exports=table513!(summary.export_offset,summary.export_count,32,|r|Export::read(r,names.len()));
    let mut package=Package{summary,names,imports,exports};
    let mut small=Vec::new();
    let terrain48=utx422;
    let mut ranges=vec![None;package.exports.len()];
    let mut jobs513=Vec::new();
    for (i,range) in ranges.iter_mut().enumerate(){
        let exp=&package.exports[i];
        let (offset,size)=(exp.serial_offset,exp.serial_size);
        if offset.checked_add(size).is_none_or(|end|end>len)||(!terrain48 && size>12*1024*1024){return Err(invalid())}
        match package.object_name(exp.class_index) {
            Some(class) if graphics && (class.eq_ignore_ascii_case("Texture")||class.eq_ignore_ascii_case("MovieTexture"))=>{
                // Material traversal reads tagged properties before raw mip data.
                // Keep only that prefix, defer pixel payloads to with_export30.
                let start=small.len();
                let n=size.min(512);
                *range=Some((offset,size));
                small.try_reserve(n).or_else(|_|small.try_reserve_exact(n)).map_err(|_|Io::from(ErrorKind::OutOfMemory))?;
                small.resize(start+n,0);
                jobs513.push((offset,start,n));
                package.exports[i].serial_offset=start;
                package.exports[i].serial_size=n;
            }
            Some("Sound") if graphics && path.extension().is_some_and(|ext|ext.eq_ignore_ascii_case("uax"))=>{
                *range=Some((offset,size));
                package.exports[i].serial_size=0;
                package.exports[i].serial_offset=0;
            }
            Some("StaticMesh") if graphics=>{
                *range=Some((offset,size));
                package.exports[i].serial_size=0;
                package.exports[i].serial_offset=0;
            }
            // Preserve VM-visible objects. Pixel payloads are read only on demand.
            Some("MaterialSwitch") if terrain48 && size>64*1024=>return Err(invalid()),
            class if terrain48 && (matches!(class,None|Some("Texture"|"Palette"|"Cubemap"|"Package")) || size>64*1024)=>{
                *range=Some((offset,size));
                package.exports[i].serial_size=0;
                package.exports[i].serial_offset=0;
            }
            Some("MeshAnimation"|"SkeletalMesh")=>{
                *range=Some((offset,size));
                package.exports[i].serial_size=0;
                package.exports[i].serial_offset=0;
            }
            _=>{
                let start=small.len();
                let limit=if graphics{4*1024*1024}else if terrain48{512*1024}else{4*1024*1024};
                if start.checked_add(size).is_none_or(|end|end>limit){return Err(invalid())}
                small.try_reserve(size).or_else(|_|small.try_reserve_exact(size)).map_err(|_|Io::from(ErrorKind::OutOfMemory))?;
                small.resize(start+size,0);
                if size!=0{
                    jobs513.push((offset,start,size));
                }
                package.exports[i].serial_offset=start;
            }
        }
    }
    jobs513.sort_unstable_by_key(|j|j.0);
    let mut buffer=Vec::new();
    let mut cursor=0;
    while cursor<jobs513.len(){
        let (offset,start,n)=jobs513[cursor];
        let mut end=offset+n;
        let mut last=cursor+1;
        while last<jobs513.len(){
            let (o,_,len)=jobs513[last];
            if o>end+256 || (o+len).max(end)-offset>65536 {break}
            end=end.max(o+len);
            last+=1;
        }
        file.seek(SeekFrom::Start(offset as u64))?;
        if last==cursor+1{
            file.read_exact(&mut small[start..start+n])?;
        }else{
            buffer.try_reserve_exact((end-offset).saturating_sub(buffer.len())).map_err(|_|Io::from(ErrorKind::OutOfMemory))?;
            buffer.resize(end-offset,0);
            file.read_exact(&mut buffer)?;
            for &(o,at,len) in &jobs513[cursor..last] {
                small[at..at+len].copy_from_slice(&buffer[o-offset..o-offset+len]);
            }
        }
        cursor=last;
    }

    let size=small.len();
    MapBytes::reserve(size,path).map_err(|_|Io::from(ErrorKind::OutOfMemory))?;
    let data=MapBytes{path:path.to_owned(),size,bytes:OnceLock::new(),motion:Some(Motion30{small,ranges})};
    Ok((data,package))
}
impl LoadedPackage {
    pub fn motion30(&self)->bool { self.data.motion.is_some() }
    pub fn with_export30<T,E>(&self,index:usize,decode:impl FnOnce(&Package,&[u8],&Export)->Result<T,E>)->Option<T>{
        let entry=self.package.exports.get(index)?;
        let Some((offset,size))=self.data.motion.as_ref().and_then(|m|m.ranges.get(index).copied().flatten()) else{
            return decode(&self.package,&self.data,entry).ok()
        };
        if size==0 || size>12*1024*1024{return None}

        let mut bytes=Vec::new(); bytes.try_reserve_exact(size).ok()?; bytes.resize(size,0);
        read513(&self.path,offset,&mut bytes)?;
        let mut e=entry.clone();
        e.serial_offset=offset;
        e.serial_size=size;
        decode(&self.package,&bytes,&e).ok()
    }
}


impl LoadedPackage {
    /// Static meshes may end with megabytes of editor BVH nodes. Read up to
    /// the draw data and the BVH count. Runtime collision builds its own tree.
    pub fn mesh_window500<T,E>(&self,index:usize,mut decode:impl FnMut(&Package,&[u8],&Export)->Result<T,E>)->Option<T>{
        let entry=self.package.exports.get(index)?;
        let Some((offset,size))=self.data.motion.as_ref().and_then(|m|m.ranges.get(index).copied().flatten()) else{
            return decode(&self.package,&self.data,entry).ok()
        };

        let mut bytes=Vec::new();
        let mut e=entry.clone();
        e.serial_offset=offset;
        for mb in [2,4,8,12] {
            let at=bytes.len();
            e.serial_size=size.min(mb<<20);
            bytes.try_reserve_exact(e.serial_size-at).ok()?;
            bytes.resize(e.serial_size,0);
            read513(&self.path,offset+at,&mut bytes[at..])?;
            if let Ok(value)=decode(&self.package,&bytes,&e){return Some(value)}
            if e.serial_size==size{break}
        }
        None
    }
}

include!("directory-5.3b.rs");

// The scene reader and the VM keep their own IDs and resolved imports.
// Share only immutable, already resident, complete files. A weak reference
// cannot pin the outgoing map or reload a sleeping map from another level.
static ACTIVE58:std::sync::Mutex<Vec<std::sync::Weak<LoadedPackage>>>=std::sync::Mutex::new(Vec::new());
impl Loader {
    pub fn lend_scene58(&self){
        let mut files=ACTIVE58.lock().unwrap_or_else(|e|e.into_inner());
        files.clear();
        for p in &self.packages{
            if p.data.motion.is_none() && p.data.resident_len()!=0 &&
                p.path.extension().is_some_and(|ext|ext.eq_ignore_ascii_case("fuk")||ext.eq_ignore_ascii_case("u")){
                files.push(Arc::downgrade(p));
            }
        }
    }
    fn shared58(path:&Path)->Option<Arc<LoadedPackage>>{
        let ext=path.extension()?;
        if !ext.eq_ignore_ascii_case("fuk") && !ext.eq_ignore_ascii_case("u"){return None}
        let files=ACTIVE58.lock().unwrap_or_else(|e|e.into_inner());
        files.iter().filter_map(std::sync::Weak::upgrade).find(|p|p.path==path)
    }
    pub fn shared_bytes58(&self)->usize{
        self.packages.iter().filter(|p|Arc::strong_count(p)>1).map(|p|p.data.resident_len()).sum()
    }
    pub fn reserved58()->usize{LIVE_MAP_BYTES.load(Ordering::SeqCst)}
}

impl Loader {
 // Kept distinct from the map's own index: on a later visit load the clean FUK.
 pub fn pc_slot59(&mut self,path:&Path)->Result<PackageId,ResolveError>{
  let data=MapBytes::open(path)?;
  let package=Package::parse(&data).map_err(|source|ResolveError::Parse{path:path.to_owned(),source})?;
  let exports_by_name=ExportsByName::new(&package);
  Ok(self.push(Caseless("__pcslot59".into()),Arc::new(LoadedPackage{name:"__pcslot59".into(),path:path.to_owned(),package,data,exports_by_name})))
 }
}

// An idle handle is lent exclusively to a reader. No lock is held during I/O.
fn read513(path:&Path,offset:usize,buf:&mut[u8])->Option<()>{
    use std::{io::{Read,Seek,SeekFrom},fs::File,sync::Mutex,collections::VecDeque};
    static IDLE:Mutex<VecDeque<(std::path::PathBuf,File)>>=Mutex::new(VecDeque::new());
    let reuse=matches!(path.extension().and_then(|v|v.to_str()).map(str::to_ascii_lowercase).as_deref(),Some("utx"|"ukx"|"usx"));
    let cached=if reuse{
        let mut handles=IDLE.lock().ok()?;
        handles.iter().position(|(p,_)|p==path).and_then(|i|handles.remove(i)).map(|(_,f)|f)
    }else{None};
    let read=|f:&mut File,b:&mut [u8]|{f.seek(SeekFrom::Start(offset as u64))?;f.read_exact(b)};
    let mut f=match cached{Some(h)=>h,None=>File::open(path).ok()?};
    if read(&mut f,buf).is_err(){
        drop(f); f=File::open(path).ok()?;
        read(&mut f,buf).ok()?;
    }
    if reuse{
        let mut handles=IDLE.lock().ok()?;
        if handles.len()>=8{handles.pop_front();}
        handles.push_back((path.to_owned(),f));
    }
    Some(())
}

// Only immutable packages use this arena. References held by loaders keep the
// kernel block alive through native serialisation, sleep and rollback.
#[derive(Debug)]
enum Storage514 {
    Normal(memmap2::Mmap),
    #[cfg(target_os="vita")]
    Kernel{uid:i32,addr:usize,len:usize},
}
#[cfg(target_os="vita")]
#[allow(unsafe_code)]
unsafe extern "C" {
    fn map_read514(path:*const std::ffi::c_char,len:usize,base:*mut usize)->i32;
    fn map_free514(uid:i32,len:usize);
}
#[allow(unsafe_code)]
impl std::ops::Deref for Storage514{
    type Target=[u8];
    fn deref(&self)->&[u8]{match self{
        Self::Normal(m)=>m,
        #[cfg(target_os="vita")]
        Self::Kernel{addr,len,..}=>{
            // map_read514 publishes only a successful exact read. No writer
            // retains the allocation, and Drop is run by the final owner.
            unsafe{std::slice::from_raw_parts(*addr as *const u8,*len)}
        }
    }}
}
#[cfg(target_os="vita")]
#[allow(unsafe_code)]
impl Drop for Storage514{
    fn drop(&mut self){
        if let Self::Kernel{uid,len,..}=self{unsafe{map_free514(*uid,*len)}}
    }
}
#[allow(unsafe_code)]
fn storage514(path:&Path,_size:usize)->std::io::Result<Storage514>{
    #[cfg(target_os="vita")]
    if (1024*1024..=36*1024*1024).contains(&_size)
        && path.extension().is_some_and(|x|x.eq_ignore_ascii_case("fuk")||x.eq_ignore_ascii_case("usa"))
        && let Some(s)=path.to_str().and_then(|x|std::ffi::CString::new(x).ok()){
        let mut addr=0usize;
        let uid=unsafe{map_read514(s.as_ptr(),_size,&mut addr)};
        if uid>=0{return Ok(Storage514::Kernel{uid,addr,len:_size})}
    }
    map_file(path).map(Storage514::Normal)
}


impl LoadedPackage {
    // Measured in source bytes. An export reader keeps the original virtual
    // serial offset while the backing slice contains only that export's prefix.
    pub fn display_window518<T,E:std::fmt::Display>(&self,index:usize,mut decode:impl FnMut(&Package,&[u8],&Export)->Result<T,E>)->Result<(T,usize,usize),String> {
        let entry=self.package.exports.get(index).ok_or_else(||format!("{}#{index} index",self.name))?;
        let Some((offset,size))=self.data.motion.as_ref().and_then(|m|m.ranges.get(index).copied().flatten()) else {
            return decode(&self.package,&self.data,entry).map(|v|(v,0,0))
              .map_err(|why|format!("{}#{index} resident: {why}",self.name))
        };
        let mut bytes=Vec::new();
        let mut e=entry.clone();
        e.serial_offset=offset;
        let mut limit=64*1024usize;
        loop {
            let at=bytes.len();
            e.serial_size=size.min(limit);
            let add=e.serial_size-at;
            bytes.try_reserve_exact(add).map_err(|_|format!("{}#{index} alloc {} at {offset}",self.name,e.serial_size))?;
            bytes.resize(e.serial_size,0);
            let start=offset.checked_add(at).ok_or_else(||format!("{}#{index} offset",self.name))?;
            read513(&self.path,start,&mut bytes[at..]).ok_or_else(||format!("{}#{index} read at {start} len {add}",self.name))?;
            match decode(&self.package,&bytes,&e){
                Ok(value)=>return Ok((value,e.serial_size,size)),
                Err(err) if e.serial_size==size || limit>=12<<20 =>
                    return Err(format!("{}#{index} decode {}/{}: {err}",self.name,e.serial_size,size)),
                Err(_)=>limit=(limit*2).min(12<<20),
            }
        }
    }
}

impl LoadedPackage{
    pub fn sound_span600(path:&Path,name:&str)->Option<(usize,usize)>{
        let (package,i)=Self::entry600(path,name).ok()?;
        let e=package.exports.get(i)?;
        if !package.object_name(e.class_index)?.eq_ignore_ascii_case("Sound"){return None}
        Some((e.serial_offset,e.serial_size))
    }
}

impl LoadedPackage{
    fn entry600(path:&Path,name:&str)->std::io::Result<(Package,usize)>{
    let graphics=true;
    use std::io::{Error as Io,ErrorKind,Read,Seek,SeekFrom};
    use crate::{Summary,Name,Reader,Import};
    let invalid=||Io::from(ErrorKind::InvalidData);
    let mut file=std::fs::File::open(path)?;
    let len=usize::try_from(file.metadata()?.len()).map_err(|_|invalid())?;
    let utx422=graphics||Loader::streamed_utx422(path);
    let max422=if graphics{512*1024*1024}else if utx422 {160*1024*1024} else {64*1024*1024};
    if !(64..=max422).contains(&len){return Err(invalid())}
    // A package can be hundreds of MiB. Read only the directory prefix
    // normally required by its declared entry counts. Long names and older
    // package revisions retry with the previous full-size bounds.
    let cap=if graphics{512*1024}else{128*1024};
    let mut window=|offset:usize,estimate:usize|->std::io::Result<Vec<u8>>{
        let n=len.checked_sub(offset).ok_or_else(invalid)?.min(estimate.min(cap));
        let mut buf=Vec::new();
        buf.try_reserve_exact(n).map_err(|_|Io::from(ErrorKind::OutOfMemory))?;
        buf.resize(n,0);
        file.seek(SeekFrom::Start(offset as u64))?;
        file.read_exact(&mut buf)?;
        #[cfg(not(target_os="vita"))]
        if std::env::var_os("QA_IO513").is_some(){
            println!("IO513 {} {}",buf.len(),(len-offset).min(cap));
        }
        Ok(buf)
    };
    let summary=match Summary::read(&mut Reader::new(&window(0,512)?)){
        Ok(s)=>s,Err(_)=>Summary::read(&mut Reader::new(&window(0,cap)?)).map_err(|_|invalid())?
    };
    if summary.name_count>16384||summary.import_count>8192||summary.export_count>8192{return Err(invalid())}
    macro_rules! table513{($offset:expr,$count:expr,$bytes:expr,$read:expr)=>{{
        let estimate=($count as usize*$bytes).min(cap);
        let mut parse=|budget|->std::io::Result<Vec<_>>{
            let buf=window($offset,budget)?;
            let mut reader=Reader::new(&buf);
            (0..$count).map(|_|($read)(&mut reader)).collect::<Result<Vec<_>,_>>().map_err(|_|invalid())
        };
        match parse(estimate){Ok(v)=>v,Err(_) if estimate<cap=>parse(cap)?,Err(e)=>return Err(e)}
    }}}
    let names=table513!(summary.name_offset,summary.name_count,40,Name::read);
    let imports=table513!(summary.import_offset,summary.import_count,20,|r|Import::read(r,names.len()));
    let exports=table513!(summary.export_offset,summary.export_count,32,|r|Export::read(r,names.len()));

        let pkg=Package{summary,names,imports,exports};
        let index=ExportsByName::new(&pkg).export_by_path(&pkg,name).ok_or_else(invalid)?;
        let e=&pkg.exports[index];
        if e.serial_size==0 || e.serial_offset.checked_add(e.serial_size).is_none_or(|end|end>len){return Err(invalid())}
        Ok((pkg,index))
    }
    pub fn media600<T>(path:&Path,name:&str,decode:impl FnOnce(&Package,&[u8],usize)->Option<T>)->Option<T>{
        let (pkg,i)=Self::entry600(path,name).ok()?;
        let e=&pkg.exports[i];
        if e.serial_size>32*1024*1024{return None}
        let mut bytes=Vec::new();
        bytes.try_reserve_exact(e.serial_size).ok()?;
        bytes.resize(e.serial_size,0);
        read513(path,e.serial_offset,&mut bytes)?;
        decode(&pkg,&bytes,i)
    }
}
