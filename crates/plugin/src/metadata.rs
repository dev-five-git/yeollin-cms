//! Plugin metadata definitions

use crate::{
    AfterRestore, CarryOver, ClientIp, FrontendAssets, RestoreNote, MailTemplate, NameTable, PluginJob, ShortcutSource, MailCarrier, TrashKind, DisposalKind, VisitorBook,
    Widget,
};
use axum::Router;
use sea_orm::DatabaseConnection;
use std::future::Future;
use std::pin::Pin;
use yeollin_auth::{CurrentUser, SessionState};
use yeollin_core::{
    AccountPlace, ContentCollectionRegistration, EventBus, OwnContent, Seal,
    SetUpStep, SettingsRegistration, SiteBackups, SubscriberRegistration,
};

/// A typed content registration paired with the concrete generated handlers.
pub struct ContentCollection {
    registration: ContentCollectionRegistration,
    router: Router,
}

impl ContentCollection {
    pub fn new(registration: ContentCollectionRegistration, router: Router) -> Self {
        Self {
            registration,
            router,
        }
    }

    /// Bind both metadata and runtime routes to their plugin API namespace.
    #[must_use]
    pub fn for_plugin(mut self, plugin_name: &'static str, api_prefix: &'static str) -> Self {
        self.registration = self.registration.for_plugin(plugin_name, api_prefix);
        self.router = Router::new().nest(api_prefix, self.router);
        self
    }
}

/// Type alias for plugin initialization function
/// Called when plugin is loaded with database connection available
pub type PluginInitFn = Box<
    dyn Fn(DatabaseConnection) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>>
        + Send
        + Sync,
>;

/// Looks up the session behind a verified access token, for a request that comes
/// from this address.
pub type SessionLookup = Box<
    dyn Fn(
            DatabaseConnection,
            ClientIp,
            CurrentUser,
        ) -> Pin<Box<dyn Future<Output = anyhow::Result<SessionState>> + Send>>
        + Send
        + Sync,
>;

/// What a [`PluginCommand`] works with. The plugin's `on_init` has already run.
pub struct CommandContext {
    pub db: DatabaseConnection,
    pub events: EventBus,
    /// Arguments after the command name.
    pub args: Vec<String>,
}

/// What a command works with that is about the backups of the site.
pub struct BackupsContext {
    pub site: SiteBackups,
    /// Nothing if the command runs without the signing key.
    pub seal: Option<Seal>,
    /// Arguments after the command name.
    pub args: Vec<String>,
}

type CommandFn<Context> = Box<
    dyn Fn(Context) -> Pin<Box<dyn Future<Output = anyhow::Result<()>> + Send>> + Send + Sync,
>;

enum CommandRun {
    OnDatabase(CommandFn<CommandContext>),
    OnBackups(CommandFn<BackupsContext>),
}

/// A task an operator runs on the server with `<app> <plugin> <command>`.
///
/// It works on the same database as the site and then exits without serving.
/// Print results to stdout; logs go to stderr.
pub struct PluginCommand {
    name: &'static str,
    help: &'static str,
    run: CommandRun,
}

impl PluginCommand {
    pub fn new<F, Fut>(name: &'static str, help: &'static str, run: F) -> Self
    where
        F: Fn(CommandContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        Self {
            name,
            help,
            run: CommandRun::OnDatabase(Box::new(move |context| Box::pin(run(context)))),
        }
    }

    /// A task that is about the backups. It also runs if the database is damaged, which is
    /// when someone needs them.
    pub fn on_backups<F, Fut>(name: &'static str, help: &'static str, run: F) -> Self
    where
        F: Fn(BackupsContext) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        Self {
            name,
            help,
            run: CommandRun::OnBackups(Box::new(move |context| Box::pin(run(context)))),
        }
    }

    pub fn is_on_backups(&self) -> bool {
        matches!(self.run, CommandRun::OnBackups(_))
    }

    pub fn name(&self) -> &'static str {
        self.name
    }

    /// One line shown in the list of commands.
    pub fn help(&self) -> &'static str {
        self.help
    }

    pub async fn run(&self, context: CommandContext) -> anyhow::Result<()> {
        match &self.run {
            CommandRun::OnDatabase(run) => run(context).await,
            CommandRun::OnBackups(_) => anyhow::bail!("`{}` is about the backups", self.name),
        }
    }

    pub async fn run_on_backups(&self, context: BackupsContext) -> anyhow::Result<()> {
        match &self.run {
            CommandRun::OnBackups(run) => run(context).await,
            CommandRun::OnDatabase(_) => anyhow::bail!("`{}` needs the database", self.name),
        }
    }
}

