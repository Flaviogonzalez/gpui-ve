//! What can be put in the view. Each catalog of the project is a card, with the list of its
//! components in it, and so is what is around the view.

use gpui::{
    AnyElement, Context, Div, FontWeight, InteractiveElement, IntoElement, MouseButton,
    ParentElement, SharedString, Styled, deferred, div, px, rgba,
};
use gpui_ve::Component;

use super::controls::{action, button as act, control};
use super::inspector::hint;
use crate::editor::{Busy, DEFAULT, Editor, INSTALL};
use crate::project::{Failure, Item, Source, item_of, main_kind};
use crate::theme;

pub(super) fn catalogs(editor: &Editor, cx: &Context<Editor>) -> Vec<Div> {
    let mut sections = Vec::new();
    sections.extend(of_view(editor, cx));
    let catalogs = editor.catalogs();
    let shelf = &catalogs.shelf;
    if editor.project().is_none() {
        let button = action("Open project…", cx, |editor, window, cx| {
            editor.choose_project(window, cx);
        });
        sections.push(empty(
            "No project",
            "The components of a catalog are copied to the code of a GPUI project.",
            button,
        ));
        return sections;
    }
    if let Some(problem) = &catalogs.problem {
        let retry = act("Try again", Editor::retry, cx);
        sections.push(failure(problem, cx).child(div().flex().child(retry)));
    }
    if shelf.sources.is_empty() {
        if catalogs.is_reading {
            sections.push(hint("Reading the project…"));
        } else {
            sections.extend(of_project(&[], editor, cx));
            sections.push(empty(
                "No catalogs",
                "A catalog has components that are ready to use. Their code is copied to your \
                 project, so you can change it.",
                act("Add catalog", Editor::ask_catalog, cx),
            ));
        }
        return sections;
    }
    let mut seen = Vec::new();
    for source in &shelf.sources {
        let (card, ids) = of_catalog(source, editor, cx);
        sections.push(card);
        seen.extend(ids);
    }
    sections.extend(of_project(&seen, editor, cx));
    let add = act("Add catalog", Editor::ask_catalog, cx);
    sections.push(div().flex_none().flex().child(add));
    sections
}

/// The components of the project that are not of the items that were seen: the ones written by hand,
/// or in a file with another name.
fn of_project(seen: &[&str], editor: &Editor, cx: &Context<Editor>) -> Option<Div> {
    let others = editor.catalogs().shelf.components.iter();
    let others = others.filter(|it| !item_of(it).is_some_and(|id| owner(seen, &id).is_some()));
    let rows: Vec<_> = others.map(|it| use_row(&it.name, "", 0, cx)).collect();
    let detail = count(rows.len(), "component");
    (!rows.is_empty()).then(|| card("In the project", &detail, Some(rows), editor, cx))
}

/// The components that are around the view.
fn of_view(editor: &Editor, cx: &Context<Editor>) -> Option<Div> {
    const NAME: &str = "This view";
    let document = editor.document().read(cx);
    let components = document.components().iter().enumerate().skip(1);
    let rows = components.map(|(root, component)| {
        let row = row(&component.name, "", true, 0).child(end("+"));
        let selector = format!("Add {}", component.name);
        on_click(row, selector, cx, move |editor, cx| {
            editor.use_own(root, cx);
        })
    });
    let rows: Vec<_> = rows.collect();
    let detail = count(rows.len(), "component");
    (!rows.is_empty()).then(|| card(NAME, &detail, Some(rows), editor, cx))
}

