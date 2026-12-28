//! Components with copies, which change with them.

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size};
use gpui_ve::{Catalog, Destination, Spot};
use gpui_ve_editor::{Document, Editor, Look};
use serde_json::{Value, from_value, json};

fn node(element: &str, style: Value, children: Value) -> Value {
    let mut node = json!({ "element": element, "style": [{ "apply": style }] });
    if children != json!([]) {
        node["slots"] = json!({ "children": children });
    }
    json!({ "node": node })
}

fn copy_of(name: &str) -> Value {
    json!({ "node": { "element": name } })
}

fn component(name: &str, at: [i32; 2], body: Value) -> Value {
    let at = json!({ "x": at[0], "y": at[1] });
    json!({ "name": name, "properties": [], "at": at, "body": body["node"] })
}

/// A column in the view with these children, and what is around it.
fn document(children: Value, around: Value) -> Document {
    let view = json!({
        "name": "View",
        "properties": [],
        "body": {
            "element": "div",
            "layout": { "flex": { "direction": "column" } },
            "style": [{ "apply": ["size_full"] }],
            "slots": { "children": children },
        },
    });
    let mut components = vec![view];
    components.extend(around.as_array().unwrap().iter().cloned());
    let json = json!({ "name": "View", "components": components });
    let name = format!("gpui-ve-copies-{:?}.json", std::thread::current().id());
    let file = std::env::temp_dir().join(name.replace(['(', ')'], ""));
    std::fs::write(&file, json.to_string()).unwrap();
    let document = Document::open(&file);
    std::fs::remove_file(&file).unwrap();
    document.unwrap()
}

fn card() -> Value {
    let style = json!([{ "w": { "px": 200 } }, { "h": { "px": 60 } }, { "bg": "#ff0000" }]);
    component(
        "Card",
        [0, 900],
        node("div", style, json!([{ "text": "Hi" }])),
    )
}

fn said(document: &Document, path: &[usize]) -> Value {
    serde_json::to_value(document.node(path).unwrap()).unwrap()
}

fn into(container: &[usize], index: usize) -> Destination {
    Destination {
        container: container.to_vec(),
        index,
        place: None,
    }
}

fn open(document: Document, cx: &mut TestAppContext) -> (Entity<Editor>, &mut VisualTestContext) {
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(document, window, cx));
    cx.simulate_resize(size(px(1900.), px(1800.)));
    cx.run_until_parked();
    let look = Look {
        corner: point(px(20.), px(40.)),
        zoom: 1.,
    };
    let canvas = editor.read_with(cx, |editor, _| editor.canvas().clone());
    canvas.update(cx, |canvas, cx| canvas.look_from(look, cx));
    cx.run_until_parked();
    (editor, cx)
}

fn bounds(
    editor: &Entity<Editor>,
    path: &[usize],
    cx: &mut VisualTestContext,
) -> gpui::Bounds<gpui::Pixels> {
    let area = editor.read_with(cx, |editor, cx| editor.canvas().read(cx).area(path, cx));
    area.unwrap_or_else(|| panic!("{path:?} is not drawn"))
        .bounds
}

