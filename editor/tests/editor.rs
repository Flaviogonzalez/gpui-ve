//! The whole window: the keys, the panels, and saving.

use gpui::{Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size};
use gpui_ve::{Component, Destination};
use gpui_ve_editor::{Document, Editor, Look};
use serde_json::{from_value, json};

/// A row with two boxes, and one more in the first, which covers it.
fn component() -> Component {
    let sized = |children| {
        json!({ "node": {
            "element": "div",
            "style": [{ "apply": ["flex_none", { "w": { "px": 100 } }, { "h": { "px": 80 } }] }],
            "slots": { "children": children },
        } })
    };
    from_value(json!({
        "name": "View",
        "properties": [],
        "body": {
            "element": "div",
            "layout": { "flex": {} },
            "style": [{ "apply": ["size_full"] }],
            "slots": { "children": [sized(json!([sized(json!([]))])), sized(json!([]))] },
        },
    }))
    .unwrap()
}

fn open(document: Document, cx: &mut TestAppContext) -> (Entity<Editor>, &mut VisualTestContext) {
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(document, window, cx));
    // High enough for all the panel to be in sight.
    cx.simulate_resize(size(px(1200.), px(1800.)));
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

fn selected(editor: &Entity<Editor>, cx: &mut VisualTestContext) -> Option<Vec<usize>> {
    editor.read_with(cx, |editor, cx| {
        let selected = editor.document().read(cx).selected();
        selected.map(<[usize]>::to_vec)
    })
}

fn in_view(path: &[usize]) -> Vec<usize> {
    [&[0], path].concat()
}

fn center(
    editor: &Entity<Editor>,
    path: &[usize],
    cx: &mut VisualTestContext,
) -> gpui::Point<gpui::Pixels> {
    let area = editor.read_with(cx, |editor, cx| {
        editor.canvas().read(cx).area(&in_view(path), cx)
    });
    area.unwrap().bounds.center()
}

#[gpui::test]
fn escape_goes_up_to_the_container(cx: &mut TestAppContext) {
    let (editor, cx) = open(Document::new(component()), cx);
    let at = center(&editor, &[0, 0], cx);
    cx.simulate_click(at, Modifiers::default());
    for expected in [
        Some(vec![0, 0, 0]),
        Some(vec![0, 0]),
        Some(vec![0]),
        None,
        None,
    ] {
        assert_eq!(selected(&editor, cx), expected);
        cx.simulate_keystrokes("escape");
    }
}

#[gpui::test]
fn escape_cancels_what_is_being_dragged(cx: &mut TestAppContext) {
    let (editor, cx) = open(Document::new(component()), cx);
    let (from, to) = (center(&editor, &[1], cx), center(&editor, &[0, 0], cx));
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    let has_target = |cx: &mut VisualTestContext| {
        editor.read_with(cx, |editor, cx| editor.canvas().read(cx).target().is_some())
    };
    assert!(has_target(cx));
    cx.simulate_keystrokes("escape");
    assert!(!has_target(cx));
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    let document = editor.read_with(cx, |editor, _| editor.document().clone());
    assert!(!document.read_with(cx, |document, _| document.is_changed()));
    assert_eq!(selected(&editor, cx), Some(vec![0, 1]));
}

#[gpui::test]
fn a_row_of_the_tree_selects_its_node(cx: &mut TestAppContext) {
    let (editor, cx) = open(Document::new(component()), cx);
    // Under the bar and the title of the panel, each row is 28 high. The second one is the box
    // that can't be reached in the canvas.
    let row = |index: usize| point(px(100.), px(45. + 48. + 8. + 28. * (index as f32 + 0.5)));
    for (index, path) in [vec![0], vec![0, 0], vec![0, 0, 0], vec![0, 1]]
        .into_iter()
        .enumerate()
    {
        cx.simulate_click(row(index), Modifiers::default());
        assert_eq!(selected(&editor, cx), Some(path));
    }
    // Around the view.
    cx.simulate_click(point(px(262.), px(300.)), Modifiers::default());
    assert_eq!(selected(&editor, cx), None);
}

