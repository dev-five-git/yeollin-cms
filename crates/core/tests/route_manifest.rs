use std::fs;
use std::path::Path;

use rstest::rstest;
use tempfile::TempDir;
use yeollin_core::{
    build_menu, compile_route_manifest, MenuGroup, RouteAccess, RouteSource,
    ROUTE_MANIFEST_SCHEMA_VERSION,
};

fn page(root: &Path, relative: &str) {
    let dir = root.join(relative);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("page.tsx"), "export default function Page() {}").unwrap();
}

fn meta(root: &Path, relative: &str, json: &str) {
    let dir = root.join(relative);
    fs::create_dir_all(&dir).unwrap();
    fs::write(dir.join("route.meta.json"), json).unwrap();
}

/// App tree with a route group, a public page, a guest page, a nested page and a
/// dynamic segment; plus a plugin tree with an ordered menu entry.
fn fixture() -> (TempDir, Vec<RouteSource>) {
    let tmp = TempDir::new().unwrap();
    let app = tmp.path().join("app");
    let plugin = tmp.path().join("plugin-app");

    page(&app, "(dashboard)");
    meta(&app, "(dashboard)", r#"{"label":"Dashboard","order":0}"#);

    page(&app, "(public)/test");
    meta(&app, "(public)/test", r#"{"access":"public","menu":false}"#);

    page(&app, "(guest)/signin");
    meta(&app, "(guest)/signin", r#"{"access":"guest","menu":false}"#);

    page(&app, "(dashboard)/settings");
    page(&app, "(dashboard)/settings/plugins");
    page(&app, "(dashboard)/reports/[id]");

    page(&plugin, "(memo)");
    meta(&plugin, "(memo)", r#"{"label":"Memo","icon":"note","order":10}"#);
    page(&plugin, "(memo)/archive");

    let sources = vec![
        RouteSource::app(&app),
        RouteSource::plugin("memo-plugin", &plugin),
    ];
    (tmp, sources)
}

/// Such as the branding of the site, which has no page at `/site`.
#[test]
fn pages_get_a_menu_without_a_page_above_them() {
    let tmp = TempDir::new().unwrap();
    page(tmp.path(), "branding");
    page(tmp.path(), "settings");
    meta(tmp.path(), "settings", r#"{"menu":false}"#);
    let routes = compile_route_manifest(&[RouteSource::plugin("site", tmp.path())])
        .unwrap()
        .routes;
    let menu = build_menu(&routes, "site").unwrap();
    let paths: Vec<_> = menu.items.iter().map(|item| item.path.as_str()).collect();
    assert_eq!(paths, ["/site/branding"]);
}

/// Only right below the `app/` of a plugin, so an address can still end in `home`.
#[test]
fn a_plugin_can_bring_the_first_page() {
    let tmp = TempDir::new().unwrap();
    page(tmp.path(), "home");
    page(tmp.path(), "(memo)/home");
    let paths = |source| {
        let routes = compile_route_manifest(&[source]).unwrap().routes;
        routes.into_iter().map(|route| route.path).collect::<Vec<_>>()
    };
    assert_eq!(paths(RouteSource::plugin("memo", tmp.path())), ["/", "/memo/home"]);

    let own = TempDir::new().unwrap();
    page(own.path(), "home");
    assert_eq!(paths(RouteSource::app(own.path())), ["/home"]);
}

#[test]
fn route_manifest_fixture_is_deterministic() {
    let (_tmp, sources) = fixture();

    let manifest = compile_route_manifest(&sources).expect("fixture must compile");

    assert_eq!(manifest.schema_version, ROUTE_MANIFEST_SCHEMA_VERSION);

    let rendered: Vec<String> = manifest
        .routes
        .iter()
        .map(|route| {
            format!(
                "{} plugin={:?} label={} order={} access={:?} menu={}",
                route.path, route.plugin, route.label, route.order, route.access, route.menu
            )
        })
        .collect();

    // Sorted by (order, plugin, path): application routes precede plugin routes
    // at equal order, so menu placement never depends on directory scan order.
    assert_eq!(
        rendered,
        vec![
            "/ plugin=None label=Dashboard order=0 access=Authenticated menu=true",
            "/memo-plugin plugin=Some(\"memo-plugin\") label=Memo order=10 access=Authenticated menu=true",
            "/reports/[id] plugin=None label=[id] order=50 access=Authenticated menu=false",
            "/settings plugin=None label=settings order=50 access=Authenticated menu=true",
            "/settings/plugins plugin=None label=plugins order=50 access=Authenticated menu=true",
            "/signin plugin=None label=signin order=50 access=Guest menu=false",
            "/test plugin=None label=test order=50 access=Public menu=false",
            "/memo-plugin/archive plugin=Some(\"memo-plugin\") label=archive order=50 access=Authenticated menu=true",
        ]
    );

    // Recompiling the same tree must not reorder anything.
    let again = compile_route_manifest(&sources).expect("fixture must compile");
    assert_eq!(manifest, again);
}

#[test]
fn route_groups_never_grant_access() {
    let (_tmp, sources) = fixture();
    let manifest = compile_route_manifest(&sources).unwrap();

    // `(public)`/`(guest)` directory names are organisational. Only the sidecars
    // placed inside them may widen access.
    assert_eq!(manifest.paths_with_access(RouteAccess::Public), vec!["/test"]);
    assert_eq!(
        manifest.paths_with_access(RouteAccess::Guest),
        vec!["/signin"]
    );

    let authenticated = manifest.paths_with_access(RouteAccess::Authenticated);
    for expected in ["/", "/settings", "/settings/plugins", "/memo-plugin"] {
        assert!(
            authenticated.contains(&expected.to_string()),
            "{expected} must default to authenticated"
        );
    }
}

#[test]
fn undeclared_routes_default_to_authenticated() {
    let tmp = TempDir::new().unwrap();
    let app = tmp.path().join("app");
    page(&app, "(public)/looks-public");

    let manifest = compile_route_manifest(&[RouteSource::app(&app)]).unwrap();

    assert_eq!(manifest.routes.len(), 1);
    assert_eq!(manifest.routes[0].path, "/looks-public");
    assert_eq!(manifest.routes[0].access, RouteAccess::Authenticated);
}

#[test]
fn unknown_metadata_fields_fail_the_build() {
    let tmp = TempDir::new().unwrap();
    let app = tmp.path().join("app");
    page(&app, "(main)/typo");
    meta(&app, "(main)/typo", r#"{"acess":"public"}"#);

    let diagnostics = compile_route_manifest(&[RouteSource::app(&app)])
        .expect_err("a misspelled key must not silently default");

    assert_eq!(diagnostics.len(), 1);
    assert!(
        diagnostics[0].message.contains("not valid route metadata"),
        "unexpected diagnostic: {}",
        diagnostics[0]
    );
}

#[test]
fn invalid_access_values_fail_the_build() {
    let tmp = TempDir::new().unwrap();
    let app = tmp.path().join("app");
    page(&app, "(main)/bad");
    meta(&app, "(main)/bad", r#"{"access":"everyone"}"#);

    let diagnostics = compile_route_manifest(&[RouteSource::app(&app)]).expect_err("must reject");
    assert_eq!(diagnostics.len(), 1);
}

#[test]
fn malformed_metadata_fails_the_build() {
    let tmp = TempDir::new().unwrap();
    let app = tmp.path().join("app");
    page(&app, "(main)/broken");
    meta(&app, "(main)/broken", "{ not json");

    let diagnostics = compile_route_manifest(&[RouteSource::app(&app)]).expect_err("must reject");
    assert_eq!(diagnostics.len(), 1);
}

#[test]
fn colliding_routes_fail_the_build() {
    let tmp = TempDir::new().unwrap();
    let first = tmp.path().join("first");
    let second = tmp.path().join("second");
    page(&first, "(a)/reports");
    page(&second, "(b)/reports");

    let diagnostics =
        compile_route_manifest(&[RouteSource::app(&first), RouteSource::app(&second)])
            .expect_err("duplicate paths must not silently overwrite");

    assert_eq!(diagnostics.len(), 1);
    assert!(
        diagnostics[0].message.contains("already defined"),
        "unexpected diagnostic: {}",
        diagnostics[0]
    );
}

/// The build went well, and the page never opened.
#[rstest]
#[case::the_state_of_the_server("health", "(health)", "/health")]
#[case::the_apis("api", "reports", "/api/reports")]
#[case::files_without_a_sign_in("static", "settings", "/static/settings")]
#[case::a_page_of_the_admin("setup", "(setup)", "/setup")]
fn plugins_cannot_have_an_address_that_is_taken(
    #[case] plugin: &str,
    #[case] dir: &str,
    #[case] path: &str,
) {
    let tmp = TempDir::new().unwrap();
    page(tmp.path(), dir);
    let diagnostics =
        compile_route_manifest(&[RouteSource::plugin(plugin, tmp.path())]).unwrap_err();
    let said = diagnostics[0].to_string();
    assert!(said.contains(&format!("`{path}` is already used by")), "{said}");
}

#[rstest]
#[case("health", "history", "/health/history")]
#[case("healthy", "(healthy)", "/healthy")]
#[case("apis", "(apis)", "/apis")]
fn addresses_next_to_those_stay_free(#[case] plugin: &str, #[case] dir: &str, #[case] path: &str) {
    let tmp = TempDir::new().unwrap();
    page(tmp.path(), dir);
    let manifest = compile_route_manifest(&[RouteSource::plugin(plugin, tmp.path())]).unwrap();
    assert_eq!(manifest.routes[0].path, path);
}

#[test]
fn dynamic_routes_cannot_be_forced_into_the_menu() {
    let tmp = TempDir::new().unwrap();
    let app = tmp.path().join("app");
    page(&app, "(main)/posts/[slug]");
    meta(&app, "(main)/posts/[slug]", r#"{"menu":true}"#);

    let diagnostics = compile_route_manifest(&[RouteSource::app(&app)]).expect_err("must reject");
    assert_eq!(diagnostics.len(), 1);
    assert!(
        diagnostics[0].message.contains("dynamic segment"),
        "unexpected diagnostic: {}",
        diagnostics[0]
    );
}

#[test]
fn every_broken_sidecar_is_reported_at_once() {
    let tmp = TempDir::new().unwrap();
    let app = tmp.path().join("app");
    page(&app, "(main)/one");
    meta(&app, "(main)/one", r#"{"acess":"public"}"#);
    page(&app, "(main)/two");
    meta(&app, "(main)/two", "{ not json");

    let diagnostics = compile_route_manifest(&[RouteSource::app(&app)]).expect_err("must reject");
    assert_eq!(diagnostics.len(), 2, "both sidecars must be reported");
}

#[test]
fn directories_without_a_page_are_not_routes() {
    let tmp = TempDir::new().unwrap();
    let app = tmp.path().join("app");
    fs::create_dir_all(app.join("(main)/components")).unwrap();
    fs::write(app.join("(main)/components/Button.tsx"), "export {}").unwrap();
    page(&app, "(main)/real");

    let manifest = compile_route_manifest(&[RouteSource::app(&app)]).unwrap();

    let paths: Vec<&str> = manifest.routes.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(paths, vec!["/real"]);
}

#[test]
fn private_and_hidden_directories_are_skipped() {
    let tmp = TempDir::new().unwrap();
    let app = tmp.path().join("app");
    page(&app, "(main)/_internal");
    page(&app, "(main)/.cache");
    page(&app, "(main)/visible");

    let manifest = compile_route_manifest(&[RouteSource::app(&app)]).unwrap();

    let paths: Vec<&str> = manifest.routes.iter().map(|r| r.path.as_str()).collect();
    assert_eq!(paths, vec!["/visible"]);
}

#[test]
fn menu_section_and_korean_label_reach_the_menu() {
    let tmp = TempDir::new().unwrap();
    page(tmp.path(), "(forms)");
    meta(
        tmp.path(),
        "(forms)",
        r#"{"label":"Forms","labelKo":"폼","group":"engagement"}"#,
    );

    let manifest = compile_route_manifest(&[RouteSource::plugin("forms", tmp.path())]).unwrap();
    let menu = build_menu(&manifest.routes, "forms").expect("forms has a menu entry");

    assert_eq!(menu.items[0].label, "Forms");
    assert_eq!(menu.items[0].label_ko.as_deref(), Some("폼"));
    assert_eq!(menu.items[0].group, Some(MenuGroup::Engagement));
}

#[test]
fn unknown_menu_sections_fail_the_build() {
    let tmp = TempDir::new().unwrap();
    page(tmp.path(), "(forms)");
    meta(tmp.path(), "(forms)", r#"{"group":"engagment"}"#);

    let diagnostics = compile_route_manifest(&[RouteSource::plugin("forms", tmp.path())])
        .expect_err("a misspelled section must not fall back silently");
    assert!(diagnostics[0].message.contains("engagment"));
}

#[test]
fn pages_for_administrators_are_marked_in_the_menu() {
    let tmp = TempDir::new().unwrap();
    page(tmp.path(), "(mail)");
    meta(tmp.path(), "(mail)", r#"{"group":"engagement","adminOnly":true}"#);
    page(tmp.path(), "open");

    let manifest = compile_route_manifest(&[RouteSource::plugin("mail", tmp.path())]).unwrap();
    let menu = build_menu(&manifest.routes, "mail").expect("administrators see it");
    let [mail] = &menu.items[..] else { panic!("one entry") };
    assert!(mail.admin_only);
    assert!(!mail.children[0].admin_only, "each entry tells what its file says");
}

/// Nobody would be refused there, although the file says so.
#[rstest]
#[case::not_in_the_menu(r#"{"adminOnly":true,"menu":false}"#)]
#[case::for_everyone(r#"{"adminOnly":true,"access":"public"}"#)]
#[case::before_signing_in(r#"{"adminOnly":true,"access":"guest"}"#)]
fn pages_for_administrators_need_a_menu_entry(#[case] json: &str) {
    let tmp = TempDir::new().unwrap();
    page(tmp.path(), "(mail)");
    meta(tmp.path(), "(mail)", json);

    let diagnostics = compile_route_manifest(&[RouteSource::plugin("mail", tmp.path())])
        .expect_err("must reject");
    assert_eq!(diagnostics.len(), 1);
    assert!(diagnostics[0].message.contains("adminOnly"), "{}", diagnostics[0]);
}

#[test]
fn a_hidden_root_gives_its_place_to_its_children() {
    let tmp = TempDir::new().unwrap();
    page(tmp.path(), "(hub)");
    meta(tmp.path(), "(hub)", r#"{"menu":false}"#);
    page(tmp.path(), "(hub)/pages");

    let manifest = compile_route_manifest(&[RouteSource::plugin("hub", tmp.path())]).unwrap();
    let menu = build_menu(&manifest.routes, "hub").expect("the child stays in the menu");
    let paths: Vec<&str> = menu.items.iter().map(|item| item.path.as_str()).collect();
    assert_eq!(paths, ["/hub/pages"]);

    // A plugin whose every page is hidden adds nothing at all.
    fs::remove_dir_all(tmp.path().join("(hub)/pages")).unwrap();
    let manifest = compile_route_manifest(&[RouteSource::plugin("hub", tmp.path())]).unwrap();
    assert!(build_menu(&manifest.routes, "hub").is_none());
}
