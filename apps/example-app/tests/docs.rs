//! What the guides tell about the plugins has to be what the application says of itself.

use std::{path::Path, process::Command};

use yeollin::{ExportEnvelope, MenuItem, PluginInfo, EXPORT_ENV_VAR};

const GUIDE: &str = "../../docs/ko/plugins.md";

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

#[test]
fn every_screen_in_the_guide_is_there() {
    let guide = std::fs::read_to_string(GUIDE).expect("the guide is there");
    let folder = Path::new(GUIDE).parent().expect("it is in a folder");
    let names = guide.split("](images/").skip(1).filter_map(|rest| rest.split(')').next());
    let names: Vec<_> = names.collect();
    assert!(!names.is_empty());
    for name in names {
        assert!(folder.join("images").join(name).is_file(), "{name}");
    }
}
