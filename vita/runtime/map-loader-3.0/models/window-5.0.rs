include!("models-5.0.rs");
fn configure500(loader: &mut Loader) {
    loader.graphics500 = true;
}
fn export500<T, E>(
    loader: &Loader,
    id: PackageId,
    index: usize,
    f: impl FnOnce(&p2_package::Package, &[u8], &p2_package::Export) -> Result<T, E>,
) -> Option<T> {
    loader.package(id).with_export30(index, f)
}
fn texture500(loader: &Loader, id: PackageId, index: usize) -> Option<Texture> {
    export500(loader, id, index, |pkg, bytes, e| {
        p2_assets::read_texture_window64(&mut Objects::new(loader),Source{package:pkg,data:bytes},bytes,e)
    })
}
