use super::{Context, snapshot};
use std::cell::RefCell;

thread_local! {
    static ACTIVE: RefCell<Option<Context>> = const { RefCell::new(None) };
}

pub fn current() -> Option<Context> {
    ACTIVE.with_borrow(|slot| slot.as_ref().map(snapshot))
}

pub struct Restore(Option<Context>);

pub fn enter(selected: Context) -> Restore {
    Restore(ACTIVE.replace(Some(selected)))
}

impl Drop for Restore {
    fn drop(&mut self) {
        ACTIVE.set(self.0.take());
    }
}
