//! What the guides tell about the plugins has to be what the application says of itself.

use std::{collections::BTreeSet, path::Path, process::Command};

use rstest::rstest;
use serde_json::Value;
use yeollin::{ExportEnvelope, MenuItem, PluginInfo, EXPORT_ENV_VAR};

const GUIDE: &str = "../../docs/ko/plugins.md";
const API: &str = "../../docs/ko/api.md";
const SCREENS: &str = "../../docs/ko/ui-patterns.md";
const PLUGINS: &str = "../../docs/ko/plugin-authoring.md";
const MANUAL: &str = "../../docs/ko/admin-guide.md";
const MACROS: &str = "../../crates/plugin-macros/src/lib.rs";

fn exported() -> ExportEnvelope {
    let output = Command::new(env!("CARGO_BIN_EXE_example-app"))
        .env(EXPORT_ENV_VAR, "1")
        .output()
        .expect("the application runs");
    serde_json::from_slice(&output.stdout).expect("only the metadata is on stdout")
}

/// Its part of the guide, up to the next plugin.
fn part<'a>(guide: &'a str, plugin: &PluginInfo) -> Option<&'a str> {
    let title = plugin.title_ko.as_ref().or(plugin.title.as_ref()).unwrap_or(&plugin.name);
    let (_, rest) = guide.split_once(&format!("\n## {title} (`{}`)\n", plugin.name))?;
    Some(rest.split("\n## ").next().unwrap_or(rest))
}

fn paths(items: &[MenuItem]) -> Vec<String> {
    items.iter().flat_map(|item| [vec![item.path.clone()], paths(&item.children)].concat()).collect()
}

/// Lines of a file, however far they are indented.
fn lines(text: &str) -> Vec<&str> {
    text.lines().map(str::trim).filter(|line| !line.is_empty()).collect()
}

/// Run `yeollin plugin catalog --lang ko` and take over what has changed if this fails.
#[test]
fn the_guide_tells_what_the_plugins_do() {
    let guide = std::fs::read_to_string(GUIDE).expect("the guide is there");
    let envelope = exported();
    let mut missing = vec![];
    // The examples are not for the applications of others.
    for plugin in envelope.plugins.iter().filter(|plugin| !plugin.name.starts_with("example-")) {
        let Some(part) = part(&guide, plugin) else {
            missing.push(format!("{}: no part of its own", plugin.name));
            continue;
        };
        let menus = envelope.menus.iter().filter(|menu| menu.plugin == plugin.name);
        let facts = menus
            .flat_map(|menu| paths(&menu.items))
            .chain(plugin.public_api_routes.iter().cloned())
            .chain(plugin.needs.iter().cloned())
            .map(|name| format!("`{name}`"))
            .chain(plugin.description_ko.iter().cloned())
            .chain(plugin.set_up.iter().map(|step| step.text_ko.clone()));
        missing.extend(
            facts.filter(|fact| !part.contains(fact.as_str())).map(|fact| format!("{}: {fact}", plugin.name)),
        );
    }
    assert!(missing.is_empty(), "{GUIDE} lacks:\n{}", missing.join("\n"));
}

/// Every piece of code in these guides is from a file, which its first line names. Take over the
/// lines of that file if this fails.
#[rstest]
#[case::screens(SCREENS)]
#[case::plugins(PLUGINS)]
fn a_guide_shows_what_the_code_does(#[case] path: &str) {
    let guide = std::fs::read_to_string(path).expect("the guide is there");
    let mut wrong = vec![];
    let mut checked = 0;
    let is_code = |language: &str| ["ts", "tsx", "rust", "jsonc"].contains(&language);
    for (_, code) in blocks(&guide).into_iter().filter(|(language, _)| is_code(language)) {
        let (name, code) = code.split_once('\n').expect("the first line names the file");
        let name = name.trim_start_matches("// ");
        let file = std::fs::read_to_string(Path::new("../..").join(name)).unwrap_or_default();
        let (file, code) = (lines(&file), lines(code));
        let mut from = 0;
        for part in code.split(|line| *line == "// …") {
            let place = file[from..].windows(part.len()).position(|own| own == part);
            match place {
                Some(place) => from += place + part.len(),
                None => wrong.push(format!("{name}: {}", part.join("\n    "))),
            }
        }
        checked += 1;
    }
    assert!(checked > 15, "only {checked} pieces");
    assert!(wrong.is_empty(), "{path} shows what is not there:\n{}", wrong.join("\n"));
}

