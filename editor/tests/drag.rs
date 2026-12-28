//! Moving the nodes of a view with the mouse.

use std::collections::BTreeMap;

use gpui::{
    AppContext, Entity, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px, size,
};
use gpui_ve::{Catalog, Component, Content, Node};
use gpui_ve_editor::{Canvas, Document, Look, Tool};
use serde_json::{Value, from_value, json};

/// A box with this in it. Its size is its name.
fn sized(width: u32, height: u32, extra: Value) -> Value {
    let mut node = json!({
        "element": "div",
        "style": [{ "apply": ["flex_none", { "w": { "px": width } }, { "h": { "px": height } }] }],
    });
    let extra = extra.as_object().unwrap().clone();
    node.as_object_mut().unwrap().extend(extra);
    json!({ "node": node })
}

fn plain(width: u32, height: u32) -> Value {
    sized(width, height, json!({}))
}

fn container(width: u32, height: u32, layout: Value, children: &[Value]) -> Value {
    let mut extra = json!({ "slots": { "children": children } });
    if !layout.is_null() {
        extra["layout"] = layout;
    }
    sized(width, height, extra)
}

fn component(root: &Value) -> Component {
    from_value(json!({ "name": "View", "properties": [], "body": root["node"] })).unwrap()
}

/// With the corner of the screen in the one of the canvas, and as big as it is, so that the
/// numbers are the ones of the view.
fn look_at_corner(canvas: &Entity<Canvas>, cx: &mut VisualTestContext) {
    cx.run_until_parked();
    let look = Look {
        corner: point(px(0.), px(0.)),
        zoom: 1.,
    };
    canvas.update(cx, |canvas, cx| canvas.look_from(look, cx));
    cx.run_until_parked();
}

type View = (Entity<Document>, Entity<Canvas>);

fn open<'a>(root: &Value, cx: &'a mut TestAppContext) -> (View, &'a mut VisualTestContext) {
    let document = cx.new(|_| Document::new(component(root)));
    let shown = document.clone();
    let (canvas, cx) = cx.add_window_view(|_, cx| Canvas::new(shown, cx));
    cx.simulate_resize(size(px(800.), px(600.)));
    look_at_corner(&canvas, cx);
    ((document, canvas), cx)
}

type At = (f32, f32);

/// Presses and moves, without dropping it.
fn hold(from: At, to: At, cx: &mut VisualTestContext) {
    let [from, to] = [from, to].map(|(x, y)| point(px(x), px(y)));
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
}

fn drop_at((x, y): At, cx: &mut VisualTestContext) {
    cx.simulate_mouse_up(point(px(x), px(y)), MouseButton::Left, Modifiers::default());
}

/// `[x, y, width, height]` of the guide, and if it is a line.
fn guide(view: &View, cx: &mut VisualTestContext) -> Option<([f32; 4], bool)> {
    view.1.read_with(cx, |view, _| {
        let guide = view.target()?.guide;
        let b = guide.bounds;
        let numbers = [b.origin.x, b.origin.y, b.size.width, b.size.height];
        Some((numbers.map(f32::from), guide.is_line))
    })
}

/// The width of each node, with what is in it.
fn tree(node: &Node) -> String {
    let style = serde_json::to_value(&node.style).unwrap();
    let mut text = style[0]["apply"][1]["w"]["px"].to_string();
    let children: Vec<_> = node
        .children()
        .iter()
        .map(|content| match content {
            Content::Node(node) => tree(node),
            _ => "text".into(),
        })
        .collect();
    if !children.is_empty() {
        text += &format!("({})", children.join(" "));
    }
    text
}

fn after(view: &View, cx: &mut VisualTestContext) -> String {
    view.0.read_with(cx, |view, _| {
        let component = view.component();
        let catalog = Catalog {
            name: String::new(),
            version: String::new(),
            imports: Vec::new(),
            theme: BTreeMap::new(),
            components: vec![component.clone()],
        };
        let problems = catalog.check();
        assert!(problems.is_empty(), "{problems:?}");
        tree(component.node(&[]).unwrap())
    })
}