/// A resolved, permanent redirect target contributed by a plugin.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RedirectTarget {
    location: String,
}

impl RedirectTarget {
    /// Create a permanent redirect to a validated location.
    #[must_use]
    pub fn permanent(location: impl Into<String>) -> Self {
        Self {
            location: location.into(),
        }
    }

    /// HTTP location header value for this redirect.
    #[must_use]
    pub fn location(&self) -> &str {
        &self.location
    }
}

/// Plugin-owned lookup that can intercept an incoming public page path.
///
/// The path excludes the query string and is supplied as an owned string so a
/// resolver can safely perform asynchronous database work.
pub type RedirectResolver = Box<
    dyn Fn(
            DatabaseConnection,
            String,
        ) -> Pin<Box<dyn Future<Output = anyhow::Result<Option<RedirectTarget>>> + Send>>
        + Send
        + Sync,
>;

/// Plugin metadata containing all information needed to register a plugin
pub struct PluginMetadata {
    /// Plugin name (used as identifier)
    pub name: &'static str,
    /// Plugin version (semver)
    pub version: &'static str,
    /// Plugin author
    pub author: Option<&'static str>,
    /// Name for people. `name` stands in without it.
    pub title: Option<&'static str>,
    pub title_ko: Option<&'static str>,
    /// Optional description
    pub description: Option<&'static str>,
    pub description_ko: Option<&'static str>,
    /// Whether the menu must always show the plugin, so nobody can hide it.
    pub always_in_menu: bool,
    /// Plugin license (e.g., "MIT", "Apache-2.0")
    pub license: Option<&'static str>,
    /// Axum router with plugin routes
    pub router: Router,
    /// Frontend assets (TSX, menu config, etc.)
    pub frontend: FrontendAssets,
    /// Frontend path on filesystem (for prebuild)
    pub frontend_path: Option<&'static str>,
    /// Optional initialization callback (called with database connection)
    pub on_init: Option<PluginInitFn>,
    /// The table that lists the plugin's migrations, and the latest of them.
    pub migrations: Option<(&'static str, i64)>,
    /// Optional typed settings contract.
    pub settings: Option<SettingsRegistration>,
    /// Compile-time typed content collections owned by this plugin.
    pub content_collections: Vec<ContentCollectionRegistration>,
    /// Content that the plugin has its own screens and API for.
    pub own_content: Vec<OwnContent>,
    /// Observe-only event subscribers owned by this plugin.
    pub subscribers: Vec<SubscriberRegistration>,
    /// Exact API paths that are reachable without authentication.
    pub public_api_routes: Vec<&'static str>,
    /// Those that answer without authentication too, but that no site calls.
    pub open_routes: Vec<&'static str>,
    /// Whether startup must provide writable runtime storage.
    pub requires_runtime_storage: bool,
    /// Axum body budget required before stricter route-level validation runs.
    pub request_body_limit: Option<usize>,
    /// Optional lookup that resolves permanent redirects before auth and static handling.
    pub redirect_resolver: Option<RedirectResolver>,
    /// Tasks an operator can run on the server.
    pub commands: Vec<PluginCommand>,
    /// Work that goes on while the server runs.
    pub jobs: Vec<PluginJob>,
    /// Session lookup of the plugin that issues access tokens.
    pub session_lookup: Option<SessionLookup>,
    /// What the plugin offers to show on the dashboard.
    pub widgets: Vec<Widget>,
    /// Links it offers for the shortcuts of the dashboard.
    pub shortcuts: Vec<ShortcutSource>,
    /// What the plugin deletes into the trash, apart from content.
    pub trash_kinds: Vec<TrashKind>,
    /// Personal data of the plugin that goes once a period is over.
    pub disposal_kinds: Vec<DisposalKind>,
    /// Tables whose names follow the default language of the site.
    pub name_tables: Vec<NameTable>,
    /// Where its tables and events have usernames of administrators.
    pub accounts: Vec<AccountPlace>,
    /// Kinds of mail that the plugin sends.
    pub mail_templates: Vec<MailTemplate>,
    /// Of the plugin that sends the mails of all plugins.
    pub takes_mail: Option<MailCarrier>,
    /// What it does after someone went back to a backup.
    pub after_restore: Option<AfterRestore>,
    /// Newer records that it brings over then.
    pub carries_over: Option<CarryOver>,
    /// What stays erased then, such as "deleted form responses".
    pub stays_erased: Option<RestoreNote>,
    /// What is as it was at the time of the backup, and what to do about it.
    pub goes_back: Option<RestoreNote>,
    /// What stops working if someone brings a backup to a server with another signing key.
    pub needs_key: Option<RestoreNote>,
    /// Of the plugin that knows who has signed in on the site.
    pub knows_visitors: Option<VisitorBook>,
    /// Whether people can bring deleted things back with this plugin.
    pub restores_trash: bool,
    /// Whether administrators choose with it for how long personal data stays.
    pub chooses_periods: bool,
    /// Whether it serves the images that content refers to.
    pub serves_images: bool,
    /// Whether it cannot do without a plugin that serves images.
    pub needs_images: bool,
    /// Whether it is of no use without content collections.
    pub needs_content: bool,
    /// Whether it handles personal data of visitors.
    pub personal_data: bool,
    /// Whether it shows who did what with personal data.
    pub shows_activity: bool,
    /// Names of plugins that it cannot do without.
    pub needs: Vec<&'static str>,
    /// What to do before it works.
    pub set_up: Vec<SetUpStep>,
}

impl PluginMetadata {
    /// Create a new plugin metadata builder
    pub fn builder(name: &'static str, version: &'static str) -> PluginMetadataBuilder {
        PluginMetadataBuilder {
            name,
            version,
            author: None,
            title: None,
            title_ko: None,
            description: None,
            description_ko: None,
            always_in_menu: false,
            license: None,
            router: Router::new(),
            frontend: FrontendAssets::empty(),
            frontend_path: None,
            on_init: None,
            migrations: None,
            settings: None,
            content_collections: vec![],
            own_content: vec![],
            subscribers: vec![],
            public_api_routes: vec![],
            open_routes: vec![],
            requires_runtime_storage: false,
            request_body_limit: None,
            redirect_resolver: None,
            commands: vec![],
            jobs: vec![],
            session_lookup: None,
            widgets: vec![],
            shortcuts: vec![],
            trash_kinds: vec![],
            disposal_kinds: vec![],
            name_tables: vec![],
            accounts: vec![],
            mail_templates: vec![],
            takes_mail: None,
            after_restore: None,
            carries_over: None,
            stays_erased: None,
            goes_back: None,
            needs_key: None,
            knows_visitors: None,
            restores_trash: false,
            chooses_periods: false,
            serves_images: false,
            needs_images: false,
            needs_content: false,
            personal_data: false,
            shows_activity: false,
            needs: vec![],
            set_up: vec![],
        }
    }
}

/// Builder for PluginMetadata
pub struct PluginMetadataBuilder {
    name: &'static str,
    version: &'static str,
    author: Option<&'static str>,
    title: Option<&'static str>,
    title_ko: Option<&'static str>,
    description: Option<&'static str>,
    description_ko: Option<&'static str>,
    always_in_menu: bool,
    license: Option<&'static str>,
    router: Router,
    frontend: FrontendAssets,
    frontend_path: Option<&'static str>,
    on_init: Option<PluginInitFn>,
    migrations: Option<(&'static str, i64)>,
    settings: Option<SettingsRegistration>,
    content_collections: Vec<ContentCollectionRegistration>,
    own_content: Vec<OwnContent>,
    subscribers: Vec<SubscriberRegistration>,
    public_api_routes: Vec<&'static str>,
    open_routes: Vec<&'static str>,
    requires_runtime_storage: bool,
    request_body_limit: Option<usize>,
    redirect_resolver: Option<RedirectResolver>,
    commands: Vec<PluginCommand>,
    jobs: Vec<PluginJob>,
    session_lookup: Option<SessionLookup>,
    widgets: Vec<Widget>,
    shortcuts: Vec<ShortcutSource>,
    trash_kinds: Vec<TrashKind>,
    disposal_kinds: Vec<DisposalKind>,
    name_tables: Vec<NameTable>,
    accounts: Vec<AccountPlace>,
    mail_templates: Vec<MailTemplate>,
    takes_mail: Option<MailCarrier>,
    after_restore: Option<AfterRestore>,
    carries_over: Option<CarryOver>,
    stays_erased: Option<RestoreNote>,
    goes_back: Option<RestoreNote>,
    needs_key: Option<RestoreNote>,
    knows_visitors: Option<VisitorBook>,
    restores_trash: bool,
    chooses_periods: bool,
    serves_images: bool,
    needs_images: bool,
    needs_content: bool,
    personal_data: bool,
    shows_activity: bool,
    needs: Vec<&'static str>,
    set_up: Vec<SetUpStep>,
}

impl PluginMetadataBuilder {
    /// Set plugin author
    pub fn author(mut self, author: &'static str) -> Self {
        self.author = Some(author);
        self
    }

