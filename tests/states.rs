//! The states of a view: reading them, and what a body has in each one.

use std::{fs, path::PathBuf};

use gpui_ve::{Catalog, CodeStates, Component, Content, DataType, Node, UserCode, state_types};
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

/// The files of a crate, that are not there after the test.
struct Crate(PathBuf);

impl Crate {
    fn new(name: &str, files: &[(&str, &str)]) -> Self {
        let folder = format!("gpui-ve-crate-{name}-{}", std::process::id());
        let this = Self(std::env::temp_dir().join(folder));
        for (file, code) in files {
            this.write(file, code);
        }
        this
    }

    fn write(&self, file: &str, code: &str) {
        let file = self.0.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, code).unwrap();
    }
}

impl Drop for Crate {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

/// The texts of the first variant of the first type.
fn shown(found: &CodeStates) -> String {
    found.types[0].variants[0].data(DataType::Text).join(" ")
}

#[test]
fn the_data_is_followed_to_other_files() {
    let files = [
        ("src/main.rs", "mod other;"),
        ("src/other.rs", ""),
        (
            "src/lib.rs",
            "mod models; mod views; #[path = \"far/away.rs\"] mod place; mod not_there;",
        ),
        (
            "src/models/mod.rs",
            "mod team; mod user; pub use user::*; pub use team::Team as Group;",
        ),
        (
            "src/models/user.rs",
            "use super::team::Team; use crate::place::City;
            pub struct User { pub name: Name, pub team: Team, pub city: City, pub age: Age, secret: String }
            pub type Name = std::sync::Arc<str>; pub struct Age(pub u8);",
        ),
        (
            "src/models/team.rs",
            "pub struct Team { pub size: usize, pub lead: Option<super::User>, pub again: Box<Team> }",
        ),
        ("src/far/away.rs", "pub struct City { pub zip: u32 }"),
        ("src/views.rs", "mod profile;"),
        (
            "src/views/profile.rs",
            "use crate::models::{self, User};
            enum Profile { Ready { user: User, own: models::Group, other: elsewhere::User } }",
        ),
    ];
    let project = Crate::new("follow", &files);
    let found = UserCode::default().states(&project.0.join("src/views/profile.rs"));
    let found = found.unwrap();
    assert_eq!(found.unknown, None);
    assert_eq!(
        shown(&found),
        "user.name user.team.size user.city.zip user.age.0 own.size"
    );
}

#[test]
fn a_file_is_read_again_when_it_changes() {
    let project = Crate::new(
        "again",
        &[
            ("src/lib.rs", "mod user; mod profile;"),
            ("src/user.rs", "pub struct User { pub name: String"),
            (
                "src/profile.rs",
                "enum Profile { Ready(crate::user::User) }",
            ),
        ],
    );
    let file = project.0.join("src/profile.rs");
    let mut code = UserCode::default();
    // It was never whole, so what is in it is not known.
    let found = code.states(&file).unwrap();
    let unknown = found.unknown.as_deref().unwrap();
    assert!(unknown.starts_with("src/user.rs is not Rust"), "{unknown}");
    assert_eq!(shown(&found), "");
    project.write("src/user.rs", "pub struct User { pub name: String }");
    assert_eq!(shown(&code.states(&file).unwrap()), "user.name");
    // Now it was, so that is what it says until it is whole again.
    project.write("src/user.rs", "pub struct User { pub name: String, pub");
    let found = code.states(&file).unwrap();
    assert_eq!((shown(&found), found.unknown), ("user.name".into(), None));
    project.write(
        "src/user.rs",
        "mod team; pub struct User { pub team: team::Team }",
    );
    assert_eq!(shown(&code.states(&file).unwrap()), "");
    // A file that was declared before being there.
    project.write("src/user/team.rs", "pub struct Team { pub size: u8 }");
    assert_eq!(shown(&code.states(&file).unwrap()), "user.team.size");

    project.write("src/profile.rs", "enum Profile {");
    assert!(code.states(&file).unwrap_err().starts_with("is not Rust"));
    // Out of any crate, there is only what is in it.
    project.write(
        "src/profile.rs",
        "struct Own { pub id: u8 } enum Profile { Ready(Own, crate::user::User) }",
    );
    project.write("src/lib.rs", "");
    assert_eq!(shown(&code.states(&file).unwrap()), "own.id");
}

#[test]
fn an_alias_of_itself_ends() {
    let types = state_types("type A = B; type B = A; enum Profile { Ready(A) }").unwrap();
    assert!(types[0].variants[0].fields[0].fields.is_empty());
}
