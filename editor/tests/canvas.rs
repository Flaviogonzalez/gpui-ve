//! Where GPUI puts each node of a view, and what a click selects.

use gpui::{
    AppContext, Bounds, Entity, Modifiers, MouseButton, Pixels, ScrollDelta, ScrollEvent,
    TestAppContext, VisualTestContext, point, px, size,
};
use gpui_ve::Component;
use gpui_ve_editor::{Canvas, Document, Look, describe, notes};
use serde_json::{Value, from_value, json};

fn view(properties: Value, body: Value) -> Component {
    let view = json!({ "name": "View", "properties": properties, "body": body,
        "screen": { "width": 800, "height": 600 } });
    from_value(view).unwrap()
}

/// A box of this size.
fn sized(width: u32, height: u32, extra: Value) -> Value {
    let mut node = json!({
        "element": "div",
        "style": [{ "apply": ["flex_none", { "w": { "px": width } }, { "h": { "px": height } }] }],
    });
    node.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    node
}

fn numbers(b: Bounds<Pixels>) -> [f32; 4] {
    [b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from)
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

/// The path in the view, from the whole canvas.
fn in_view(path: &[usize]) -> Vec<usize> {
    [&[0], path].concat()
}

/// `[x, y, width, height]` of each node, by its path. It goes through the same way as a user:
/// selecting must not move anything, so it is measured with a node selected.
fn positions(view: Component, paths: &[&[usize]], cx: &mut TestAppContext) -> Vec<[f32; 4]> {
    assert!(
        notes(std::slice::from_ref(&view)).is_empty(),
        "{:?}",
        notes(std::slice::from_ref(&view))
    );
    let document = cx.new(|_| Document::new(view));
    let (view, cx) = cx.add_window_view(|_, cx| Canvas::new(document, cx));
    cx.simulate_resize(size(px(800.), px(600.)));
    look_at_corner(&view, cx);
    let bounds = |path: &&[usize]| {
        cx.run_until_parked();
        let area = view
            .read_with(cx, |view, cx| view.area(&in_view(path), cx))
            .unwrap();
        cx.simulate_click(area.bounds.center(), Modifiers::default());
        cx.run_until_parked();
        let after = view
            .read_with(cx, |view, cx| view.area(&in_view(path), cx))
            .unwrap();
        assert_eq!(area, after);
        numbers(area.bounds)
    };
    paths.iter().map(bounds).collect()
}

const CHILDREN: &[&[usize]] = &[&[0], &[1], &[2]];

/// A container of 300 by 200 with this layout, and these boxes in it.
fn container(layout: Value, children: &[Value]) -> Component {
    let children: Vec<_> = children.iter().map(|c| json!({ "node": c })).collect();
    let mut extra = json!({ "slots": { "children": children } });
    if !layout.is_null() {
        extra["layout"] = layout;
    }
    view(json!([]), sized(300, 200, extra))
}

#[gpui::test]
fn a_column_centers_across(cx: &mut TestAppContext) {
    let layout =
        json!({ "flex": { "direction": "column", "align": "center", "gap_y": { "px": 10 } } });
    let children = [sized(100, 20, json!({})), sized(50, 30, json!({}))];
    assert_eq!(
        positions(container(layout, &children), &CHILDREN[..2], cx),
        [[100., 0., 100., 20.], [125., 30., 50., 30.]]
    );
}

#[gpui::test]
fn a_row_puts_the_space_between(cx: &mut TestAppContext) {
    let layout = json!({ "flex": { "justify": "between" } });
    let children = [
        sized(50, 20, json!({})),
        sized(50, 20, json!({})),
        sized(50, 20, json!({})),
    ];
    assert_eq!(
        positions(container(layout, &children), CHILDREN, cx),
        [
            [0., 0., 50., 20.],
            [125., 0., 50., 20.],
            [250., 0., 50., 20.]
        ]
    );
}

#[gpui::test]
fn a_cell_takes_the_columns_it_says(cx: &mut TestAppContext) {
    let layout = json!({ "grid": { "columns": 3, "gap_x": { "px": 30 } } });
    let cell = json!({
        "element": "div",
        "place": { "cell": { "column": 2, "column_span": 2 } },
        "style": [{ "apply": [{ "h": { "px": 20 } }] }],
    });
    assert_eq!(
        positions(container(layout, &[cell]), &CHILDREN[..1], cx),
        [[110., 0., 190., 20.]]
    );
}

#[gpui::test]
fn a_block_stacks_and_an_absolute_goes_to_its_corner(cx: &mut TestAppContext) {
    let corner =
        json!({ "place": { "absolute": { "right": { "px": 5 }, "bottom": { "px": 5 } } } });
    let children = [
        sized(50, 20, json!({})),
        sized(50, 20, json!({})),
        sized(40, 40, corner),
    ];
    assert_eq!(
        positions(container(Value::Null, &children), CHILDREN, cx),
        [
            [0., 0., 50., 20.],
            [0., 20., 50., 20.],
            [255., 155., 40., 40.]
        ]
    );
}

#[gpui::test]
fn it_is_drawn_at_rest_with_the_defaults(cx: &mut TestAppContext) {
    let properties = json!([
        { "name": "size", "kind": "value", "type": { "choice": ["small", "large"] }, "default": "large" },
    ]);
    let height = |height: u32| json!([{ "h": { "px": height } }]);
    let body = json!({
        "element": "div",
        "style": [
            { "if": [{ "is": ["size", "small"] }], "apply": height(10) },
            { "if": [{ "is": ["size", "large"] }], "apply": height(40) },
            { "if": ["hover"], "apply": height(90) },
        ],
    });
    assert_eq!(
        positions(view(properties, body), &[&[]], cx),
        [[0., 0., 800., 40.]]
    );
}

#[test]
fn what_is_not_drawn_is_said() {
    let body = json!({
        "element": "div",
        "style": [{ "apply": ["font_bold", { "bg": { "theme": "color.primary" } }] }],
        "slots": { "children": [{ "node": { "element": "Button" } }] },
    });
    let notes: Vec<_> = notes(&[view(json!([]), body)]).into_iter().collect();
    assert_eq!(
        notes,
        [
            "GPUI has no style method `font_bold` that takes nothing",
            "`Button` is not drawn, only its place",
            "`bg` uses `color.primary` of the theme, which is not read yet",
        ]
    );
}

#[test]
fn the_view_of_the_repository_is_drawn_whole() {
    let json = include_str!("../../views/profile.json");
    let view: Component = serde_json::from_str(json).unwrap();
    assert!(notes(std::slice::from_ref(&view)).is_empty());
}

/// The path of what a click selects, and how its container is described.
fn click(view: Component, at: &[(f32, f32)], cx: &mut TestAppContext) -> Vec<(Vec<usize>, String)> {
    let document = cx.new(|_| Document::new(view));
    let shown = document.clone();
    let (canvas, cx) = cx.add_window_view(|_, cx| Canvas::new(shown, cx));
    cx.simulate_resize(size(px(800.), px(600.)));
    look_at_corner(&canvas, cx);
    let click = |(x, y): &(f32, f32)| {
        cx.simulate_click(point(px(*x), px(*y)), Modifiers::default());
        cx.run_until_parked();
        document.read_with(cx, |document, _| {
            let path = document.selected().map(|path| path[1..].to_vec());
            let container = document.container().filter(|path| !path.is_empty());
            let container = container.map(|path| {
                let node = document.node(path).unwrap();
                describe(node.layout.as_ref())
            });
            (path.unwrap_or(vec![99]), container.unwrap_or_default())
        })
    };
    at.iter().map(click).collect()
}

#[gpui::test]
fn a_click_selects_the_deepest_node_and_its_container(cx: &mut TestAppContext) {
    let inner = json!([{ "node": sized(20, 20, json!({})) }]);
    let row = json!({ "layout": { "flex": {} }, "slots": { "children": inner } });
    let layout = json!({ "grid": { "columns": 3 } });
    let view = container(layout, &[sized(60, 40, row)]);
    let at = [(10., 10.), (50., 10.), (10., 100.), (500., 100.)];
    assert_eq!(
        click(view, &at, cx),
        [
            (vec![0, 0], "flex row".to_owned()),
            (vec![0], "grid, 3 columns".to_owned()),
            (vec![], String::new()),
            // Out of the view, so nothing is selected.
            (vec![99], String::new()),
        ]
    );
}

#[gpui::test]
fn a_click_selects_what_is_on_top(cx: &mut TestAppContext) {
    let corner = json!({ "place": { "absolute": { "top": { "px": 0 }, "left": { "px": 0 } } } });
    let children = [sized(50, 20, json!({})), sized(20, 20, corner)];
    let block = |path| (path, "block".to_owned());
    assert_eq!(
        click(
            container(Value::Null, &children),
            &[(10., 10.), (40., 10.)],
            cx
        ),
        [block(vec![1]), block(vec![0])]
    );
}

#[gpui::test]
fn a_click_doesnt_reach_what_is_hidden(cx: &mut TestAppContext) {
    let inner = json!([{ "node": sized(200, 20, json!({})) }]);
    let mut clip = sized(50, 20, json!({ "slots": { "children": inner } }));
    clip["style"][0]["apply"]
        .as_array_mut()
        .unwrap()
        .push(json!("overflow_hidden"));
    let selected = click(
        container(Value::Null, &[clip]),
        &[(10., 10.), (100., 10.)],
        cx,
    );
    assert_eq!(selected[0].0, [0, 0]);
    assert_eq!(selected[1].0, [0; 0]);
}

fn bounds(canvas: &Entity<Canvas>, path: &[usize], cx: &mut VisualTestContext) -> [f32; 4] {
    cx.run_until_parked();
    numbers(
        canvas
            .read_with(cx, |canvas, cx| canvas.area(&in_view(path), cx))
            .unwrap()
            .bounds,
    )
}

#[gpui::test]
fn everything_is_smaller_from_farther(cx: &mut TestAppContext) {
    let child = json!({
        "element": "div",
        "style": [{ "apply": [
            "border_2", { "p": { "rem": 1 } }, { "ml": { "px": 20 } }, { "w": { "relative": 0.5 } },
        ] }],
        "slots": { "children": [{ "node": sized(40, 20, json!({})) }] },
    });
    let view = container(Value::Null, &[child]);
    let (canvas, cx) = cx.add_window_view(|_, cx| {
        let document = cx.new(|_| Document::new(view));
        Canvas::new(document, cx)
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    look_at_corner(&canvas, cx);
    let paths: [&[usize]; 3] = [&[], &[0], &[0, 0]];
    let whole = paths.map(|path| bounds(&canvas, path, cx));
    assert_eq!(whole[1], [20., 0., 150., 56.]);
    let look = Look {
        corner: point(px(100.), px(50.)),
        zoom: 0.5,
    };
    canvas.update(cx, |canvas, cx| canvas.look_from(look, cx));
    for (path, [x, y, width, height]) in paths.into_iter().zip(whole) {
        let half = [100. + x / 2., 50. + y / 2., width / 2., height / 2.];
        assert_eq!(bounds(&canvas, path, cx), half);
    }
}

#[gpui::test]
fn the_canvas_moves_and_gets_nearer(cx: &mut TestAppContext) {
    let view = container(Value::Null, &[]);
    let (canvas, cx) = cx.add_window_view(|_, cx| {
        let document = cx.new(|_| Document::new(view));
        Canvas::new(document, cx)
    });
    cx.simulate_resize(size(px(800.), px(600.)));
    cx.run_until_parked();
    // At first all of the screen is seen, in the middle of the window, which was bigger.
    let look = canvas.read_with(cx, |canvas, _| canvas.look()).unwrap();
    assert_eq!((look.corner, look.zoom), (point(px(560.), px(240.)), 1.));

    look_at_corner(&canvas, cx);
    let scroll = |modifiers, cx: &mut VisualTestContext| {
        cx.simulate_event(ScrollEvent {
            position: point(px(100.), px(100.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(-60.))),
            modifiers,
            ..Default::default()
        });
        cx.run_until_parked();
    };
    scroll(Modifiers::default(), cx);
    assert_eq!(bounds(&canvas, &[], cx), [0., -60., 300., 200.]);
    // What is under the pointer stays there.
    let modifiers = cx.update(|_, cx| Modifiers::secondary_key(cx));
    scroll(modifiers, cx);
    let [x, y, width, _] = bounds(&canvas, &[], cx);
    let zoom = width / 300.;
    assert!(zoom < 0.9);
    assert!(((100. - x) / zoom - 100.).abs() < 1.);
    assert!(((100. - y) / zoom - 160.).abs() < 1.);

    // Around the view, the button moves the canvas.
    let [from, to] = [point(px(600.), px(400.)), point(px(630.), px(390.))];
    cx.simulate_mouse_down(from, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_move(to, MouseButton::Left, Modifiers::default());
    cx.simulate_mouse_up(to, MouseButton::Left, Modifiers::default());
    let [new_x, new_y, ..] = bounds(&canvas, &[], cx);
    assert!((new_x - x - 30.).abs() < 0.1 && (new_y - y + 10.).abs() < 0.1);
}
