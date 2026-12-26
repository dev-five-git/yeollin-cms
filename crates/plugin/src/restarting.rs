//! Starting the server again from within.

use std::sync::Arc;

use tokio::sync::Notify;

/// Lets the server start again, such as with a backup in the place of the database. Handlers
/// get it as an `Extension`.
#[derive(Clone, Debug, Default)]
pub struct Restart(Arc<Notify>);

impl Restart {
    /// Only where a process can put a new one in its place. It keeps its ID then, so whoever
    /// watches over the server does not take it for one that has stopped.
    pub const IS_POSSIBLE: bool = cfg!(unix);

    /// The server ends what it is doing, for a few seconds at most, and starts again.
    pub fn ask(&self) {
        self.0.notify_one();
    }

    pub async fn asked(&self) {
        self.0.notified().await;
    }
}
