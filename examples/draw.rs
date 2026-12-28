//! Follows the code of the components of a catalog, and says what each one looks like.
//!
//! `cargo run --example draw -- ../gpui-catalog` says for each one how much could be known.
//! `cargo run --example draw -- ../gpui-catalog Button variant=Outline` writes its body.

use std::{collections::BTreeMap, env, error::Error, path::Path};

use gpui_ve::{Content, Node, Program, Runner};
use serde_json::Value;

fn main() {
    // What a component is made of goes deep.
    let thread = std::thread::Builder::new().stack_size(Runner::STACK);
    let thread = thread.spawn(|| draw().map_err(|error| error.to_string()));
    let done = thread.expect("there are threads").join();
    if let Err(error) = done.expect("it doesn't panic") {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

fn draw() -> Result<(), Box<dyn Error>> {
    let mut arguments = env::args().skip(1);
    let root = arguments
        .next()
        .ok_or("the folder of a catalog is missing")?;
    let program = Program::open(Path::new(&root), &["registry"])?;
    let (components, _) = program.describe("components");
    let program = program.plain();
    let runner = Runner::new(&program, "crate::registry::init");

    if let Some(name) = arguments.next() {
        let component = components.iter().find(|component| component.name == name);
        let component = component.ok_or("there is no component with that name")?;
        let given = arguments.filter_map(|argument| {
            let (name, value) = argument.split_once('=')?;
            let value = serde_json::from_str(value).unwrap_or(Value::from(value));
            Some((name.to_owned(), value))
        });
        let drawn = runner.draw(component, &given.collect::<BTreeMap<_, _>>());
        println!("{}", serde_json::to_string_pretty(&drawn.body)?);
        for note in drawn.notes {
            eprintln!("{note}");
        }
        return Ok(());
    }

    let mut drawn = 0;
    for component in &components {
        let what = runner.draw(component, &BTreeMap::new());
        drawn += usize::from(what.body.is_some());
        let nodes = what.body.as_ref().map_or(0, count);
        println!("{} ({nodes}): {}", component.name, what.notes.join("; "));
    }
    println!("{drawn} of {}", components.len());
    Ok(())
}

fn count(node: &Node) -> usize {
    let inside = node.slots.values().flatten().map(|content| match content {
        Content::Node(node) => count(node),
        _ => 1,
    });
    1 + inside.sum::<usize>()
}
