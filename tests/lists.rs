//! Colors and lists, whose items can have elements and more items.

use gpui_ve::{Catalog, Color, Type};
use serde_json::{Value, from_value, json};

/// A tree whose items have a color and an icon, and a list of more items.
fn item() -> Value {
    json!([
        { "name": "label", "kind": "value", "type": "text", "required": true },
        { "name": "color", "kind": "value", "type": "color" },
        { "name": "icon", "kind": "slot", "many": false },
        { "name": "children", "kind": "value", "type": "nested" },
    ])
}

fn write() -> Value {
    json!({
        "create": "Item::new({label})",
        "write": {
            "label": { "as": "argument", "code": "{value}" },
            "color": { "as": "method", "code": ".color({value})" },
            "icon": { "as": "child", "code": ".icon({element})" },
            "children": { "as": "nested", "code": ".child({item})" },
        },
    })
}

/// What is wrong with the description of the tree, and with a view that gives it these items.
fn problems(item: Value, write: Value, items: Value) -> Vec<String> {
    let catalog: Catalog = from_value(json!({
        "name": "test", "version": "0", "imports": [],
        "components": [
            {
                "name": "Tree",
                "properties": [{ "name": "items", "kind": "value", "type": { "list": item } }],
                "code": {
                    "create": "Tree::new()",
                    "write": { "items": { "as": "items", "code": ".items(vec![{items}])", "item": write } },
                },
            },
            {
                "name": "View", "properties": [],
                "body": { "element": "Tree", "properties": { "items": { "literal": items } } },
            },
        ],
    }))
    .unwrap();
    catalog.check().into_iter().map(|p| p.message).collect()
}

#[test]
fn a_color_is_written_with_its_opacity() {
    let code = |text| Color::parse(text).map(Color::code);
    assert_eq!(code("#3366ff").as_deref(), Some("rgba(0x3366ffff)"));
    assert_eq!(code("#3366ff80").as_deref(), Some("rgba(0x3366ff80)"));
    for wrong in ["3366ff", "#36f", "#+366ff", "#3366fg", "red"] {
        assert!(!Type::Color.accepts(&json!(wrong)), "{wrong}");
    }
}

#[test]
fn items_can_have_elements_and_more_items() {
    let items = json!([
        { "label": "src", "children": [
            { "label": "read", "children": [{ "label": "mod.rs", "color": "#ff0000" }] },
        ] },
        { "label": "docs", "icon": { "node": { "element": "div" } } },
    ]);
    assert_eq!(problems(item(), write(), items), [""; 0]);
}

#[test]
fn a_wrong_item_is_found_at_any_depth() {
    let doesnt_fit = "what `items` of `Tree` receives doesn't fit";
    for wrong in [
        json!([{ "color": "#ff0000" }]),
        json!([{ "label": "a", "size": 1 }]),
        json!([{ "label": "a", "icon": "text" }]),
        json!([{ "label": "a", "children": [{ "label": "b", "children": [{ "label": 1 }] }] }]),
    ] {
        assert_eq!(
            problems(item(), write(), wrong.clone()),
            [doesnt_fit],
            "{wrong}"
        );
    }
    let missing = json!([{ "label": "a", "children": [
        { "label": "b", "icon": { "node": { "element": "Icon" } } },
    ] }]);
    assert_eq!(
        problems(item(), write(), missing),
        ["the body uses `Icon`, which is not in the catalog"]
    );
}

#[test]
fn an_item_is_checked_like_a_component() {
    let mut code = write();
    code["write"].as_object_mut().unwrap().remove("color");
    code["create"] = json!("Item::new({name})");
    assert_eq!(
        problems(item(), code, json!([])),
        [
            "in the items of `items`: `label` is an argument, but `create` has no place for it",
            "in the items of `items`: nothing says how to write `color`",
            "in the items of `items`: nothing fills `{name}` in `create`",
        ]
    );
    let event = json!([{ "name": "on_click", "kind": "event" }]);
    let code = json!({
        "create": "Item::new()",
        "write": { "on_click": { "as": "method", "code": ".on_click({handler})" } },
    });
    assert_eq!(
        problems(event, code, json!([])),
        ["in the items of `items`: `on_click` is a event, and an item only has values and slots"]
    );
}