    /// Set plugin description
    pub fn description(mut self, desc: &'static str) -> Self {
        self.description = Some(desc);
        self
    }

    /// Set the name that people read, in English and in Korean
    pub fn title(mut self, title: &'static str) -> Self {
        self.title = Some(title);
        self
    }

    pub fn title_ko(mut self, title: &'static str) -> Self {
        self.title_ko = Some(title);
        self
    }

    pub fn description_ko(mut self, desc: &'static str) -> Self {
        self.description_ko = Some(desc);
        self
    }

    /// Keep the plugin in the menu, whatever an administrator prefers
    pub fn always_in_menu(mut self) -> Self {
        self.always_in_menu = true;
        self
    }

    /// Set plugin license
    pub fn license(mut self, license: &'static str) -> Self {
        self.license = Some(license);
        self
    }

    /// Set plugin router
    pub fn router(mut self, router: Router) -> Self {
        self.router = router;
        self
    }

    /// Set frontend assets
    pub fn frontend(mut self, frontend: FrontendAssets) -> Self {
        self.frontend = frontend;
        self
    }

    /// Set frontend path for prebuild (usually concat!(env!("CARGO_MANIFEST_DIR"), "/../app"))
    pub fn frontend_path(mut self, path: &'static str) -> Self {
        self.frontend_path = Some(path);
        self
    }