/// Drags, and returns the guide that was shown and how it ends.
fn drag(
    root: &Value,
    from: At,
    to: At,
    cx: &mut TestAppContext,
) -> (Option<([f32; 4], bool)>, String) {
    let (view, cx) = open(root, cx);
    hold(from, to, cx);
    let guide = guide(&view, cx);
    drop_at(to, cx);
    (guide, after(&view, cx))
}

fn place(view: &View, path: &[usize], cx: &mut VisualTestContext) -> Value {
    view.0.read_with(cx, |view, _| {
        serde_json::to_value(&view.component().node(path).unwrap().place).unwrap()
    })
}

#[gpui::test]
fn in_a_row_the_line_is_between_two(cx: &mut TestAppContext) {
    let row = json!({ "flex": { "gap_x": { "px": 10 } } });
    let root = container(
        300,
        100,
        row,
        &[plain(50, 40), plain(51, 40), plain(52, 40)],
    );
    // 50 is at 0, 51 at 60 and 52 at 121. It goes between the last two.
    let (guide, tree) = drag(&root, (20., 20.), (116., 20.), cx);
    assert_eq!(guide, Some(([114.5, 0., 3., 40.], true)));
    assert_eq!(tree, "300(51 50 52)");
}

#[gpui::test]
fn it_goes_to_the_start_and_to_the_end(cx: &mut TestAppContext) {
    let root = container(
        300,
        100,
        json!({ "flex": {} }),
        &[plain(50, 40), plain(51, 40)],
    );
    assert_eq!(drag(&root, (20., 20.), (250., 20.), cx).1, "300(51 50)");
    assert_eq!(drag(&root, (70., 20.), (3., 20.), cx).1, "300(51 50)");
    // Backwards, the first one is at the right.
    let root = container(
        300,
        100,
        json!({ "flex": { "direction": "row_reverse" } }),
        &[plain(50, 40), plain(51, 40)],
    );
    assert_eq!(drag(&root, (280., 20.), (20., 20.), cx).1, "300(51 50)");
}

#[gpui::test]
fn in_a_block_the_line_goes_across(cx: &mut TestAppContext) {
    let children = [json!({ "text": "a" }), plain(50, 40), plain(51, 40)];
    let root = container(300, 200, Value::Null, &children);
    let (guide, tree) = drag(&root, (20., 90.), (100., 2.), cx);
    let (bounds, is_line) = guide.unwrap();
    assert!(is_line);
    assert_eq!((bounds[1], bounds[3]), (0., 3.));
    assert_eq!(tree, "300(51 text 50)");
}

#[gpui::test]
fn it_goes_into_another_container_or_beside_it(cx: &mut TestAppContext) {
    let inner = container(100, 80, Value::Null, &[]);
    let root = container(300, 100, json!({ "flex": {} }), &[plain(50, 40), inner]);
    // In the middle it goes in, and the guide is the whole of it.
    let (guide, tree) = drag(&root, (20., 20.), (100., 40.), cx);
    assert_eq!(guide, Some(([50., 0., 100., 80.], false)));
    assert_eq!(tree, "300(100(50))");
    // At its right side it goes after it.
    assert_eq!(drag(&root, (20., 20.), (145., 40.), cx).1, "300(100 50)");
}

#[gpui::test]
fn dropping_it_where_it_is_changes_nothing(cx: &mut TestAppContext) {
    let root = container(
        300,
        100,
        json!({ "flex": {} }),
        &[plain(50, 40), plain(51, 40)],
    );
    let (view, cx) = open(&root, cx);
    // Over itself, next to itself and out of the view.
    for to in [(40., 20.), (55., 20.), (700., 500.)] {
        hold((20., 20.), to, cx);
        assert_eq!(guide(&view, cx), None);
        drop_at(to, cx);
        assert!(!view.0.read_with(cx, |view, _| view.is_changed()));
    }
}

