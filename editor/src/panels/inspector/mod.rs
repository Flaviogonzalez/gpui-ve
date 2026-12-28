//! What the selected node says, in sections, and how to change it.

mod copies;
mod data;
mod layout;
mod position;
mod states;
mod style;

use gpui::{
    Context, Div, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div,
};
use gpui_ve::{Condition, Content, Input, Length, Method, Node, StyleValue};

pub(super) use states::hint;

use crate::canvas::notes;
use crate::data::visible;
use crate::document::Document;
use crate::editor::Editor;
use crate::panels::controls::field;
use crate::property::Property;
use crate::ui::{panel_title, row, section};
use crate::{screen, theme};

pub(crate) fn inspector(editor: &Editor, cx: &Context<Editor>) -> impl IntoElement + use<> {
    let document = editor.document().read(cx);
    let (title, sections) = match (document.selected_in(), document.selected_node()) {
        (Some((component, path)), Some(node)) => {
            let is_view = document.selected() == Some(&[0]);
            let (title, first) = if !path.is_empty() {
                let container = document.container().and_then(|path| document.node(path));
                let position =
                    container.map(|container| position::position(node, container, editor, cx));
                (node.element.clone(), position)
            } else if is_view {
                let name = screen::name(screen::of(component)).to_owned();
                (name, Some(position::screen(component, editor, cx)))
            } else {
                (
                    component.name.clone(),
                    Some(position::component(editor, cx)),
                )
            };
            let mut sections: Vec<_> = first.into_iter().collect();
            if is_view {
                sections.push(states::source(document, editor, cx));
            }
            if !is_view {
                sections.extend(copies::copies(node, document, editor, cx));
            }
            sections.extend(states::node(node, document, cx));
            if is_view || node.by_state {
                sections.extend(states::state(document, editor, cx));
            }
            sections.extend(looks(node, is_view, editor, cx));
            (title, sections)
        }
        (Some((component, path)), None) => {
            let sections = of_text(component.content(path), document, editor, cx);
            ("Text".into(), sections)
        }
        _ => ("View".into(), of_view(document)),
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
    let hint = hint
        .child("Click an element to change it, or draw a new one: F for a frame, T for a text.");
    let mut sections = vec![section("Selection").child(hint)];
    if !component.properties.is_empty() {
        let names = component.properties.iter();
        let names = names.map(|property| SharedString::from(property.name.clone()));
        sections.push(section("Properties").children(names));
    }
    let notes = notes(document.components());
    if !notes.is_empty() {
        let notes = notes.into_iter().map(SharedString::from);
        sections.push(section("Not drawn as it is").children(notes));
    }
    sections
}

/// How it looks, in the same order for everything.
fn looks(node: &Node, is_view: bool, editor: &Editor, cx: &Context<Editor>) -> Vec<Div> {
    let mut sections = vec![style::typography(node, editor, cx)];
    sections.extend(style::colors(editor, cx));
    sections.push(layout::layout(node, is_view, editor, cx));
    sections.push(style::border(node, editor, cx));
    sections.push(style::appearance(node, editor, cx));
    sections.push(style::shadow(node, editor, cx));
    sections.extend(read_only(node));
    sections
}

fn of_text(
    content: Option<&Content>,
    document: &Document,
    editor: &Editor,
    cx: &Context<Editor>,
) -> Vec<Div> {
    let hint = |text: String| {
        div()
            .text_color(theme::dim())
            .child(SharedString::from(text))
    };
    let what = match content {
        // Data can only be given to what is always the same.
        Some(Content::Property(_)) => row("Says").child(field(Property::Text, "", editor, cx)),
        Some(Content::Slot(name)) => hint(format!("It is what is put in `{name}`.")),
        _ => data::property("Says", Property::Text, "", editor, cx),
    };
    let style = hint("Its size and its color are of the element it is in.".into());
    let mut sections = vec![section("Text").child(what).child(style)];
    match content {
        Some(Content::Property(name)) if document.selected().is_some_and(|it| it[0] == 0) => {
            let text = format!("It is what the property `{name}` says when it is not given.");
            sections.push(section("Property").child(hint(text)));
        }
        Some(content) => sections.extend(copies::text(content, document, cx)),
        None => {}
    }
    sections
}

/// What can't be changed here yet, so that nothing the node says is hidden.
fn read_only(node: &Node) -> Vec<Div> {
    let mut sections = Vec::new();
    // The state has its own section.
    let others = node.conditions.iter();
    let others = others.filter(|it| !matches!(it, Condition::State(_)));
    let others: Vec<_> = others.cloned().collect();
    if !others.is_empty() {
        let text = SharedString::from(conditions(&others));
        sections.push(section("Only there").child(text));
    }
    // The rest has its own control.
    let given = node.properties.iter();
    let given = given.filter(|(_, input)| match input {
        Input::Literal(value) => !value.is_string() && !value.is_boolean(),
        _ => true,
    });
    let given: Vec<_> = given.collect();
    if !given.is_empty() {
        let rows = given.into_iter().map(|(name, input)| {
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
    // The one that says whether it is seen has its own control.
    let rules = node.style.iter().filter(|rule| visible(rule).is_none());
    for rule in rules.filter(|rule| !rule.conditions.is_empty()) {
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
            StyleValue::Text(value) => value.text.clone(),
            StyleValue::Data(value) => format!("{{{}}}", value.data),
            StyleValue::Color(value) => value.clone(),
        };
        row(name).child(SharedString::from(text))
    });
    calls.collect()
}

fn conditions(conditions: &[Condition]) -> String {
    let texts = conditions.iter().map(|condition| match condition {
        Condition::Data(data) => format!("if {data}"),
        Condition::Not(other) => {
            format!("not {}", self::conditions(std::slice::from_ref(&**other)))
        }
        Condition::Is(name, value) => format!("if {name} is {value}"),
        Condition::Has(name) => format!("if it has {name}"),
        Condition::State(name) => format!("in the state {name}"),
        Condition::Hover => "on hover".into(),
        Condition::Active => "while pressed".into(),
        Condition::FocusVisible => "with the focus".into(),
    });
    texts.collect::<Vec<_>>().join(", ")
}
