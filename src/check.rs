//! What a description has to meet, besides its shape: that every name in it leads somewhere.

use std::fmt;

use serde::Deserialize;
use serde_json::Value;

use crate::{
    Catalog, Code, Color, Component, Condition, Content, Input, Kind, Node, Property, StyleValue,
    Type, Write,
    code::placeholders,
    layout::{Cell, Grid, Layout, Place, is_layout_method, is_place_method},
    measure::{Length, units_of},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub component: String,
    pub message: String,
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.component, self.message)
    }
}

impl Catalog {
    /// Everything wrong with the descriptions. Empty when there is nothing.
    pub fn check(&self) -> Vec<Problem> {
        let known = Known {
            catalog: self,
            is_partial: false,
        };
        known.check(self.components.len())
    }

    /// The same when the components can also use others, which are not part of this catalog. One
    /// that is in neither is not a problem, because where it comes from may not be known yet.
    pub fn check_with(&self, others: &[Component]) -> Vec<Problem> {
        let mut all = self.clone();
        let others = others
            .iter()
            .filter(|it| self.component(&it.name).is_none());
        all.components.extend(others.cloned());
        let known = Known {
            catalog: &all,
            is_partial: true,
        };
        known.check(self.components.len())
    }
}

/// The components that can be used.
struct Known<'a> {
    catalog: &'a Catalog,
    /// There can be others.
    is_partial: bool,
}

impl std::ops::Deref for Known<'_> {
    type Target = Catalog;

    fn deref(&self) -> &Catalog {
        self.catalog
    }
}

impl Known<'_> {
    /// Checks the first ones.
    fn check(&self, count: usize) -> Vec<Problem> {
        let mut problems = Vec::new();
        for (index, component) in self.components[..count].iter().enumerate() {
            let mut report = |message: String| {
                problems.push(Problem {
                    component: component.name.clone(),
                    message,
                })
            };
            if self.components[..index]
                .iter()
                .any(|c| c.name == component.name)
            {
                report("there is another component with this name".into());
            }
            if component.name == "div" {
                report("`div` is the one of GPUI".into());
            }
            if self.is_made_of(&component.name, &component.name) {
                report("it is made of itself, so it has no end".into());
            }
            check_contract(component, false, &mut report);
            if component
                .screen
                .is_some_and(|s| s.width == 0 || s.height == 0)
            {
                report("a screen can't be empty".into());
            }
            if let Some(code) = &component.code {
                check_code(component, code, &mut report);
            }
            if let Some(body) = &component.body {
                check_node(self, component, body, None, &mut report);
                check_states(component, body, false, false, &mut report);
            }
            if component.code.is_none() && component.body.is_none() {
                report("it has neither code nor body, so it can't be used".into());
            }
        }
        problems
    }
}

/// An item of a list is checked as a component, with `is_item`.
fn check_contract(component: &Component, is_item: bool, report: &mut dyn FnMut(String)) {
    for (index, property) in component.properties.iter().enumerate() {
        let name = &property.name;
        if component.properties[..index]
            .iter()
            .any(|p| &p.name == name)
        {
            report(format!("`{name}` is there twice"));
        }
        match &property.kind {
            Kind::Value {
                ty: Type::Nested, ..
            } if !is_item => {
                report(format!("`{name}` is nested, and it is not in an item"));
            }
            Kind::Value {
                ty: Type::List(item),
                ..
            } => {
                let item = as_component(item);
                check_contract(&item, true, &mut |message| {
                    report(format!("in the items of `{name}`: {message}"));
                });
            }
            Kind::Value { .. } | Kind::Slot { .. } => {}
            kind if is_item => report(format!(
                "`{name}` is a {}, and an item only has values and slots",
                kind.name()
            )),
            _ => {}
        }
        if let Kind::Value {
            ty,
            required,
            default: Some(default),
        } = &property.kind
        {
            if *required {
                report(format!(
                    "`{name}` is required, so its default is never used"
                ));
            }
            if !ty.accepts(default) {
                report(format!("the default of `{name}` is not of its type"));
            }
        }
    }
}

fn as_component(item: &[Property]) -> Component {
    Component {
        name: String::new(),
        description: String::new(),
        properties: item.to_vec(),
        screen: None,
        at: None,
        states: None,
        commands: Vec::new(),
        code: None,
        body: None,
    }
}

