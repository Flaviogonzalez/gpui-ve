//! A view with a screen for each variant of an `enum` of the user's code.

use std::fs;
use std::path::PathBuf;

use gpui::{
    Entity, Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, point, px,
    size,
};
use gpui_ve::{Component, Content, DataType, Node};
use gpui_ve_editor::{Document, Editor, Look};
use serde_json::{from_value, json};

/// A folder like the one of a project, that is not there after the test.
struct Project(PathBuf);

impl Project {
    fn new(name: &str, code: &str) -> Self {
        let folder = std::env::temp_dir().join(format!("gpui-ve-{name}-{}", std::process::id()));
        fs::create_dir_all(folder.join("src")).unwrap();
        fs::create_dir_all(folder.join("views")).unwrap();
        let project = Self(folder);
        project.write(code);
        project
    }

    fn write(&self, code: &str) {
        fs::write(self.0.join("src/profile.rs"), code).unwrap();
    }

    fn view(&self) -> PathBuf {
        self.0.join("views/profile.json")
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

const CODE: &str = "enum Profile { Loading, Ready(User), Failed(Error) }";

/// 200 × 200, with a header, and under it something that takes the rest and has a box.
fn component(states: bool) -> Component {
    let sized = |height: u32, children| {
        json!({ "node": {
            "element": "div",
            "style": [{ "apply": ["flex_none", { "h": { "px": height } }] }],
            "slots": { "children": children },
        } })
    };
    let mut view = json!({
        "name": "View",
        "properties": [],
        "screen": { "width": 200, "height": 200 },
        "body": {
            "element": "div",
            "layout": { "flex": { "direction": "column" } },
            "style": [{ "apply": ["size_full"] }],
            "slots": { "children": [
                sized(40, json!([])),
                { "node": { "element": "div", "slots": { "children": [sized(60, json!([]))] } } },
            ] },
        },
    });
    if states {
        view["states"] = json!({ "file": "src/profile.rs", "type": "Profile" });
    }
    from_value(view).unwrap()
}

type View = (Entity<Editor>, Entity<Document>);

fn open<'a>(
    project: &Project,
    states: bool,
    cx: &'a mut TestAppContext,
) -> (View, &'a mut VisualTestContext) {
    let document = Document::new(component(states)).with_file(project.view());
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(document, window, cx));
    // Wide enough for the names of all the screens.
    cx.simulate_resize(size(px(2400.), px(1800.)));
    cx.run_until_parked();
    look(&editor, cx);
    let document = editor.read_with(cx, |editor, _| editor.document().clone());
    ((editor, document), cx)
}

/// The corner of the first screen is at 300, 200, and there are 280 pixels to the next one.
fn look(editor: &Entity<Editor>, cx: &mut VisualTestContext) {
    let canvas = editor.read_with(cx, |editor, _| editor.canvas().clone());
    let look = Look {
        corner: point(px(44.), px(155.)),
        zoom: 1.,
    };
    canvas.update(cx, |canvas, cx| canvas.look_from(look, cx));
    cx.run_until_parked();
}

fn at(screen: usize, x: f32, y: f32) -> Point<Pixels> {
    point(px(300. + 280. * screen as f32 + x), px(200. + y))
}

fn click(at: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_click(at, Modifiers::default());
    cx.run_until_parked();
}

fn press(selector: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(selector);
    click(
        bounds.unwrap_or_else(|| panic!("no {selector}")).center(),
        cx,
    );
}

fn drag(from: Point<Pixels>, to: Point<Pixels>, cx: &mut VisualTestContext) {
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    cx.run_until_parked();
}

/// The number of things in each container, with their states.
fn tree(view: &View, cx: &mut VisualTestContext) -> String {
    fn text(node: &Node) -> String {
        let children = node.children().iter().map(|content| match content {
            Content::Node(node) => format!("{}({})", node.state().unwrap_or(""), text(node)),
            Content::Text(text) => text.clone(),
            Content::Data(data) => format!("{{{data}}}"),
            _ => unreachable!(),
        });
        children.collect::<Vec<_>>().join(" ")
    }
    view.1
        .read_with(cx, |document, _| text(document.node(&[0]).unwrap()))
}

fn state(view: &View, cx: &mut VisualTestContext) -> String {
    view.1.read_with(cx, |document, _| {
        document.state().map_or("", |state| &state.name).to_owned()
    })
}

/// `[x, y, width, height]` in its screen.
fn area(
    view: &View,
    screen: usize,
    path: &[usize],
    cx: &mut VisualTestContext,
) -> Option<[f32; 4]> {
    let area = view.0.read_with(cx, |editor, cx| {
        editor.canvas().read(cx).area_in(screen, path)
    })?;
    let from = area.bounds.origin - at(screen, 0., 0.);
    let size = area.bounds.size;
    Some([from.x, from.y, size.width, size.height].map(f32::from))
}