    /// Set initialization callback (called with database connection when available)
    ///
    /// # Example
    ///
    /// ```rust,ignore
    /// PluginMetadata::builder("my-plugin", "1.0.0")
    ///     .on_init(|db| Box::pin(async move {
    ///         // Run migrations, seed data, etc.
    ///         Ok(())
    ///     }))
    ///     .build()
    /// ```
    pub fn on_init<F, Fut>(mut self, f: F) -> Self
    where
        F: Fn(DatabaseConnection) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<()>> + Send + 'static,
    {
        self.on_init = Some(Box::new(move |db| Box::pin(f(db))));
        self
    }

    /// Tell the table that lists the plugin's migrations, and the latest of them. The server
    /// does not start with a database that has later ones.
    pub fn migrations(mut self, table: &'static str, latest: i64) -> Self {
        self.migrations = Some((table, latest));
        self
    }

    /// Register the plugin's typed settings contract.
    pub fn settings(mut self, settings: SettingsRegistration) -> Self {
        self.settings = Some(settings);
        self
    }

    /// Register one compile-time typed content collection.
    pub fn content_collection(mut self, collection: ContentCollection) -> Self {
        self.router = self.router.merge(collection.router);
        self.content_collections.push(collection.registration);
        self
    }

    /// Register content without generating an API and screens for it.
    pub fn own_content(mut self, content: OwnContent) -> Self {
        self.own_content.push(content);
        self
    }

    /// Add an Inline or Deferred event subscriber.
    pub fn subscriber(mut self, subscriber: SubscriberRegistration) -> Self {
        self.subscribers.push(subscriber);
        self
    }

    /// Declare one fully resolved, exact public API path.
    pub fn public_api_route(mut self, route: &'static str) -> Self {
        self.public_api_routes.push(route);
        self
    }