/// Whoever writes a plugin finds everything that `yeollin_plugin!` takes in the guide.
#[test]
fn the_guide_to_plugins_has_every_field() {
    let guide = std::fs::read_to_string(PLUGINS).expect("the guide is there");
    let macros = std::fs::read_to_string(MACROS).expect("the macros are there");
    let (_, input) = macros.split_once("impl Parse for PluginDef").expect("it reads the fields");
    let (input, _) = input.split_once("unknown field").expect("it refuses others");
    let fields: Vec<_> = input
        .lines()
        .filter_map(|line| line.trim().strip_prefix('"')?.strip_suffix("\" => {"))
        .collect();
    assert!(fields.len() > 40, "only {fields:?}");
    let missing: Vec<_> =
        fields.into_iter().filter(|field| !guide.contains(&format!("`{field}`"))).collect();
    assert!(missing.is_empty(), "{PLUGINS} lacks {missing:?}");
}

#[rstest]
#[case::plugins(GUIDE)]
#[case::manual(MANUAL)]
fn every_screen_in_the_guide_is_there(#[case] path: &str) {
    let guide = std::fs::read_to_string(path).expect("the guide is there");
    let folder = Path::new(path).parent().expect("it is in a folder");
    let names = guide.split("](images/").skip(1).filter_map(|rest| rest.split(')').next());
    let names: Vec<_> = names.collect();
    assert!(!names.is_empty());
    for name in names {
        assert!(folder.join("images").join(name).is_file(), "{name}");
    }
}

/// Parts of the manual in order, each with the mark around it, as `plugin: faq`. What everyone
/// gets has none.
fn marked_parts(manual: &str) -> Vec<(&str, String)> {
    let mut parts = vec![];
    let mut mark = "";
    let mut text = String::new();
    for line in manual.lines() {
        let Some(next) = line.strip_prefix("<!-- ").and_then(|rest| rest.strip_suffix(" -->")) else {
            text.push_str(line);
            text.push('\n');
            continue;
        };
        parts.push((mark, std::mem::take(&mut text)));
        mark = match next.strip_prefix('/') {
            Some(closed) => {
                assert_eq!(closed, mark, "this closes what is not open");
                ""
            }
            None => {
                assert_eq!(mark, "", "{next} begins before this ends");
                next
            }
        };
    }
    assert_eq!(mark, "", "this does not end");
    parts.push((mark, text));
    parts
}

/// A site without a plugin gets the manual without its chapters, and customers get it without
/// the other guides.
#[test]
fn the_manual_can_leave_out_every_plugin() {
    let manual = std::fs::read_to_string(MANUAL).expect("the manual is there");
    let parts = marked_parts(&manual);
    let envelope = exported();
    let plugins = envelope.plugins.iter().filter(|plugin| !plugin.name.starts_with("example-"));
    let plugins: BTreeSet<_> = plugins.map(|plugin| plugin.name.as_str()).collect();
    let marked: BTreeSet<_> =
        parts.iter().filter_map(|(mark, _)| mark.strip_prefix("plugin: ")).collect();
    assert_eq!(marked, plugins);
    for (mark, text) in &parts {
        if mark.starts_with("plugin: ") {
            assert!(text.starts_with("## "), "{mark} has to hold whole chapters");
            assert!(!text.contains("\n# "), "{mark} takes a part of the manual with it");
        }
        assert!(*mark == "repository" || !text.contains(".md"), "`{mark}` leads to another guide");
    }
}

/// The code of the screens in a folder, without that of the demo.
fn screens(folder: &Path) -> String {
    let mut code = String::new();
    for entry in std::fs::read_dir(folder).expect("the folder is there") {
        let path = entry.expect("it can be read").path();
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        if path.is_dir() {
            code.push_str(&screens(&path));
        } else if !name.starts_with("demo") && (name.ends_with(".ts") || name.ends_with(".tsx")) {
            code.push_str(&std::fs::read_to_string(&path).expect("it is text"));
        }
    }
    code
}

/// Names in square brackets, but neither links nor boxes to tick.
fn buttons(text: &str) -> BTreeSet<&str> {
    let names = text.split('[').skip(1).filter_map(|rest| rest.split_once(']'));
    names.filter(|(name, rest)| *name != " " && !rest.starts_with('(')).map(|(name, _)| name).collect()
}

/// Someone who reads the manual looks for these words. Change them there too if this fails.
#[test]
fn the_buttons_of_the_manual_are_on_the_screens() {
    let manual = std::fs::read_to_string(MANUAL).expect("the manual is there");
    let shared = screens(Path::new("../../packages/app/src"));
    let parts = marked_parts(&manual);
    let of_plugin = |mark: &str| {
        let name = mark.strip_prefix("plugin: ")?;
        Some(screens(&Path::new("../../plugins").join(name).join("ui")))
    };
    let of_plugins: String = parts.iter().filter_map(|(mark, _)| of_plugin(mark)).collect();
    let mut missing = vec![];
    let mut checked = 0;
    for (mark, text) in &parts {
        // Outside of the chapters of a plugin, it can be a button of any of them.
        let own = of_plugin(mark).unwrap_or_else(|| of_plugins.clone());
        for name in buttons(text) {
            let quoted = format!("'{name}'");
            if !shared.contains(&quoted) && !own.contains(&quoted) {
                missing.push(format!("{mark}: [{name}]"));
            }
            checked += 1;
        }
    }
    assert!(checked > 40, "only {checked} buttons");
    assert!(missing.is_empty(), "no screen has:\n{}", missing.join("\n"));
}

