use p2_package::{Loader, Package};
use p2_script::{Objects, Source};
use crate::{
    ClassId, Error, LoaderRef, ObjectId, PropertyBlock, Slot, Value, Vm, interp, native_id, natives,
    props,
};

impl<L: LoaderRef> Vm<L> {
    pub fn property_slot(&self, class: ClassId, name: &str) -> Option<Slot> {
        self.store.property_index(class, name).map(Slot)
    }

    pub fn read_ordered<R>(&self, object: ObjectId, reader: &'static str, f: impl FnOnce(&dyn Fn(&str) -> Option<Value>) -> R) -> R {
        let Some(class) = self.store.object(object).class else {
            return f(&|name: &str| self.store.get(object, name));
        };
        let recorded = self.script.slot_lists.lock().ok().and_then(|lists| lists.get(&(class, reader)).cloned());
        let ordered = props::Ordered::new(recorded.as_deref());
        let result =
            f(&|name: &str| ordered.slot(name, |name| self.property_slot(class, name)).and_then(|slot| self.store.get(object, slot)));
        if let Some(list) = ordered.into_recorded()
            && let Ok(mut lists) = self.script.slot_lists.lock()
        {
            lists.insert((class, reader), list);
        }
        result
    }

    pub fn property_block(&self, object: ObjectId) -> &PropertyBlock {
        self.store.object(object).mem()
    }

    pub fn export_class(&self, path: &str, wanted: &str) -> Option<Option<String>> {
        let package = path.split('.').next()?;
        self.loader.loaded_id(package)?;
        let by_class = (!wanted.is_empty())
            .then(|| {
                std::iter::once(wanted)
                    .chain(interp::intrinsic_subclasses(wanted))
                    .find_map(|class| self.loader.loaded_export_by_path_of_class(path, class))
            })
            .flatten();
        Some(by_class.or_else(|| self.loader.loaded_export_by_path(path)).map(|(id, export)| {
            let pkg = &self.loader.package(id).package;
            pkg.object_name(pkg.exports[export].class_index).unwrap_or(crate::class_load::CLASS).to_owned()
        }))
    }

    pub fn call_native(&mut self, name: &str, this: Option<ObjectId>, args: &mut [Value]) -> Result<Option<Value>, Error> {
        natives::call(self, name, native_id::Native::from_name(name), this, args)
    }

    pub fn texture_size(&mut self, texture: ObjectId) -> [i32; 2] {
        if let Some(&size) = self.media.texture_sizes.get(&texture) {
            return size;
        }
        let phase = self.profile_start();
        let path = self.store.object(texture).path.clone();
        let size_of = |loader: &Loader, package: &Package, data: &[u8], export: usize| {
            let texture = p2_assets::read_texture(&mut Objects::new(loader), Source { package, data }, export).ok()?;
            texture.mips.first().map(|mip| [mip.width as i32, mip.height as i32])
        };
        let size = match self.export_of(texture) {
            Some((package, export)) => {
                let loaded = self.loader.package(package);
                size_of(&self.loader, &loaded.package, &loaded.data, export)
            }
            None => {
                if let Some((pkg,name))=path.split_once('.') && let Some(file)=self.loader.find(pkg)
                  && file.extension().is_some_and(|ext|ext.eq_ignore_ascii_case("utx")){
                    p2_package::LoadedPackage::media600(file,name,|p,b,i|size_of(&self.loader,p,b,i))
                }else{self.side_export(&path).and_then(|(side,export)|size_of(&self.loader,&side.package,&side.data,export))}
            },
        }
        .unwrap_or([0, 0]);
        self.media.texture_sizes.insert(texture, size);
        self.profile_phase("load: texture size", phase);
        size
    }

    pub fn sound_file(&mut self, path: &str) -> Option<p2_assets::Sound> {
        if let Some((package, export)) = self.loader.loaded_export_by_path(path) {
            let loaded = self.loader.package(package);
            return p2_assets::read_sound(&loaded.package, &loaded.data, &loaded.package.exports[export]).ok();
        }
        if let Some((pkg,name))=path.split_once('.') && let Some(file)=self.loader.find(pkg)
          && file.extension().is_some_and(|ext|ext.eq_ignore_ascii_case("uax")){
            return p2_package::LoadedPackage::media600(file,name,|p,b,i|p2_assets::read_sound(p,b,&p.exports[i]).ok());
        }
        let (side, export) = self.side_export(path)?;
        p2_assets::read_sound(&side.package, &side.data, &side.package.exports[export]).ok()
    }