    /// Declare one that answers without authentication, but is not for the site.
    pub fn open_route(mut self, route: &'static str) -> Self {
        self.open_routes.push(route);
        self
    }

    /// Require the host application to configure writable runtime storage.
    pub fn requires_runtime_storage(mut self) -> Self {
        self.requires_runtime_storage = true;
        self
    }

    /// Raise Axum's request-body ceiling for this plugin.
    ///
    /// Handlers must still enforce their own tighter semantic limits.
    pub fn request_body_limit(mut self, bytes: usize) -> Self {
        self.request_body_limit = Some(bytes);
        self
    }

    /// Register a lookup that can permanently redirect an incoming page path.
    ///
    /// The application runs these lookups before authentication and its static
    /// fallback. A plugin registering one therefore requires a database at
    /// runtime, just like a plugin with an initialization callback.
    pub fn redirect_resolver<F, Fut>(mut self, f: F) -> Self
    where
        F: Fn(DatabaseConnection, String) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<Option<RedirectTarget>>> + Send + 'static,
    {
        self.redirect_resolver = Some(Box::new(move |db, path| Box::pin(f(db, path))));
        self
    }

    /// Add a task an operator can run on the server.
    pub fn command(mut self, command: PluginCommand) -> Self {
        self.commands.push(command);
        self
    }

    /// Add work that goes on while the server runs.
    pub fn job(mut self, job: PluginJob) -> Self {
        self.jobs.push(job);
        self
    }

    /// Check every access token against the session it was issued for.
    ///
    /// Only the plugin that issues the tokens can answer, so an application
    /// accepts one lookup.
    pub fn session_lookup<F, Fut>(mut self, f: F) -> Self
    where
        F: Fn(DatabaseConnection, ClientIp, CurrentUser) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = anyhow::Result<SessionState>> + Send + 'static,
    {
        self.session_lookup = Some(Box::new(move |db, address, user| {
            Box::pin(f(db, address, user))
        }));
        self
    }

    /// Offer a widget for the dashboard.
    pub fn widget(mut self, widget: Widget) -> Self {
        self.widgets.push(widget);
        self
    }

    /// Offer links for the shortcuts of the dashboard.
    pub fn shortcut(mut self, source: ShortcutSource) -> Self {
        self.shortcuts.push(source);
        self
    }

    /// Bring something back from the trash that the plugin deletes into it.
    pub fn trash_kind(mut self, kind: TrashKind) -> Self {
        self.trash_kinds.push(kind);
        self
    }

    /// Let administrators see when personal data goes, and choose how long it stays.
    pub fn disposal_kind(mut self, kind: DisposalKind) -> Self {
        self.disposal_kinds.push(kind);
        self
    }

    /// Let the names in a table follow the default language of the site.
    pub fn name_table(mut self, table: NameTable) -> Self {
        self.name_tables.push(table);
        self
    }

    /// Forget the username there once nobody may know anymore whose it was.
    pub fn account(mut self, place: AccountPlace) -> Self {
        self.accounts.push(place);
        self
    }

    /// Send a kind of mail. Administrators can change what it says.
    pub fn mail_template(mut self, template: MailTemplate) -> Self {
        self.mail_templates.push(template);
        self
    }

    /// Send the mails of all plugins. An application has one plugin for that.
    pub fn takes_mail(mut self, carrier: MailCarrier) -> Self {
        self.takes_mail = Some(carrier);
        self
    }

    /// Put the data of the plugin right after someone went back to a backup.
    pub fn after_restore(mut self, run: AfterRestore) -> Self {
        self.after_restore = Some(run);
        self
    }

    /// Bring newer records over from what was there before
    pub fn carries_over(mut self, what: CarryOver) -> Self {
        self.carries_over = Some(what);
        self
    }

    /// What stays erased then, as part of a sentence
    pub fn stays_erased(mut self, what: RestoreNote) -> Self {
        self.stays_erased = Some(what);
        self
    }

    /// What is as it was then, and what to do about it
    pub fn goes_back(mut self, note: RestoreNote) -> Self {
        self.goes_back = Some(note);
        self
    }

    /// What stops working on a server with another signing key
    pub fn needs_key(mut self, note: RestoreNote) -> Self {
        self.needs_key = Some(note);
        self
    }

