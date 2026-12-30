use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::ops::Deref;

#[derive(Debug)]
pub struct Mmap(Vec<u8>);

impl Mmap {
    /// Copies a read-only package into memory on platforms without file mappings.
    ///
    /// # Safety
    ///
    /// Access to the file offset must be exclusive until the call returns.
    pub unsafe fn map(mut file: &File) -> io::Result<Self> {
        let length = usize::try_from(file.metadata()?.len())
            .map_err(|_| io::Error::from(io::ErrorKind::OutOfMemory))?;
        let mut bytes = Vec::new();
        bytes
            .try_reserve_exact(length)
            .map_err(|_| io::Error::from(io::ErrorKind::OutOfMemory))?;
        bytes.resize(length, 0);

        let original_position = file.stream_position()?;
        file.seek(SeekFrom::Start(0))?;
        let read = file.read_exact(&mut bytes);
        let restore = file.seek(SeekFrom::Start(original_position));
        read?;
        restore?;
        Ok(Self(bytes))
    }
}

impl Deref for Mmap {
    type Target = [u8];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn reads_entire_file_and_preserves_cursor() -> io::Result<()> {
        let mut file = tempfile::tempfile()?;
        file.write_all(b"package")?;
        file.seek(SeekFrom::Start(4))?;
        // This temporary file has no other borrowers during the read.
        let data = unsafe { Mmap::map(&file)? };
        assert_eq!(&data[..], b"package");
        assert_eq!(file.stream_position()?, 4);
        Ok(())
    }

    #[test]
    fn reads_empty_file() -> io::Result<()> {
        let file = tempfile::tempfile()?;
        // This temporary file has no other borrowers during the read.
        let data = unsafe { Mmap::map(&file)? };
        assert!(data.is_empty());
        Ok(())
    }
}