/// The card of a catalog, with the list of what it has, and the items that are in it.
fn of_catalog<'a>(
    source: &'a Source,
    editor: &'a Editor,
    cx: &Context<Editor>,
) -> (Div, Vec<&'a str>) {
    let catalogs = editor.catalogs();
    let shelf = &catalogs.shelf;
    let items = catalogs.items.iter().flatten();
    let items: Vec<&Item> = items.filter(|it| it.catalog == source.name).collect();
    let is_known = !items.is_empty();
    // What is installed is known without asking the catalog.
    let mut ids: Vec<(&str, Option<&Item>)> = if is_known {
        let items = items.into_iter();
        items.map(|item| (&item.id[..], Some(item))).collect()
    } else {
        let installed = shelf.installed.iter();
        let installed = installed.filter(|(_, from)| **from == source.name);
        installed.map(|(id, _)| (&id[..], None)).collect()
    };
    let kind = |id: &'a str| id.split_once('/').map_or("", |(kind, _)| kind);
    let kinds: Vec<_> = ids.iter().map(|(id, _)| kind(id)).collect();
    let is_main = main_kind(&kinds);
    ids.retain(|(id, _)| is_main(&kind(id)));
    // Two catalogs can have the same one, and the project has it from one of them.
    let is_here = |id: &str| shelf.installed.get(id) == Some(&source.name);
    ids.sort_by_key(|(id, _)| !is_here(id));

    let all: Vec<_> = ids.iter().map(|(id, _)| *id).collect();
    let here = all.iter().filter(|id| is_here(id)).count();
    let detail = match (is_known, &catalogs.busy) {
        (true, _) => format!("{here} of {} in the project", all.len()),
        (false, Some(Busy::Listing)) => "Asking what it has…".to_owned(),
        (false, _) => format!("{here} in the project"),
    };
    if !editor.is_catalog_open(&source.name) {
        return (card(&source.name, &detail, None, editor, cx), all);
    }
    let mut rows = Vec::new();
    for (id, item) in ids {
        let name = label(id);
        let description = item.map_or("", |item| &item.description);
        if is_here(id) {
            let of = |it: &&Component| item_of(it).and_then(|of| owner(&all, &of)) == Some(id);
            let components: Vec<_> = shelf.components.iter().filter(of).collect();
            match components[..] {
                [] => rows.push(row(&name, "can't be used yet", true, 0)),
                [component] => rows.push(use_row(&component.name, description, 0, cx)),
                _ => {
                    rows.push(row(&name, description, true, 0));
                    let components = components.iter();
                    rows.extend(components.map(|it| use_row(&it.name, "", 1, cx)));
                }
            }
            continue;
        }
        if let Some(from) = shelf.installed.get(id) {
            rows.push(row(&name, &format!("from {from}"), false, 0));
            continue;
        }
        let row = row(&name, description, false, 0);
        rows.push(match (item.cloned(), &catalogs.busy) {
            (Some(item), Some(Busy::Installing(other))) if *other == item => row.child(
                div()
                    .flex_none()
                    .text_color(theme::dim())
                    .child("Installing…"),
            ),
            (Some(item), None) => {
                let selector = format!("Install {name}");
                row.child(on_click(end("Install"), selector, cx, move |editor, cx| {
                    editor.install(item.clone(), cx);
                }))
            }
            _ => row,
        });
    }
    (card(&source.name, &detail, Some(rows), editor, cx), all)
}

/// The item that has this one, which can be a module in it.
fn owner<'a>(ids: &[&'a str], id: &str) -> Option<&'a str> {
    let mut ids = ids.iter();
    let is_in = |of: &str| {
        id.strip_prefix(of)
            .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    };
    ids.find(|of| is_in(of)).copied()
}

/// The name of an item, to be read: `Date picker` in `components/date_picker`.
fn label(id: &str) -> String {
    let name = id.rsplit('/').next().unwrap_or(id).replace('_', " ");
    let mut letters = name.chars();
    let first = letters.next().map(|first| first.to_ascii_uppercase());
    first.into_iter().chain(letters).collect()
}

fn count(count: usize, of: &str) -> String {
    format!("{count} {of}{}", if count == 1 { "" } else { "s" })
}

/// What a catalog is called: the last part of where it is, because the name it has in the project
/// can be any.
fn title(source: &Source) -> &str {
    let address = source.address.split('#').next().unwrap_or_default();
    let last = address.trim_end_matches(['/', '\\']).rsplit(['/', ':']);
    let last = last.map(|it| it.trim_end_matches(".git"));
    last.into_iter()
        .find(|it| !it.is_empty())
        .unwrap_or(&source.name)
}