fn mark(cx: &mut VisualTestContext) {
    // In the second screen, under the box.
    click(at(1, 100., 90.), cx);
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    press("By state", cx);
}

#[gpui::test]
fn the_file_and_the_type_are_chosen_in_the_panel(cx: &mut TestAppContext) {
    let project = Project::new("choose", "enum Other { A } enum Profile { Loading, Ready }");
    let (view, cx) = open(&project, false, cx);
    let screens = |cx: &mut VisualTestContext| {
        view.1.read_with(cx, |document, _| {
            let states = document.states().iter();
            states.map(|state| state.name.clone()).collect::<Vec<_>>()
        })
    };
    click(at(0, 100., 180.), cx);
    press("StatesFile field", cx);
    cx.simulate_input("src\\nothing.rs");
    cx.simulate_keystrokes("enter");
    let error = |cx: &mut VisualTestContext| {
        view.1
            .read_with(cx, |d, _| d.state_error().map(str::to_owned))
    };
    assert_eq!(error(cx).unwrap(), "There is no src/nothing.rs");
    press("StatesFile field", cx);
    cx.simulate_input("src/profile.rs");
    cx.simulate_keystrokes("enter");
    assert_eq!(error(cx), None);
    assert_eq!(screens(cx), [""; 0]);
    press("state type", cx);
    press("Profile", cx);
    assert_eq!(screens(cx), ["Loading", "Ready"]);
    // The first time, all of them are seen.
    look(&view.0, cx);
    assert_eq!(area(&view, 1, &[0], cx), Some([0., 0., 200., 200.]));
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(screens(cx), [""; 0]);
}

#[gpui::test]
fn what_is_marked_is_only_of_the_state_that_was_seen(cx: &mut TestAppContext) {
    let project = Project::new("mark", CODE);
    let (view, cx) = open(&project, true, cx);
    assert_eq!(tree(&view, cx), "() (())");
    mark(cx);
    assert_eq!(tree(&view, cx), "() (Ready())");
    assert_eq!(state(&view, cx), "Ready");
    // The header is in all, and the box in one.
    for screen in 0..3 {
        assert_eq!(area(&view, screen, &[0, 0], cx), Some([0., 0., 200., 40.]));
        // The rest keeps the space of the box.
        assert_eq!(area(&view, screen, &[0, 1], cx), Some([0., 40., 200., 60.]));
        let is_there = area(&view, screen, &[0, 1, 0], cx).is_some();
        assert_eq!(is_there, screen == 1);
    }
    press("Never", cx);
    assert_eq!(tree(&view, cx), "() (())");
}

#[gpui::test]
fn what_is_put_in_a_state_is_only_there(cx: &mut TestAppContext) {
    let project = Project::new("put", CODE);
    let (view, cx) = open(&project, true, cx);
    mark(cx);
    cx.simulate_keystrokes("f");
    click(at(2, 100., 70.), cx);
    assert_eq!(tree(&view, cx), "() (Ready() Failed())");
    assert_eq!(state(&view, cx), "Failed");
    cx.simulate_keystrokes("t");
    click(at(0, 100., 70.), cx);
    cx.simulate_input("Wait");
    cx.simulate_keystrokes("enter");
    assert_eq!(tree(&view, cx), "() (Ready() Failed() Loading(Wait))");
    // In the header it is in all of them.
    cx.simulate_keystrokes("f");
    click(at(0, 100., 20.), cx);
    assert_eq!(tree(&view, cx), "(()) (Ready() Failed() Loading(Wait))");
    // Out of what changes it is in all, and in another screen it is of another state.
    drag(at(1, 100., 70.), at(1, 100., 170.), cx);
    assert_eq!(tree(&view, cx), "(()) (Failed() Loading(Wait)) ()");
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(state(&view, cx), "Ready");
    drag(at(1, 100., 70.), at(2, 150., 60.), cx);
    assert_eq!(tree(&view, cx), "(()) (Failed() Failed() Loading(Wait))");
    assert_eq!(state(&view, cx), "Failed");
}

