//! Lengths, layouts and places, in a view that is only a body.

use gpui_ve::{Catalog, Layout, Length, Node, Place, Type, Unit};
use serde_json::{Value, from_value, json};

/// What is wrong with a view whose body is this.
fn problems(body: Value) -> Vec<String> {
    let catalog: Catalog = from_value(json!({
        "name": "test", "version": "0", "imports": [], "theme": {},
        "components": [{ "name": "View", "properties": [], "body": body }],
    }))
    .unwrap();
    catalog.check().into_iter().map(|p| p.message).collect()
}

fn layout(json: Value) -> String {
    from_value::<Layout>(json).unwrap().code()
}

fn place(json: Value) -> String {
    from_value::<Place>(json).unwrap().code()
}

#[test]
fn a_length_only_fits_where_its_unit_does() {
    let pixels = Type::Length(vec![Unit::Px]);
    assert!(pixels.accepts(&json!({ "px": 200 })));
    for wrong in [
        json!(200),
        json!("auto"),
        json!({ "rem": 2 }),
        json!({ "px": "200" }),
    ] {
        assert!(!pixels.accepts(&wrong), "{wrong}");
    }
    assert!(Type::Length(vec![Unit::Auto]).accepts(&json!("auto")));
    assert!(Type::Duration.accepts(&json!({ "ms": 300 })));
    assert!(!Type::Duration.accepts(&json!(300)));
    assert_eq!(Length::Relative(0.5).code(), "relative(0.5)");
}

#[test]
fn a_layout_is_written_with_the_methods_of_gpui() {
    assert_eq!(layout(json!({ "flex": {} })), ".flex()");
    assert_eq!(
        layout(json!({ "flex": {
            "direction": "column", "justify": "between", "align": "center",
            "gap_x": { "px": 8 }, "gap_y": { "px": 8 },
        } })),
        ".flex().flex_col().justify_between().items_center().gap(px(8.0))"
    );
    assert_eq!(
        layout(json!({ "grid": { "columns": 3, "gap_y": { "rem": 1 } } })),
        ".grid().grid_cols(3).gap_y(rems(1.0))"
    );
}

#[test]
fn the_span_of_a_cell_is_written_before_its_start() {
    assert_eq!(
        place(json!({ "cell": { "column": 2, "column_span": 2, "row": 1 } })),
        ".col_span(2).col_start(2).row_start(1)"
    );
    assert_eq!(
        place(json!({ "absolute": { "left": { "px": 24 }, "top": { "relative": 0.5 } } })),
        ".absolute().top(relative(0.5)).left(px(24.0))"
    );
}

#[test]
fn a_view_with_every_layout_is_right_and_survives_being_written() {
    let body = json!({
        "element": "div",
        "layout": { "grid": { "columns": 3, "rows": 2, "gap_x": { "px": 8.0 } } },
        "style": [{ "apply": [{ "w": "auto" }, { "p": { "px": 12.0 } }, { "opacity": 0.5 }] }],
        "slots": { "children": [
            { "node": { "element": "div", "place": { "cell": { "column": 2, "column_span": 2 } } } },
            { "node": {
                "element": "div",
                "layout": { "flex": { "direction": "column" } },
                "place": { "absolute": { "right": { "px": 4.0 } } },
            } },
        ] },
    });
    let node: Node = from_value(body.clone()).unwrap();
    assert_eq!(serde_json::to_value(node).unwrap(), body);
    assert_eq!(problems(body), [""; 0]);
}

#[test]
fn a_wrong_measure_in_a_style_is_found() {
    let body = json!({
        "element": "div",
        "style": [{ "apply": [
            { "h": 36 }, { "p": "auto" }, { "opacity": { "px": 1 } }, { "w": "#ffffff" },
        ] }],
    });
    assert_eq!(
        problems(body),
        [
            "`h` takes a length, with its unit",
            "`p` can't be auto()",
            "`opacity` doesn't take a length",
            "`w` takes a length, with its unit",
        ]
    );
}

#[test]
fn a_layout_hidden_in_the_style_is_found() {
    let body = json!({
        "element": "div",
        "style": [{ "apply": ["flex", "gap_2", { "left": { "px": 4 } }, "flex_1"] }],
    });
    let hidden = |name| {
        format!("`{name}` is in the style, and it goes in the layout or the place of the node")
    };
    assert_eq!(problems(body), ["flex", "gap_2", "left"].map(hidden));
}

#[test]
fn a_cell_has_to_be_inside_a_grid() {
    let inside = |layout: Value, cell: Value| {
        problems(json!({
            "element": "div", "layout": layout,
            "slots": { "children": [{ "node": { "element": "div", "place": { "cell": cell } } }] },
        }))
    };
    assert_eq!(
        inside(json!({ "flex": {} }), json!({ "column": 1 })),
        ["`div` has a cell, but it is not in a grid"]
    );
    let grid = json!({ "grid": { "columns": 3 } });
    assert_eq!(
        inside(grid.clone(), json!({ "column": 3, "column_span": 2 })),
        ["a cell reaches the column 4, and the grid has 3"]
    );
    assert_eq!(
        inside(grid.clone(), json!({ "row": 0 })),
        ["the rows of a cell start at 1, and it takes at least one"]
    );
    // The rows were not limited.
    assert_eq!(inside(grid, json!({ "row": 9 })), [""; 0]);
}
