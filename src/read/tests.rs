use serde_json::json;

use super::*;

/// Reads `components` out of these modules, written as `("components::button", "code")`.
fn read(modules: &[(&str, &str)]) -> (Vec<Component>, Vec<Skipped>) {
    let mut source = Source::default();
    source.crates.insert("gpui".to_owned());
    // The folders they are in, which nothing here looks inside.
    for folder in ["components", "headless"] {
        source.add(vec![folder.to_owned()], Vec::new());
    }
    for (name, code) in modules {
        let name = name.split("::").map(str::to_owned).collect();
        source.add(name, syn::parse_str::<syn::File>(code).unwrap().items);
    }
    describe(&source, "components")
}

/// The only component, as JSON.
fn read_one(modules: &[(&str, &str)]) -> Value {
    let (components, skipped) = read(modules);
    assert_eq!(skipped, []);
    assert_eq!(components.len(), 1);
    json!(components[0])
}

#[test]
fn a_default_is_found_through_the_unstyled_component() {
    let button = read_one(&[
        (
            "components::button",
            "use crate::headless::button;
            #[derive(IntoElement)]
            pub struct Button { base: button::Button }
            impl Button {
                pub fn new() -> Self { Self { base: button::Button::new() } }
                pub fn disabled(mut self, disabled: bool) -> Self {
                    self.base = self.base.disabled(disabled);
                    self
                }
            }",
        ),
        (
            "headless::button",
            "pub struct Button { off: bool }
            impl Button {
                pub fn new() -> Self { Self { off: true } }
                pub fn disabled(mut self, disabled: bool) -> Self { self.off = disabled; self }
            }",
        ),
    ]);
    assert_eq!(button["properties"][0]["default"], json!(true));
}

#[test]
fn a_measure_keeps_its_unit() {
    let toast = read_one(&[(
        "components::toast",
        "#[derive(IntoElement)]
        pub struct Toast { width: Pixels, inset: Length, timeout: Option<Duration> }
        impl Toast {
            pub fn new() -> Self {
                Self { width: px(320.), inset: auto(), timeout: Some(Duration::from_secs(5)) }
            }
            pub fn width(mut self, width: Pixels) -> Self { self.width = width; self }
            pub fn inset(mut self, inset: impl Into<Length>) -> Self { self.inset = inset.into(); self }
            pub fn timeout(mut self, timeout: Option<Duration>) -> Self { self.timeout = timeout; self }
        }",
    )]);
    let of = |index: usize| {
        let property = &toast["properties"][index];
        (property["type"].clone(), property["default"].clone())
    };
    assert_eq!(of(0), (json!({ "length": ["px"] }), json!({ "px": 320.0 })));
    let units = json!({ "length": ["px", "rem", "relative", "auto"] });
    assert_eq!(of(1), (units, json!("auto")));
    assert_eq!(of(2), (json!("duration"), json!({ "ms": 5000 })));
    assert_eq!(
        toast["code"]["write"]["timeout"]["code"],
        ".timeout(Some({value}))"
    );
}

#[test]
fn an_enum_of_another_crate_is_a_choice() {
    let bar = read_one(&[
        ("gpui", "pub use geometry::*; pub use style::*;"),
        // `geometry` goes through `style` first, and finds nothing. The root still has to look.
        (
            "gpui::geometry",
            "use crate::style::other::*; use crate::*;",
        ),
        (
            "gpui::style",
            "use super::*; pub struct Pixels(f32); pub enum Side { Left, Right }",
        ),
        ("gpui::style::other", "pub struct Other;"),
        (
            "components::bar",
            "use gpui::{Pixels, Side, prelude::*};
            #[derive(IntoElement)]
            pub struct Bar { side: Side, other: Option<Side>, width: Pixels }
            impl Bar {
                pub fn new() -> Self { Self { side: Side::Right, other: None, width: px(4.) } }
                pub fn side(mut self, side: Side) -> Self { self.side = side; self }
                pub fn other(mut self, other: Option<Side>) -> Self { self.other = other; self }
                pub fn width(mut self, width: Pixels) -> Self { self.width = width; self }
            }",
        ),
    ]);
    let side = &bar["properties"][0];
    assert_eq!(side["type"], json!({ "choice": ["left", "right"] }));
    assert_eq!(side["default"], "right");
    assert_eq!(bar["properties"][1]["default"], Value::Null);
    let write = &bar["code"]["write"];
    assert_eq!(write["side"]["code"]["left"], ".side(Side::Left)");
    assert_eq!(write["other"]["code"]["left"], ".other(Some(Side::Left))");
    assert_eq!(bar["properties"][2]["type"], json!({ "length": ["px"] }));
    // `Side` comes with `gpui::*`.
    assert_eq!(
        bar["code"]["imports"],
        json!(["crate::components::bar::Bar"])
    );
}