fn check_code(component: &Component, code: &Code, report: &mut dyn FnMut(String)) {
    for property in &component.properties {
        let name = &property.name;
        match (&property.kind, code.write.get(name)) {
            (Kind::Style, None) => {}
            (Kind::Style, Some(_)) => report(format!("`{name}` is a style, which is not written")),
            (_, None) => report(format!("nothing says how to write `{name}`")),
            (kind, Some(write)) => check_write(component, code, name, kind, write, report),
        }
    }
    for name in code.write.keys() {
        if component.property(name).is_none() {
            report(format!("it writes `{name}`, which is not a property"));
        }
    }

    // Every hole of the component is filled by an argument or a state.
    for name in placeholders(&code.create) {
        match code.write.get(name) {
            Some(
                Write::Argument { on: None, .. }
                | Write::Options { on: None, .. }
                | Write::Items { on: None, .. }
                | Write::Nested { .. }
                | Write::Keep { .. },
            ) => {}
            _ => report(format!("nothing fills `{{{name}}}` in `create`")),
        }
    }
    for command in &component.commands {
        if !code.commands.contains_key(command) {
            report(format!("nothing says how to write the command `{command}`"));
        }
    }
    for (command, template) in &code.commands {
        if !component.commands.contains(command) {
            report(format!("it writes `{command}`, which is not a command"));
        }
        for name in placeholders(template) {
            if !is_state(component, name) {
                report(format!(
                    "the command `{command}` uses `{name}`, which is not a state"
                ));
            }
        }
    }
}

fn check_write(
    component: &Component,
    code: &Code,
    name: &str,
    kind: &Kind,
    write: &Write,
    report: &mut dyn FnMut(String),
) {
    if let Some(on) = write.on()
        && !is_state(component, on)
    {
        report(format!(
            "`{name}` is written on `{on}`, which is not a state"
        ));
        return;
    }

    let mut holes = |template: &str, expected: &[&str]| {
        for hole in expected {
            if !placeholders(template).any(|name| name == *hole) {
                report(format!("the code of `{name}` doesn't use `{{{hole}}}`"));
            }
        }
        for hole in placeholders(template) {
            if !expected.contains(&hole) {
                report(format!(
                    "nothing fills `{{{hole}}}` in the code of `{name}`"
                ));
            }
        }
    };

    match (kind, write) {
        (
            Kind::Value {
                ty: Type::List(properties),
                ..
            },
            Write::Items {
                code: list, item, ..
            },
        ) => {
            holes(list, items_hole(list));
            check_code(&as_component(properties), item, &mut |message| {
                report(format!("in the items of `{name}`: {message}"));
            });
        }
        (
            Kind::Value {
                ty: Type::Nested, ..
            },
            Write::Nested { code },
        ) => {
            holes(code, items_hole(code));
        }
        (
            Kind::Value {
                ty: Type::List(_) | Type::Nested,
                ..
            },
            _,
        ) => {
            report(format!("`{name}` is a list, which is not written that way"));
        }
        (Kind::Value { .. }, Write::Method { code, .. }) => holes(code, &["value"]),
        (
            Kind::Value {
                required, default, ..
            },
            Write::Argument {
                on,
                code: argument,
                absent,
            },
        ) => {
            holes(argument, &["value"]);
            let create = match on.as_ref().and_then(|on| code.write.get(on)) {
                Some(Write::Keep { create, .. }) => create,
                _ => &code.create,
            };
            if !placeholders(create).any(|hole| hole == name) {
                report(format!(
                    "`{name}` is an argument, but `create` has no place for it"
                ));
            }
            if !required && default.is_none() && absent.is_none() {
                report(format!(
                    "`{name}` is an argument, but nothing goes there without a value"
                ));
            }
        }
        (
            Kind::Value {
                ty: Type::Choice(options),
                required,
                default,
            },
            Write::Options {
                code: options_code, ..
            },
        ) => {
            let create = match write.on().and_then(|on| code.write.get(on)) {
                Some(Write::Keep { create, .. }) => create,
                _ => &code.create,
            };
            if !required && default.is_none() && placeholders(create).any(|hole| hole == name) {
                report(format!(
                    "`{name}` is an argument, but nothing goes there without a value"
                ));
            }
            for option in options {
                if !options_code.contains_key(option) {
                    report(format!("nothing says how to write `{option}` in `{name}`"));
                }
            }
            for option in options_code.keys() {
                if !options.contains(option) {
                    report(format!(
                        "`{name}` writes `{option}`, which is not an option"
                    ));
                }
            }
        }
        (Kind::Value { ty: Type::Bool, .. }, Write::Flag { code, .. }) => holes(code, &[]),
        (Kind::Event { .. }, Write::Method { on: None, code }) => holes(code, &["handler"]),
        (Kind::Event { .. }, Write::Subscribe { .. }) => {}
        (
            Kind::Slot { many: false },
            Write::Argument {
                on: None,
                code: argument,
                ..
            },
        ) => {
            holes(argument, &["element"]);
            if !placeholders(&code.create).any(|hole| hole == name) {
                report(format!(
                    "`{name}` is an argument, but `create` has no place for it"
                ));
            }
        }
        (Kind::Slot { .. }, Write::Child { code }) => holes(code, &["element"]),
        (Kind::Slot { .. }, Write::Builder { code, child }) => {
            holes(code, &["children"]);
            holes(child, &["element"]);
        }
        (Kind::State, Write::Keep { create, .. }) => {
            for hole in placeholders(create).filter(|hole| *hole != "chain") {
                let fills = matches!(
                    code.write.get(hole),
                    Some(Write::Argument { on: Some(on), .. } | Write::Options { on: Some(on), .. } | Write::Items { on: Some(on), .. })
                        if on == name
                );
                if !fills {
                    report(format!("nothing fills `{{{hole}}}` when creating `{name}`"));
                }
            }
            let has_methods = code.write.iter().any(|(property, write)| {
                let is_call = match write {
                    Write::Method { .. } | Write::Flag { .. } => true,
                    Write::Options { .. } | Write::Items { .. } => {
                        !placeholders(create).any(|hole| hole == property)
                    }
                    _ => false,
                };
                is_call && write.on() == Some(name)
            });
            if has_methods && !placeholders(create).any(|hole| hole == "chain") {
                report(format!(
                    "`{name}` takes methods, but has no `{{chain}}` for them"
                ));
            }
        }
        (kind, _) => report(format!(
            "`{name}` is a {}, which is not written that way",
            kind.name()
        )),
    }
}

