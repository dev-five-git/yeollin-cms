//! What the server does with its backups right now.
//!
//! One thing at a time, as nobody should delete what someone else goes back to.

use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc, Mutex, PoisonError,
};

use super::Backups;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BackupWork {
    Making,
    Deleting,
    Restoring(RestoreStep),
}

/// How far a restore is before the server starts again.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RestoreStep {
    /// Whether the backup is still what it was.
    Checking,
    Database,
    Files,
    /// The server is about to stop, and comes back with the backup.
    Starting,
}

#[derive(Debug, Default)]
pub(super) struct Work {
    now: Mutex<Option<BackupWork>>,
    done: AtomicU64,
    total: AtomicU64,
    /// For whoever changes the record.
    pub(super) record: Mutex<()>,
    /// For whoever looks whose folder it is. Two that find a new one at once would each give the
    /// server another ID, and the mark of one of them would be that of a stranger from then on.
    pub(super) folder: Mutex<()>,
}

impl Work {
    fn set(&self, work: Option<BackupWork>) {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner) = work;
    }
}

/// Nothing else begins until it is gone.
#[derive(Debug)]
pub struct Working(Arc<Work>);

impl Drop for Working {
    fn drop(&mut self) {
        self.0.set(None);
    }
}

impl Backups {
    /// Nothing if there is something else to wait for.
    pub fn begin(&self, work: BackupWork) -> Option<Working> {
        let mut now = self.work.now.lock().unwrap_or_else(PoisonError::into_inner);
        if now.is_some() {
            return None;
        }
        *now = Some(work);
        self.work.done.store(0, Ordering::Relaxed);
        self.work.total.store(0, Ordering::Relaxed);
        Some(Working(Arc::clone(&self.work)))
    }

    pub fn doing(&self) -> Option<BackupWork> {
        *self.work.now.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Of a restore, from 0 to 99. The rest is up to the server that starts then.
    pub fn percent(&self) -> u8 {
        let total = self.work.total.load(Ordering::Relaxed);
        let done = self.work.done.load(Ordering::Relaxed);
        let percent = (u128::from(done) * 100).checked_div(u128::from(total)).unwrap_or(0);
        u8::try_from(percent.min(99)).unwrap_or(99)
    }

    /// Bytes that a restore has to go through.
    pub(super) fn expect_work(&self, total: u64) {
        self.work.total.store(total, Ordering::Relaxed);
    }

    pub(super) fn advance(&self, bytes: u64) {
        self.work.done.fetch_add(bytes, Ordering::Relaxed);
    }

    /// Only of a restore that someone has begun.
    pub fn reach(&self, step: RestoreStep) {
        if matches!(self.doing(), Some(BackupWork::Restoring(_))) {
            self.work.set(Some(BackupWork::Restoring(step)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RuntimeStorage;

    #[test]
    fn one_thing_at_a_time() {
        let own = Backups::new(RuntimeStorage::new("nowhere"), None);
        assert_eq!(own.doing(), None);
        let making = own.begin(BackupWork::Making).unwrap();
        let restore = BackupWork::Restoring(RestoreStep::Checking);
        assert!(own.clone().begin(restore).is_none(), "every copy knows of it");
        own.reach(RestoreStep::Files);
        assert_eq!(own.doing(), Some(BackupWork::Making), "that is no restore");
        drop(making);

        let restoring = own.begin(restore).unwrap();
        assert_eq!(own.percent(), 0);
        own.expect_work(200);
        own.advance(124);
        own.reach(RestoreStep::Files);
        assert_eq!(own.percent(), 62);
        assert_eq!(own.doing(), Some(BackupWork::Restoring(RestoreStep::Files)));
        own.advance(500);
        assert_eq!(own.percent(), 99);
        drop(restoring);
        assert_eq!(own.doing(), None);
    }
}
