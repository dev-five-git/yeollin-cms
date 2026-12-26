//! Guards the generated OpenAPI document.
//!
//! Vespera reads handler return types syntactically. A change that hides the
//! success type behind a type alias still compiles, still serves correct JSON,
//! and still passes every other test — it only degrades the published schema to
//! `{"type":"object"}`, which then produces wrong types in generated clients.
//! Nothing else in the suite notices, so these assertions do.

use std::path::PathBuf;

use serde_json::Value;

fn spec() -> Value {
    // Vespera resolves the `openapi` path against the crate that declares it.
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("openapi.json");

    let raw = std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "could not read the generated spec at {}: {error}",
            path.display()
        )
    });

    serde_json::from_str(&raw).expect("generated spec must be valid JSON")
}

fn collect_refs(node: &Value, found: &mut Vec<String>) {
    match node {
        Value::Object(map) => {
            for (key, value) in map {
                if key == "$ref" {
                    if let Some(reference) = value.as_str() {
                        found.push(reference.to_string());
                    }
                } else {
                    collect_refs(value, found);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| collect_refs(item, found)),
        _ => {}
    }
}

#[test]
fn documented_responses_reference_named_schemas() {
    let spec = spec();

    // Each of these handlers returns a named type. A bare object here means the
    // return type stopped being resolvable, not that the endpoint changed.
    for (path, method) in [
        ("/api/example-memo-plugin", "get"),
        ("/api/example-memo-plugin/{id}", "get"),
        ("/api/auth/login", "post"),
        ("/api/auth/me", "get"),
        ("/api/forms", "get"),
        ("/api/forms/public", "get"),
        ("/api/faq", "get"),
        ("/api/faq/public", "get"),
        ("/api/backup", "get"),
        ("/api/banners", "get"),
        ("/api/policies", "get"),
        ("/api/policies/public", "get"),
        ("/api/popups", "get"),
        ("/api/boards", "get"),
        ("/api/boards/posts", "get"),
        ("/api/redirects", "get"),
    ] {
        let schema = &spec["paths"][path][method]["responses"]["200"]["content"]
            ["application/json"]["schema"];

        assert!(
            schema.get("$ref").is_some(),
            "{method} {path} lost its schema reference and is documented as {schema}. \
             A `#[vespera::route]` handler must spell out `Result<Json<T>, PluginError>`; \
             a type alias such as `PluginResult<Json<T>>` is not resolved."
        );
    }
}

#[test]
fn every_reference_resolves_to_a_component() {
    let spec = spec();

    let mut refs = Vec::new();
    collect_refs(&spec["paths"], &mut refs);
    assert!(!refs.is_empty(), "spec should reference some components");

    for reference in refs {
        let name = reference
            .strip_prefix("#/components/schemas/")
            .unwrap_or_else(|| panic!("unexpected reference form: {reference}"));

        assert!(
            spec["components"]["schemas"].get(name).is_some(),
            "{reference} points at a component that is not in the document"
        );
    }
}

#[test]
fn every_plugin_route_lives_under_its_declared_namespace() {
    let spec = spec();

    let paths: Vec<&str> = spec["paths"]
        .as_object()
        .expect("paths must be an object")
        .keys()
        .map(String::as_str)
        .collect();

    // A plugin's public URL comes from its `name` (or `api_base`), never from
    // where its handler files happen to sit. Moving a handler must not move
    // the endpoint, so the full set is pinned here.
    let mut actual: Vec<&str> = paths.clone();
    actual.sort_unstable();

    assert_eq!(
        actual,
        vec![
            "/api/audit-log",
            "/api/audit-log/expiring",
            "/api/audit-log/export",
            "/api/auth/login",
            "/api/auth/logout",
            "/api/auth/me",
            "/api/auth/names/{username}",
            "/api/auth/otp",
            "/api/auth/otp/disable",
            "/api/auth/otp/start",
            "/api/auth/password",
            "/api/auth/refresh",
            "/api/auth/security",
            "/api/auth/setup",
            "/api/auth/setup/verify",
            "/api/auth/users",
            "/api/auth/users/{id}",
            "/api/auth/users/{id}/otp",
            "/api/auth/users/{id}/password",
            "/api/backup",
            "/api/backup/downloads/files/{link}",
            "/api/backup/downloads/{id}",
            "/api/backup/restores/{id}",
            "/api/backup/restores/{id}/check",
            "/api/backup/settings",
            "/api/backup/{id}",
            "/api/backup/{id}/room",
            "/api/banners",
            "/api/banners/positions",
            "/api/banners/positions/{id}",
            "/api/banners/positions/{id}/move",
            "/api/banners/public",
            "/api/banners/{id}",
            "/api/banners/{id}/move",
            "/api/banners/{id}/show",
            "/api/banners/{id}/stop",
            "/api/banners/{id}/translations/{locale}",
            "/api/boards",
            "/api/boards/attachments",
            "/api/boards/attachments/{id}",
            "/api/boards/posts",
            "/api/boards/posts/{id}",
            "/api/boards/posts/{id}/changes",
            "/api/boards/posts/{id}/publish",
            "/api/boards/posts/{id}/review",
            "/api/boards/posts/{id}/translations/{locale}",
            "/api/boards/posts/{id}/unpublish",
            "/api/boards/public",
            "/api/boards/public/file",
            "/api/boards/public/post",
            "/api/boards/public/posts",
            "/api/boards/reviews",
            "/api/boards/reviews/approve",
            "/api/boards/reviews/reject",
            "/api/boards/{id}",
            "/api/boards/{id}/position",
            "/api/dashboard",
            "/api/dashboard/arrangement",
            "/api/dashboard/widgets/{id}",
            "/api/disposal/erase",
            "/api/disposal/history",
            "/api/disposal/outlook",
            "/api/disposal/periods",
            "/api/disposal/upcoming",
            "/api/example-memo-plugin",
            "/api/example-memo-plugin/{id}",
            "/api/example-plugin/items",
            "/api/example-plugin/items/{id}",
            "/api/faq",
            "/api/faq/categories",
            "/api/faq/categories/{id}",
            "/api/faq/categories/{id}/move",
            "/api/faq/public",
            "/api/faq/{id}",
            "/api/faq/{id}/move",
            "/api/faq/{id}/translations/{locale}",
            "/api/forms",
            "/api/forms/files/{id}",
            "/api/forms/public",
            "/api/forms/submissions",
            "/api/forms/submissions/export",
            "/api/forms/submissions/{id}",
            "/api/forms/submit",
            "/api/forms/submit-files",
            "/api/forms/{id}",
            "/api/forms/{id}/outlook",
            "/api/inquiries/answers",
            "/api/inquiries/answers/draft",
            "/api/inquiries/answers/{id}",
            "/api/inquiries/answers/{id}/send",
            "/api/inquiries/consents",
            "/api/inquiries/export",
            "/api/inquiries/files/{id}",
            "/api/inquiries/notes",
            "/api/inquiries/notes/{id}",
            "/api/inquiries/public",
            "/api/inquiries/public/mine",
            "/api/inquiries/public/submit",
            "/api/inquiries/public/submit-files",
            "/api/inquiries/search",
            "/api/inquiries/{id}",
            "/api/inquiries/{id}/assignee",
            "/api/inquiries/{id}/state",
            "/api/mail",
            "/api/mail/messages/search",
            "/api/mail/messages/{id}/send",
            "/api/mail/settings",
            "/api/mail/test",
            "/api/mail/{id}",
            "/api/mail/{id}/translations/{locale}",
            "/api/media",
            "/api/media/file",
            "/api/media/rules",
            "/api/media/{id}",
            "/api/media/{id}/uses",
            "/api/members/accounts/export",
            "/api/members/accounts/search",
            "/api/members/accounts/{id}",
            "/api/members/accounts/{id}/leave",
            "/api/members/documents",
            "/api/members/documents/versions/{id}",
            "/api/members/documents/{id}",
            "/api/members/imports",
            "/api/members/imports/{id}",
            "/api/members/imports/{id}/check",
            "/api/members/imports/{id}/register",
            "/api/members/kinds",
            "/api/members/kinds/members",
            "/api/members/notes",
            "/api/members/notes/{id}",
            "/api/members/oauth/{service}",
            "/api/members/public",
            "/api/members/public/consents",
            "/api/members/public/email",
            "/api/members/public/forgot",
            "/api/members/public/join",
            "/api/members/public/leave",
            "/api/members/public/me",
            "/api/members/public/password",
            "/api/members/public/reset",
            "/api/members/public/sign-in",
            "/api/members/public/sign-out",
            "/api/members/public/social/disconnect",
            "/api/members/public/social/finish",
            "/api/members/public/social/start",
            "/api/members/restrictions",
            "/api/members/restrictions/lift",
            "/api/members/services",
            "/api/members/services/{service}",
            "/api/policies",
            "/api/policies/public",
            "/api/policies/public/policy",
            "/api/policies/versions",
            "/api/policies/versions/{id}",
            "/api/policies/versions/{id}/translations/{locale}",
            "/api/policies/{id}",
            "/api/popups",
            "/api/popups/public",
            "/api/popups/{id}",
            "/api/popups/{id}/move",
            "/api/popups/{id}/show",
            "/api/popups/{id}/stop",
            "/api/popups/{id}/translations/{locale}",
            "/api/redirects",
            "/api/redirects/{id}",
            "/api/search",
            "/api/site/languages",
            "/api/site/languages/progress",
            "/api/site/logo",
            "/api/site/logos",
            "/api/site/logos/{background}",
            "/api/site/public",
            "/api/trash",
            "/api/trash/losses",
            "/api/trash/purge",
            "/api/trash/restore",
            "/api/webhooks",
            "/api/webhooks/deliveries",
            "/api/webhooks/deliveries/{id}/retry",
            "/api/webhooks/{id}",
        ]
    );

    for path in paths {
        assert!(
            path.starts_with("/api/"),
            "{path} is a backend route and must live under /api"
        );
        assert!(
            !path.contains('_'),
            "{path} should use hyphens; underscores are not the URL convention"
        );
    }
}

#[test]
fn schema_names_are_unique_across_plugins() {
    let spec = spec();

    let schemas = spec["components"]["schemas"]
        .as_object()
        .expect("components.schemas must be an object");

    // Two plugins each defining their own `ErrorResponse` used to collapse into a
    // single component, silently publishing one plugin's shape for both.
    assert!(
        !schemas.contains_key("ErrorResponse"),
        "plugins must share the framework error body instead of each declaring `ErrorResponse`"
    );
}
