//! The states of a view: reading them, and what a body has in each one.

use gpui_ve::{Catalog, Component, Content, DataType, Node, state_types};
use serde_json::{Value, from_value, json};

#[test]
fn it_reads_the_types_that_have_states() {
    let types = state_types(
        r#"
        pub struct User { name: String }
        #[derive(Clone)]
        pub enum Profile {
            Loading,
            Ready(User, Vec<Option<u32>>),
            Failed { why: std::io::Error, text: &'static str },
        }
        pub type Saved = Result<(), SaveError>;
        type Names = Vec<String>;
        mod inner { pub type Found = Option<super::User>; }
        "#,
    )
    .unwrap();
    let read: Vec<_> = types
        .iter()
        .map(|ty| {
            let variants = ty.variants.iter().map(|variant| {
                let fields = variant
                    .fields
                    .iter()
                    .map(|field| format!("{}: {}", field.name, field.ty));
                format!(
                    "{}({})",
                    variant.name,
                    fields.collect::<Vec<_>>().join(", ")
                )
            });
            format!("{} = {}", ty.name, variants.collect::<Vec<_>>().join(" | "))
        })
        .collect();
    assert_eq!(
        read,
        [
            "Profile = Loading() | Ready(user: User, vec: Vec<Option<u32>>) \
             | Failed(why: std::io::Error, text: &'static str)",
            "Saved = Ok(value: ()) | Err(save_error: SaveError)",
            "Found = Some(user: super::User) | None()",
        ]
    );
    assert!(state_types("enum {").is_err());
}

#[test]
fn data_is_used_as_what_it_is() {
    let types = state_types(
        r#"
        struct User { pub name: String, password: String, pub team: Arc<Team>, pub born: Date }
        struct Team { pub name: &'static str, pub size: usize, pub owner: Box<User> }
        enum Profile {
            Ready(User, User, u32, String),
            Failed { code: i32, type_: Kind },
            Typed(Type),
        }
        "#,
    )
    .unwrap();
    let texts: Vec<_> = types[0]
        .variants
        .iter()
        .map(|it| it.data(DataType::Text))
        .collect();
    let of_user = |user: &str| {
        let names = ["name", "team.name", "team.size"];
        names.map(|name| format!("{user}.{name}"))
    };
    let mut ready = [of_user("user"), of_user("user2")].concat();
    ready.extend(["value".into(), "value2".into()]);
    assert_eq!(texts, [ready, vec!["code".into()], vec![]]);
    assert_eq!(types[0].variants[2].fields[0].name, "value");
    let password = &types[0].variants[0].fields[0].fields[1];
    assert!(password.is_private && !password.types.is_empty());

    let types = state_types(
        r#"
        struct Rgba(u8);
        struct User { pub is_admin: bool, pub fade: f32, pub age: f64, pub tint: gpui::Hsla, pub own: Rgba }
        enum Profile { Ready(&'static User) }
        "#,
    )
    .unwrap();
    let data = |ty| types[0].variants[0].data(ty).join(" ");
    assert_eq!(data(DataType::Text), "user.is_admin user.fade user.age");
    assert_eq!(data(DataType::Bool), "user.is_admin");
    assert_eq!(data(DataType::Number), "user.fade");
    assert_eq!(data(DataType::Color), "user.tint");
}

fn view(body: Value, states: bool) -> Component {
    let mut view = json!({ "name": "View", "properties": [], "body": body });
    if states {
        view["states"] = json!({ "file": "src/profile.rs", "type": "Profile" });
    }
    from_value(view).unwrap()
}

fn problems(component: &Component) -> Vec<String> {
    let catalog = json!({ "name": "", "components": [component] });
    let problems = from_value::<Catalog>(catalog).unwrap().check();
    problems
        .into_iter()
        .map(|problem| problem.message)
        .collect()
}

/// The texts, with the state of what they are in.
fn texts(node: &Node) -> String {
    let texts = node.children().iter().map(|content| match content {
        Content::Node(node) => match node.state() {
            Some(state) => format!("{state}({})", texts(node)),
            None => format!("({})", texts(node)),
        },
        Content::Text(text) => text.clone(),
        _ => unreachable!(),
    });
    texts.collect::<Vec<_>>().join(" ")
}

#[test]
fn a_div_changes_with_the_state() {
    let body = json!({ "element": "div", "slots": { "children": [
        { "text": "a" },
        { "node": { "element": "div", "slots": { "children": [{ "text": "b" }] } } },
    ] } });
    let mut view = view(body, true);
    let now = |view: &Component| texts(view.body.as_ref().unwrap());

    view.set_by_state(&[], true, "Ready").unwrap();
    assert_eq!(now(&view), "Ready(a) Ready(b)");
    assert_eq!(problems(&view), [""; 0]);
    view.copy_state("Ready", "Failed").unwrap();
    // It already has something, so it stays.
    view.copy_state("Failed", "Ready").unwrap();
    assert_eq!(now(&view), "Ready(a) Ready(b) Failed(a) Failed(b)");
    assert_eq!(view.designed_states(), ["Ready", "Failed"]);
    view.remove_state("Ready").unwrap();
    assert_eq!(now(&view), "Failed(a) Failed(b)");
    view.copy_state("Failed", "Ready").unwrap();
    view.set_by_state(&[], false, "Failed").unwrap();
    assert_eq!(now(&view), "(a) (b)");
    assert_eq!(view.designed_states(), [""; 0]);
}

#[test]
fn what_is_of_a_state_goes_in_what_changes_with_it() {
    let of = |state: &str| json!({ "node": { "element": "div", "if": [{ "state": state }] } });
    let within = |by_state: bool, children: Value| json!({ "element": "div", "by_state": by_state, "slots": { "children": children } });
    let good = within(true, json!([of("Ready"), { "text": "shared" }]));
    assert_eq!(problems(&view(good.clone(), true)), [""; 0]);
    let has = |body, states, text: &str| {
        let problems = problems(&view(body, states));
        assert!(problems.iter().any(|it| it.contains(text)), "{problems:?}");
    };
    has(good.clone(), false, "nothing says which ones");
    has(
        within(false, json!([of("Ready")])),
        true,
        "doesn't change with it",
    );
    has(
        within(true, json!([{ "node": good }])),
        true,
        "already does",
    );
    let hidden = json!([{ "if": [{ "not": { "data": "user.is_admin" } }], "apply": ["invisible", { "bg": { "data": "user.tint" } }] }]);
    let data = json!({ "element": "div", "if": [{ "state": "Ready" }], "style": hidden });
    assert_eq!(
        problems(&view(within(true, json!([{ "node": data }])), true)),
        [""; 0]
    );
    let but_one = json!({ "element": "div", "if": [{ "not": { "state": "Ready" } }] });
    has(
        within(true, json!([{ "node": but_one }])),
        true,
        "all the states but one",
    );
    let twice = json!({ "element": "div", "if": [{ "state": "A" }, { "state": "B" }] });
    has(within(true, json!([{ "node": twice }])), true, "two states");
}