/// A catalog. A click opens its list or closes it.
fn card(
    id: &str,
    detail: &str,
    rows: Option<Vec<Div>>,
    editor: &Editor,
    cx: &Context<Editor>,
) -> Div {
    let is_open = editor.is_catalog_open(id);
    let source = editor.catalogs().shelf.sources.iter();
    let source = source.into_iter().find(|source| source.name == id);
    let name = SharedString::from(source.map_or(id, title).to_owned());
    let address = source.filter(|source| title(source) != source.address);
    let address = address.map(|source| {
        div()
            .truncate()
            .text_color(theme::dim())
            .child(SharedString::from(source.address.clone()))
    });
    let selector = format!("{name} card");
    let id = id.to_owned();
    let head = div()
        .debug_selector(move || selector)
        .p_3()
        .flex()
        .flex_col()
        .gap_1()
        .cursor_pointer()
        .hover(|style| style.bg(theme::control()))
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |editor, _, _, cx| editor.toggle_catalog(&id, cx)),
        )
        .child(
            div()
                .flex()
                .justify_between()
                .font_weight(FontWeight::SEMIBOLD)
                .child(div().min_w_0().truncate().child(name))
                .child(
                    div()
                        .text_color(theme::dim())
                        .child(if is_open { "⌄" } else { "›" }),
                ),
        )
        .children(address)
        .child(hint(detail.to_owned()));
    let rows = rows.filter(|_| is_open).map(|rows| {
        div()
            .p_1()
            .border_t_1()
            .border_color(theme::border())
            .children(rows)
    });
    div()
        .flex_none()
        .rounded_lg()
        .border_1()
        .border_color(theme::control_on())
        .overflow_hidden()
        .child(head)
        .children(rows)
}

/// As the ones of the layers. The mark is of the color of a layer when it can be used.
fn row(name: &str, detail: &str, is_here: bool, level: usize) -> Div {
    let color = if is_here {
        theme::selected()
    } else {
        theme::control_on()
    };
    let mark = div()
        .size(px(10.))
        .flex_none()
        .rounded(px(2.))
        .border_1()
        .border_color(color);
    let detail = SharedString::from(detail.to_owned());
    div()
        .group("item")
        .h(px(28.))
        .flex_none()
        .flex()
        .items_center()
        .gap_2()
        .rounded_md()
        .whitespace_nowrap()
        .overflow_hidden()
        .pr_2()
        .pl(px(8. + 14. * level as f32))
        .hover(|style| style.bg(theme::control()))
        .child(mark)
        .child(div().flex_none().child(SharedString::from(name.to_owned())))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_color(theme::dim())
                .child(detail),
        )
}

/// A component of the project, which can be put in the view.
fn use_row(name: &str, detail: &str, level: usize, cx: &Context<Editor>) -> Div {
    let component = name.to_owned();
    let row = row(name, detail, true, level).child(end("+"));
    on_click(row, format!("Add {name}"), cx, move |editor, cx| {
        editor.use_installed(&component, cx);
    })
}

/// What a row does, at its end. It is only seen under the pointer, as the lock of a layer.
fn end(label: &'static str) -> Div {
    div()
        .flex_none()
        .px_2()
        .rounded_md()
        .bg(theme::control_on())
        .opacity(0.)
        .group_hover("item", |style| style.opacity(1.))
        .child(label)
}

fn on_click(
    element: Div,
    selector: String,
    cx: &Context<Editor>,
    act: impl Fn(&mut Editor, &mut Context<Editor>) + 'static,
) -> Div {
    element
        .debug_selector(move || selector)
        .cursor_pointer()
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |editor, _, _, cx| act(editor, cx)),
        )
}

/// What there is when there is nothing, and how to begin.
fn empty(title: &'static str, text: &'static str, button: impl IntoElement) -> Div {
    div()
        .flex_none()
        .px_4()
        .py_6()
        .flex()
        .flex_col()
        .items_center()
        .gap_3()
        .rounded_lg()
        .border_1()
        .border_dashed()
        .border_color(theme::control_on())
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
        .child(hint(text).text_center())
        .child(div().w_full().flex().child(button))
}

