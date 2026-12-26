//! Work that plugins do now and then while the server runs.

use std::{future::Future, pin::Pin, time::Duration};

use sea_orm::DatabaseConnection;
use tokio::{task::JoinHandle, time::MissedTickBehavior};
use yeollin_core::{AccountPlaces, EventBus, Images, RuntimeStorage, Seal, SiteBackups};

use crate::{DisposalKinds, MailTemplates, Mailer};

/// What a [`PluginJob`] works with.
#[derive(Clone)]
pub struct JobContext {
    pub db: DatabaseConnection,
    pub events: EventBus,
    /// Whether the application serves the images that content refers to.
    pub images: Images,
    /// Of an application that has plugins with files.
    pub storage: Option<RuntimeStorage>,
    /// Of every plugin.
    pub mail_templates: MailTemplates,
    pub mailer: Mailer,
    /// For secrets in the database.
    pub seal: Seal,
    /// Of every plugin.
    pub accounts: AccountPlaces,
    /// Of every plugin.
    pub disposals: DisposalKinds,
    /// Of a site whose database is a file.
    pub backups: Option<SiteBackups>,
}

type JobFn = Box<
    dyn Fn(JobContext) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>> + Send + Sync,
>;

/// Something that has to happen without anyone asking for it, such as telling others
/// when a planned time has come. It runs once when the server starts, and then again
/// after every pause, never twice at the same time.
pub struct PluginJob {
    name: &'static str,
    pause: Duration,
    run: JobFn,
}

impl PluginJob {
    pub fn new<F, Fut>(name: &'static str, pause: Duration, run: F) -> Self
    where
        F: Fn(JobContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        Self {
            name,
            pause,
            run: Box::new(move |context| Box::pin(run(context))),
        }
    }

    /// Work until the task is aborted. A failure only goes to the log.
    pub fn start(self, plugin: &'static str, context: JobContext) -> JoinHandle<()> {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(self.pause);
            interval.set_missed_tick_behavior(MissedTickBehavior::Delay);
            loop {
                interval.tick().await;
                if let Err(error) = (self.run)(context.clone()).await {
                    tracing::error!(%error, plugin, job = self.name, "A job failed");
                }
            }
        })
    }
}
