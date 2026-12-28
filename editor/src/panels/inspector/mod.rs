//! What the selected node says, in sections, and how to change it.

mod layout;
mod position;
mod style;

use gpui::{
    Context, Div, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div,
};
use gpui_ve::{Condition, Content, Input, Length, Method, Node, StyleValue};

use crate::canvas::notes;
use crate::document::Document;
use crate::editor::Editor;
use crate::panels::controls::field;
use crate::property::Property;
use crate::ui::{panel_title, row, section};
use crate::{screen, theme};

pub(crate) fn inspector(editor: &Editor, cx: &Context<Editor>) -> impl IntoElement + use<> {
    let document = editor.document().read(cx);
    let component = document.component();
    let (title, sections) = match (document.selected(), document.selected_node()) {
        (Some([]), Some(node)) => {
            let mut sections = vec![position::screen(component, editor, cx)];
            // Usually it takes all of the screen, and then there is nothing else to say.
            let full = Some("100%".to_owned());
            let sides = [Property::Width, Property::Height];
            if sides.iter().any(|side| side.read_node(node) != full) {
                sections.push(position::size(node, editor, cx));
            }
            sections.extend(looks(node, editor, cx));
            (screen::name(screen::of(component)).to_owned(), sections)
        }
        (_, Some(node)) => (node.element.clone(), of_node(node, document, editor, cx)),
        (Some(path), None) => ("Text".into(), of_text(component.content(path), editor, cx)),
        (None, None) => ("View".into(), of_view(document)),
    };
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(panel_title(title))
        .child(
            div()
                .id("properties")
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .children(sections),
        )
}

fn of_view(document: &Document) -> Vec<Div> {
    let component = document.component();
    let hint = div().text_color(theme::dim());
    let hint = hint.child("Click an element to change it.");
    let mut sections = vec![section("Selection").child(hint)];
    if !component.properties.is_empty() {
        let names = component.properties.iter();
        let names = names.map(|property| SharedString::from(property.name.clone()));
        sections.push(section("Properties").children(names));
    }
    let notes = notes(component);
    if !notes.is_empty() {
        let notes = notes.into_iter().map(SharedString::from);
        sections.push(section("Not drawn as it is").children(notes));
    }
    sections
}

fn of_node(node: &Node, document: &Document, editor: &Editor, cx: &Context<Editor>) -> Vec<Div> {
    let mut sections = Vec::new();
    let container = document.container();
    let container = container.and_then(|path| document.component().node(path));
    if let Some(container) = container {
        sections.push(position::position(node, container, editor, cx));
    }
    sections.push(position::size(node, editor, cx));
    sections.extend(looks(node, editor, cx));
    sections
}

/// What the screen and what is in it have in common.
fn looks(node: &Node, editor: &Editor, cx: &Context<Editor>) -> Vec<Div> {
    let mut sections = Vec::new();
    if node.element == "div" {
        sections.push(layout::layout(node, editor, cx));
    }
    sections.push(style::typography(node, editor, cx));
    sections.push(style::styles(node, editor, cx));
    sections.extend(read_only(node));
    sections
}

fn of_text(content: Option<&Content>, editor: &Editor, cx: &Context<Editor>) -> Vec<Div> {
    let hint = |text: String| {
        div()
            .text_color(theme::dim())
            .child(SharedString::from(text))
    };
    let what = match content {
        Some(Content::Property(name)) => hint(format!("It is the property `{name}` of the view.")),
        Some(Content::Slot(name)) => hint(format!("It is what is put in `{name}`.")),
        _ => row("Says").child(field(Property::Text, "", editor, cx)),
    };
    let style = hint("Its size and its color are of the element it is in.".into());
    vec![section("Text").child(what).child(style)]
}

/// What can't be changed here yet, so that nothing the node says is hidden.
fn read_only(node: &Node) -> Vec<Div> {
    let mut sections = Vec::new();
    if !node.conditions.is_empty() {
        let text = SharedString::from(conditions(&node.conditions));
        sections.push(section("Only there").child(text));
    }
    if !node.properties.is_empty() {
        let rows = node.properties.iter().map(|(name, input)| {
            let input = match input {
                Input::Literal(value) => value.to_string(),
                Input::Property(name) => format!("{{{name}}}"),
                Input::Handler(name) => format!("{name}()"),
            };
            row(name.clone()).child(SharedString::from(input))
        });
        sections.push(section("Properties").children(rows));
    }
    let shown = style::shown();
    let always = node.style.iter().filter(|rule| rule.conditions.is_empty());
    let others = always.flat_map(|rule| &rule.apply);
    let others: Vec<_> = others
        .filter(|method| !crate::style::is_covered(method, &shown))
        .flat_map(calls)
        .collect();
    if !others.is_empty() {
        sections.push(section("Other styles").children(others));
    }
    for rule in node.style.iter().filter(|rule| !rule.conditions.is_empty()) {
        let title = conditions(&rule.conditions);
        let calls = rule.apply.iter().flat_map(calls);
        sections.push(section(format!("Styles {title}")).children(calls));
    }
    sections
}

/// Style methods, as they are called in GPUI.
fn calls(method: &Method) -> Vec<Div> {
    let calls = method.calls().into_iter().map(|(name, value)| {
        let name = SharedString::from(name.to_owned());
        let Some(value) = value else {
            return div().child(name);
        };
        let text = match value {
            StyleValue::Number(value) => value.to_string(),
            StyleValue::Length(Length::Px(value)) => format!("{value} px"),
            StyleValue::Length(Length::Rem(value)) => format!("{value} rem"),
            StyleValue::Length(Length::Relative(value)) => format!("{} %", value * 100.),
            StyleValue::Length(Length::Auto) => "auto".into(),
            StyleValue::Theme(value) => value.theme.clone(),
            StyleValue::Color(value) => value.clone(),
        };
        row(name).child(SharedString::from(text))
    });
    calls.collect()
}

fn conditions(conditions: &[Condition]) -> String {
    let texts = conditions.iter().map(|condition| match condition {
        Condition::Is(name, value) => format!("if {name} is {value}"),
        Condition::Has(name) => format!("if it has {name}"),
        Condition::Hover => "on hover".into(),
        Condition::Active => "while pressed".into(),
        Condition::FocusVisible => "with the focus".into(),
    });
    texts.collect::<Vec<_>>().join(", ")
}