#[gpui::test]
fn a_state_starts_from_another_one(cx: &mut TestAppContext) {
    let project = Project::new("copy", CODE);
    let (view, cx) = open(&project, true, cx);
    mark(cx);
    press("Failed layer", cx);
    assert_eq!(state(&view, cx), "Failed");
    press("start from", cx);
    press("Ready", cx);
    assert_eq!(tree(&view, cx), "() (Ready() Failed())");
    assert!(cx.debug_bounds("start from").is_none());
    // Selecting what is of a state shows it.
    view.1
        .update(cx, |document, _| document.select(Some(vec![0, 1, 0])));
    assert_eq!(state(&view, cx), "Ready");
    // And in another one it is not there.
    press("Failed title", cx);
    assert_eq!(state(&view, cx), "Failed");
    cx.simulate_keystrokes("escape");
    let selected = |cx: &mut VisualTestContext| {
        view.1
            .read_with(cx, |document, _| document.selected().map(<[usize]>::to_vec))
    };
    assert_eq!(selected(cx), None);
}

#[gpui::test]
fn the_screens_follow_the_code(cx: &mut TestAppContext) {
    let project = Project::new("follow", CODE);
    let (view, cx) = open(&project, true, cx);
    mark(cx);
    project.write("enum Profile { Loading, Done(User), Failed(Error), Empty }");
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    let states = |cx: &mut VisualTestContext| {
        view.1.read_with(cx, |document, _| {
            let states = document.states().iter();
            let states =
                states.map(|it| format!("{}{}", it.name, if it.is_gone { "!" } else { "" }));
            states.collect::<Vec<_>>().join(" ")
        })
    };
    // Half written, it says so and nothing changes.
    project.write("enum Profile { Loading, Done(User");
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    let error = view
        .1
        .read_with(cx, |document, _| document.state_error().map(str::to_owned));
    assert!(error.unwrap().contains("is not Rust"));
    // Its design is not lost.
    assert_eq!(states(cx), "Loading Done Failed Empty Ready!");
    look(&view.0, cx);
    press("Done title", cx);
    press("start from", cx);
    press("Ready", cx);
    press("Ready title", cx);
    press("Delete what is only in it", cx);
    assert_eq!(tree(&view, cx), "() (Done())");
    assert_eq!(states(cx), "Loading Done Failed Empty");

    // Without the code, what is designed is still seen, and the file is as it was saved.
    cx.simulate_keystrokes("secondary-s");
    fs::remove_file(project.0.join("src/profile.rs")).unwrap();
    let saved = Document::open(project.view()).unwrap();
    assert!(saved.state_error().is_some());
    assert_eq!(saved.states().len(), 1);
    assert!(!saved.states()[0].is_gone && !saved.is_changed());
    let json = fs::read_to_string(project.view()).unwrap();
    assert!(!json.contains("Loading"), "only what is designed is saved");
}

#[gpui::test]
fn a_text_shows_the_data_of_its_state(cx: &mut TestAppContext) {
    let code = |field: &str| {
        format!(
            "struct User {{ pub {field}: String }} enum Profile {{ Loading, Ready(User), Failed }}"
        )
    };
    let project = Project::new("data", &code("name"));
    let (view, cx) = open(&project, true, cx);
    mark(cx);
    // In all the states there is no data.
    cx.simulate_keystrokes("t");
    click(at(1, 100., 20.), cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    press("Says data", cx);
    assert!(cx.debug_bounds("user.name").is_none());
    cx.simulate_keystrokes("t");
    click(at(1, 150., 70.), cx);
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    press("Says data", cx);
    press("user.name", cx);
    let selected = view.1.read_with(cx, |document, _| {
        document.selected().map(<[usize]>::to_vec).unwrap()
    });
    let error = |cx: &mut VisualTestContext| {
        view.1
            .read_with(cx, |document, _| document.data_error(&selected))
    };
    assert!(tree(&view, cx).contains("Ready({user.name})"));
    assert_eq!(error(cx), None);
    cx.simulate_keystrokes("secondary-s");
    let saved = Document::open(project.view()).unwrap();
    assert_eq!(saved.data(&selected, DataType::Text), ["user.name"]);
    assert_eq!(saved.data_error(&selected), None);

    // The code changes, and only what is not there any more is said.
    let refresh = |cx: &mut VisualTestContext| {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(2));
        cx.run_until_parked();
    };
    project.write(&code("full_name"));
    refresh(cx);
    assert_eq!(error(cx).unwrap(), "There is no text user.name in Ready");
    press("Says data", cx);
    press("user.full_name", cx);
    assert_eq!(error(cx), None);

    // Another state doesn't have it, and what is in all of them either.
    view.1.update(cx, |document, _| {
        assert!(document.edit(|component, _| component.copy_state("Ready", "Failed")));
        let copy = document.node(&[0, 1]).unwrap().children().len() - 1;
        let error = document
            .data_error(&[0, 1, copy, 0])
            .or(document.data_error(&[0, 1, copy - 1, 0]));
        assert_eq!(error.unwrap(), "There is no text user.full_name in Failed");
        document.select(Some(vec![0, 1]));
        document.show_screen(1);
        assert!(document.edit(|component, path| component.set_by_state(path, false, "Ready")));
        let error = document.data_error(&selected).unwrap();
        assert!(error.contains("this is in all"), "{error}");
    });
}

