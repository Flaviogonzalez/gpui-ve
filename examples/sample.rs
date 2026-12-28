//! Writes a view that uses everything a catalog describes, to compile it against the real crates:
//! each component once with only what is required, and once per option of its longest choice with
//! every property.
//!
//! It is not the generator of the editor. It only proves that the descriptions are true.
//!
//! `cargo run --example sample -- catalogs/gpui-kit.json > sample.rs`

use std::{collections::BTreeSet, env, error::Error, fs};

use gpui_ve::{
    Catalog, Code, Color, Component, Content, Duration, Kind, Length, Property, Type, Unit, Write,
};
use serde::Deserialize;
use serde_json::{Map, Value, json};

/// The pieces of the view, which each element adds to.
#[derive(Default)]
struct View {
    fields: String,
    created: Vec<String>,
    create: String,
    subscribe: String,
    methods: String,
    render: String,
}

fn main() -> Result<(), Box<dyn Error>> {
    let path = env::args()
        .nth(1)
        .ok_or("the path of a catalog is missing")?;
    let catalog = Catalog::from_json(&fs::read_to_string(path)?)?;
    if let Some(problem) = catalog.check().first() {
        return Err(problem.to_string().into());
    }

    println!("// Written by `cargo run --example sample`.");
    for component in &catalog.components {
        let Some(code) = &component.code else {
            continue;
        };
        let mut view = View::default();
        element(&mut view, component, code, "required", None);
        for index in 0..longest_choice(component) {
            element(
                &mut view,
                component,
                code,
                &format!("all_{index}"),
                Some(index),
            );
        }
        let imports = catalog.imports.iter().chain(&code.imports);
        view.print(
            &component.name.to_lowercase(),
            &imports.map(String::as_str).collect(),
        );
    }
    Ok(())
}

impl View {
    /// Each component has its module, because two of them can use different types with one name.
    fn print(&self, name: &str, imports: &BTreeSet<&str>) {
        println!("pub mod {name} {{");
        for line in merge(imports) {
            println!("use {line};");
        }
        println!("pub struct Sample {{\n{}}}\n", self.fields);
        println!("impl Sample {{");
        println!("pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {{");
        println!(
            "{}{}Self {{ {} }}\n}}\n",
            self.create,
            self.subscribe,
            self.created.join(", ")
        );
        println!("{}}}\n", self.methods);
        println!("impl Render for Sample {{");
        println!(
            "fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {{"
        );
        println!("let mut root = div();\n{}root\n}}\n}}\n}}", self.render);
    }
}

/// `Size` or a trait can come from several components, and Rust doesn't take a name twice.
fn merge(imports: &BTreeSet<&str>) -> Vec<String> {
    let mut lines = BTreeSet::new();
    for import in imports {
        flatten("", import, &mut lines);
    }
    lines.into_iter().collect()
}

fn flatten(prefix: &str, import: &str, lines: &mut BTreeSet<String>) {
    let Some((path, group)) = import.split_once('{') else {
        lines.insert(format!("{prefix}{import}"));
        return;
    };
    let group = group.strip_suffix('}').expect("the group is not closed");
    let (mut depth, mut start) = (0, 0);
    for (index, c) in group.char_indices().chain([(group.len(), ',')]) {
        match c {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                flatten(
                    &format!("{prefix}{path}"),
                    group[start..index].trim(),
                    lines,
                );
                start = index + 1;
            }
            _ => {}
        }
    }
}

fn longest_choice(component: &Component) -> usize {
    let choices = component.properties.iter().filter_map(|p| match &p.kind {
        Kind::Value {
            ty: Type::Choice(options),
            ..
        } => Some(options.len()),
        Kind::Value {
            ty: Type::Length(units),
            ..
        } => Some(units.len()),
        _ => None,
    });
    choices.max().unwrap_or(1)
}