fn press(name: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(name).unwrap_or_else(|| panic!("no {name}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
}

fn drag(
    from: gpui::Point<gpui::Pixels>,
    to: gpui::Point<gpui::Pixels>,
    cx: &mut VisualTestContext,
) {
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
}

#[gpui::test]
fn all_the_copies_change_with_the_component(cx: &mut TestAppContext) {
    // One is wider, and that is only of it. One is in another component.
    let wide = node("Card", json!([{ "w": { "px": 300 } }]), json!([]));
    let frame = component(
        "Frame",
        [600, 900],
        node("div", json!([]), json!([copy_of("Card")])),
    );
    let document = document(json!([copy_of("Card"), wide]), json!([card(), frame]));
    let (editor, cx) = open(document, cx);
    let size = |path: &[usize], cx: &mut VisualTestContext| {
        let size = bounds(&editor, path, cx).size;
        (f32::from(size.width), f32::from(size.height))
    };
    assert_eq!(size(&[0, 0], cx), (200., 60.));
    assert_eq!(size(&[0, 1], cx), (300., 60.));

    let at = bounds(&editor, &[1], cx).center();
    cx.simulate_click(at, Modifiers::default());
    for (field, keys) in [
        ("Width field", "2 5 0 enter"),
        ("Height field", "9 0 enter"),
    ] {
        press(field, cx);
        cx.simulate_keystrokes(keys);
    }
    assert_eq!(size(&[1], cx), (250., 90.));
    assert_eq!(size(&[0, 0], cx), (250., 90.));
    assert_eq!(size(&[0, 1], cx), (300., 90.));
    assert_eq!(size(&[2, 0], cx), (250., 90.));

    // A copy is one thing: what is in it is of the component.
    let inside = bounds(&editor, &[0, 0], cx).origin + point(px(5.), px(8.));
    cx.simulate_click(inside, Modifiers::default());
    let document = editor.read_with(cx, |editor, _| editor.document().clone());
    let selected = document.read_with(cx, |it, _| it.selected().map(<[usize]>::to_vec));
    assert_eq!(selected, Some(vec![0, 0]));
    press("Go to component", cx);
    let selected = document.read_with(cx, |it, _| it.selected().map(<[usize]>::to_vec));
    assert_eq!(selected, Some(vec![1]));
}

#[gpui::test]
fn a_div_is_made_a_component_and_nothing_moves(cx: &mut TestAppContext) {
    let filled = node(
        "div",
        json!([{ "h": { "px": 50 } }]),
        json!([{ "text": "Hi" }]),
    );
    let half = node(
        "div",
        json!([{ "w": { "relative": 0.5 } }, { "h": { "px": 40 } }]),
        json!([]),
    );
    let (editor, cx) = open(document(json!([filled, half]), json!([])), cx);
    for (index, root) in [(0, 1), (1, 2)] {
        let before = bounds(&editor, &[0, index], cx);
        cx.simulate_click(before.center(), Modifiers::default());
        press("Make component", cx);
        assert_eq!(bounds(&editor, &[0, index], cx), before);
        // Apart it has no container, and it is as big.
        assert_eq!(bounds(&editor, &[root], cx).size, before.size);
    }
    let document = editor.read_with(cx, |editor, _| editor.document().clone());
    document.read_with(cx, |document, _| {
        let names: Vec<_> = document
            .components()
            .iter()
            .map(|it| &it.name[..])
            .collect();
        assert_eq!(names, ["View", "Component", "Component2"]);
        assert_eq!(said(document, &[0, 0])["element"], "Component");
        // The second one is under the first.
        let y = |root: usize| document.components()[root].at.unwrap().y;
        assert_eq!((y(1), y(2)), (960, 1170));
    });
    cx.simulate_keystrokes("secondary-z secondary-z");
    assert!(!document.read_with(cx, |document, _| document.is_changed()));
}

#[gpui::test]
fn a_component_with_copies_is_dragged_as_one_more(cx: &mut TestAppContext) {
    let (editor, cx) = open(document(json!([copy_of("Card")]), json!([card()])), cx);
    let from = bounds(&editor, &[1], cx).center();
    let view = bounds(&editor, &[0], cx);
    let to = point(view.center().x, view.top() + px(300.));
    drag(from, to, cx);
    let document = editor.read_with(cx, |editor, _| editor.document().clone());
    document.read_with(cx, |document, _| {
        assert_eq!(document.components().len(), 2);
        assert_eq!(document.copies(1), 2);
        assert_eq!(document.selected(), Some(&[0, 1][..]));
    });
    // Not in one of its copies: it goes beside it.
    let to = bounds(&editor, &[0, 0], cx).center();
    drag(from, to, cx);
    assert_eq!(document.read_with(cx, |document, _| document.copies(1)), 3);
    // And a copy doesn't go in its own component.
    let copy = bounds(&editor, &[0, 0], cx).center();
    drag(copy, from, cx);
    document.read_with(cx, |document, _| {
        assert_eq!(document.copies(1), 3);
        assert_eq!(document.node(&[1]).unwrap().children().len(), 1);
    });
}

#[test]
fn without_copies_it_goes_back_in() {
    let mut document = document(json!([]), json!([card()]));
    assert!(document.move_node(&[1], into(&[0], 0)));
    assert_eq!(document.components().len(), 1);
    assert_eq!(said(&document, &[0, 0])["element"], "div");
}

#[test]
fn nothing_is_made_of_itself() {
    let inner = component(
        "Frame",
        [600, 900],
        node("div", json!([]), json!([copy_of("Card")])),
    );
    let mut document = document(json!([copy_of("Frame")]), json!([card(), inner]));
    // In itself, and through another one.
    assert!(!document.move_node(&[2, 0], into(&[1], 0)));
    assert!(!document.move_node(&[2], into(&[1], 0)));
    assert!(!document.is_changed());

    let own = component(
        "Own",
        [0, 0],
        node("div", json!([]), json!([copy_of("Own")])),
    );
    let catalog = json!({ "name": "Own", "components": [own] });
    let problems = from_value::<Catalog>(catalog).unwrap().check();
    assert!(
        problems[0].message.contains("made of itself"),
        "{problems:?}"
    );
}

#[test]
fn a_new_name_is_in_all_the_copies() {
    let mut document = document(json!([copy_of("Card")]), json!([card()]));
    document.select(Some(vec![1]));
    let name = |to: &'static str| {
        move |component: &mut gpui_ve::Component, _: &[usize]| {
            component.name = to.into();
            Some(())
        }
    };
    assert!(document.edit(name("Tile")));
    assert_eq!(said(&document, &[0, 0])["element"], "Tile");
    assert!(!document.edit(name("View")));
    assert!(!document.edit(name("div")));
    assert_eq!(said(&document, &[0, 0])["element"], "Tile");
    document.undo();
    assert_eq!(said(&document, &[0, 0])["element"], "Card");
}

#[test]
fn deleting_the_component_leaves_the_copies_as_they_are() {
    let mut copy = node("Card", json!([{ "bg": "#00ff00" }]), json!([]));
    copy["node"]["place"] = json!({ "absolute": { "top": { "px": 5 } } });
    let mut document = document(json!([copy, copy_of("Card")]), json!([card()]));
    document.select(Some(vec![0, 1]));
    assert!(document.detach());
    assert_eq!(document.copies(1), 1);
    document.select(Some(vec![1]));
    assert!(document.delete());
    assert_eq!(document.components().len(), 1);
    let left = said(&document, &[0, 0]);
    assert_eq!(left["element"], "div");
    assert_eq!(left["place"], json!({ "absolute": { "top": { "px": 5 } } }));
    assert_eq!(left["slots"]["children"], json!([{ "text": "Hi" }]));
    // What it said is still over what the component did.
    assert_eq!(left["style"][1]["apply"], json!([{ "bg": "#00ff00" }]));
    document.undo();
    assert_eq!(document.copies(1), 1);
}

#[test]
fn a_copy_taken_out_says_no_size_that_it_has() {
    let mut document = document(json!([copy_of("Card")]), json!([card()]));
    let to = Destination {
        container: vec![],
        index: 0,
        place: from_value(json!({ "absolute": { "top": { "px": 0 }, "left": { "px": 900 } } }))
            .unwrap(),
    };
    assert!(document.take_out(&[0, 0], to, [200., 60.]));
    assert_eq!(said(&document, &[2]), json!({ "element": "Card" }));
}

#[test]
fn the_data_of_a_state_stays_in_the_copy() {
    let filled = node(
        "div",
        json!([{ "h": { "px": 9 } }, { "bg": { "data": "user.color" } }]),
        json!([]),
    );
    let named = node("div", json!([]), json!([{ "data": "user.name" }]));
    let mut document = document(json!([filled, named]), json!([]));
    let at = Spot { x: 0, y: 900 };
    document.select(Some(vec![0, 0]));
    assert!(document.make_component(at, [100., 9.]));
    let style = |document: &Document, path: &[usize]| said(document, path)["style"].to_string();
    assert!(style(&document, &[0, 0]).contains("user.color"));
    assert!(!style(&document, &[1]).contains("user.color"));

    // Inside of it there is no way to say it yet.
    document.select(Some(vec![0, 1]));
    assert!(document.why_not_component().unwrap().contains("data"));
    assert!(!document.make_component(at, [100., 9.]));
}

/// What a node shows in its first place, with the copy it is in.
fn texts(document: &Document, path: &[usize]) -> Value {
    said(document, path)["properties"].clone()
}

#[gpui::test]
fn each_copy_says_its_own_text(cx: &mut TestAppContext) {
    let children = json!([copy_of("Card"), copy_of("Card")]);
    let (editor, cx) = open(document(children, json!([card()])), cx);
    let document = editor.read_with(cx, |editor, _| editor.document().clone());
    let select = |path: &[usize], cx: &mut VisualTestContext| {
        let path = path.to_vec();
        document.update(cx, |document, cx| {
            document.select(Some(path));
            cx.notify();
        });
        cx.run_until_parked();
    };
    select(&[1, 0], cx);
    press("Of each one", cx);
    // It is still written in the component, for the copies that don't say theirs.
    press("Text field", cx);
    cx.simulate_keystrokes("O k enter");
    select(&[0, 1], cx);
    press("TextOfCopy(0) field", cx);
    cx.simulate_keystrokes("S a v e enter");
    document.read_with(cx, |document, _| {
        assert_eq!(document.components()[1].default_text("hi"), Some("Ok"));
        assert_eq!(texts(document, &[0, 0]), Value::Null);
        let own = json!({ "hi": { "literal": "Save" } });
        assert_eq!(texts(document, &[0, 1]), own);
    });

    // On its own, each one says what it said.
    for (index, text) in [(0, "Ok"), (1, "Save")] {
        select(&[0, index], cx);
        press("Detach", cx);
        document.read_with(cx, |document, _| {
            let children = &said(document, &[0, index])["slots"]["children"];
            assert_eq!(children, &json!([{ "text": text }]));
        });
        cx.simulate_keystrokes("secondary-z");
    }

    // The same again, so there is nothing that a copy can say.
    select(&[1, 0], cx);
    press("The same", cx);
    document.read_with(cx, |document, _| {
        assert_eq!(texts(document, &[0, 1]), Value::Null);
        assert!(document.components()[1].properties.is_empty());
        assert_eq!(
            said(document, &[1])["slots"]["children"],
            json!([{ "text": "Ok" }])
        );
    });
    cx.simulate_keystrokes("secondary-z");
    document.read_with(cx, |document, _| {
        assert_ne!(texts(document, &[0, 1]), Value::Null);
    });
}

#[test]
fn a_text_that_is_gone_is_not_asked_for() {
    let mut document = document(json!([copy_of("Card")]), json!([card()]));
    document.select(Some(vec![1, 0]));
    assert!(document.set_text_of_copy(true));
    assert!(document.delete());
    assert!(document.components()[1].properties.is_empty());
    document.undo();
    // Out of the component there is no such property, so it is a text again.
    assert!(document.move_node(&[1, 0], into(&[0], 0)));
    let content = document.component().content(&[0]).unwrap();
    assert_eq!(
        serde_json::to_value(content).unwrap(),
        json!({ "text": "Hi" })
    );
    assert!(document.components()[1].properties.is_empty());
}

#[test]
fn a_component_goes_back_in_with_its_texts() {
    let mut document = document(json!([]), json!([card()]));
    document.select(Some(vec![1, 0]));
    assert!(document.set_text_of_copy(true));
    assert!(document.move_node(&[1], into(&[0], 0)));
    let children = &said(&document, &[0, 0])["slots"]["children"];
    assert_eq!(children, &json!([{ "text": "Hi" }]));
}

#[gpui::test]
fn nothing_goes_in_what_is_locked(cx: &mut TestAppContext) {
    let sized = |children| {
        let style = json!([{ "w": { "px": 300 } }, { "h": { "px": 200 } }]);
        node("div", style, children)
    };
    let small = || {
        node(
            "div",
            json!([{ "w": { "px": 50 } }, { "h": { "px": 40 } }]),
            json!([]),
        )
    };
    let children = json!([sized(json!([small(), small()])), small()]);
    let (editor, cx) = open(document(children, json!([])), cx);
    let document = editor.read_with(cx, |editor, _| editor.document().clone());
    let count = |path: &[usize], cx: &mut VisualTestContext| {
        document.read_with(cx, |document, _| {
            document.node(path).unwrap().children().len()
        })
    };
    press("lock [0, 0]", cx);
    // The padlock is at the end of its row.
    let lock = cx.debug_bounds("lock [0, 0]").unwrap();
    cx.simulate_click(
        point(lock.right() - px(8.), lock.center().y),
        Modifiers::default(),
    );
    assert!(document.read_with(cx, |document, _| document.is_locked(&[0, 0])));

    // Beside it, and not in it.
    let from = bounds(&editor, &[0, 1], cx).center();
    let middle = bounds(&editor, &[0, 0], cx).center();
    drag(from, middle, cx);
    let locked = document.read_with(cx, |document, _| {
        let children = 0..document.node(&[0]).unwrap().children().len();
        children
            .map(|index| vec![0, index])
            .find(|path| document.is_locked(path))
    });
    let locked = locked.unwrap();
    assert_eq!((count(&[0], cx), count(&locked, cx)), (2, 2));
    cx.simulate_keystrokes("f");
    cx.simulate_click(middle, Modifiers::default());
    assert_eq!((count(&[0], cx), count(&[0, 0], cx)), (3, 0));
    cx.simulate_keystrokes("secondary-z");

    // What is in it can be put in another order, goes out, and has a lock of its own.
    let inner = |index: usize| [&locked[..], &[index]].concat();
    document.update(cx, |document, _| {
        assert!(document.move_node(&inner(0), into(&locked, 2)));
        assert!(document.insert(gpui_ve::Content::Text("In".into()), into(&inner(0), 0)));
        assert!(!document.insert(gpui_ve::Content::Text("No".into()), into(&locked, 0)));
        document.select(Some(inner(0)));
        assert!(!document.duplicate());
        assert!(document.move_node(&inner(0), into(&[0], 0)));
    });
}
