//! What the guides tell about the plugins has to be what the application says of itself.

use std::{path::Path, process::Command};

use yeollin::{ExportEnvelope, MenuItem, PluginInfo, EXPORT_ENV_VAR};

const GUIDE: &str = "../../docs/ko/plugins.md";
const SCREENS: &str = "../../docs/ko/ui-patterns.md";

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

/// Every piece of code in the guide to the screens is from a file, which its first line names.
/// Take over the lines of that file if this fails.
#[test]
fn the_guide_to_the_screens_shows_what_the_code_does() {
    let guide = std::fs::read_to_string(SCREENS).expect("the guide is there");
    let blocks = guide.split("\n```").skip(1).step_by(2).filter_map(|part| part.split_once('\n'));
    let mut wrong = vec![];
    let mut checked = 0;
    for (_, code) in blocks.filter(|(language, _)| language.starts_with("ts")) {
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
    assert!(wrong.is_empty(), "{SCREENS} shows what is not there:\n{}", wrong.join("\n"));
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