/// Adds an element. Without `option`, it only has what is required.
fn element(view: &mut View, component: &Component, code: &Code, id: &str, option: Option<usize>) {
    let mut create = code.create.clone();
    let mut chain = String::new();

    for property in &component.properties {
        let name = &property.name;
        let Some(write) = code.write.get(name) else {
            continue;
        };
        match (&property.kind, write) {
            (Kind::State, Write::Keep { ty, create: state }) => {
                let field = format!("{id}_{name}");
                let mut state = state.clone();
                let mut methods = String::new();
                for property in &component.properties {
                    let (
                        Kind::Value {
                            ty,
                            required,
                            default,
                        },
                        Some(write),
                    ) = (&property.kind, code.write.get(&property.name))
                    else {
                        continue;
                    };
                    if write.on() != Some(name.as_str()) {
                        continue;
                    }
                    let value = given(ty, *required, option, id);
                    let hole = format!("{{{}}}", property.name);
                    if state.contains(&hole) {
                        let text = argument(ty, write, value.as_ref().or(default.as_ref()));
                        state = state.replace(&hole, &text);
                    } else {
                        methods += &call(ty, write, value.as_ref());
                    }
                }
                state = state.replace("{chain}", &methods);
                view.fields += &format!("{field}: {ty},\n");
                view.create += &format!("let {field} = {state};\n");
                create = create.replace(&format!("{{{name}}}"), &format!("self.{field}"));
                view.created.push(field);
            }
            (
                Kind::Value {
                    ty,
                    required,
                    default,
                },
                write,
            ) if write.on().is_none() => {
                let value = given(ty, *required, option, id);
                let hole = format!("{{{name}}}");
                if create.contains(&hole) {
                    let text = argument(ty, write, value.as_ref().or(default.as_ref()));
                    create = create.replace(&hole, &text);
                } else {
                    chain += &call(ty, write, value.as_ref());
                }
            }
            (Kind::Event { arguments }, write) if option.is_some() => {
                let method = format!("{id}_{name}");
                let names: Vec<_> = arguments.iter().map(|a| a.name.as_str()).collect();
                let typed: String = arguments
                    .iter()
                    .map(|a| format!("_{}: {}, ", a.name, a.ty))
                    .collect();
                view.methods += &format!(
                    "fn {method}(&mut self, {typed}_window: &mut Window, _cx: &mut Context<Self>) {{}}\n"
                );
                let passed: String = names.iter().map(|name| format!("{name}, ")).collect();
                match write {
                    // `cx.listener` only takes one argument, by reference.
                    Write::Method { code, .. } if matches!(&arguments[..], [a] if a.ty.starts_with('&')) =>
                    {
                        let handler = format!("cx.listener(Self::{method})");
                        chain += &code.replace("{handler}", &handler);
                    }
                    Write::Method { code, .. } => {
                        let handler = format!(
                            "{{ let view = cx.weak_entity(); move |{passed}window, cx| {{ \
                             view.update(cx, |this, cx| this.{method}({passed}window, cx)).ok(); }} }}"
                        );
                        chain += &code.replace("{handler}", &handler);
                    }
                    Write::Subscribe { on, event, pattern } => {
                        view.subscribe += &format!(
                            "cx.subscribe_in(&{id}_{on}, window, |this, _, event: &{event}, window, cx| {{\n\
                             #[allow(irrefutable_let_patterns)]\n\
                             if let {pattern} = event {{ this.{method}({passed}window, cx); }}\n}}).detach();\n"
                        );
                    }
                    _ => unreachable!("`check` allows no other way"),
                }
            }
            (Kind::Slot { .. }, Write::Argument { code, .. }) => {
                let text = code.replace("{element}", "div().child(\"One\")");
                create = create.replace(&format!("{{{name}}}"), &text);
            }
            (Kind::Slot { many }, write) if option.is_some() => {
                let texts = if *many { &["One", "Two"][..] } else { &["One"] };
                let each = |code: &str| -> String {
                    texts
                        .iter()
                        .map(|text| code.replace("{element}", &format!("div().child({text:?})")))
                        .collect()
                };
                chain += &match write {
                    Write::Child { code } => each(code),
                    Write::Builder { code, child } => code.replace("{children}", &each(child)),
                    _ => unreachable!("`check` allows no other way"),
                };
            }
            (Kind::Style, _) | (Kind::Event { .. } | Kind::Slot { .. }, _) => {}
            _ => {}
        }
    }

    let has_style = component
        .properties
        .iter()
        .any(|p| matches!(p.kind, Kind::Style));
    if has_style && option.is_some() {
        chain += ".mt_2().opacity(0.9)";
    }
    view.render += &format!("root = root.child({create}{chain});\n");

    if option.is_some() {
        for (command, statement) in &code.commands {
            let mut statement = statement.clone();
            for property in component
                .properties
                .iter()
                .filter(|p| matches!(p.kind, Kind::State))
            {
                let field = format!("self.{id}_{}", property.name);
                statement = statement.replace(&format!("{{{}}}", property.name), &field);
            }
            view.methods += &format!(
                "fn {id}_{command}(&mut self, window: &mut Window, cx: &mut Context<Self>) {{ {statement} }}\n"
            );
        }
    }
}

/// The value of the sample, when it has one.
fn given(ty: &Type, required: bool, option: Option<usize>, id: &str) -> Option<Value> {
    (required || option.is_some()).then(|| sample(ty, option.unwrap_or(0), id))
}