/// Three columns of 100 and rows of 40, with space under them. The last box takes two columns.
fn grid() -> Value {
    let wide = sized(
        200,
        40,
        json!({ "place": { "cell": { "column_span": 2 } } }),
    );
    let layout = json!({ "grid": { "columns": 3, "gap_y": { "px": 10 } } });
    let mut grid = container(300, 200, layout, &[plain(100, 40), plain(101, 40), wide]);
    let style = grid["node"]["style"][0]["apply"].as_array_mut().unwrap();
    style.push(json!({ "pb": { "px": 110 } }));
    grid
}

#[gpui::test]
fn in_a_grid_it_takes_a_free_cell(cx: &mut TestAppContext) {
    let (view, cx) = open(&grid(), cx);
    // The first box, to the third column of the first row.
    hold((50., 20.), (250., 20.), cx);
    assert_eq!(guide(&view, cx), Some(([200., 0., 100., 40.], false)));
    drop_at((250., 20.), cx);
    assert_eq!(
        place(&view, &[0], cx),
        json!({ "cell": { "column": 3, "row": 1 } })
    );
    after(&view, cx);
    // It lands where the guide said.
    let area = view
        .1
        .read_with(cx, |view, cx| view.area(&[0, 0], cx))
        .unwrap();
    assert_eq!(area.bounds.origin, point(px(200.), px(0.)));
}

#[gpui::test]
fn in_a_grid_there_is_a_new_row_after_the_last(cx: &mut TestAppContext) {
    let (view, cx) = open(&grid(), cx);
    // The wide one, whose two columns don't fit from the third.
    hold((50., 70.), (290., 150.), cx);
    let (bounds, _) = guide(&view, cx).unwrap();
    assert_eq!(bounds, [100., 90., 200., 110.]);
    drop_at((290., 150.), cx);
    assert_eq!(
        place(&view, &[2], cx),
        json!({ "cell": { "column": 2, "row": 3, "column_span": 2 } })
    );
    after(&view, cx);
}

#[gpui::test]
fn in_a_grid_it_goes_before_what_is_in_a_cell(cx: &mut TestAppContext) {
    let (view, cx) = open(&grid(), cx);
    hold((50., 70.), (3., 20.), cx);
    assert_eq!(guide(&view, cx), Some(([0., 0., 3., 40.], true)));
    drop_at((3., 20.), cx);
    assert_eq!(after(&view, cx), "300(200 100 101)");
    assert_eq!(
        place(&view, &[0], cx),
        json!({ "cell": { "column_span": 2 } })
    );
}

#[gpui::test]
fn out_of_a_grid_it_has_no_cell(cx: &mut TestAppContext) {
    let root = container(400, 300, Value::Null, &[grid(), plain(50, 40)]);
    // The wide one goes after the grid, and then after the box.
    let (view, cx) = open(&root, cx);
    hold((50., 70.), (100., 280.), cx);
    drop_at((100., 280.), cx);
    assert_eq!(after(&view, cx), "400(300(100 101) 50 200)");
    assert_eq!(place(&view, &[2], cx), Value::Null);
}

#[gpui::test]
fn what_is_absolute_moves_freely_from_the_same_sides(cx: &mut TestAppContext) {
    let corner = json!({ "place": { "absolute": { "right": { "px": 10 }, "top": { "rem": 1 } } } });
    let mut root = container(300, 200, Value::Null, &[sized(40, 40, corner)]);
    root["node"]["style"][0]["apply"]
        .as_array_mut()
        .unwrap()
        .push(json!("border_2"));
    let (view, cx) = open(&root, cx);
    let before = view
        .1
        .read_with(cx, |view, cx| view.area(&[0, 0], cx))
        .unwrap()
        .bounds;
    hold((260., 30.), (240., 60.), cx);
    drop_at((240., 60.), cx);
    assert_eq!(
        place(&view, &[0], cx),
        json!({ "absolute": { "top": { "px": 46 }, "right": { "px": 30 } } })
    );
    cx.run_until_parked();
    let bounds = view
        .1
        .read_with(cx, |view, cx| view.area(&[0, 0], cx))
        .unwrap()
        .bounds;
    assert_eq!(bounds.origin - before.origin, point(px(-20.), px(30.)));
}