fn failure(problem: &Failure, cx: &Context<Editor>) -> Div {
    let error = |text: SharedString| div().text_color(theme::error()).child(text);
    let column = div().flex_none().flex().flex_col().gap_2();
    match problem {
        Failure::NoProgram => column
            .child(error("gpui-registry is not installed".into()))
            .child(hint(
                "It copies the components of the catalogs. To install it:",
            ))
            .child(div().p_2().rounded_md().bg(theme::control()).child(INSTALL))
            .child(div().flex().child(act("Copy it", Editor::copy_install, cx))),
        Failure::Said(text) => column.child(error(text.clone().into())),
    }
}

/// One of the ways to add a catalog.
fn choice(name: &'static str) -> Div {
    div()
        .p_3()
        .flex()
        .flex_col()
        .gap_2()
        .rounded_lg()
        .border_1()
        .border_color(theme::border())
        .child(div().font_weight(FontWeight::MEDIUM).child(name))
}

/// Which catalog to add. It covers all of the window, and nothing under it takes a click.
pub(crate) fn catalog_dialog(editor: &Editor, cx: &Context<Editor>) -> Option<AnyElement> {
    let catalogs = editor.catalogs();
    let dialog = catalogs.dialog.as_ref()?;
    let is_adding = catalogs.busy == Some(Busy::Adding);
    let is_there = |source: &Source| source.address.ends_with(DEFAULT);
    let first = choice("gpui-catalog")
        .child(hint(
            "The one of the editor: buttons, fields, dialogs, tables and more.",
        ))
        .child(
            div()
                .flex()
                .child(if catalogs.shelf.sources.iter().any(is_there) {
                    hint("It is already in the project").into_any_element()
                } else {
                    action("Add gpui-catalog", cx, |editor, _, cx| {
                        editor.add_catalog(DEFAULT.into(), cx);
                    })
                    .into_any_element()
                }),
        );
    let address = &dialog.address;
    let written = if address.is_empty() {
        hint("owner/repo").into_any_element()
    } else {
        SharedString::from(address.clone()).into_any_element()
    };
    let caret = div().w(px(1.)).h(px(14.)).bg(theme::text());
    let field = control()
        .debug_selector(|| "catalog address".into())
        .px_2()
        .items_center()
        .overflow_hidden()
        .border_1()
        .border_color(theme::selected());
    let field = if address.is_empty() {
        field.child(caret).child(written)
    } else {
        field.child(written).child(caret)
    };
    let other = choice("Another one")
        .child(hint(
            "A repository of GitHub, the address of another one, a website, or a folder from the \
             one of the project.",
        ))
        .child(
            div()
                .flex()
                .gap_2()
                .child(field)
                .child(
                    div()
                        .w(px(64.))
                        .flex()
                        .child(act("Add", Editor::add_written_catalog, cx)),
                ),
        );
    let close = div()
        .debug_selector(|| "close dialog".into())
        .px_2()
        .cursor_pointer()
        .text_color(theme::dim())
        .hover(|style| style.text_color(theme::text()))
        .child("×")
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(|editor, _, _, cx| editor.close_dialog(cx)),
        );
    let title = div()
        .flex()
        .justify_between()
        .text_size(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .child("Add a catalog")
        .child(close);
    let state = match &dialog.problem {
        _ if is_adding => Some(hint("Reading the catalog…")),
        Some(problem) => Some(failure(problem, cx)),
        None => None,
    };
    let window = div()
        .w(px(420.))
        .p_4()
        .flex()
        .flex_col()
        .gap_3()
        .rounded_lg()
        .bg(theme::panel())
        .border_1()
        .border_color(theme::control_on())
        .shadow_lg()
        .text_color(theme::text())
        .text_size(px(12.))
        .child(title)
        .child(first)
        .child(other)
        .children(state);
    let cover = div()
        .absolute()
        .inset_0()
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .bg(rgba(0x000000a0))
        .child(window);
    Some(deferred(cover).with_priority(1).into_any_element())
}
