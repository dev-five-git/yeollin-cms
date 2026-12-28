//! Yeollin application builder

use crate::dev_proxy::dev_proxy_router;
use crate::hidden_menus::{get_hidden_menus, show_in_menu};
use crate::mail_state::get_mail_state;
use crate::restore_state::{get_restore_state, wait_for_restore};
use crate::server::{Server, Stopped, TRUSTED_PROXIES_VAR};
use crate::state::AppState;
use crate::static_files::static_router;
use anyhow::Context as _;
use axum::{
    extract::{DefaultBodyLimit, Request, State},
    http::{header, Method},
    middleware::{self, Next},
    response::{IntoResponse, Redirect, Response},
    Extension, Json, Router,
};
use chrono::Utc;
use include_dir::Dir;
use sea_orm::{DatabaseConnection, DbBackend};
use serde::Serialize;
use std::{collections::BTreeMap, path::PathBuf, sync::Arc};
use vespera::Schema;
use yeollin_auth::{auth_middleware, AuthConfig, AuthState, SessionUnavailable};
use yeollin_core::{
    address_taken_by, erasures_since, finish_restore, left_to_restore, migration_versions, newer_migrations, note_restore, read_erasures, write_down_erasures, AccountPlaces, Previous, BackupPlugin, BackupWork, Backups, Begun, Restore, RestoreFailure, SiteBackups, build_menu, compile_route_manifest, start_erasure_list, start_request_expiry, start_trash_expiry, ContentCollections, EventBus, ExportEnvelope, Images, MenuConfig, PluginInfo,
    MenuGroup, RouteAccess, RouteEntry, RouteSource, RuntimeStorage, Seal, SettingsRegistration, SettingsStore,
    SubscriberRegistration, CORE_MIGRATIONS, EXPORT_ENV_VAR, EXPORT_SCHEMA_VERSION, TEMPLATE_PAGES,
};
use yeollin_plugin::{
    AdminPages, AfterRestore, BackupsContext, CarryOver, ClientIp, CommandContext, DisposalKinds, JobContext, MailTemplates, Mailer, NameTables, PluginCommand, PluginJob, PluginMetadata, RedirectResolver, Restart, RestoreNotes, ShortcutRegistry, Trash, TrashKind,
    TrashKinds, TrustedProxies, Visitors, WidgetRegistry, WidgetText,
};

/// Shared menus for Extension layer
#[derive(Clone)]
pub struct SharedMenus(pub Arc<Vec<MenuConfig>>);

/// Health check response
#[derive(Serialize, Schema)]
pub struct HealthResponse {
    pub status: String,
    pub version: String,
}

/// Shared plugins for Extension layer
#[derive(Clone)]
pub struct SharedPlugins(pub Arc<Vec<PluginInfo>>);

/// Stored plugin init callback with name for logging
pub struct PluginInitCallback {
    pub name: String,
    pub callback: yeollin_plugin::PluginInitFn,
}

/// Redirect lookups shared by the outermost request middleware.
#[derive(Clone)]
struct RedirectMiddlewareState {
    resolvers: Arc<Vec<RedirectResolver>>,
    database: Option<DatabaseConnection>,
    admin_pages: AdminPages,
}