/// A list is written item by item, or whole.
fn items_hole(code: &str) -> &'static [&'static str] {
    if placeholders(code).any(|hole| hole == "item") {
        &["item"]
    } else {
        &["items"]
    }
}

fn is_state(component: &Component, name: &str) -> bool {
    component
        .property(name)
        .is_some_and(|property| matches!(property.kind, Kind::State))
}

/// `container` is the layout of the `div` it is in.
fn check_node(
    catalog: &Known,
    owner: &Component,
    node: &Node,
    container: Option<&Layout>,
    report: &mut dyn FnMut(String),
) {
    let element = &node.element;
    let used = match catalog.component(element) {
        None if element != "div" && catalog.is_partial => return,
        None if element != "div" => {
            report(format!(
                "the body uses `{element}`, which is not in the catalog"
            ));
            return;
        }
        used => used,
    };

    let rules = node.style.iter().flat_map(|rule| &rule.conditions);
    for condition in node.conditions.iter().chain(rules) {
        let mut condition = condition;
        while let Condition::Not(other) = condition {
            condition = other;
            if matches!(condition, Condition::State(_)) {
                report("something is of all the states but one, and it can only be of one".into());
            }
        }
        match condition {
            Condition::Is(name, value) => match owner.property(name).map(|p| &p.kind) {
                Some(Kind::Value { ty, .. }) if ty.accepts(value) => {}
                _ => report(format!(
                    "the body compares `{name}` with {value}, which it can't be"
                )),
            },
            Condition::Has(name) if owner.property(name).is_none() => {
                report(format!(
                    "the body asks for `{name}`, which is not a property"
                ));
            }
            _ => {}
        }
    }
    for rule in &node.style {
        for (name, value) in rule.apply.iter().flat_map(|method| method.calls()) {
            check_style(catalog, node, name, value, report);
        }
    }
    check_layout(node, container, report);
    if node.locked && element != "div" {
        report(format!("`{element}` is locked, and only a `div` can be"));
    }

    for (name, input) in &node.properties {
        let Some(target) = used.and_then(|used| used.property(name)) else {
            report(format!("`{element}` has no property `{name}`"));
            continue;
        };
        let fits = match (input, &target.kind) {
            (Input::Literal(value), Kind::Value { ty, .. }) => {
                if let Type::List(item) = ty {
                    check_items(catalog, owner, item, value, report);
                }
                ty.accepts(value)
            }
            (Input::Handler(_), Kind::Event { .. }) => true,
            (Input::Property(from), kind) => match (owner.property(from).map(|p| &p.kind), kind) {
                (Some(Kind::Value { ty: from, .. }), Kind::Value { ty, .. }) => from == ty,
                (Some(Kind::Event { .. }), Kind::Event { .. }) => true,
                (Some(Kind::State), Kind::State) => true,
                _ => false,
            },
            _ => false,
        };
        if !fits {
            report(format!("what `{name}` of `{element}` receives doesn't fit"));
        }
    }

    for (slot, contents) in &node.slots {
        let many = match used {
            None => (slot == "children").then_some(true),
            Some(used) => used.property(slot).and_then(|p| match p.kind {
                Kind::Slot { many } => Some(many),
                _ => None,
            }),
        };
        match many {
            None => report(format!("`{element}` has no slot `{slot}`")),
            Some(false) if contents.len() > 1 => {
                report(format!(
                    "the slot `{slot}` of `{element}` takes one element"
                ));
            }
            _ => {}
        }
        for content in contents {
            check_content(catalog, owner, content, node.layout.as_ref(), report);
        }
    }
}

