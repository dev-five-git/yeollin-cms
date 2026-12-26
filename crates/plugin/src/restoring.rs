//! What plugins do after someone went back to a backup.

use std::{future::Future, pin::Pin};

use yeollin_core::Erasure;

use crate::JobContext;

type RestoreFn = Box<
    dyn Fn(JobContext, Vec<Erasure>) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>>
        + Send
        + Sync,
>;

/// Puts the data of a plugin right after a restore, before the site opens.
///
/// It gets what the plugin has erased since the backup was made, and has to erase it again.
/// Whatever waited to be sent then has been sent since, so that has to stop as well. It may
/// run twice if the server stops in between. If it fails, the site goes back to what it had.
pub struct AfterRestore(RestoreFn);

impl AfterRestore {
    pub fn new<F, Fut>(run: F) -> Self
    where
        F: Fn(JobContext, Vec<Erasure>) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        Self(Box::new(move |context, erasures| Box::pin(run(context, erasures))))
    }

    pub async fn run(&self, context: JobContext, erasures: Vec<Erasure>) -> anyhow::Result<()> {
        (self.0)(context, erasures).await
    }
}