#[gpui::test]
fn it_is_saved_and_asks_before_closing(cx: &mut TestAppContext) {
    let file = std::env::temp_dir().join(format!("gpui-ve-{}.json", std::process::id()));
    let (editor, cx) = open(Document::new(component()).with_file(&file), cx);
    let document = editor.read_with(cx, |editor, _| editor.document().clone());
    assert!(cx.simulate_close());

    let to = Destination {
        container: vec![0],
        index: 0,
        place: None,
    };
    document.update(cx, |document, cx| {
        document.move_node(&[0, 1], to);
        cx.notify();
    });
    cx.run_until_parked();
    assert_eq!(cx.window_title().as_deref(), Some("• View"));
    assert!(!cx.simulate_close());
    cx.simulate_prompt_answer("Cancel");
    cx.run_until_parked();
    assert!(document.read_with(cx, |document, _| document.is_changed()));

    cx.simulate_keystrokes("secondary-s");
    assert_eq!(cx.window_title().as_deref(), Some("View"));
    assert!(cx.simulate_close());
    let saved = Document::open(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(saved.component().node(&[0]).unwrap().children().len(), 0);
    assert_eq!(saved.component().node(&[1]).unwrap().children().len(), 1);
}

/// Clicks what has this name in the panel of the right.
fn press(name: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(name).unwrap_or_else(|| panic!("no {name}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
}

/// What the selected node says, in JSON.
fn said(editor: &Entity<Editor>, cx: &mut VisualTestContext) -> serde_json::Value {
    editor.read_with(cx, |editor, cx| {
        let node = editor.document().read(cx).selected_node().unwrap();
        serde_json::to_value(node).unwrap()
    })
}

#[gpui::test]
fn a_field_changes_the_node_when_it_is_finished(cx: &mut TestAppContext) {
    let (editor, cx) = open(Document::new(component()), cx);
    let at = center(&editor, &[1], cx);
    cx.simulate_click(at, Modifiers::default());

    press("Width field", cx);
    cx.simulate_keystrokes("2 5 0");
    let widths = |cx: &mut VisualTestContext| {
        let area = editor.read_with(cx, |editor, cx| editor.canvas().read(cx).area(&[0, 1], cx));
        f32::from(area.unwrap().bounds.size.width)
    };
    assert_eq!(widths(cx), 100.);
    cx.simulate_keystrokes("enter");
    assert_eq!(widths(cx), 250.);

    // Clicking somewhere else finishes it too, and the arrows change it at once.
    press("Width field", cx);
    cx.simulate_keystrokes("9 backspace 6 0");
    press("Fill field", cx);
    assert_eq!(widths(cx), 60.);
    cx.simulate_keystrokes("f f 0 0 0 0 enter");
    press("Width field", cx);
    cx.simulate_keystrokes("shift-up down");
    assert_eq!(widths(cx), 69.);
    cx.simulate_keystrokes("escape");
    let style = json!([{ "apply": ["flex_none", { "h": { "px": 80 } }, { "bg": "#ff0000" }, { "w": { "px": 69 } }] }]);
    assert_eq!(said(&editor, cx)["style"], style);

    // What is not a value changes nothing.
    press("Width field", cx);
    cx.simulate_keystrokes("x enter");
    assert_eq!(said(&editor, cx)["style"], style);
}

#[gpui::test]
fn another_layout_places_the_children_at_once(cx: &mut TestAppContext) {
    let (editor, cx) = open(Document::new(component()), cx);
    let origin = |path: &[usize], cx: &mut VisualTestContext| {
        let area = editor.read_with(cx, |editor, cx| {
            editor.canvas().read(cx).area(&in_view(path), cx)
        });
        let origin = area.unwrap().bounds.origin;
        (f32::from(origin.x), f32::from(origin.y))
    };
    let (x, y) = origin(&[], cx);
    assert_eq!(origin(&[1], cx), (x + 100., y));
    let at = center(&editor, &[0, 0], cx);
    cx.simulate_click(at, Modifiers::default());
    cx.simulate_keystrokes("escape escape");
    press("↓", cx);
    assert_eq!(origin(&[1], cx), (x, y + 80.));
    press("distribute", cx);
    press("End", cx);
    assert_eq!(origin(&[1], cx).0, x);
    assert!(origin(&[0], cx).1 > y + 300.);
    press("Grid", cx);
    assert!(origin(&[1], cx).0 > x + 200.);
    assert_eq!(origin(&[1], cx).1, y);

    // Three changes, one after another.
    cx.simulate_keystrokes("secondary-z secondary-z secondary-z");
    assert_eq!(origin(&[1], cx), (x + 100., y));
    let document = editor.read_with(cx, |editor, _| editor.document().clone());
    assert!(!document.read_with(cx, |document, _| document.is_changed()));
    cx.simulate_keystrokes("secondary-shift-z");
    assert_eq!(origin(&[1], cx), (x, y + 80.));
}

#[gpui::test]
fn what_becomes_absolute_stays_where_it_was(cx: &mut TestAppContext) {
    let (editor, cx) = open(Document::new(component()), cx);
    let at = center(&editor, &[1], cx);
    cx.simulate_click(at, Modifiers::default());
    press("Absolute", cx);
    let place = json!({ "absolute": { "top": { "px": 0 }, "left": { "px": 100 } } });
    assert_eq!(said(&editor, cx)["place"], place);
    assert_eq!(center(&editor, &[1], cx), at);
    press("In order", cx);
    assert_eq!(said(&editor, cx).get("place"), None);
}

#[gpui::test]
fn a_template_changes_the_screen(cx: &mut TestAppContext) {
    let (editor, cx) = open(Document::new(component()), cx);
    let document = editor.read_with(cx, |editor, _| editor.document().clone());
    document.update(cx, |document, cx| {
        document.select(Some(vec![0]));
        cx.notify();
    });
    cx.run_until_parked();
    let screen = |cx: &mut VisualTestContext| {
        document.read_with(cx, |document, _| {
            let screen = document.component().screen;
            screen.map(|screen| (screen.width, screen.height))
        })
    };
    press("template", cx);
    press("Phone", cx);
    assert_eq!(screen(cx), Some((390, 844)));
    // It is seen whole again, and the root takes all of it.
    let look = editor.read_with(cx, |editor, cx| editor.canvas().read(cx).look());
    let area = editor.read_with(cx, |editor, cx| editor.canvas().read(cx).area(&[0], cx));
    let width = f32::from(area.unwrap().bounds.size.width);
    assert!((width - 390. * look.unwrap().zoom).abs() < 1.);

    press("ScreenWidth field", cx);
    cx.simulate_keystrokes("5 0 0 enter");
    assert_eq!(screen(cx), Some((500, 844)));
    press("ScreenWidth field", cx);
    cx.simulate_keystrokes("0 enter");
    assert_eq!(screen(cx), Some((500, 844)));
    cx.simulate_keystrokes("secondary-z secondary-z");
    assert_eq!(screen(cx), None);
}

#[gpui::test]
fn a_double_click_writes_a_text(cx: &mut TestAppContext) {
    let mut view = serde_json::to_value(component()).unwrap();
    view["body"]["slots"]["children"][1] = json!({ "text": "Hello" });
    let (editor, cx) = open(Document::new(from_value(view).unwrap()), cx);
    let at = center(&editor, &[1], cx);
    cx.simulate_event(gpui::MouseDownEvent {
        position: at,
        button: MouseButton::Left,
        click_count: 2,
        ..Default::default()
    });
    cx.run_until_parked();
    assert_eq!(selected(&editor, cx), Some(vec![0, 1]));
    cx.simulate_keystrokes("B y e enter");
    let text = editor.read_with(cx, |editor, cx| {
        let component = editor.document().read(cx).component();
        serde_json::to_value(component.content(&[1]).unwrap()).unwrap()
    });
    assert_eq!(text, json!({ "text": "Bye" }));
}

#[gpui::test]
fn the_keys_create_copy_and_delete(cx: &mut TestAppContext) {
    let (editor, cx) = open(Document::new(component()), cx);
    let document = editor.read_with(cx, |editor, _| editor.document().clone());
    let names = |cx: &mut VisualTestContext| {
        document.read_with(cx, |document, _| {
            let components = document.components().iter();
            let names = components.map(|component| component.name.clone());
            names.collect::<Vec<_>>()
        })
    };
    // Under the screen, which is 800 high.
    let under = point(px(400.), px(1000.));
    cx.simulate_keystrokes("t");
    cx.simulate_click(under, Modifiers::default());
    cx.run_until_parked();
    cx.simulate_keystrokes("H i enter");
    assert_eq!(selected(&editor, cx), Some(vec![1, 0]));
    let text = document.read_with(cx, |document, _| {
        let content = document.components()[1].content(&[0]).unwrap();
        serde_json::to_value(content).unwrap()
    });
    assert_eq!(text, json!({ "text": "Hi" }));

    // The whole component, twice, and one with another name.
    cx.simulate_keystrokes("escape secondary-d");
    assert_eq!(names(cx), ["View", "Text", "Text2"]);
    press("Name field", cx);
    cx.simulate_keystrokes("C a r d enter");
    assert_eq!(names(cx), ["View", "Text", "Card"]);
    // It is not deleted while its name is written, nor called as another one.
    press("Name field", cx);
    cx.simulate_keystrokes("T e x t x backspace enter");
    assert_eq!(names(cx), ["View", "Text", "Card"]);
    cx.simulate_keystrokes("delete");
    assert_eq!(names(cx), ["View", "Text"]);
    assert_eq!(selected(&editor, cx), None);

    // The view stays, and what is in it doesn't.
    let at = center(&editor, &[1], cx);
    cx.simulate_click(at, Modifiers::default());
    cx.simulate_keystrokes("backspace");
    assert_eq!(selected(&editor, cx), Some(vec![0]));
    cx.simulate_keystrokes("backspace");
    assert_eq!(names(cx), ["View", "Text"]);
    let count = document.read_with(cx, |document, _| {
        document.node(&[0]).unwrap().children().len()
    });
    assert_eq!(count, 1);
}

#[gpui::test]
fn what_is_around_the_view_is_saved_with_it(cx: &mut TestAppContext) {
    let file = std::env::temp_dir().join(format!("gpui-ve-around-{}.json", std::process::id()));
    let (editor, cx) = open(Document::new(component()).with_file(&file), cx);
    cx.simulate_keystrokes("f");
    cx.simulate_click(point(px(400.), px(1000.)), Modifiers::default());
    cx.run_until_parked();
    cx.simulate_keystrokes("secondary-s");
    assert_eq!(selected(&editor, cx), Some(vec![1]));
    let saved = Document::open(&file).unwrap();
    std::fs::remove_file(&file).unwrap();
    assert_eq!(saved.components().len(), 2);
    assert!(saved.components()[1].at.is_some());
}

#[gpui::test]
fn the_sections_say_the_rest_of_the_style(cx: &mut TestAppContext) {
    let (editor, cx) = open(Document::new(component()), cx);
    let at = center(&editor, &[1], cx);
    cx.simulate_click(at, Modifiers::default());
    press("Italic", cx);
    press("Under", cx);
    press("Dashed", cx);
    press("shadow", cx);
    press("Large", cx);
    press("LineHeight field", cx);
    cx.simulate_keystrokes("1 . 5 enter");
    press("MarginLeft field", cx);
    cx.simulate_keystrokes("- 8 enter");
    press("Fill field", cx);
    cx.simulate_keystrokes("r g b a ( 0 , 0 , 0 , 0 . 5 ) enter");
    press("FontFamily field", cx);
    cx.simulate_keystrokes("A r i a l enter");
    let style = json!([{ "apply": [
        "flex_none", { "w": { "px": 100 } }, { "h": { "px": 80 } },
        "italic", "underline", "border_dashed", "shadow_lg",
        { "line_height": { "relative": 1.5 } }, { "ml": { "px": -8 } }, { "bg": "#00000080" },
        { "font_family": { "text": "Arial" } },
    ] }]);
    assert_eq!(said(&editor, cx)["style"], style);
    // And back.
    press("Normal", cx);
    press("None", cx);
    press("Solid", cx);
    press("shadow", cx);
    press("2XS", cx);
    let said = said(&editor, cx)["style"].to_string();
    for gone in ["italic", "underline", "dashed", "shadow_lg"] {
        assert!(!said.contains(gone), "{said}");
    }
    assert!(said.contains("shadow_2xs"));
}