fn check_content(
    catalog: &Known,
    owner: &Component,
    content: &Content,
    container: Option<&Layout>,
    report: &mut dyn FnMut(String),
) {
    match content {
        Content::Node(node) => check_node(catalog, owner, node, container, report),
        // Whether it is there is said by the user's code, which is not known here.
        Content::Text(_) | Content::Data(_) => {}
        Content::Property(name) => {
            let is_text = owner
                .property(name)
                .is_some_and(|p| matches!(p.kind, Kind::Value { ty: Type::Text, .. }));
            if !is_text {
                report(format!("the body shows `{name}`, which is not a text"));
            }
        }
        Content::Slot(name) => {
            let is_slot = owner
                .property(name)
                .is_some_and(|p| matches!(p.kind, Kind::Slot { .. }));
            if !is_slot {
                report(format!("the body places `{name}`, which is not a slot"));
            }
        }
    }
}

/// What is of a state goes right in what changes with it, so the canvas knows what is missing.
fn check_states(
    owner: &Component,
    node: &Node,
    in_by_state: bool,
    is_known: bool,
    report: &mut dyn FnMut(String),
) {
    let is_state = |condition: &Condition| matches!(condition, Condition::State(_));
    let count = node.conditions.iter().filter(|it| is_state(it)).count();
    if owner.states.is_none() && (node.by_state || count > 0) {
        report("the body changes with the state, and nothing says which ones there are".into());
        return;
    }
    if count > 1 {
        report("something is of two states at once, so it is never there".into());
    }
    if count > 0 && !in_by_state {
        report("something is of a state, but what it is in doesn't change with it".into());
    }
    if node.by_state && node.element != "div" {
        report(format!(
            "`{}` changes with the state, and only a `div` can",
            node.element
        ));
    }
    if node.by_state && is_known {
        report("something changes with the state, and it is in what already does".into());
    }
    if node
        .style
        .iter()
        .flat_map(|rule| &rule.conditions)
        .any(is_state)
    {
        report("a style depends on the state, and only an element can".into());
    }
    for content in node.slots.values().flatten() {
        if let Content::Node(child) = content {
            check_states(
                owner,
                child,
                node.by_state,
                is_known || node.by_state,
                report,
            );
        }
    }
}

