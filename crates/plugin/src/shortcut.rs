//! Links that plugins offer for the shortcuts of the dashboard.
//!
//! They come and go with what they lead to, such as a board, so a plugin tells them
//! anew each time. An administrator turns them on and puts them in order.

use std::{collections::HashSet, future::Future, sync::Arc};

use sea_orm::DatabaseConnection;

use crate::{widget::Ask, WidgetText};

/// One link, as its plugin offers it now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OfferedShortcut {
    /// Of what it belongs to. It has to stay the same when that gets another name.
    pub id: String,
    /// What it belongs to is called, such as the name of a board.
    pub owner: WidgetText,
    pub name: WidgetText,
    /// A page of the admin, starting with `/`.
    pub address: String,
}

/// Links of the same kind, such as one for each board.
#[derive(Clone)]
pub struct ShortcutSource {
    id: &'static str,
    kind: WidgetText,
    help: WidgetText,
    list: Ask<DatabaseConnection, Vec<OfferedShortcut>>,
}

impl ShortcutSource {
    /// `kind` says what each of them belongs to, such as "board", and `help` when they
    /// come and go, for whoever arranges the dashboard.
    pub fn new<F, Fut>(id: &'static str, kind: WidgetText, help: WidgetText, list: F) -> Self
    where
        F: Fn(DatabaseConnection) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<Vec<OfferedShortcut>>> + Send + 'static,
    {
        Self {
            id,
            kind,
            help,
            list: Arc::new(move |db| Box::pin(list(db))),
        }
    }
}

/// A link together with where it came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstalledShortcut {
    /// `<plugin>.<source>.<link>`, unique in the application.
    pub id: String,
    /// What it belongs to, such as "board".
    pub kind: WidgetText,
    pub owner: WidgetText,
    pub name: WidgetText,
    pub address: String,
}

/// Every source of the installed plugins, in the order they were registered.
#[derive(Clone, Default)]
pub struct ShortcutRegistry(Arc<Vec<(String, ShortcutSource)>>);

impl ShortcutRegistry {
    /// # Panics
    ///
    /// When a plugin declares the same id twice.
    pub fn new(sources: impl IntoIterator<Item = (&'static str, ShortcutSource)>) -> Self {
        let mut ids = HashSet::new();
        let sources = sources.into_iter().map(|(plugin, source)| {
            let id = format!("{plugin}.{}", source.id);
            assert!(ids.insert(id.clone()), "shortcuts `{id}` are declared twice");
            (id, source)
        });
        Self(Arc::new(sources.collect()))
    }

    /// When the links of each source come and go.
    pub fn help(&self) -> Vec<WidgetText> {
        self.0.iter().map(|(_, source)| source.help.clone()).collect()
    }

    /// What every plugin offers now. One that fails does not take the others along.
    pub async fn load(&self, db: &DatabaseConnection) -> Vec<InstalledShortcut> {
        let mut found = vec![];
        for (id, source) in self.0.iter() {
            match (source.list)(db.clone()).await {
                Ok(shortcuts) => found.extend(shortcuts.into_iter().map(|shortcut| {
                    InstalledShortcut {
                        id: format!("{id}.{}", shortcut.id),
                        kind: source.kind.clone(),
                        owner: shortcut.owner,
                        name: shortcut.name,
                        address: shortcut.address,
                    }
                })),
                Err(error) => tracing::error!(source = %id, %error, "shortcuts failed to load"),
            }
        }
        found
    }
}
