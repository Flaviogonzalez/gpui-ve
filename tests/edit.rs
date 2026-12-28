//! Moving a node in a body.

use gpui_ve::{Cell, Component, Content, Destination, Node, Place};
use serde_json::json;

/// `a` has `b` and `c`, and after it goes `d`. Their names are the texts in them.
fn component() -> Component {
    let leaf =
        |name| json!({ "node": { "element": "div", "slots": { "children": [{ "text": name }] } } });
    serde_json::from_value(json!({
        "name": "View",
        "properties": [],
        "body": { "element": "div", "slots": { "children": [
            { "node": { "element": "div", "slots": { "children": [{ "text": "a" }, leaf("b"), leaf("c")] } } },
            leaf("d"),
        ] } },
    }))
    .unwrap()
}

fn names(node: &Node) -> String {
    let name = |content: &Content| match content {
        Content::Node(node) => format!("({})", names(node)),
        Content::Text(text) => text.clone(),
        _ => unreachable!(),
    };
    node.children().iter().map(name).collect()
}

fn to(container: &[usize], index: usize) -> Destination {
    Destination {
        container: container.to_vec(),
        index,
        place: None,
    }
}

#[test]
fn a_node_moves_and_says_where_it_is() {
    for (from, to, path, expected) in [
        // In the same container, forwards and backwards.
        (&[0, 1][..], to(&[0], 3), &[0, 2][..], "(a(c)(b))(d)"),
        (&[0, 2], to(&[0], 0), &[0, 0], "((c)a(b))(d)"),
        // Where it already is.
        (&[0, 1], to(&[0], 1), &[0, 1], "(a(b)(c))(d)"),
        (&[0, 1], to(&[0], 2), &[0, 1], "(a(b)(c))(d)"),
        // A text.
        (&[0, 0], to(&[], 1), &[1], "((b)(c))a(d)"),
        // Out of its container, and into another.
        (&[0, 1], to(&[], 0), &[0], "(b)(a(c))(d)"),
        (&[1], to(&[0, 2], 1), &[0, 2, 1], "(a(b)(c(d)))"),
        // Into one that is after it, whose path changes when it leaves.
        (&[0], to(&[1], 0), &[0, 0], "((a(b)(c))d)"),
        (&[0, 1], to(&[0, 2], 0), &[0, 1, 0], "(a((b)c))(d)"),
    ] {
        let mut component = component();
        assert_eq!(component.move_node(from, to).as_deref(), Some(path));
        assert_eq!(names(component.node(&[]).unwrap()), expected);
        assert!(component.content(path).is_some());
    }
}

#[test]
fn a_node_doesnt_go_where_it_cant() {
    for (from, to) in [
        (&[][..], to(&[0], 0)),
        // Inside itself.
        (&[0], to(&[0], 0)),
        (&[0], to(&[0, 1], 0)),
        // Out of the end, and what is not there.
        (&[0], to(&[], 3)),
        (&[7], to(&[], 0)),
        (&[0], to(&[7], 0)),
    ] {
        let mut component = component();
        assert_eq!(component.move_node(from, to), None);
        assert_eq!(names(component.node(&[]).unwrap()), "(a(b)(c))(d)");
    }
}

#[test]
fn the_place_is_the_one_of_the_destination() {
    let mut component = component();
    let cell = Place::Cell(Cell::default());
    let destination = Destination {
        place: Some(cell.clone()),
        ..to(&[], 0)
    };
    let path = component.move_node(&[1], destination).unwrap();
    assert_eq!(component.node(&path).unwrap().place, Some(cell));
    let path = component.move_node(&path, to(&[], 2)).unwrap();
    assert_eq!(component.node(&path).unwrap().place, None);
}

#[test]
fn whole_numbers_are_written_as_they_were_read() {
    let json = include_str!("../views/profile.json");
    let component: Component = serde_json::from_str(json).unwrap();
    let written = serde_json::to_string(&component).unwrap();
    assert!(written.contains(r#"{"px":16}"#));
    assert!(!written.contains(".0"));
}

#[test]
fn a_new_layout_keeps_the_cells_that_fit() {
    let mut component: Component = serde_json::from_value(json!({
        "name": "View",
        "properties": [],
        "body": {
            "element": "div",
            "layout": { "grid": { "columns": 4 } },
            "slots": { "children": [
                { "node": { "element": "div", "place": { "cell": { "column": 4, "row": 2 } } } },
                { "node": { "element": "div", "place": { "cell": { "column_span": 3 } } } },
                { "node": { "element": "div", "place": { "absolute": { "top": { "px": 1 } } } } },
            ] },
        },
    }))
    .unwrap();
    let mut places = |layout| {
        let layout = serde_json::from_value(layout).unwrap();
        component.set_layout(&[], layout).unwrap();
        let place = |index| component.node(&[index]).unwrap().place.clone();
        serde_json::to_value([place(0), place(1), place(2)]).unwrap()
    };
    let absolute = json!({ "absolute": { "top": { "px": 1 } } });
    assert_eq!(
        places(json!({ "grid": { "columns": 2 } })),
        json!([
            { "cell": { "column": 2, "row": 2 } },
            { "cell": { "column_span": 2 } },
            absolute
        ])
    );
    assert_eq!(places(json!({ "flex": {} })), json!([null, null, absolute]));
}