/// Checks the elements inside of the items of a list. Whether the items fit is not looked at here.
fn check_items(
    catalog: &Known,
    owner: &Component,
    item: &[Property],
    value: &Value,
    report: &mut dyn FnMut(String),
) {
    for given in value.as_array().into_iter().flatten() {
        for property in item {
            let Some(value) = given.get(&property.name) else {
                continue;
            };
            match &property.kind {
                Kind::Value {
                    ty: Type::List(item),
                    ..
                } => {
                    check_items(catalog, owner, item, value, report);
                }
                Kind::Value {
                    ty: Type::Nested, ..
                } => {
                    check_items(catalog, owner, item, value, report);
                }
                Kind::Slot { many } => {
                    let contents = if *many {
                        Vec::<Content>::deserialize(value).unwrap_or_default()
                    } else {
                        Content::deserialize(value).into_iter().collect()
                    };
                    for content in &contents {
                        check_content(catalog, owner, content, None, report);
                    }
                }
                _ => {}
            }
        }
    }
}

fn check_style(
    catalog: &Known,
    node: &Node,
    name: &str,
    value: Option<&StyleValue>,
    report: &mut dyn FnMut(String),
) {
    // The canvas only looks for these in one place. A component can still take a `gap`.
    if is_place_method(name) || (node.element == "div" && is_layout_method(name)) {
        report(format!(
            "`{name}` is in the style, and it goes in the layout or the place of the node"
        ));
        return;
    }
    match (value, units_of(name)) {
        (Some(StyleValue::Theme(theme)), _) => {
            let theme = &theme.theme;
            if !catalog.theme.contains_key(theme) {
                report(format!(
                    "the body uses `{theme}`, which is not in the theme"
                ));
            }
        }
        (Some(StyleValue::Length(length)), _) => check_length(name, *length, report),
        (Some(_), Some(_)) => report(format!("`{name}` takes a length, with its unit")),
        (value, None) if takes_text(name) != matches!(value, Some(StyleValue::Text(_))) => {
            report(if takes_text(name) {
                format!("`{name}` takes a text")
            } else {
                format!("`{name}` doesn't take a text")
            });
        }
        (Some(StyleValue::Color(color)), None) if Color::parse(color).is_none() => {
            report(format!("`{color}` is not a color"));
        }
        _ => {}
    }
}

/// The style methods that take a text.
fn takes_text(method: &str) -> bool {
    method == "font_family"
}

fn check_length(method: &str, length: Length, report: &mut dyn FnMut(String)) {
    match units_of(method) {
        None => report(format!("`{method}` doesn't take a length")),
        Some(units) if !units.contains(&length.unit()) => {
            report(format!("`{method}` can't be {}", length.code()));
        }
        _ => {}
    }
}

fn check_layout(node: &Node, container: Option<&Layout>, report: &mut dyn FnMut(String)) {
    if let Some(layout) = &node.layout {
        if node.element != "div" {
            report(format!(
                "`{}` has a layout, and only a `div` can have one",
                node.element
            ));
        }
        for gap in layout.gaps().into_iter().flatten() {
            check_length("gap", gap, report);
        }
        if let Layout::Grid(Grid { columns, rows, .. }) = layout
            && (*columns == 0 || *rows == Some(0))
        {
            report("a grid needs at least one column and one row".into());
        }
    }

    match (&node.place, container) {
        (Some(Place::Cell(cell)), Some(Layout::Grid(grid))) => check_cell(cell, grid, report),
        (Some(Place::Cell(_)), _) => {
            report(format!(
                "`{}` has a cell, but it is not in a grid",
                node.element
            ));
        }
        (Some(place @ Place::Absolute(_)), _) => {
            for (side, length) in place.sides() {
                if let Some(length) = length {
                    check_length(side, length, report);
                }
            }
        }
        (None, _) => {}
    }
}

fn check_cell(cell: &Cell, grid: &Grid, report: &mut dyn FnMut(String)) {
    for (name, start, span, count) in [
        ("column", cell.column, cell.column_span, Some(grid.columns)),
        ("row", cell.row, cell.row_span, grid.rows),
    ] {
        if start == Some(0) || span == 0 {
            report(format!(
                "the {name}s of a cell start at 1, and it takes at least one"
            ));
            continue;
        }
        let last = u32::from(start.unwrap_or(1)) + u32::from(span) - 1;
        if let Some(count) = count
            && last > u32::from(count)
        {
            report(format!(
                "a cell reaches the {name} {last}, and the grid has {count}"
            ));
        }
    }
}
