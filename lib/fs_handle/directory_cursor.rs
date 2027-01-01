//! Retain only the iterator, never a DirEntry or a reconstructed child path.
use super::{DirectoryCursor, DirectoryEntry, FileErr};
use std::collections::HashMap;
use std::fs::ReadDir;
use std::sync::{Arc, LazyLock, Mutex};

enum State {
    Reading(ReadDir),
    End,
    Failed(FileErr),
}

type Cursors = HashMap<usize, Arc<Mutex<State>>>;
static CURSORS: LazyLock<Mutex<Cursors>> = LazyLock::new(Mutex::default);

impl DirectoryCursor {
    // The nonempty immutable String has an allocation distinct from any
    // other live cursor, even when its text is equal. No address is dereferenced.
    fn key(&self) -> usize {
        self.value.as_ptr().addr()
    }

    pub(crate) fn register(&self, reader: ReadDir) {
        let cursor = Arc::new(Mutex::new(State::Reading(reader)));
        CURSORS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(self.key(), cursor);
    }

    pub(crate) fn close_cursor(&self) -> Result<(), FileErr> {
        release_label(&self.value).then_some(()).ok_or(FileErr::Closed)
    }

    pub(crate) fn next_entry(&self) -> Result<Option<DirectoryEntry>, FileErr> {
        let cursor = CURSORS
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&self.key())
            .cloned()
            .ok_or(FileErr::Closed)?;
        let mut state = cursor.lock().unwrap_or_else(|e| e.into_inner());
        let next = match &mut *state {
            State::End => return Ok(None),
            State::Failed(error) => return Err(error.clone()),
            State::Reading(reader) => reader.next(),
        };
        match next {
            Some(Ok(entry)) => Ok(Some(DirectoryEntry {
                name_bytes: entry.file_name().into_encoded_bytes(),
                metadata: entry.metadata().map(Into::into).map_err(Into::into),
            })),
            Some(Err(error)) => {
                let cause = FileErr::from(error);
                *state = State::Failed(cause.clone());
                Err(cause)
            }
            None => {
                *state = State::End;
                Ok(None)
            }
        }
    }
}

pub(crate) fn release_label(label: &str) -> bool {
    CURSORS
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .remove(&label.as_ptr().addr())
        .is_some()
}