#[test]
fn a_closure_is_a_slot_only_if_it_returns_an_element() {
    let (components, skipped) = read(&[(
        "components::card",
        "#[derive(IntoElement)]
        pub struct Card;
        impl Card {
            pub fn new() -> Self { Self }
            pub fn body<E: IntoElement>(mut self, body: impl Fn(&mut Window, &mut App) -> E + 'static) -> Self { self }
            pub fn title<E>(mut self, title: impl FnOnce(bool) -> E) -> Self where E: IntoElement { self }
            pub fn icon(mut self, icon: impl Fn() -> AnyElement + 'static) -> Self { self }
            pub fn check(mut self, check: impl Fn(&str) -> bool + 'static) -> Self { self }
            pub fn map<T: Clone>(mut self, map: impl Fn(&str) -> T + 'static) -> Self { self }
        }",
    )]);
    let card = json!(components[0]);
    let write = &card["code"]["write"];
    assert_eq!(write["body"]["code"], ".body(move |_, _| {children})");
    assert_eq!(write["body"]["child"], "{element}");
    assert_eq!(write["title"]["code"], ".title(move |_| {children})");
    assert_eq!(write["icon"]["code"], ".icon(move || {children})");
    assert_eq!(write["icon"]["child"], "{element}.into_any_element()");
    let skipped: Vec<_> = skipped.iter().map(Skipped::to_string).collect();
    assert_eq!(
        skipped,
        [
            "Card.check: `check` is a closure that returns `bool`",
            "Card.map: `map` is a closure that returns `T`",
        ]
    );
}

#[test]
fn a_method_that_adds_is_a_list() {
    let select = read_one(&[(
        "components::select",
        "#[derive(IntoElement)]
        pub struct Select { options: Vec<Choice> }
        impl Select {
            pub fn new() -> Self { Self { options: Vec::new() } }
            pub fn option(mut self, value: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
                self.options.push(Choice { value: value.into(), label: label.into() });
                self
            }
        }",
    )]);
    let text = |name| json!({ "name": name, "kind": "value", "type": "text", "required": true });
    let item = [text("value"), text("label")];
    assert_eq!(select["properties"][0]["name"], "options");
    assert_eq!(select["properties"][0]["type"], json!({ "list": item }));
    let write = &select["code"]["write"]["options"];
    assert_eq!(write["code"], ".option({item})");
    assert_eq!(write["item"]["create"], "{value}, {label}");
}

#[test]
fn a_state_behind_an_alias_only_has_what_is_for_its_mode() {
    let input = read_one(&[
        (
            "components::input",
            "pub use crate::headless::input::InputState;
            #[derive(IntoElement)]
            pub struct Input { state: Entity<InputState> }
            impl Input {
                pub fn new(state: &Entity<InputState>) -> Self { Self { state: state.clone() } }
            }",
        ),
        (
            "headless::input",
            "pub use state::*;
            pub type InputState = Base<OneLine>;
            pub struct OneLine;
            pub struct Many;
            impl Rows for Many {}",
        ),
        (
            "headless::input::state",
            "pub struct Base<M> { mode: M }
            pub enum Event { Change, Enter { shift: bool } }
            impl<M> EventEmitter<Event> for Base<M> {}
            impl Base<super::Many> {
                pub fn new(rows: usize, cx: &mut Context<Self>) -> Self { todo!() }
            }
            impl Base<crate::headless::input::OneLine> {
                pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self { todo!() }
            }
            impl<M> Base<M> {
                pub fn masked(mut self, masked: bool) -> Self { self.masked = masked; self }
            }
            impl<M: Rows> Base<M> {
                pub fn rows(mut self, rows: usize) -> Self { self.rows = rows; self }
            }",
        ),
    ]);
    let names: Vec<_> = input["properties"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["masked", "state", "on_change", "on_enter"]);
    let write = &input["code"]["write"];
    assert_eq!(
        write["state"]["create"],
        "cx.new(|cx| InputState::new(window, cx){chain})"
    );
    assert_eq!(write["on_enter"]["pattern"], "Event::Enter { shift }");
    // `state` could be private, and `input` exports it.
    let imports = input["code"]["imports"].as_array().unwrap();
    assert!(
        imports.contains(&json!("crate::headless::input::Event")),
        "{imports:?}"
    );
}

#[test]
fn what_is_not_understood_is_reported() {
    let (components, skipped) = read(&[(
        "components::table",
        "table_part!(Row, |base| base);
        #[derive(IntoElement)]
        pub struct Table;
        impl Table {
            pub fn new() -> Self { Self }
            pub fn zone(mut self, zone: TimeZone) -> Self { self.zone = zone; self }
        }",
    )]);
    assert_eq!(components.len(), 1);
    let skipped: Vec<_> = skipped.iter().map(Skipped::to_string).collect();
    assert_eq!(
        skipped,
        [
            "components::table: it uses the macro `table_part!`, and what it makes is not read",
            "Table.zone: `zone` is a `TimeZone`",
        ]
    );
}

#[test]
fn an_item_is_read_like_a_component() {
    let (components, skipped) = read(&[(
        "components::tree",
        "#[derive(IntoElement)]
        pub struct Tree { items: Vec<Leaf>, colors: Vec<Hsla> }
        impl Tree {
            pub fn new() -> Self { Self { items: Vec::new(), colors: Vec::new() } }
            pub fn items(mut self, items: impl Into<Vec<Leaf>>) -> Self { self.items = items.into(); self }
            pub fn colors(mut self, colors: impl IntoIterator<Item = Hsla>) -> Self { self.colors = colors.into_iter().collect(); self }
            pub fn tab(mut self, value: impl Into<SharedString>, label: impl IntoElement) -> Self {
                self.tabs.push((value.into(), label.into_any_element()));
                self
            }
        }
        pub struct Leaf { leaves: Vec<Leaf>, open: bool }
        impl Leaf {
            pub fn new(label: impl Into<SharedString>) -> Self { Self { leaves: Vec::new(), open: false } }
            pub fn leaf(mut self, leaf: Leaf) -> Self { self.leaves.push(leaf); self }
            pub fn open(mut self, open: bool) -> Self { self.open = open; self }
            pub fn on_open(mut self, handler: impl Fn(&bool, &mut Window, &mut App) + 'static) -> Self { self }
        }",
    )]);
    let tree = json!(components[0]);
    let write = &tree["code"]["write"];

    let leaf = &tree["properties"][0]["type"]["list"];
    assert_eq!(leaf[0]["name"], "label");
    assert_eq!(leaf[1]["name"], "leaves");
    assert_eq!(leaf[1]["type"], "nested");
    assert_eq!(leaf[2]["default"], false);
    assert_eq!(write["items"]["code"], ".items(vec![{items}])");
    assert_eq!(write["items"]["item"]["create"], "Leaf::new({label})");
    assert_eq!(
        write["items"]["item"]["write"]["leaves"]["code"],
        ".leaf({item})"
    );

    assert_eq!(tree["properties"][1]["type"]["list"][0]["type"], "color");
    let color = &write["colors"]["item"]["write"]["value"]["code"];
    assert_eq!(color, "{value}.into()");

    assert_eq!(tree["properties"][2]["name"], "tabs");
    assert_eq!(tree["properties"][2]["type"]["list"][1]["kind"], "slot");
    assert_eq!(write["tabs"]["code"], ".tab({item})");

    let imports = &tree["code"]["imports"];
    assert_eq!(imports[0], "crate::components::tree::Leaf");
    let skipped: Vec<_> = skipped.iter().map(Skipped::to_string).collect();
    assert_eq!(
        skipped,
        ["Leaf.on_open: the items of a list can't have this kind of property: event"]
    );
}

#[test]
fn a_new_that_can_fail_is_reported() {
    let (components, skipped) = read(&[(
        "components::form",
        "#[derive(IntoElement)]
        pub struct Form;
        impl Form { pub fn new() -> Result<Self, Error> { todo!() } }",
    )]);
    assert!(components.is_empty());
    let reason = "Form: its `new` doesn't return it, so it could fail";
    assert_eq!(skipped[0].to_string(), reason);
}
