// Package search roots are generated from the game paths. Vita paths use a
// device prefix, so do not pass them to host canonicalize/current_dir.
fn search_dir53b(base: &Path, pattern: &str) -> PathBuf {
    let mut path = base.to_owned();
    for piece in pattern.split(['/', '\\']) {
        match piece {
            "" | "." => (),
            ".." if path.file_name().is_some_and(|s| !s.as_encoded_bytes().contains(&b':')) => {
                path.pop();
            }
            _ => path.push(piece),
        }
    }
    path
}

#[cfg(not(target_os = "vita"))]
fn entries53b(dir: &Path) -> std::io::Result<Vec<std::ffi::OsString>> {
    std::fs::read_dir(dir)?.map(|e| e.map(|e| e.file_name())).collect()
}

#[cfg(target_os = "vita")]
#[allow(unsafe_code, reason = "VitaSDK directory handles are managed by Directory and names are copied by p2_next53b")]
fn entries53b(dir: &Path) -> std::io::Result<Vec<std::ffi::OsString>> {
    use std::{ffi::{CString, OsString, c_char}, io, os::unix::ffi::OsStringExt};
    unsafe extern "C" {
        fn sceIoDopen(path: *const c_char) -> i32;
        fn p2_next53b(fd: i32, out: *mut u8) -> i32;
        fn sceIoDclose(fd: i32) -> i32;
    }
    struct Directory(i32);
    impl Drop for Directory {
        fn drop(&mut self) {
            // SAFETY: this wrapper is created once for each successful open.
            unsafe { sceIoDclose(self.0); }
        }
    }
    let path = CString::new(dir.as_os_str().as_encoded_bytes())?;
    // SAFETY: path is a NUL-terminated buffer alive across the call.
    let fd = unsafe { sceIoDopen(path.as_ptr()) };
    if fd as u32 == 0x80010002 { return Err(io::ErrorKind::NotFound.into()); }
    if fd < 0 { return Err(io::Error::other(format!("sceIoDopen {fd:#010x}"))); }
    let handle = Directory(fd);
    let mut result = Vec::new();
    loop {
        let mut bytes = [0u8; 256];
        // SAFETY: C copies at most 256 bytes and never retains the buffer.
        let rc = unsafe { p2_next53b(handle.0, bytes.as_mut_ptr()) };
        if rc == 0 { break; }
        if rc < 0 { return Err(io::Error::other(format!("sceIoDread {rc:#010x}"))); }
        let len = bytes.iter().position(|&b| b == 0).ok_or(io::ErrorKind::InvalidData)?;
        let name = &bytes[..len];
        if name == b"." || name == b".." { continue; }
        if name.is_empty() || name.iter().any(|b| b"/\\:".contains(b)) {
            return Err(io::ErrorKind::InvalidData.into());
        }
        result.push(OsString::from_vec(name.to_vec()));
    }
    Ok(result)
}