#[gpui::test]
fn a_property_takes_data_of_its_type(cx: &mut TestAppContext) {
    let code = |tint: &str| {
        format!(
            "struct User {{ pub name: String, pub is_admin: bool, pub fade: f32, pub tint: {tint} }}
            enum Profile {{ Loading, Ready(User), Failed }}"
        )
    };
    let project = Project::new("types", &code("Hsla"));
    let (view, cx) = open(&project, true, cx);
    mark(cx);
    let path = [0, 1, 0];
    let style = |cx: &mut VisualTestContext| {
        view.1.read_with(cx, |document, _| {
            serde_json::to_value(&document.node(&path).unwrap().style).unwrap()
        })
    };
    let before = style(cx);
    // What is in all of them can't have any.
    click(at(1, 100., 20.), cx);
    press("Fill data", cx);
    assert!(cx.debug_bounds("user.tint").is_none());
    click(at(1, 100., 70.), cx);
    press("Fill field", cx);
    cx.simulate_input("ff0000");
    cx.simulate_keystrokes("enter");
    cx.run_until_parked();
    press("Fill data", cx);
    for other in ["user.name", "user.is_admin", "user.fade"] {
        assert!(cx.debug_bounds(other).is_none(), "{other}");
    }
    press("user.tint", cx);
    press("Opacity data", cx);
    press("user.fade", cx);
    press("Visible data", cx);
    press("user.is_admin", cx);
    let size = json!({ "h": { "px": 60 } });
    let connected = json!([
        { "apply": ["flex_none", size, { "bg": { "data": "user.tint" } }, { "opacity": { "data": "user.fade" } }] },
        { "if": [{ "not": { "data": "user.is_admin" } }], "apply": ["invisible"] },
    ]);
    assert_eq!(style(cx), connected);
    // There is no value to write over, and changing something else leaves them.
    assert!(cx.debug_bounds("Fill field").is_none());
    press("Width field", cx);
    cx.simulate_input("50");
    cx.simulate_keystrokes("enter");
    assert_eq!(style(cx).to_string().matches("data").count(), 3);
    cx.simulate_keystrokes("secondary-z");
    assert_eq!(style(cx), connected);
    cx.simulate_keystrokes("secondary-s");
    let saved = Document::open(project.view()).unwrap();
    assert_eq!(saved.data_error(&path), None);

    // The same name with another type is not the same data.
    project.write(&code("String"));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    cx.run_until_parked();
    let error = view
        .1
        .read_with(cx, |document, _| document.data_error(&path));
    assert_eq!(error.unwrap(), "There is no color user.tint in Ready");
    for name in [
        "Fill disconnect",
        "Opacity disconnect",
        "Visible disconnect",
    ] {
        press(name, cx);
    }
    assert_eq!(style(cx), before);
}

#[gpui::test]
fn the_data_of_another_file_is_followed_too(cx: &mut TestAppContext) {
    let project = Project::new(
        "files",
        "use crate::user::User; enum Profile { Loading, Ready(User) }",
    );
    let user = project.0.join("src/user.rs");
    fs::write(project.0.join("src/lib.rs"), "mod profile; mod user;").unwrap();
    fs::write(&user, "pub struct User { pub tint: gpui::Hsla }").unwrap();
    let (view, cx) = open(&project, true, cx);
    mark(cx);
    click(at(1, 100., 70.), cx);
    press("Fill data", cx);
    press("user.tint", cx);
    let error = |cx: &mut VisualTestContext| {
        cx.executor()
            .advance_clock(std::time::Duration::from_secs(2));
        cx.run_until_parked();
        view.1
            .read_with(cx, |document, _| document.data_error(&[0, 1, 0]))
    };
    assert_eq!(error(cx), None);
    fs::write(&user, "pub struct User { pub color: gpui::Hsla }").unwrap();
    assert_eq!(error(cx).unwrap(), "There is no color user.tint in Ready");
    cx.simulate_keystrokes("secondary-s");

    // Half written since the view was opened, it is not known whether it is there.
    fs::write(&user, "pub struct User {").unwrap();
    let saved = Document::open(project.view()).unwrap();
    assert!(
        saved
            .state_error()
            .unwrap()
            .starts_with("src/user.rs is not Rust")
    );
    assert_eq!(saved.states().len(), 2);
    assert_eq!(saved.data_error(&[0, 1, 0]), None);
}