#[gpui::test]
fn a_container_covered_by_its_child_moves_when_it_is_selected(cx: &mut TestAppContext) {
    let inner = container(100, 80, Value::Null, &[plain(100, 80)]);
    let root = container(300, 100, json!({ "flex": {} }), &[inner, plain(50, 40)]);
    let (view, cx) = open(&root, cx);
    cx.simulate_click(point(px(50.), px(40.)), Modifiers::default());
    view.0.update(cx, |document, _| document.select_container());
    hold((50., 40.), (250., 20.), cx);
    drop_at((250., 20.), cx);
    assert_eq!(after(&view, cx), "300(50 100(100))");
    let selected = view.0.read_with(cx, |d, _| d.selected().unwrap().to_vec());
    assert_eq!(selected, [0, 1]);
}

#[gpui::test]
fn a_text_moves_when_it_is_selected(cx: &mut TestAppContext) {
    let children = [json!({ "text": "a" }), plain(50, 40), plain(51, 40)];
    let root = container(300, 200, Value::Null, &children);
    let (view, cx) = open(&root, cx);
    view.0.update(cx, |document, cx| {
        document.select(Some(vec![0, 0]));
        cx.notify();
    });
    cx.run_until_parked();
    hold((3., 5.), (100., 190.), cx);
    drop_at((100., 190.), cx);
    assert_eq!(after(&view, cx), "300(50 51 text)");
    assert_eq!(
        view.0.read_with(cx, |d, _| d.selected().unwrap().to_vec()),
        [0, 2]
    );
}

#[gpui::test]
fn from_farther_the_sides_are_still_of_the_view(cx: &mut TestAppContext) {
    let corner = json!({ "place": { "absolute": { "left": { "px": 10 }, "top": { "px": 10 } } } });
    let root = container(300, 200, Value::Null, &[sized(40, 40, corner)]);
    let (view, cx) = open(&root, cx);
    let look = Look {
        corner: point(px(100.), px(100.)),
        zoom: 0.5,
    };
    view.1.update(cx, |canvas, cx| canvas.look_from(look, cx));
    cx.run_until_parked();
    hold((110., 110.), (140., 120.), cx);
    drop_at((140., 120.), cx);
    assert_eq!(
        place(&view, &[0], cx),
        json!({ "absolute": { "top": { "px": 30 }, "left": { "px": 70 } } })
    );
}

fn names(view: &View, cx: &mut VisualTestContext) -> Vec<String> {
    view.0.read_with(cx, |document, _| {
        let components = document.components().iter();
        components.map(|component| component.name.clone()).collect()
    })
}

/// The width of the screen is the default one, 1280, so from a zoom of a half there is canvas at
/// its right.
fn from_farther<'a>(root: &Value, cx: &'a mut TestAppContext) -> (View, &'a mut VisualTestContext) {
    let (view, cx) = open(root, cx);
    let look = Look {
        corner: point(px(0.), px(0.)),
        zoom: 0.5,
    };
    view.1.update(cx, |canvas, cx| canvas.look_from(look, cx));
    cx.run_until_parked();
    (view, cx)
}

#[gpui::test]
fn a_node_goes_out_to_the_canvas_and_comes_back(cx: &mut TestAppContext) {
    let root = container(
        300,
        100,
        json!({ "flex": {} }),
        &[plain(50, 40), plain(51, 40)],
    );
    let (view, cx) = from_farther(&root, cx);
    hold((10., 10.), (710., 110.), cx);
    assert_eq!(guide(&view, cx), Some(([700., 100., 25., 20.], false)));
    drop_at((710., 110.), cx);
    assert_eq!(after(&view, cx), "300(51)");
    assert_eq!(names(&view, cx), ["View", "Frame"]);
    view.0.read_with(cx, |document, _| {
        let at = document.components()[1].at.unwrap();
        assert_eq!((at.x, at.y), (1400, 200));
        assert_eq!(document.selected(), Some(&[1][..]));
    });
    cx.run_until_parked();
    let area = view
        .1
        .read_with(cx, |view, cx| view.area(&[1], cx))
        .unwrap();
    assert_eq!(area.bounds.origin, point(px(700.), px(100.)));

    // To another place of the canvas, and then before the other one.
    hold((710., 110.), (720., 210.), cx);
    drop_at((720., 210.), cx);
    let at = view.0.read_with(cx, |d, _| d.components()[1].at.unwrap());
    assert_eq!((at.x, at.y), (1420, 400));
    cx.run_until_parked();
    hold((720., 210.), (2., 10.), cx);
    drop_at((2., 10.), cx);
    assert_eq!(after(&view, cx), "300(50 51)");
    assert_eq!(names(&view, cx), ["View"]);
}

