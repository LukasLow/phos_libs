use super::{EntryKind, EntryMetadata, Identity, Metadata};

impl From<std::fs::Metadata> for Metadata {
    fn from(m: std::fs::Metadata) -> Self {
        #[cfg(unix)]
        let (identity, links, mode, block_size) = {
            use std::os::unix::fs::MetadataExt;
            (
                Some(Identity {
                    device: m.dev(),
                    inode: m.ino(),
                }),
                Some(m.nlink()),
                Some(m.mode()),
                Some(m.blksize()),
            )
        };
        #[cfg(not(unix))]
        let (identity, links, mode, block_size) = (None, None, None, None);
        let nanos = |time: std::time::SystemTime| match time.duration_since(std::time::UNIX_EPOCH) {
            Ok(d) => d.as_nanos() as i128,
            Err(e) => -(e.duration().as_nanos() as i128),
        };
        Metadata {
            size: m.len(),
            readonly: m.permissions().readonly(),
            modified_ns: m.modified().ok().map(nanos),
            accessed_ns: m.accessed().ok().map(nanos),
            created_ns: m.created().ok().map(nanos),
            identity,
            links,
            mode,
            block_size,
        }
    }
}

impl From<std::fs::Metadata> for EntryMetadata {
    fn from(m: std::fs::Metadata) -> Self {
        let kind = if m.is_symlink() {
            EntryKind::Symlink
        } else if m.is_dir() {
            EntryKind::Directory
        } else if m.is_file() {
            EntryKind::Regular
        } else {
            EntryKind::Other
        };
        Self {
            kind,
            info: m.into(),
        }
    }
}