fn sample(ty: &Type, option: usize, id: &str) -> Value {
    match ty {
        Type::Id => json!(id),
        Type::Text => json!("Some \"text\""),
        Type::Bool => json!(true),
        Type::Integer => json!(1),
        Type::Number => json!(1.5),
        Type::Length(units) => json!(match units[option % units.len()] {
            Unit::Px => Length::Px(12.0),
            Unit::Rem => Length::Rem(1.5),
            Unit::Relative => Length::Relative(0.5),
            Unit::Auto => Length::Auto,
        }),
        Type::Duration => json!(Duration::Ms(300)),
        Type::Choice(options) => json!(options[option % options.len()]),
        Type::Color => json!("#3366ff80"),
        Type::List(item) => {
            let mut outer = sample_item(item, option, id);
            let inner = sample_item(item, option, id);
            for property in item {
                if let Kind::Value {
                    ty: Type::Nested, ..
                } = property.kind
                {
                    outer.insert(property.name.clone(), json!([inner, inner]));
                }
            }
            json!([outer, inner])
        }
        Type::Nested => unreachable!("the list adds it"),
    }
}

/// Everything an item can have, except more items like it.
fn sample_item(item: &[Property], option: usize, id: &str) -> Map<String, Value> {
    let given = item.iter().filter_map(|property| {
        let value = match &property.kind {
            Kind::Value {
                ty: Type::Nested, ..
            } => return None,
            Kind::Value { ty, .. } => sample(ty, option, id),
            Kind::Slot { many: false } => json!(Content::Text("One".into())),
            _ => json!([Content::Text("One".into()), Content::Text("Two".into())]),
        };
        Some((property.name.clone(), value))
    });
    given.collect()
}

fn argument(ty: &Type, write: &Write, value: Option<&Value>) -> String {
    match (write, value) {
        (Write::Argument { code, .. }, Some(value)) => code.replace("{value}", &literal(ty, value)),
        (Write::Argument { absent, .. }, None) => absent.clone().unwrap_or_default(),
        _ => call(ty, write, value),
    }
}

fn call(ty: &Type, write: &Write, value: Option<&Value>) -> String {
    let Some(value) = value else {
        return String::new();
    };
    match (write, ty) {
        (Write::Method { code, .. }, _) => code.replace("{value}", &literal(ty, value)),
        (Write::Options { code, .. }, _) => code[value.as_str().expect("a choice is text")].clone(),
        (Write::Flag { code, .. }, _) if value == &json!(true) => code.clone(),
        (Write::Items { code, item, .. }, Type::List(properties)) => {
            items(code, properties, item, value)
        }
        _ => String::new(),
    }
}

fn items(code: &str, properties: &[Property], item: &Code, value: &Value) -> String {
    let values = value.as_array().expect("a list is an array");
    let items = values
        .iter()
        .map(|value| write_item(properties, item, value));
    if code.contains("{item}") {
        items.map(|item| code.replace("{item}", &item)).collect()
    } else {
        code.replace("{items}", &items.collect::<Vec<_>>().join(", "))
    }
}

/// An item, with the values it has.
fn write_item(properties: &[Property], item: &Code, given: &Value) -> String {
    let mut create = item.create.clone();
    let mut chain = String::new();
    for property in properties {
        let write = &item.write[&property.name];
        let value = given.get(&property.name);
        let hole = format!("{{{}}}", property.name);
        let text = match (&property.kind, write) {
            (Kind::Value { .. }, Write::Nested { code }) => {
                value.map_or(String::new(), |value| items(code, properties, item, value))
            }
            (Kind::Value { ty, default, .. }, write) if create.contains(&hole) => {
                argument(ty, write, value.or(default.as_ref()))
            }
            (Kind::Value { ty, .. }, write) => call(ty, write, value),
            (_, Write::Argument { code, .. } | Write::Child { code }) => {
                let contents = match value {
                    Some(Value::Array(contents)) => contents.iter().collect(),
                    value => value.into_iter().collect::<Vec<_>>(),
                };
                let element = |content: &&Value| {
                    code.replace("{element}", &format!("div().child({})", content["text"]))
                };
                contents.iter().map(element).collect()
            }
            (_, Write::Builder { code, child }) => {
                let child = child.replace("{element}", "div().child(\"One\")");
                code.replace("{children}", &child)
            }
            _ => unreachable!("`check` allows no other way"),
        };
        if create.contains(&hole) {
            create = create.replace(&hole, &text);
        } else {
            chain += &text;
        }
    }
    create + &chain
}

/// Rust writes numbers and booleans like JSON.
fn literal(ty: &Type, value: &Value) -> String {
    let checked = "`check` looks at the types";
    match (ty, value) {
        (Type::Length(_), value) => Length::deserialize(value).expect(checked).code(),
        (Type::Duration, value) => Duration::deserialize(value).expect(checked).code(),
        (Type::Color, value) => {
            let color = value.as_str().and_then(Color::parse);
            color.expect(checked).code()
        }
        (_, Value::String(text)) => format!("{text:?}"),
        (_, value) => value.to_string(),
    }
}