#[gpui::test]
fn a_node_goes_from_one_component_to_another(cx: &mut TestAppContext) {
    let root = container(
        300,
        100,
        json!({ "flex": {} }),
        &[plain(200, 80), plain(51, 40)],
    );
    let (view, cx) = from_farther(&root, cx);
    for (from, to) in [((10., 10.), (680., 110.)), ((10., 10.), (720., 120.))] {
        hold(from, to, cx);
        drop_at(to, cx);
        cx.run_until_parked();
    }
    assert_eq!(after(&view, cx), "300");
    assert_eq!(names(&view, cx), ["View", "Frame"]);
    let other = view.0.read_with(cx, |document, _| {
        tree(document.components()[1].node(&[]).unwrap())
    });
    assert_eq!(other, "200(51)");
}

#[gpui::test]
fn a_frame_is_drawn_in_a_container_or_in_the_canvas(cx: &mut TestAppContext) {
    let root = container(
        300,
        100,
        json!({ "flex": {} }),
        &[plain(50, 40), plain(51, 40)],
    );
    let (view, cx) = from_farther(&root, cx);
    let draw = |from, to, cx: &mut VisualTestContext| {
        view.1
            .update(cx, |canvas, cx| canvas.use_tool(Some(Tool::Frame), cx));
        hold(from, to, cx);
        drop_at(to, cx);
        cx.run_until_parked();
    };
    draw((100., 10.), (120., 30.), cx);
    draw((700., 100.), (760., 130.), cx);
    draw((720., 200.), (720., 200.), cx);
    let json = |path: &[usize], cx: &mut VisualTestContext| {
        view.0.read_with(cx, |document, _| {
            serde_json::to_value(&document.node(path).unwrap().style[0].apply).unwrap()
        })
    };
    assert_eq!(names(&view, cx), ["View", "Frame", "Frame2"]);
    let size = |width, height| json!([{ "w": { "px": width } }, { "h": { "px": height } }, { "bg": "#d4d4d8" }]);
    assert_eq!(json(&[0, 2], cx), size(40, 40));
    assert_eq!(json(&[1], cx), size(120, 60));
    assert_eq!(json(&[2], cx), size(100, 100));
    assert_eq!(view.1.read_with(cx, |canvas, _| canvas.tool()), None);
}

#[gpui::test]
fn the_sides_of_what_is_selected_change_its_size(cx: &mut TestAppContext) {
    let root = container(
        300,
        100,
        json!({ "flex": {} }),
        &[plain(50, 40), plain(51, 40)],
    );
    let (view, cx) = from_farther(&root, cx);
    cx.simulate_click(point(px(10.), px(10.)), Modifiers::default());
    cx.run_until_parked();
    // Its corner is at 25, 20.
    hold((26., 21.), (36., 31.), cx);
    assert_eq!(guide(&view, cx), None);
    drop_at((36., 31.), cx);
    cx.run_until_parked();
    let area = view
        .1
        .read_with(cx, |view, cx| view.area(&[0, 0], cx))
        .unwrap();
    assert_eq!(area.bounds.size, size(px(35.), px(30.)));
    // Only the right one.
    hold((36., 10.), (46., 25.), cx);
    drop_at((46., 25.), cx);
    cx.run_until_parked();
    let area = view
        .1
        .read_with(cx, |view, cx| view.area(&[0, 0], cx))
        .unwrap();
    assert_eq!(area.bounds.size, size(px(45.), px(30.)));
}