    pub fn set_packed_sound_size(&mut self, lookup: fn(&str) -> Option<i32>) {
        self.options.packed_sound_size = Some(lookup);
    }

    pub fn set_bank_duration(&mut self, lookup: fn(&str) -> Option<f32>) {
        self.options.bank_duration = Some(lookup);
    }

    pub fn sound_duration(&mut self, sound: ObjectId) -> Option<f32> {
        // A bank here is the active installation's UAX catalog. No file operation
        // or side-package decode is necessary to obtain PCM duration.
        if let Some(&Some(t))=self.media.sound_durations.get(&sound)
            && t.is_finite() && t>0.0{return Some(t)}
        if let Some(lookup)=self.options.bank_duration
            && let Some(t)=lookup(&self.store.object(sound).path)
            && t.is_finite() && t>0.0 {
            self.media.sound_durations.insert(sound,Some(t));
            return Some(t)
        }
        self.package_sound_duration(sound).filter(|s|s.is_finite()&&*s>0.0)
    }

    fn package_sound_duration(&mut self, sound: ObjectId) -> Option<f32> {
        if let Some(&duration) = self.media.sound_durations.get(&sound) {
            return duration;
        }
        let phase = self.profile_start();
        let path = self.store.object(sound).path.clone();
        let duration = |pkg: &Package, data: &[u8], export: usize| p2_assets::read_sound_duration(pkg, data, &pkg.exports[export]).ok()?;
        let found = match self.export_of(sound) {
            Some((package, export)) => {
                let loaded = self.loader.package(package);
                duration(&loaded.package, &loaded.data, export)
            }
            None => {
                if let Some((pkg,name))=path.split_once('.') && let Some(file)=self.loader.find(pkg)
                    && file.extension().is_some_and(|ext|ext.eq_ignore_ascii_case("uax")){
                    sound_duration600(file,name)
                }else{self.side_export(&path).and_then(|(side, export)| duration(&side.package, &side.data, export))}
            },
        };
        self.media.sound_durations.insert(sound, found);
        self.profile_phase("load: sound duration", phase);
        found
    }

    pub fn class_package(&self, name: &str) -> Option<String> {
        self.loader.package_names().filter_map(|package| self.loader.loaded_id(package)).find_map(|id| {
            let loaded = self.loader.package(id);
            let pkg = &loaded.package;
            pkg.exports
                .iter()
                .any(|e| e.class_index == 0 && pkg.name(e.object_name).eq_ignore_ascii_case(name))
                .then(|| loaded.name.clone())
        })
    }
}

fn sound_duration600(file:&std::path::Path,name:&str)->Option<f32>{
    use std::io::{Read,Seek,SeekFrom};
    let (offset,size)=p2_package::LoadedPackage::sound_span600(file,name)?;
    let mut f=std::fs::File::open(file).ok()?;
    let mut bytes=[0u8;512];
    let b=&mut bytes[..size.min(512)];
    f.seek(SeekFrom::Start(offset as u64)).ok()?;
    f.read_exact(b).ok()?;
    let pos=b.windows(12).position(|s|&s[..4]==b"RIFF" && &s[8..]==b"WAVE")?;
    let len=size.checked_sub(pos)?;
    let mut ok=true;
    let duration=p2_assets::wave_duration_by(len,|at,buf|{
        if let Some(chunk)=b.get(pos+at..pos+at+buf.len()){buf.copy_from_slice(chunk);}
        else if at.checked_add(buf.len()).is_none_or(|end|end>len)
            || f.seek(SeekFrom::Start((offset+pos+at) as u64)).is_err()
            || f.read_exact(buf).is_err(){ok=false;buf.fill(0);}
    });
    duration.filter(|v|ok && v.is_finite() && *v>0.)
}