    /// Tell other plugins who has signed in on the site. An application has one plugin for
    /// that.
    pub fn knows_visitors(mut self, book: VisitorBook) -> Self {
        self.knows_visitors = Some(book);
        self
    }

    /// Let administrators choose for how long personal data of every plugin stays.
    pub fn chooses_periods(mut self) -> Self {
        self.chooses_periods = true;
        self
    }

    /// Keep what people delete, because this plugin brings it back.
    pub fn restores_trash(mut self) -> Self {
        self.restores_trash = true;
        self
    }

    /// Serve what content refers to with `media:`. Without such a plugin the public
    /// gets content without its images.
    pub fn serves_images(mut self) -> Self {
        self.serves_images = true;
        self
    }

    /// Only work in applications with a plugin that serves images.
    pub fn needs_images(mut self) -> Self {
        self.needs_images = true;
        self
    }

    /// Stay out of the menu of applications without content collections.
    pub fn needs_content(mut self) -> Self {
        self.needs_content = true;
        self
    }

    /// Only work in applications that also have the plugin with this name.
    pub fn needs(mut self, plugin: &'static str) -> Self {
        self.needs.push(plugin);
        self
    }

    /// Tell what to do before the plugin works. The steps come in the order of the calls.
    pub fn set_up(mut self, step: SetUpStep) -> Self {
        self.set_up.push(step);
        self
    }

    /// Only work in applications that also show who used the personal data.
    pub fn personal_data(mut self) -> Self {
        self.personal_data = true;
        self
    }

    /// Show who did what, as plugins with personal data need it.
    pub fn shows_activity(mut self) -> Self {
        self.shows_activity = true;
        self
    }

    /// Build the plugin metadata
    pub fn build(self) -> PluginMetadata {
        PluginMetadata {
            name: self.name,
            version: self.version,
            author: self.author,
            title: self.title,
            title_ko: self.title_ko,
            description: self.description,
            description_ko: self.description_ko,
            always_in_menu: self.always_in_menu,
            license: self.license,
            router: self.router,
            frontend: self.frontend,
            frontend_path: self.frontend_path,
            on_init: self.on_init,
            migrations: self.migrations,
            settings: self.settings,
            content_collections: self.content_collections,
            own_content: self.own_content,
            subscribers: self.subscribers,
            public_api_routes: self.public_api_routes,
            open_routes: self.open_routes,
            requires_runtime_storage: self.requires_runtime_storage,
            request_body_limit: self.request_body_limit,
            redirect_resolver: self.redirect_resolver,
            commands: self.commands,
            jobs: self.jobs,
            session_lookup: self.session_lookup,
            widgets: self.widgets,
            shortcuts: self.shortcuts,
            trash_kinds: self.trash_kinds,
            disposal_kinds: self.disposal_kinds,
            name_tables: self.name_tables,
            accounts: self.accounts,
            mail_templates: self.mail_templates,
            takes_mail: self.takes_mail,
            after_restore: self.after_restore,
            carries_over: self.carries_over,
            stays_erased: self.stays_erased,
            goes_back: self.goes_back,
            needs_key: self.needs_key,
            knows_visitors: self.knows_visitors,
            restores_trash: self.restores_trash,
            chooses_periods: self.chooses_periods,
            serves_images: self.serves_images,
            needs_images: self.needs_images,
            needs_content: self.needs_content,
            personal_data: self.personal_data,
            shows_activity: self.shows_activity,
            needs: self.needs,
            set_up: self.set_up,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builder_retains_classified_subscribers() {
        let metadata = PluginMetadata::builder("example", "1.0.0")
            .subscriber(SubscriberRegistration::deferred(
                "observer",
                ["memo.created"],
                |_event, _db| async { Ok(()) },
            ))
            .build();

        assert_eq!(metadata.subscribers.len(), 1);
        assert_eq!(
            metadata.subscribers[0].mode(),
            yeollin_core::SubscriberMode::Deferred
        );
    }

    #[test]
    fn builder_retains_a_redirect_resolver() {
        let metadata = PluginMetadata::builder("redirects", "1.0.0")
            .redirect_resolver(|_db, _path| async { Ok(None) })
            .build();

        assert!(metadata.redirect_resolver.is_some());
    }
}
