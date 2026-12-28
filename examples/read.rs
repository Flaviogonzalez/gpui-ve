//! Reads the components of a catalog from its code. The descriptions go to the output, and what
//! was left out, to the error output.
//!
//! With a description written by hand, it shows where the two differ instead.
//!
//! `cargo run --example read -- ../gpui-catalog > read.json`
//! `cargo run --example read -- ../gpui-catalog catalogs/gpui-catalog.json`
//!
//! To read also the types of a crate, add its name and root: `gpui=../gpui/src/gpui.rs`.

use std::{collections::BTreeSet, env, error::Error, fs, path::Path};

use gpui_ve::{Catalog, Component};
use serde_json::{Value, json};

fn main() -> Result<(), Box<dyn Error>> {
    let (crates, arguments): (Vec<_>, Vec<_>) = env::args()
        .skip(1)
        .partition(|argument| argument.contains('='));
    let crates: Vec<_> = crates
        .iter()
        .filter_map(|argument| argument.split_once('='))
        .map(|(name, root)| (name.to_owned(), root.into()))
        .collect();
    let mut arguments = arguments.into_iter();
    let root = arguments
        .next()
        .ok_or("the folder of a catalog is missing")?;
    let (components, skipped) = gpui_ve::read(Path::new(&root), "components", &crates)?;

    if let Some(path) = arguments.next() {
        let written = Catalog::from_json(&fs::read_to_string(path)?)?;
        for expected in &written.components {
            match components.iter().find(|c| c.name == expected.name) {
                Some(read) => {
                    println!("{}", expected.name);
                    compare("", &comparable(read), &comparable(expected));
                }
                None => println!("{}\n  it was not read", expected.name),
            }
        }
        return Ok(());
    }

    let catalog = Catalog {
        name: "gpui-catalog".into(),
        version: "read".into(),
        imports: vec!["gpui::{prelude::*, *}".into()],
        theme: Default::default(),
        components,
    };
    println!("{}", serde_json::to_string_pretty(&catalog)?);
    for skipped in &skipped {
        eprintln!("{skipped}");
    }
    let problems = catalog.check();
    for problem in &problems {
        eprintln!("PROBLEM {problem}");
    }
    eprintln!(
        "{} components, {} skipped",
        catalog.components.len(),
        skipped.len()
    );
    Ok(())
}

/// Properties by name, because their order means nothing, and without what the reader doesn't
/// look for: the body and the description.
fn comparable(component: &Component) -> Value {
    let properties: serde_json::Map<_, _> = component
        .properties
        .iter()
        .map(|property| (property.name.clone(), json!(property)))
        .collect();
    let code = component.code.as_ref();
    let imports: BTreeSet<_> = code
        .iter()
        .flat_map(|code| &code.imports)
        .flat_map(|import| paths(import))
        .collect();
    json!({
        "properties": properties,
        "create": code.map(|code| &code.create),
        "write": code.map(|code| &code.write),
        "commands": code.map(|code| &code.commands),
        "imports": imports,
    })
}

/// `a::{B, C}` is `a::B` and `a::C`. The descriptions only have one level of braces.
fn paths(import: &str) -> Vec<String> {
    match import.split_once('{') {
        Some((path, group)) => group
            .trim_end_matches('}')
            .split(',')
            .map(|name| format!("{path}{}", name.trim()))
            .collect(),
        None => vec![import.to_owned()],
    }
}

fn compare(path: &str, read: &Value, written: &Value) {
    match (read, written) {
        (Value::Object(read), Value::Object(written)) => {
            let keys: BTreeSet<_> = read.keys().chain(written.keys()).collect();
            for key in keys {
                let path = format!("{path}/{key}");
                match (read.get(key), written.get(key)) {
                    (Some(read), Some(written)) => compare(&path, read, written),
                    (Some(read), None) => println!("  only read     {path}: {read}"),
                    (None, Some(written)) => println!("  only written  {path}: {written}"),
                    (None, None) => {}
                }
            }
        }
        _ if read != written => println!("  different     {path}: {read}, and by hand {written}"),
        _ => {}
    }
}
