//! Keep std::fs::File out of public language fields.
//! The registry owns the OS files. Its lock never spans file I/O.
use super::{File, FileErr};
use std::collections::HashMap;
use std::io;
use std::sync::{Arc, LazyLock, Mutex};

struct Handle {
    file: std::fs::File,
    writable: bool,
    append: bool,
}

#[derive(Default)]
struct Table {
    last: u64,
    files: HashMap<usize, Arc<Handle>>,
}

static TABLE: LazyLock<Mutex<Table>> = LazyLock::new(Mutex::default);

impl File {
    // The nonempty String is immutable, moves without moving its buffer, and
    // remains alive until after the drop hook removes this entry. No address
    // is dereferenced. Reconstructing the same text creates a different key.
    fn key(&self) -> usize {
        self.value.as_ptr().addr()
    }

    pub(crate) fn reserve_label() -> Result<String, FileErr> {
        let mut table = TABLE.lock().unwrap_or_else(|e| e.into_inner());
        let token = table.last.checked_add(1).ok_or(FileErr::Busy)?;
        table.last = token;
        drop(table);
        Ok(token.to_string())
    }

    pub(crate) fn register(&self, file: std::fs::File, writable: bool, append: bool) {
        let handle = Handle {
            file,
            writable,
            append,
        };
        TABLE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .files
            .insert(self.key(), Arc::new(handle));
    }

    fn handle(&self) -> Result<Arc<Handle>, FileErr> {
        TABLE
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .files
            .get(&self.key())
            .cloned()
            .ok_or(FileErr::Closed)
    }

    // Native operations expose typed results, not registry entries or OS
    // file handles. They are public for generated cross-package Rust calls.
    pub fn read_bytes(&self, buffer: &mut [u8]) -> Result<i64, FileErr> {
        use io::Read;
        let h = self.handle()?;
        if h.append { return Err(FileErr::WrongMode); }
        Ok((&h.file).read(buffer)? as i64)
    }

    pub fn write_bytes(&self, data: &[u8]) -> Result<i64, FileErr> {
        use io::Write;
        let h = self.handle()?;
        if !h.writable { return Err(FileErr::WrongMode); }
        Ok((&h.file).write(data)? as i64)
    }

    pub fn read_at_offset(&self, buffer: &mut [u8], offset: i64) -> Result<i64, FileErr> {
        if offset < 0 { return Err(FileErr::InvalidOffset); }
        let h = self.handle()?;
        if h.append { return Err(FileErr::WrongMode); }
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileExt;
            Ok(h.file.read_at(buffer, offset as u64)? as i64)
        }
        #[cfg(not(unix))]
        {
            let _ = buffer;
            Err(FileErr::Unsupported)
        }
    }

    pub fn write_at_offset(&self, data: &[u8], offset: i64) -> Result<i64, FileErr> {
        if offset < 0 { return Err(FileErr::InvalidOffset); }
        let h = self.handle()?;
        if !h.writable || h.append { return Err(FileErr::WrongMode); }
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileExt;
            Ok(h.file.write_at(data, offset as u64)? as i64)
        }
        #[cfg(not(unix))]
        {
            let _ = data;
            Err(FileErr::Unsupported)
        }
    }

    pub fn set_length(&self, size: i64) -> Result<(), FileErr> {
        if size < 0 { return Err(FileErr::InvalidOffset); }
        let h = self.handle()?;
        if !h.writable || h.append { return Err(FileErr::WrongMode); }
        Ok(h.file.set_len(size as u64)?)
    }

    pub fn seek_absolute(&self, offset: i64) -> Result<u64, FileErr> {
        use io::{Seek, SeekFrom};
        if offset < 0 { return Err(FileErr::InvalidOffset); }
        let h = self.handle()?;
        if h.append { return Err(FileErr::WrongMode); }
        Ok((&h.file).seek(SeekFrom::Start(offset as u64))?)
    }

    pub fn current_position(&self) -> Result<u64, FileErr> {
        use io::Seek;
        let h = self.handle()?;
        Ok((&h.file).stream_position()?)
    }

    pub fn query_metadata(&self) -> Result<std::fs::Metadata, FileErr> {
        Ok(self.handle()?.file.metadata()?)
    }

    pub fn sync_bytes(&self, data_only: bool) -> Result<(), FileErr> {
        let h = self.handle()?;
        if !h.writable { return Err(FileErr::WrongMode); }
        if data_only { h.file.sync_data()?; } else { h.file.sync_all()?; }
        Ok(())
    }

    pub fn sync_before_close(&self) -> Result<(), FileErr> {
        let h = self.handle()?;
        if h.writable { h.file.sync_all()?; }
        Ok(())
    }
}

pub(crate) fn release_label(label: &str) {
    let _removed = TABLE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .files
        .remove(&label.as_ptr().addr());
}

impl From<io::Error> for FileErr {
    fn from(error: io::Error) -> Self {
        use io::ErrorKind::*;
        match error.kind() {
            NotFound => Self::NotFound,
            AlreadyExists => Self::AlreadyExists,
            PermissionDenied => Self::PermissionDenied,
            InvalidInput => Self::InvalidInput,
            Interrupted => Self::Interrupted,
            IsADirectory | NotADirectory => Self::NotRegular,
            Unsupported => Self::Unsupported,
            WouldBlock => Self::Busy,
            WriteZero => Self::NoProgress,
            _ => Self::Io(i64::from(error.raw_os_error().unwrap_or_default())),
        }
    }
}