/// Yeollin CMS Application
pub struct YeollinApp {
    router: Router,
    menus: Vec<MenuConfig>,
    plugins: Vec<PluginInfo>,
    state: AppState,
    /// Database connection (if configured)
    database: Option<DatabaseConnection>,
    /// Plugin initialization callbacks
    init_callbacks: Vec<PluginInitCallback>,
    /// The latest migration of the framework and of each plugin, by the name of their table.
    known_migrations: BTreeMap<String, i64>,
    /// Retained so `run` can reject an unsigned-capable config before serving
    auth_config: Option<AuthConfig>,
    /// Compiled page routes, exported for prebuild
    routes: Vec<RouteEntry>,
    /// Connected lazily by `run`, so export mode touches no database
    database_url: Option<String>,
    /// Settings contracts are retained until a database exists at runtime.
    settings_registrations: Vec<SettingsRegistration>,
    /// Subscribers are bound to the event bus after the database is connected.
    subscriber_registrations: Vec<SubscriberRegistration>,
    /// Writable objects are initialized only after export mode exits.
    runtime_storage: Option<RuntimeStorage>,
    /// Plugins that cannot serve without runtime storage.
    storage_required_by: Vec<String>,
    /// Typed content collections require the shared database repository.
    content_required_by: Vec<String>,
    /// Redirect lookups need a database before they can safely serve traffic.
    redirects_required_by: Vec<String>,
    /// Tasks an operator can run instead of serving, by plugin name.
    commands: Vec<(&'static str, PluginCommand)>,
    /// Work that goes on while the server runs, by plugin name.
    jobs: Vec<(&'static str, PluginJob)>,
    images: Images,
    mail_templates: MailTemplates,
    accounts: AccountPlaces,
    mailer: Mailer,
    seal: Seal,
    /// What plugins do after someone went back to a backup.
    after_restore: Vec<(&'static str, AfterRestore)>,
    carries_over: Vec<(&'static str, CarryOver)>,
    restart: Restart,
    disposals: DisposalKinds,
}

impl YeollinApp {
    /// Run the CMS server, or the plugin command named by the arguments.
    ///
    /// When [`EXPORT_ENV_VAR`] is set the process instead writes one
    /// [`ExportEnvelope`] to stdout and exits. That branch is deliberately the
    /// very first thing `run` does: prebuild invokes the binary purely to read
    /// metadata, so it must not connect to a database, run plugin
    /// initialisation, or require deployment secrets.
    pub async fn run(mut self) -> anyhow::Result<()> {
        if std::env::var_os(EXPORT_ENV_VAR).is_some() {
            let envelope = ExportEnvelope {
                schema_version: EXPORT_SCHEMA_VERSION,
                plugins: self.plugins,
                menus: self.menus,
                routes: self.routes,
            };
            // Exactly one document, and nothing else, so the reader never has to
            // guess where the payload starts.
            println!("{}", serde_json::to_string(&envelope)?);
            return Ok(());
        }

        let arguments: Vec<String> = std::env::args().skip(1).collect();
        if !arguments.is_empty() {
            return self.run_command(arguments).await;
        }

        // Fail before any traffic is served rather than issuing forgeable tokens.
        // Deliberately placed after the export branch, which never signs anything
        // and runs during prebuild without deployment secrets present.
        if let Some(auth_config) = &self.auth_config {
            auth_config.validate()?;
        }
        let proxies = std::env::var(TRUSTED_PROXIES_VAR)
            .unwrap_or_default()
            .parse::<TrustedProxies>()
            .with_context(|| format!("{TRUSTED_PROXIES_VAR} cannot be read"))?;

        if self.runtime_storage.is_none() && !self.storage_required_by.is_empty() {
            anyhow::bail!(
                "runtime storage is required by plugins [{}]; configure it with `with_storage_dir`",
                self.storage_required_by.join(", ")
            );
        }
        if let Some(storage) = &self.runtime_storage {
            storage.initialize().await?;
            tracing::info!(root = %storage.root().display(), "Runtime storage initialized");
        }

        let restoring = self.site_backups();
        if let Some(own) = &restoring {
            // Nobody may add anything that is gone in a moment.
            let wait = middleware::from_fn_with_state(own.backups.clone(), wait_for_restore);
            self.router = std::mem::take(&mut self.router).layer(Extension(own.clone())).layer(wait);
        }
        let begun = match &restoring {
            Some(own) => own.begin().await?,
            None => Begun::Nothing,
        };
        if let Begun::Undone(restore) = &begun {
            tracing::error!(backup = restore.backup, "The server could not start with a backup, so the site has what it had before");
            if let Some(own) = &restoring {
                own.backups
                    .note(|record| record.restore = Some((Utc::now(), RestoreFailure::Starting)))
                    .await?;
            }
        }
        let context = match self.open(restoring.as_ref(), &begun).await {
            Err(error) if matches!(begun, Begun::Restored(_)) => {
                tracing::error!(%error, "The site does not work with the backup and goes back to what it had");
                if let Some(db) = self.database.take() {
                    db.close().await?;
                }
                restoring.expect("it has begun").undo().await?;
                return Err(start_again());
            }
            opened => opened?,
        };

        let mut tasks = vec![];
        if let Some(context) = &context {
            let (events, storage) = (&context.events, &self.runtime_storage);
            tasks.push(events.start_drainer());
            tasks.push(start_trash_expiry(events.clone(), storage.clone()));
            tasks.push(start_request_expiry(events.database().clone()));
            if let Some(storage) = storage {
                tasks.push(start_erasure_list(events.database().clone(), storage.clone()));
            }
            let jobs = self.jobs.into_iter();
            tasks.extend(jobs.map(|(plugin, job)| job.start(plugin, context.clone())));
        }
        if let Some(own) = restoring {
            let has_previous = match begun {
                Begun::Restored(_) | Begun::Settled => true,
                Begun::Nothing | Begun::Undone(_) => false,
            };
            // Nobody else begins with a backup before that is over.
            let working = own.backups.begin(BackupWork::Making);
            let seal = self.seal.clone();
            tasks.push(tokio::spawn(async move {
                tidy_backups(own, has_previous, seal).await;
                drop(working);
            }));
        }
        let server = Server::new(self.router, self.state, proxies);
        let stopped = server.run(self.restart).await;
        for task in tasks {
            task.abort();
        }
        if stopped? == Stopped::ToRestart {
            if let Some(context) = context {
                if let Some(storage) = &context.storage {
                    write_down_erasures(&context.db, storage).await?;
                }
                context.db.close().await?;
            }
            return Err(start_again());
        }
        Ok(())
    }

    /// Where the backups go to and come from, if the site has a database in a file.
    fn site_backups(&self) -> Option<SiteBackups> {
        let database = file_of(self.database_url.as_ref()?)?;
        let storage = self.runtime_storage.clone()?;
        let folder = std::env::var_os(BACKUP_DIR_VAR).filter(|folder| !folder.is_empty());
        let plugins = self.plugins.iter().map(|plugin| {
            let title = plugin.title.as_ref().unwrap_or(&plugin.name);
            BackupPlugin {
                name: plugin.name.clone(),
                title: title.clone(),
                title_ko: plugin.title_ko.as_ref().unwrap_or(title).clone(),
                personal_data: plugin.personal_data,
            }
        });
        let backups = Backups::new(storage, folder.map(PathBuf::from));
        let backups = backups.with_plugins(plugins.collect()).with_migrations(self.known_migrations.clone());
        Some(SiteBackups { database, backups })
    }

    /// Get everything ready that needs the database, and nothing that others notice yet.
    async fn open(
        &mut self,
        restoring: Option<&SiteBackups>,
        begun: &Begun,
    ) -> anyhow::Result<Option<JobContext>> {
        if self.database.is_none() {
            if let Some(url) = self.database_url.clone() {
                tracing::info!("Connecting to database");
                let db = yeollin_core::open_database(&url).await?;
                self.router = std::mem::take(&mut self.router).layer(Extension(db.clone()));
                self.database = Some(db);
            }
        }

        let event_bus = if let Some(db) = self.database.clone() {
            refuse_newer(&db, &self.known_migrations, &self.commands).await?;
            yeollin_core::migrate_core(&db).await?;

            if !self.settings_registrations.is_empty() {
                let settings = SettingsStore::new(db.clone(), std::mem::take(&mut self.settings_registrations))?;
                settings.initialize().await?;
                self.router = std::mem::take(&mut self.router).layer(Extension(settings));
            }

            let events = EventBus::new(db, std::mem::take(&mut self.subscriber_registrations))?.with_seal(self.seal.clone());
            self.router = std::mem::take(&mut self.router).layer(Extension(events.clone()));
            Some(events)
        } else {
            if !self.settings_registrations.is_empty() {
                anyhow::bail!("plugins register settings but no database is configured");
            }
            if !self.subscriber_registrations.is_empty() {
                anyhow::bail!("plugins register event subscribers but no database is configured");
            }
            if !self.content_required_by.is_empty() {
                anyhow::bail!(
                    "content collections are registered by plugins [{}] but no database is configured",
                    self.content_required_by.join(", ")
                );
            }
            if !self.redirects_required_by.is_empty() {
                anyhow::bail!(
                    "redirect lookups are registered by plugins [{}] but no database is configured",
                    self.redirects_required_by.join(", ")
                );
            }
            None
        };

        // Run plugin initialization callbacks if database is available
        if let Some(db) = &self.database {
            for init in &self.init_callbacks {
                tracing::info!(plugin = %init.name, "Running plugin initialization");
                if let Err(e) = (init.callback)(db.clone()).await {
                    tracing::error!(plugin = %init.name, error = %e, "Plugin initialization failed");
                    return Err(anyhow::anyhow!(
                        "Plugin '{}' initialization failed: {}",
                        init.name,
                        e
                    ));
                }
                tracing::info!(plugin = %init.name, "Plugin initialization completed");
            }
        } else if !self.init_callbacks.is_empty() {
            tracing::warn!(
                "Plugins with on_init callbacks registered but no database configured. \
                 Skipping initialization for: {}",
                self.init_callbacks
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }

        let Some(events) = event_bus else { return Ok(None) };
        let context = JobContext {
            db: events.database().clone(),
            events,
            images: self.images,
            storage: self.runtime_storage.clone(),
            mail_templates: self.mail_templates.clone(),
            mailer: self.mailer,
            seal: self.seal.clone(),
            accounts: self.accounts.clone(),
            disposals: self.disposals.clone(),
            backups: restoring.cloned(),
        };
        if let (Some(own), Begun::Restored(restore)) = (restoring, begun) {
            tracing::info!(backup = restore.backup, "The site has gone back to a backup");
            note_restore(&context.db, restore).await?;
            // The database may have been damaged, which is why someone went back.
            let previous = self.open_previous(own, restore).await;
            let mut lost = self.carry_over(&context, previous.as_ref(), false).await;
            self.finish_restores(&context).await?;
            lost.extend(self.carry_over(&context, previous.as_ref(), true).await);
            if let Some(previous) = previous {
                previous.db.close().await?;
            }
            let backup = restore.backup.clone();
            own.backups.note(move |record| record.has_restored(&backup, lost)).await?;
            own.settle(restore.clone()).await?;
        } else {
            self.finish_restores(&context).await?;
        }
        Ok(Some(context))
    }

    /// What was erased in the last minute before the server stopped is only in there, and
    /// everyone would be back otherwise.
    async fn open_previous(&self, own: &SiteBackups, restore: &Restore) -> Option<Previous> {
        let db = match own.open_previous().await {
            Ok(db) => db,
            Err(error) => {
                tracing::error!(%error, "Could not open what was there before the restore");
                return None;
            }
        };
        if let Err(error) = write_down_erasures(&db, own.backups.storage()).await {
            tracing::error!(%error, "Could not read what was erased right before the restore");
        }
        Some(Previous { db, since: restore.since.into(), is_from_here: restore.is_from_here })
    }

    /// Answers the names of the plugins whose records stay behind.
    async fn carry_over(
        &self,
        context: &JobContext,
        previous: Option<&Previous>,
        is_last: bool,
    ) -> Vec<String> {
        let mut lost = vec![];
        for (plugin, own) in self.carries_over.iter().filter(|(_, own)| own.is_last() == is_last) {
            let done = match previous {
                Some(previous) => own.run(context.clone(), previous.clone()).await,
                None => Err(anyhow::anyhow!("nobody can read them")),
            };
            if let Err(error) = done {
                tracing::error!(plugin, %error, "Records from after the backup are not in the site");
                lost.push((*plugin).to_string());
            }
        }
        lost
    }

    /// Plugins put their data right. One that was not installed at the restore does it now.
    async fn finish_restores(&self, context: &JobContext) -> anyhow::Result<()> {
        let mut erasures = None;
        for (plugin, run) in &self.after_restore {
            let Some(since) = left_to_restore(&context.db, plugin).await? else { continue };
            if erasures.is_none() {
                erasures = Some(match &context.storage {
                    Some(storage) => read_erasures(storage).await?,
                    None => vec![],
                });
            }
            let own = erasures_since(erasures.as_deref().unwrap_or_default(), plugin, since);
            tracing::info!(plugin, erasures = own.len(), "Putting data right after a restore");
            run.run(context.clone(), own)
                .await
                .with_context(|| format!("plugin `{plugin}` could not put its data right"))?;
            finish_restore(&context.db, plugin).await?;
        }
        Ok(())
    }

    /// Run one plugin command against the site's database and return.
    ///
    /// Safe while the server runs: it takes the same database locks, serves
    /// nothing, and needs neither `JWT_SECRET` nor runtime storage.
    async fn run_command(self, arguments: Vec<String>) -> anyhow::Result<()> {
        let command = match arguments.as_slice() {
            [plugin, name, ..] => self
                .commands
                .iter()
                .find(|(owner, command)| owner == plugin && command.name() == name),
            _ => None,
        };
        let Some((owner, command)) = command else {
            let list: String = self
                .commands
                .iter()
                .map(|(owner, command)| {
                    format!("\n  {owner} {}  {}", command.name(), command.help())
                })
                .collect();
            let usage = format!("Run without arguments to start the server, or use one of:{list}");
            if matches!(arguments[0].as_str(), "help" | "--help" | "-h") {
                println!("{usage}");
                return Ok(());
            }
            anyhow::bail!("unknown command `{}`\n{usage}", arguments.join(" "));
        };
        if command.is_on_backups() {
            let site = self.site_backups().context("the application has no backups")?;
            // In the wrong directory this must fail, and not begin with another site.
            for path in [site.database.as_path(), site.backups.storage().root()] {
                if !path.exists() {
                    anyhow::bail!("there is no {}; run this where the server runs, with the same environment, once it has started", path.display());
                }
            }
            let has_key = self.auth_config.as_ref().is_some_and(|own| own.validate().is_ok());
            let seal = has_key.then_some(self.seal);
            let args = arguments[2..].to_vec();
            return command.run_on_backups(BackupsContext { site, seal, args }).await;
        }

        let db = match (self.database, self.database_url) {
            (Some(db), _) => db,
            // In the wrong directory this must fail, not create an empty database.
            (None, Some(url)) => {
                let url = url.replace("mode=rwc", "mode=rw");
                yeollin_core::open_database(&url)
                    .await
                    .with_context(|| format!("could not open the database at {url}"))?
            }
            (None, None) => anyhow::bail!("no database is configured"),
        };
        refuse_newer(&db, &self.known_migrations, &self.commands).await?;
        yeollin_core::migrate_core(&db).await?;
        let events = EventBus::new(db.clone(), self.subscriber_registrations)?;
        if let Some(init) = self.init_callbacks.iter().find(|init| init.name == *owner) {
            (init.callback)(db.clone()).await?;
        }

        let args = arguments[2..].to_vec();
        command.run(CommandContext { db, events, args }).await
    }

    /// Get all registered plugins
    pub fn plugins(&self) -> &[PluginInfo] {
        &self.plugins
    }

    /// Get all registered menus
    pub fn menus(&self) -> &[MenuConfig] {
        &self.menus
    }

    /// Export plugins as JSON for CLI prebuild
    pub fn export_plugins_json(&self) -> String {
        serde_json::to_string_pretty(&self.plugins).unwrap_or_default()
    }

    /// Export menus as JSON for frontend consumption
    pub fn export_menus_json(&self) -> String {
        serde_json::to_string_pretty(&self.menus).unwrap_or_default()
    }
}

/// Builder for Yeollin CMS Application
pub struct YeollinAppBuilder {
    plugins: Vec<PluginMetadata>,
    routers: Vec<Router>,
    host: String,
    port: u16,
    static_dir: Option<&'static Dir<'static>>,
    dev_proxy_port: Option<u16>,
    auth_config: Option<AuthConfig>,
    database: Option<DatabaseConnection>,
    app_frontend: Option<(&'static str, &'static str)>,
    database_url: Option<String>,
    storage_dir: Option<PathBuf>,
}

impl YeollinAppBuilder {
    pub(crate) fn new() -> Self {
        Self {
            plugins: vec![],
            routers: vec![],
            host: "0.0.0.0".to_string(),
            port: 3001,
            static_dir: None,
            dev_proxy_port: None,
            auth_config: None,
            database: None,
            app_frontend: None,
            database_url: None,
            storage_dir: None,
        }
    }

    /// Connect to the database when the server starts rather than at build time.
    ///
    /// Preferred over [`Self::with_database`]: metadata-export runs never open a
    /// connection, so prebuild cannot create or migrate a database as a side
    /// effect of reading plugin information.
    pub fn with_database_url(mut self, url: impl Into<String>) -> Self {
        self.database_url = Some(url.into());
        self
    }

    /// Configure the writable root for runtime objects such as uploaded media.
    ///
    /// This stores only the path while the app is built. The directory is first
    /// created by [`YeollinApp::run`] after metadata-export mode has returned.
    pub fn with_storage_dir(mut self, path: impl Into<PathBuf>) -> Self {
        self.storage_dir = Some(path.into());
        self
    }

    /// Register the host application's own `app/` directory so its route
    /// metadata contributes access rules, exactly like a plugin's.
    ///
    /// `embedded` holds the same routes compiled at build time and is used when
    /// `path` is absent, which is the case for a binary running away from the
    /// machine that built it.
    pub fn app_frontend(mut self, path: &'static str, embedded: &'static str) -> Self {
        self.app_frontend = Some((path, embedded));
        self
    }

    /// Register a plugin
    pub fn register_plugin(mut self, metadata: PluginMetadata) -> Self {
        tracing::info!(
            plugin = metadata.name,
            version = metadata.version,
            "Registering plugin"
        );
        self.plugins.push(metadata);
        self
    }

    /// Merge an external router (e.g., vespera-generated routes)
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let vespera_router = vespera::vespera!(
    ///     openapi = "openapi.json",
    ///     title = "My API",
    ///     version = "1.0.0",
    ///     docs_url = "/docs"
    /// );
    ///
    /// let app = yeollin::app()
    ///     .merge(vespera_router)
    ///     .build();
    /// ```
    pub fn merge(mut self, router: Router) -> Self {
        self.routers.push(router);
        self
    }

    /// Set the server host
    pub fn host(mut self, host: impl Into<String>) -> Self {
        self.host = host.into();
        self
    }

    /// Set the server port
    pub fn port(mut self, port: u16) -> Self {
        self.port = port;
        self
    }

    /// Set the static files directory (embedded vinext output)
    ///
    /// When set, the server will serve static files from this directory
    /// as a fallback for routes not matched by API endpoints.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// use include_dir::{include_dir, Dir};
    ///
    /// static STATIC_DIR: Dir = include_dir!("$CARGO_MANIFEST_DIR/../.yeollin/app/out");
    ///
    /// let app = yeollin::app()
    ///     .with_static(&STATIC_DIR)
    ///     .build();
    /// ```
    pub fn with_static(mut self, dir: &'static Dir<'static>) -> Self {
        self.static_dir = Some(dir);
        self
    }

    /// Set the dev proxy port (for development mode)
    ///
    /// When set, the server will proxy non-API requests to the vinext dev server
    /// running on the specified port. This is mutually exclusive with `with_static`.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// let app = yeollin::app()
    ///     .with_dev_proxy(3000)  // Proxy to vinext dev server on port 3000
    ///     .build();
    /// ```
    pub fn with_dev_proxy(mut self, port: u16) -> Self {
        self.dev_proxy_port = Some(port);
        self
    }

    /// Configure authentication
    ///
    /// Sets up JWT-based authentication with the provided configuration.
    /// Public routes are automatically detected from the `(public)` directory
    /// during prebuild (stored in `.yeollin/app/src/public-routes.json`).
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// use yeollin_auth::AuthConfig;
    /// use std::time::Duration;
    ///
    /// let app = yeollin::app()
    ///     .with_auth(
    ///         AuthConfig::new("your-secret-key")
    ///             .superadmin("admin", "password")
    ///             .access_token_expiry(Duration::from_secs(3600))
    ///     )
    ///     .build();
    /// ```
    pub fn with_auth(mut self, config: AuthConfig) -> Self {
        self.auth_config = Some(config);
        self
    }

    /// Configure database connection
    ///
    /// Sets up sea-orm database connection that will be available to all routes
    /// via Axum's Extension layer. Plugins can access it by extracting
    /// `Extension<DatabaseConnection>` in their handlers.
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// use sea_orm::Database;
    ///
    /// let db = Database::connect("postgres://...").await?;
    ///
    /// let app = yeollin::app()
    ///     .with_database(db)
    ///     .build();
    /// ```
    pub fn with_database(mut self, db: DatabaseConnection) -> Self {
        self.database = Some(db);
        self
    }

    /// Build the application
    pub fn build(mut self) -> YeollinApp {
        // Auto-detect dev proxy from environment
        if self.dev_proxy_port.is_none() {
            if let Ok(dev_proxy_port) = std::env::var("YEOLLIN_DEV_PROXY") {
                if let Ok(port) = dev_proxy_port.parse::<u16>() {
                    self.dev_proxy_port = Some(port);
                }
            }
        }

        // Vite dev paths are only reachable while the dev proxy is live, so they
        // are exempted from auth only then.
        let dev_mode = self.dev_proxy_port.is_some();
        if let Some(ref mut auth_config) = self.auth_config {
            auth_config.dev_mode = dev_mode;
        }

        let mut router = Router::new();
        let mut menus = vec![];
        let mut plugins = vec![];
        let mut init_callbacks = vec![];
        let (table, latest) = CORE_MIGRATIONS;
        let mut known_migrations = BTreeMap::from([(table.to_string(), latest)]);
        let mut settings_registrations = vec![];
        let mut subscriber_registrations = vec![];
        let mut page_routes: Vec<RouteEntry> = vec![];
        let mut public_api_routes = vec![];
        let mut storage_required_by = vec![];
        let mut content_required_by = vec![];
        let mut redirects_required_by = vec![];
        let mut redirect_resolvers = vec![];
        let mut commands = vec![];
        let mut jobs = vec![];
        let mut session_lookup = None;
        let mut widgets = vec![];
        let mut shortcuts = vec![];
        let mut trash_kinds = vec![];
        let mut disposal_kinds = vec![];
        let mut mail_templates = vec![];
        let mut takes_mail = None;
        let mut knows_visitors = None;
        let mut name_tables = vec![];
        let mut accounts = vec![];
        let mut after_restore = vec![];
        let mut carries_over: Vec<(&'static str, CarryOver)> = vec![];
        let mut stays_erased = vec![];
        let mut goes_back = vec![];
        let mut needs_key = vec![];
        let restart = Restart::default();
        let mut images = Images::Missing;
        let mut shapes = vec![];
        let mut request_body_limit = None;
        let mut collection_names = std::collections::HashSet::new();
        let has_content = self.plugins.iter().any(|plugin| {
            !plugin.content_collections.is_empty() || !plugin.own_content.is_empty()
        });

        if let Some((path, embedded)) = self.app_frontend {
            if std::path::Path::new(path).is_dir() {
                match compile_route_manifest(&[RouteSource::app(path)]) {
                    Ok(manifest) => page_routes.extend(manifest.routes),
                    Err(diagnostics) => {
                        let details = diagnostics
                            .iter()
                            .map(|diagnostic| format!("\n  {diagnostic}"))
                            .collect::<String>();
                        panic!("application has invalid route metadata:{details}");
                    }
                }
            } else {
                page_routes
                    .extend(serde_json::from_str::<Vec<RouteEntry>>(embedded).unwrap_or_default());
            }
        }

        // Merge external routers (e.g., vespera)
        for external_router in self.routers {
            router = router.merge(external_router);
        }

        // Merge all plugin routers
        for plugin in self.plugins {
            tracing::info!(
                plugin = plugin.name,
                has_frontend = plugin.frontend.has_frontend(),
                has_on_init = plugin.on_init.is_some(),
                subscribers = plugin.subscribers.len(),
                "Merging plugin router"
            );

            public_api_routes.extend(
                plugin
                    .public_api_routes
                    .iter()
                    .chain(&plugin.open_routes)
                    .map(|route| route.to_string()),
            );
            let content_before = shapes.len();
            shapes.extend(plugin.content_collections.iter().map(|collection| collection.shape()));
            shapes.extend(plugin.own_content.iter().map(|own| own.shape()));
            for shape in &shapes[content_before..] {
                assert!(
                    collection_names.insert(shape.name),
                    "content collection `{}` is registered more than once",
                    shape.name
                );
            }
            if shapes.len() > content_before {
                content_required_by.push(plugin.name.to_string());
            }
            let collection_infos = plugin
                .content_collections
                .iter()
                .map(|collection| {
                    public_api_routes.push(collection.public_api_path().to_string());
                    collection.export_info()
                })
                .collect();
            if plugin.serves_images {
                images = Images::Served;
            }
            if plugin.requires_runtime_storage {
                storage_required_by.push(plugin.name.to_string());
            }
            if let Some(resolver) = plugin.redirect_resolver {
                redirects_required_by.push(plugin.name.to_string());
                redirect_resolvers.push(resolver);
            }
            if let Some(limit) = plugin.request_body_limit {
                request_body_limit =
                    Some(request_body_limit.map_or(limit, |current: usize| current.max(limit)));
            }

            // Collect plugin info for export
            let settings_info = plugin
                .settings
                .as_ref()
                .map(SettingsRegistration::export_info);
            plugins.push(PluginInfo {
                name: plugin.name.to_string(),
                version: plugin.version.to_string(),
                author: plugin.author.map(|s| s.to_string()),
                title: plugin.title.map(|s| s.to_string()),
                title_ko: plugin.title_ko.map(|s| s.to_string()),
                description: plugin.description.map(|s| s.to_string()),
                description_ko: plugin.description_ko.map(|s| s.to_string()),
                always_in_menu: plugin.always_in_menu,
                restores_trash: plugin.restores_trash,
                chooses_periods: plugin.chooses_periods,
                sends_mail: plugin.takes_mail.is_some(),
                personal_data: plugin.personal_data,
                shows_activity: plugin.shows_activity,
                needs: plugin.needs.iter().map(|name| name.to_string()).collect(),
                set_up: plugin.set_up.clone(),
                serves_images: plugin.serves_images,
                needs_images: plugin.needs_images,
                // Known once the menu is built below.
                in_menu: false,
                own_settings_page: plugin.settings.is_none()
                    && plugin
                        .frontend
                        .routes()
                        .iter()
                        .any(|route| route.path == format!("/{}/settings", plugin.name)),
                public_api_routes: plugin
                    .public_api_routes
                    .iter()
                    .map(|route| route.to_string())
                    .chain(
                        plugin
                            .content_collections
                            .iter()
                            .map(|collection| collection.public_api_path().to_string()),
                    )
                    .collect(),
                license: plugin.license.map(|s| s.to_string()),
                frontend_path: plugin.frontend_path.map(|s| s.to_string()),
                settings: settings_info,
                collections: collection_infos,
                own_content: plugin.own_content.iter().map(|own| own.export_info()).collect(),
            });

            if let Some(settings) = plugin.settings {
                settings_registrations.push(settings);
            }

            subscriber_registrations.extend(
                plugin
                    .subscribers
                    .into_iter()
                    .map(|subscriber| subscriber.for_plugin(plugin.name)),
            );

            if let Some(lookup) = plugin.session_lookup {
                assert!(
                    session_lookup.replace(lookup).is_none(),
                    "plugin `{}` adds a second session lookup; only one plugin may issue sessions",
                    plugin.name
                );
            }

            widgets.extend(
                plugin
                    .widgets
                    .into_iter()
                    .map(|widget| (plugin.name, widget)),
            );
            shortcuts.extend(
                plugin
                    .shortcuts
                    .into_iter()
                    .map(|source| (plugin.name, source)),
            );

            trash_kinds.extend(plugin.content_collections.iter().map(|collection| {
                let label = collection.label();
                let title = WidgetText::new(label, collection.label_ko().unwrap_or(label));
                TrashKind::content(collection.name(), title)
            }));
            trash_kinds.extend(plugin.trash_kinds);
            disposal_kinds.extend(plugin.disposal_kinds);
            name_tables.extend(plugin.name_tables);
            accounts.extend(plugin.accounts);
            after_restore.extend(plugin.after_restore.map(|run| (plugin.name, run)));
            carries_over.extend(plugin.carries_over.map(|own| (plugin.name, own)));
            stays_erased.extend(plugin.stays_erased);
            goes_back.extend(plugin.goes_back);
            needs_key.extend(plugin.needs_key);
            mail_templates.extend(plugin.mail_templates);
            if let Some(take) = plugin.takes_mail {
                assert!(
                    takes_mail.replace(take).is_none(),
                    "plugin `{}` would send mails as well; only one plugin may do that",
                    plugin.name
                );
            }

            if let Some(book) = plugin.knows_visitors {
                assert!(
                    knows_visitors.replace(book).is_none(),
                    "plugin `{}` would sign visitors in as well; only one plugin may do that",
                    plugin.name
                );
            }

            jobs.extend(plugin.jobs.into_iter().map(|job| (plugin.name, job)));
            commands.extend(
                plugin
                    .commands
                    .into_iter()
                    .map(|command| (plugin.name, command)),
            );

            known_migrations.extend(plugin.migrations.map(|(table, latest)| (table.to_string(), latest)));

            // Collect on_init callback if present
            if let Some(callback) = plugin.on_init {
                init_callbacks.push(PluginInitCallback {
                    name: plugin.name.to_string(),
                    callback,
                });
            }

            // Merge the router
            router = router.merge(plugin.router);

            let mut plugin_routes = plugin.frontend.routes().to_vec();
            if plugin.needs_content && !has_content {
                plugin_routes.iter_mut().for_each(|route| route.menu = false);
            }
            if !plugin.content_collections.is_empty() {
                let root_path = format!("/{}", plugin.name);
                // Pages of files were checked where the plugin was compiled. These have none.
                let own = plugin.content_collections.iter().map(|content| content.page_path());
                for path in own.chain([root_path.as_str()]) {
                    if let Some(owner) = address_taken_by(path) {
                        panic!(
                            "the page `{path}` of the plugin `{}` is already used by {owner}; choose another name",
                            plugin.name
                        );
                    }
                }
                if !plugin_routes.iter().any(|route| route.path == root_path) {
                    plugin_routes.push(RouteEntry {
                        path: root_path,
                        plugin: Some(plugin.name.to_string()),
                        label: humanize_identifier(plugin.name),
                        label_ko: None,
                        group: Some(MenuGroup::Content),
                        icon: None,
                        order: plugin
                            .content_collections
                            .iter()
                            .map(|collection| collection.order())
                            .min()
                            .unwrap_or(50),
                        access: RouteAccess::Authenticated,
                        admin_only: false,
                        // An index of the collections below, which the menu
                        // already lists.
                        menu: false,
                    });
                }
                for collection in &plugin.content_collections {
                    if plugin_routes
                        .iter()
                        .any(|route| route.path == collection.page_path())
                    {
                        panic!(
                            "content collection page `{}` collides with a plugin frontend route",
                            collection.page_path()
                        );
                    }
                    plugin_routes.push(RouteEntry {
                        path: collection.page_path().to_string(),
                        plugin: Some(plugin.name.to_string()),
                        label: collection.label().to_string(),
                        label_ko: collection.label_ko().map(str::to_string),
                        group: Some(MenuGroup::Content),
                        icon: None,
                        order: collection.order(),
                        access: RouteAccess::Authenticated,
                        admin_only: false,
                        menu: true,
                    });
                }
            }

            if let Some(menu) = build_menu(&plugin_routes, plugin.name) {
                if let Some(info) = plugins.last_mut() {
                    info.in_menu = true;
                }
                menus.push(menu);
            }
            page_routes.extend(plugin_routes);
        }

        let admin_pages = AdminPages::new(
            TEMPLATE_PAGES
                .into_iter()
                .map(String::from)
                .chain(page_routes.iter().map(|route| route.path.clone()))
                .chain(
                    plugins
                        .iter()
                        .filter_map(PluginInfo::settings_page),
                ),
        );
        let trash = match plugins.iter().any(|plugin| plugin.restores_trash) {
            true => Trash::Kept,
            false => Trash::Skipped,
        };
        let disposals = DisposalKinds::new(disposal_kinds);
        let mail_templates = MailTemplates::new(mail_templates);
        let mailer = Mailer::new(takes_mail);
        let signing_key = self.auth_config.as_ref().map(|config| config.jwt_secret.as_str());
        let seal = signing_key.map(Seal::new).unwrap_or_default();
        let state = AppState::new(self.host, self.port);
        let shared_menus = SharedMenus(Arc::new(menus.clone()));
        let shared_plugins = SharedPlugins(Arc::new(plugins.clone()));
        let runtime_storage = self.storage_dir.map(RuntimeStorage::new);

        let restore_notes = RestoreNotes::new(stays_erased, goes_back, needs_key)
            .with_carried(carries_over.iter().map(|(plugin, own)| (*plugin, own)));

        // Add core routes with vespera
        router = router
            .route("/health", axum::routing::get(health_check))
            .route("/api/menus", axum::routing::get(get_menus))
            .route("/api/menus/hidden", axum::routing::get(get_hidden_menus))
            .route("/api/plugins", axum::routing::get(get_plugins))
            .route("/api/mail-state", axum::routing::get(get_mail_state))
            .route("/api/restore", axum::routing::get(get_restore_state))
            .route("/api/plugins/{name}/menu", axum::routing::put(show_in_menu))
            .layer(Extension(shared_menus))
            .layer(Extension(shared_plugins))
            .layer(Extension(WidgetRegistry::new(widgets)))
            .layer(Extension(ShortcutRegistry::new(shortcuts)))
            .layer(Extension(TrashKinds::new(trash_kinds)))
            .layer(Extension(disposals.clone()))
            .layer(Extension(restore_notes))
            .layer(Extension(NameTables::new(name_tables)))
            .layer(Extension(restart.clone()))
            .layer(Extension(mail_templates.clone()))
            .layer(Extension(mailer))
            .layer(Extension(Visitors::new(knows_visitors)))
            .layer(Extension(trash))
            .layer(Extension(images))
            .layer(Extension(seal.clone()))
            .layer(Extension(ContentCollections::new(shapes, images)))
            .layer(Extension(admin_pages.clone()));

        // Add database connection if configured
        if let Some(ref db) = self.database {
            router = router.layer(Extension(db.clone()));
            tracing::info!("Database connection configured");
        }

        if let Some(ref storage) = runtime_storage {
            router = router.layer(Extension(storage.clone()));
            tracing::info!(root = %storage.root().display(), "Runtime storage configured");
        }

        // Publish the auth config so plugins can sign and verify tokens. The
        // framework itself owns no credential store: login lives in a plugin.
        if let Some(ref auth_config) = self.auth_config {
            router = router.layer(Extension(Arc::new(auth_config.clone())));
            tracing::info!("Auth configured");
        }

        // Add static file serving or dev proxy as fallback
        if let Some(dev_proxy_port) = self.dev_proxy_port {
            router = router.merge(dev_proxy_router(dev_proxy_port));
            tracing::info!("Dev proxy enabled -> http://127.0.0.1:{}", dev_proxy_port);
        } else if let Some(static_dir) = self.static_dir {
            router = router.merge(static_router(static_dir));
            tracing::info!("Static file serving enabled");
        }

        if let Some(bytes) = request_body_limit {
            router = router.layer(DefaultBodyLimit::max(bytes));
            tracing::info!(bytes, "Raised request body ceiling for plugin uploads");
        }

        // Apply auth middleware if auth is configured
        // This wraps all routes including the fallback (dev proxy/static)
        if let Some(ref mut auth_config) = self.auth_config {
            let mut public_api = 0usize;
            for route in public_api_routes {
                if !auth_config.public_routes.contains(&route) {
                    auth_config.public_routes.push(route);
                    public_api += 1;
                }
            }

            // Access comes from compiled route metadata only. Directory names such
            // as `(public)` organise files and grant nothing, so a route that
            // declares no access rule stays authenticated.
            let mut public = 0usize;
            let mut guest = 0usize;
            for route in &page_routes {
                let (bucket, counter) = match route.access {
                    RouteAccess::Public => (&mut auth_config.public_routes, &mut public),
                    RouteAccess::Guest => (&mut auth_config.guest_routes, &mut guest),
                    RouteAccess::Authenticated => continue,
                };
                if !bucket.contains(&route.path) {
                    bucket.push(route.path.clone());
                    *counter += 1;
                }
            }
            tracing::info!(
                public,
                public_api,
                guest,
                "Applied exact route access rules"
            );

            let mut auth_state = AuthState::new(auth_config.clone());
            if let Some(lookup) = session_lookup {
                let database = self.database.clone();
                auth_state = auth_state.with_session_check(Arc::new(move |extensions, user| {
                    // `run` adds a lazily opened connection to every request, and
                    // the server the address.
                    let answer = extensions
                        .get::<DatabaseConnection>()
                        .or(database.as_ref())
                        .zip(extensions.get::<ClientIp>())
                        .map(|(db, address)| lookup(db.clone(), *address, user));
                    Box::pin(async move {
                        answer.ok_or(SessionUnavailable)?.await.map_err(|error| {
                            tracing::error!(%error, "session lookup failed");
                            SessionUnavailable
                        })
                    })
                }));
            }
            router = router.layer(middleware::from_fn_with_state(auth_state, auth_middleware));
            tracing::info!("Auth middleware applied");
        }

        // This layer is deliberately added after auth so it is outermost: a
        // configured legacy path redirects before the auth middleware or static
        // fallback can claim it. The database-url path installs its Extension in
        // `run`, outside this layer; an eagerly supplied connection is retained
        // here for the same behavior.
        if !redirect_resolvers.is_empty() {
            let redirect_state = RedirectMiddlewareState {
                resolvers: Arc::new(redirect_resolvers),
                database: self.database.clone(),
                admin_pages,
            };
            router = router.layer(middleware::from_fn_with_state(
                redirect_state,
                redirect_middleware,
            ));
            tracing::info!("Redirect middleware applied");
        }

        YeollinApp {
            router,
            menus,
            plugins,
            state,
            database: self.database,
            init_callbacks,
            known_migrations,
            auth_config: self.auth_config,
            routes: page_routes,
            database_url: self.database_url,
            settings_registrations,
            subscriber_registrations,
            runtime_storage,
            storage_required_by,
            content_required_by,
            redirects_required_by,
            commands,
            jobs,
            images,
            mail_templates,
            accounts: AccountPlaces::new(accounts),
            mailer,
            seal,
            after_restore,
            carries_over,
            restart,
            disposals,
        }
    }
}

/// Where backups go, if not beside the files. A folder on another disk outlives this one.
pub const BACKUP_DIR_VAR: &str = "YEOLLIN_BACKUP_DIR";

/// The file behind the address of a SQLite database, if there is one.
fn file_of(url: &str) -> Option<PathBuf> {
    let rest = url.strip_prefix("sqlite:")?;
    let path = rest.strip_prefix("//").unwrap_or(rest);
    let path = path.split('?').next().unwrap_or_default();
    (!path.is_empty() && path != ":memory:").then(|| PathBuf::from(path))
}

/// What the last server has left behind: half a backup, and what the site had before a restore,
/// which becomes one. It reads every file, and nobody has to wait for that.
async fn tidy_backups(own: SiteBackups, has_previous: bool, seal: Seal) {
    if let Err(error) = own.backups.remove_unfinished().await {
        // Such as if its disk is not there. The screen says so as well.
        tracing::warn!(%error, "Could not look into the folder with the backups");
    }
    if !has_previous {
        return;
    }
    match own.keep_previous(&seal).await {
        Ok(Some(kept)) => {
            tracing::info!(backup = kept.id, "Kept what was there before the restore");
        }
        Ok(None) => {}
        // The plugin for backups tries again.
        Err(error) => tracing::error!(%error, "Could not keep what was there before the restore"),
    }
}

/// Stop before anything is written to a database that a newer version of the application has
/// changed. It could go wrong much later, when nobody thinks of the version anymore.
async fn refuse_newer(
    db: &DatabaseConnection,
    known: &BTreeMap<String, i64>,
    commands: &[(&'static str, PluginCommand)],
) -> anyhow::Result<()> {
    if db.get_database_backend() != DbBackend::Sqlite {
        return Ok(());
    }
    let found = migration_versions(db).await?;
    let newer = newer_migrations(&found, known);
    if newer.is_empty() {
        return Ok(());
    }
    let versions = newer.iter().map(|table| format!("{table} is at {} instead of {}", found[*table], known[*table]));
    let versions = versions.collect::<Vec<_>>().join(", ");
    let has_backups = commands.iter().any(|(_, command)| command.is_on_backups());
    let back = if has_backups {
        "run `backup restore <ID>` with the backup from right before the upgrade and do what it says"
    } else {
        "put back the copy of the database and the files from right before the upgrade"
    };
    anyhow::bail!("a newer version of the application has changed the database ({versions}). This version has changed nothing now. Put the newer one back and start it, and nothing is lost. To stay with this version, the data has to go back as well: {back}, and start the server again")
}

/// Put a new process in the place of this one, with the same ID, arguments, and environment.
/// Only answers if that fails.
fn start_again() -> anyhow::Error {
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;

        // An upgrade may have replaced the file already. This is still the version that runs.
        let running = PathBuf::from("/proc/self/exe");
        let program = if running.exists() { Ok(running) } else { std::env::current_exe() };
        let error = match program {
            Ok(program) => {
                std::process::Command::new(program).args(std::env::args_os().skip(1)).exec()
            }
            Err(error) => error,
        };
        anyhow::Error::new(error).context("the server could not start again")
    }
    #[cfg(not(unix))]
    anyhow::anyhow!("the server has to be started again")
}

/// Resolve plugin redirects before authentication and fallback routing.
async fn redirect_middleware(
    State(state): State<RedirectMiddlewareState>,
    request: Request,
    next: Next,
) -> Response {
    // A rule from before a page existed must not lock people out of it.
    if !is_redirect_candidate(request.method(), request.uri().path())
        || state.admin_pages.contains(request.uri().path())
    {
        return next.run(request).await;
    }

    let Some(database) = request
        .extensions()
        .get::<DatabaseConnection>()
        .cloned()
        .or_else(|| state.database.clone())
    else {
        return next.run(request).await;
    };
    let path = request.uri().path().to_string();

    for resolver in state.resolvers.iter() {
        match resolver(database.clone(), path.clone()).await {
            Ok(Some(target)) => {
                // Browsers remember a permanent redirect for good otherwise, and would
                // follow it even after an administrator has changed it.
                let headers = [(header::CACHE_CONTROL, "no-store")];
                return (headers, Redirect::permanent(target.location())).into_response();
            }
            Ok(None) => {}
            Err(error) => {
                tracing::error!(%error, %path, "Plugin redirect lookup failed");
            }
        }
    }

    next.run(request).await
}

fn is_redirect_candidate(method: &Method, path: &str) -> bool {
    matches!(*method, Method::GET | Method::HEAD)
        && path != "/api"
        && !path.starts_with("/api/")
        && !path.starts_with("/_next/")
        && !path.starts_with("/static/")
        && !path.starts_with("/@")
        && !path.starts_with("/__vite_hmr")
        && !path.starts_with("/node_modules/")
        && !path.starts_with("/src/")
        && !path.starts_with("/df/")
        && path != "/favicon.ico"
        && path != "/health"
}

/// Health check endpoint
#[vespera::route(get, path = "/health", tags = ["system"])]
pub async fn health_check() -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".to_string(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })
}

/// Get all registered menus
#[vespera::route(get, path = "/api/menus", tags = ["system"])]
pub async fn get_menus(Extension(menus): Extension<SharedMenus>) -> Json<Vec<MenuConfig>> {
    Json((*menus.0).clone())
}

/// Get all registered plugins
#[vespera::route(get, path = "/api/plugins", tags = ["system"])]
pub async fn get_plugins(Extension(plugins): Extension<SharedPlugins>) -> Json<Vec<PluginInfo>> {
    // Return plugins without frontend_path (internal info)
    let public_plugins: Vec<PluginInfo> = plugins
        .0
        .iter()
        .map(|plugin| PluginInfo {
            frontend_path: None,
            ..plugin.clone()
        })
        .collect();
    Json(public_plugins)
}

fn humanize_identifier(value: &str) -> String {
    value
        .split(['-', '_'])
        .filter(|part| !part.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            chars
                .next()
                .map(|first| first.to_uppercase().chain(chars).collect::<String>())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::{is_redirect_candidate, YeollinAppBuilder};
    use axum::{http::Method, Router};
    use serde::{Deserialize, Serialize};
    use serde_json::json;
    use yeollin_core::{
        compile_route_manifest, ContentCollectionRegistration, ContentFields, OwnContent, RouteSource,
        TEMPLATE_PAGES,
    };
    use yeollin_plugin::{ContentCollection, PluginMetadata};

    #[derive(Clone, Default, Serialize, Deserialize)]
    struct Post {
        body: String,
    }

    impl ContentFields for Post {}

    fn board(name: &'static str) -> PluginMetadata {
        let posts = OwnContent::new::<Post>("posts", "Posts", "/boards", |_, _| {
            Box::pin(async { Ok(None) })
        })
        .with_label_ko("글");
        PluginMetadata::builder(name, "1.0.0").own_content(posts).build()
    }

    /// Where people come back to from another service is nothing that a site calls.
    #[test]
    fn open_routes_are_not_listed_as_the_public_api() {
        let plugin = PluginMetadata::builder("members", "1.0.0")
            .public_api_route("/api/members/public")
            .open_route("/api/members/oauth/kakao")
            .build();
        let app = YeollinAppBuilder::new()
            .with_auth(yeollin_auth::AuthConfig::new("a-secret-of-at-least-32-characters"))
            .register_plugin(plugin)
            .build();

        assert_eq!(app.plugins()[0].public_api_routes, ["/api/members/public"]);
        let open = &app.auth_config.as_ref().expect("a secret").public_routes;
        for route in ["/api/members/public", "/api/members/oauth/kakao"] {
            assert!(open.iter().any(|own| own == route), "{route} is not in {open:?}");
        }
    }

    #[test]
    fn nothing_is_generated_for_own_content() {
        let app = YeollinAppBuilder::new().register_plugin(board("boards")).build();

        let [plugin] = app.plugins() else { panic!("one plugin") };
        let [posts] = &plugin.own_content[..] else { panic!("one kind of content") };
        assert_eq!((posts.name.as_str(), posts.page_path.as_str()), ("posts", "/boards"));
        assert_eq!(posts.label_ko.as_deref(), Some("글"));
        assert!(plugin.collections.is_empty() && plugin.public_api_routes.is_empty());
        assert!(app.menus().is_empty() && app.routes.is_empty());
        assert_eq!(app.content_required_by, ["boards"]);
    }

    #[test]
    #[should_panic(expected = "`posts` is registered more than once")]
    fn two_plugins_cannot_have_content_of_one_name() {
        let app = YeollinAppBuilder::new().register_plugin(board("boards"));
        app.register_plugin(board("news")).build();
    }

    #[test]
    #[should_panic(expected = "of the plugin `health` is already used by the server itself")]
    fn generated_pages_cannot_have_an_address_that_is_taken() {
        let posts = ContentCollectionRegistration::new::<Post>("posts", "Posts", 0, json!({}));
        let posts = ContentCollection::new(posts.for_plugin("health", "/api/health"), Router::new());
        let plugin = PluginMetadata::builder("health", "1.0.0").content_collection(posts).build();
        YeollinAppBuilder::new().register_plugin(plugin).build();
    }

    #[test]
    fn template_pages_are_the_ones_the_template_has() {
        let template = concat!(env!("CARGO_MANIFEST_DIR"), "/../../packages/app/src/app");
        let mut pages: Vec<_> = compile_route_manifest(&[RouteSource::app(template)])
            .unwrap()
            .routes
            .into_iter()
            .map(|route| route.path)
            .collect();
        pages.sort();
        assert_eq!(pages, TEMPLATE_PAGES);
    }

    #[test]
    fn redirects_only_intercept_public_page_gets() {
        assert!(is_redirect_candidate(&Method::GET, "/legacy-page"));
        assert!(is_redirect_candidate(&Method::HEAD, "/legacy-page"));

        for (method, path) in [
            (&Method::POST, "/legacy-page"),
            (&Method::GET, "/api"),
            (&Method::GET, "/api/redirects"),
            (&Method::GET, "/_next/static/app.js"),
            (&Method::GET, "/src/app/page.tsx"),
            (&Method::GET, "/favicon.ico"),
            (&Method::GET, "/health"),
        ] {
            assert!(
                !is_redirect_candidate(method, path),
                "unexpected candidate {path}"
            );
        }
    }
}
