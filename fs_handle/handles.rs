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
    locked: Mutex<bool>,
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
            locked: Mutex::new(false),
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

    pub fn set_permission_bits(&self, bits: i64) -> Result<(), FileErr> {
        if !(0..=0o777).contains(&bits) { return Err(FileErr::InvalidInput); }
        let h = self.handle()?;
        if !h.writable { return Err(FileErr::WrongMode); }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            Ok(h.file.set_permissions(std::fs::Permissions::from_mode(bits as u32))?)
        }
        #[cfg(not(unix))]
        { Err(FileErr::Unsupported) }
    }

    pub fn set_timestamp_values(
        &self,
        accessed_ns: Option<i128>,
        modified_ns: Option<i128>,
    ) -> Result<(), FileErr> {
        use std::fs::FileTimes;

        if accessed_ns.is_none() && modified_ns.is_none() {
            return Err(FileErr::InvalidInput);
        }
        let h = self.handle()?;
        if !h.writable { return Err(FileErr::WrongMode); }
        // Convert every supplied timestamp before attempting an OS mutation.
        let mut times = FileTimes::new();
        if let Some(ns) = accessed_ns {
            times = times.set_accessed(timestamp(ns)?);
        }
        if let Some(ns) = modified_ns {
            times = times.set_modified(timestamp(ns)?);
        }
        Ok(h.file.set_times(times)?)
    }

    pub fn try_advisory_lock(&self, exclusive: bool) -> Result<(), FileErr> {
        use std::fs::TryLockError;

        let h = self.handle()?;
        let mut locked = h.locked.lock().unwrap_or_else(|e| e.into_inner());
        if *locked { return Err(FileErr::Busy); }
        let result = if exclusive { h.file.try_lock() } else { h.file.try_lock_shared() };
        match result {
            Ok(()) => { *locked = true; Ok(()) },
            Err(TryLockError::WouldBlock) => Err(FileErr::Busy),
            Err(TryLockError::Error(error)) => Err(error.into()),
        }
    }

    pub fn wait_advisory_lock(&self, exclusive: bool) -> Result<(), FileErr> {
        let h = self.handle()?;
        let mut locked = h.locked.lock().unwrap_or_else(|e| e.into_inner());
        if *locked { return Err(FileErr::Busy); }
        // Only this owner's flag is held. The registry lock has already
        // been released; the OS may wait until a competing lock is released.
        if exclusive { h.file.lock()?; } else { h.file.lock_shared()?; }
        *locked = true;
        Ok(())
    }

    pub fn unlock_advisory(&self) -> Result<(), FileErr> {
        let h = self.handle()?;
        let mut locked = h.locked.lock().unwrap_or_else(|e| e.into_inner());
        if !*locked { return Err(FileErr::NotLocked); }
        h.file.unlock()?;
        *locked = false;
        Ok(())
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

fn timestamp(ns: i128) -> Result<std::time::SystemTime, FileErr> {
    use std::time::{Duration, UNIX_EPOCH};

    let magnitude = ns.unsigned_abs();
    let seconds = u64::try_from(magnitude / 1_000_000_000)
        .map_err(|_| FileErr::InvalidInput)?;
    let delta = Duration::new(seconds, (magnitude % 1_000_000_000) as u32);
    if ns < 0 { UNIX_EPOCH.checked_sub(delta) } else { UNIX_EPOCH.checked_add(delta) }
        .ok_or(FileErr::InvalidInput)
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