/// The type behind a schema of the document, without `null`.
fn resolved<'a>(spec: &'a Value, schema: &'a Value) -> &'a Value {
    if let Some(name) = schema["$ref"].as_str() {
        let name = name.rsplit('/').next().unwrap_or(name);
        return resolved(spec, &spec["components"]["schemas"][name]);
    }
    let one_of = ["oneOf", "anyOf", "allOf"].iter().find_map(|key| schema[key].as_array());
    match one_of.and_then(|all| all.iter().find(|own| own["type"] != "null")) {
        Some(own) => resolved(spec, own),
        None => schema,
    }
}

/// Where an example differs from what the application says of itself. `is_whole` if nothing may
/// be left out, as in an answer.
fn differences(spec: &Value, schema: &Value, example: &Value, is_whole: bool, at: &str) -> Vec<String> {
    let schema = resolved(spec, schema);
    if let Some(items) = example.as_array() {
        let each = items.iter();
        return each.flat_map(|own| differences(spec, &schema["items"], own, is_whole, at)).collect();
    }
    let (Some(fields), Some(known)) = (example.as_object(), schema["properties"].as_object()) else {
        return vec![];
    };
    let unknown = fields.keys().filter(|name| !known.contains_key(*name));
    let mut found: Vec<_> = unknown.map(|name| format!("{at}.{name} does not exist")).collect();
    let required = schema["required"].as_array().into_iter().flatten().filter_map(Value::as_str);
    let needed: Vec<_> =
        if is_whole { known.keys().map(String::as_str).collect() } else { required.collect() };
    let lacking = needed.into_iter().filter(|name| !fields.contains_key(*name));
    found.extend(lacking.map(|name| format!("{at}.{name} is missing")));
    for (name, own) in fields {
        if let Some(schema) = known.get(name) {
            found.extend(differences(spec, schema, own, is_whole, &format!("{at}.{name}")));
        }
    }
    found
}

/// Blocks of code with their language, in order.
fn blocks(guide: &str) -> Vec<(&str, &str)> {
    let parts = guide.split("\n```").skip(1).step_by(2);
    parts.filter_map(|part| part.split_once('\n')).collect()
}

/// Sites are built from this guide, so what it shows has to be what they get.
#[test]
fn the_guide_to_the_api_shows_what_it_answers() {
    let guide = std::fs::read_to_string(API).expect("the guide is there");
    let envelope = exported();
    let own = envelope.plugins.iter().filter(|plugin| !plugin.name.starts_with("example-"));
    let mut wrong: Vec<_> = own
        .flat_map(|plugin| &plugin.public_api_routes)
        .filter(|route| !guide.contains(&format!(" {route}`")))
        .map(|route| format!("{route} is not in the list"))
        .collect();

    let spec = std::fs::read_to_string("openapi.json").expect("the build has written it");
    let spec: Value = serde_json::from_str(&spec).expect("it is valid");
    let mut operation = &Value::Null;
    let mut name = "";
    let mut checked = 0;
    for (language, text) in blocks(&guide) {
        if language == "http" {
            let (head, body) = text.split_once("\n\n").unwrap_or((text, ""));
            name = head.lines().next().unwrap_or(head);
            let (method, address) = name.split_once(' ').expect("a method and an address");
            let path = address.split('?').next().unwrap_or(address);
            operation = &spec["paths"][path][method.to_lowercase()];
            // Collections of content answer without a handler of their own, so nobody describes them.
            if operation.is_null() && path != "/api/content/pages/published" {
                wrong.push(format!("{name} does not exist"));
            }
            for asked in address.split('?').nth(1).into_iter().flat_map(|query| query.split('&')) {
                let asked = asked.split('=').next().unwrap_or(asked);
                let known = operation["parameters"].as_array().into_iter().flatten();
                if !operation.is_null() && !known.into_iter().any(|own| own["name"] == asked) {
                    wrong.push(format!("{name}: {asked} is not a parameter"));
                }
            }
            if !body.is_empty() {
                let sent = serde_json::from_str(body).unwrap_or_else(|error| panic!("{name}: {error}"));
                let schema = &operation["requestBody"]["content"]["application/json"]["schema"];
                wrong.extend(differences(&spec, schema, &sent, false, name));
                checked += 1;
            }
        } else if language == "json" {
            let shown: Value = serde_json::from_str(text).unwrap_or_else(|error| panic!("{name}: {error}"));
            let schema = &operation["responses"]["200"]["content"]["application/json"]["schema"];
            wrong.extend(differences(&spec, schema, &shown, true, name));
            checked += 1;
        }
    }
    assert!(checked > 30, "only {checked} examples");
    assert!(wrong.is_empty(), "{API}:\n{}", wrong.join("\n"));
}
