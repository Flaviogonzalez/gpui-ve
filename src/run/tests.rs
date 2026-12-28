use super::*;

const STYLES: &str = "
    use gpui::*;
    macro_rules! styled {
        ($($name:ident),+) => { $(
            impl Styled for $name {
                fn style(&mut self) -> &mut StyleRefinement { &mut self.style }
            }
        )+ };
    }
    pub trait StyledExt: Styled + Sized {
        fn refine_style(mut self, style: &StyleRefinement) -> Self {
            self.style().refine(style);
            self
        }
    }
    impl<E: Styled> StyledExt for E {}
    pub(crate) use styled;
";

pub fn program(modules: &[(&str, &str)]) -> Program {
    let mut source = Source::default();
    for folder in ["components", "styles"] {
        source.add(vec![folder.to_owned()], Vec::new());
    }
    for (name, code) in [("styles::part", STYLES)].iter().chain(modules) {
        let name = name.split("::").map(str::to_owned).collect();
        source.add(name, syn::parse_str::<syn::File>(code).unwrap().items);
    }
    source.expand();
    Program::new(source)
}

/// What the only component looks like, and what was left out.
fn draw(modules: &[(&str, &str)], given: Json) -> (Json, Vec<String>) {
    let program = program(modules);
    let (components, skipped) = program.describe("components");
    assert_eq!((components.len(), skipped), (1, Vec::new()));
    let program = program.plain();
    let runner = Runner::new(&program, "crate::registry::init");
    let given = serde_json::from_value(given).unwrap();
    let drawn = runner.draw(&components[0], &given);
    (json!(drawn.body), drawn.notes)
}

const BUTTON: &str = "
    use gpui::*;
    use crate::styles::part::{StyledExt as _, styled};
    #[derive(Clone, Copy, Default, PartialEq)]
    pub enum Size { Sm, #[default] Md }
    #[derive(IntoElement)]
    pub struct Button { size: Size, off: bool, label: SharedString, style: StyleRefinement }
    impl Button {
        pub fn new(label: impl Into<SharedString>) -> Self {
            Self { size: Size::default(), off: false, label: label.into(), style: StyleRefinement::default() }
        }
        pub fn size(mut self, size: Size) -> Self { self.size = size; self }
        pub fn off(mut self, off: bool) -> Self { self.off = off; self }
    }
    styled!(Button);
    impl RenderOnce for Button {
        fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
            let base = div().flex().when(self.off, |this| this.opacity(0.5));
            match self.size {
                Size::Sm => base.h(px(32.)),
                Size::Md => base.h(px(18.) * 2.),
            }
            .hover(|style| style.bg(rgb(0x3366ff)))
            .child(format!(\"{}!\", self.label))
            .refine_style(&self.style)
        }
    }
";

#[test]
fn a_component_looks_as_its_properties_say() {
    let modules = [("components::button", BUTTON)];
    let (body, notes) = draw(&modules, json!({ "label": "Save" }));
    assert_eq!(notes, [""; 0]);
    assert_eq!(
        body,
        json!({
            "element": "div",
            "style": [
                { "apply": ["flex", { "h": { "px": 36 } }] },
                { "if": ["hover"], "apply": [{ "bg": "#3366ffff" }] },
            ],
            "slots": { "children": [{ "text": "Save!" }] },
        })
    );

    let given = json!({ "label": "Save", "size": "sm", "off": true });
    let (body, _) = draw(&modules, given);
    assert_eq!(
        body["style"][0]["apply"],
        json!(["flex", { "opacity": 0.5 }, { "h": { "px": 32 } }])
    );
}

/// Nothing is called a theme here: it is only what the code keeps in a global.
#[test]
fn a_global_has_what_the_application_left_in_it() {
    let paint = "
        use gpui::*;
        #[derive(Clone, Copy, Default)]
        pub struct Paint { pub ink: Hsla, pub gap: Pixels }
        impl Global for Paint {}
        pub fn dark(cx: &mut App) { cx.set_global(Paint { ink: white(), ..Paint::default() }); }
    ";
    let line = "
        use gpui::*;
        use crate::styles::paint::Paint;
        #[derive(IntoElement)]
        pub struct Line {}
        impl Line { pub fn new() -> Self { Self {} } }
        impl RenderOnce for Line {
            fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
                let paint = *cx.global::<Paint>();
                div().gap(paint.gap).bg(paint.ink.opacity(0.5))
            }
        }
    ";
    let start = "pub fn init(cx: &mut gpui::App) { crate::styles::paint::dark(cx); }";
    let modules = [("styles::paint", paint), ("components::line", line)];
    let ink = |modules: &[(&str, &str)]| {
        let (body, notes) = draw(modules, json!({}));
        assert_eq!(notes, [""; 0]);
        assert_eq!(body["style"][0]["apply"][0], json!({ "gap": { "px": 0 } }));
        body["style"][0]["apply"][1]["bg"].clone()
    };
    assert_eq!(ink(&modules), "#00000000");
    assert_eq!(
        ink(&[&modules[..], &[("registry", start)]].concat()),
        "#ffffff80"
    );
}

#[test]
fn a_component_made_of_others_has_what_is_in_them() {
    let list = "
        use gpui::*;
        #[derive(IntoElement)]
        struct Row { number: usize, children: Vec<AnyElement> }
        impl ParentElement for Row {
            fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
                self.children.extend(elements);
            }
        }
        impl RenderOnce for Row {
            fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
                div().w(relative(1. / self.number as f32)).children(self.children)
            }
        }
        #[derive(IntoElement)]
        pub struct List { names: Vec<SharedString> }
        impl List {
            pub fn new() -> Self { Self { names: vec![\"ana\".into(), \"zoe\".into()] } }
        }
        impl RenderOnce for List {
            fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
                let count = cx.new(|_| self.names.len());
                let rows = self.names.iter().enumerate().filter(|(index, _)| *index > 0);
                div().children(rows.map(|(index, name)| {
                    let row = Row { number: *count.read(cx), children: Vec::new() };
                    row.child(name.clone()).children((index == 0).then(|| \"first\"))
                }))
            }
        }
    ";
    let (body, notes) = draw(&[("components::list", list)], json!({}));
    assert_eq!(notes, [""; 0]);
    assert_eq!(
        body["slots"]["children"],
        json!([{ "node": {
            "element": "div",
            "style": [{ "apply": [{ "w": { "relative": 0.5 } }] }],
            "slots": { "children": [{ "text": "zoe" }] },
        } }])
    );
}

/// The rest is drawn, and it ends.
#[test]
fn what_cannot_be_known_is_said() {
    let odd = "
        use gpui::*;
        struct Ink;
        impl Element for Ink {}
        #[derive(IntoElement)]
        pub struct Odd {}
        impl Odd { pub fn new() -> Self { Self {} } }
        fn forever(times: usize) -> usize { forever(times + 1) }
        #[derive(IntoElement)]
        struct Deep;
        impl RenderOnce for Deep {
            fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
                div().w(px(forever(0) as f32))
            }
        }
        impl RenderOnce for Odd {
            fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
                let mut turns = 0;
                while turns < 3 { turns += 1; }
                div().h(px(turns as f32)).w(window.viewport_size().width).child(Ink).child(Deep)
            }
        }
    ";
    let thread = std::thread::Builder::new().stack_size(Runner::STACK);
    let drawn = thread.spawn(move || draw(&[("components::odd", odd)], json!({})));
    let (body, notes) = drawn.unwrap().join().unwrap();
    assert_eq!(body["style"], json!([{ "apply": [{ "h": { "px": 3 } }] }]));
    assert_eq!(
        notes,
        [
            "`Deep` is not drawn: it goes too deep",
            "`Ink` paints itself, so it is not drawn",
            "a value of `w` is not known",
        ]
    );
}

/// Code that no component of the catalog has, but that anyone could write.
#[test]
fn rust_that_is_not_about_the_interface_is_followed() {
    let odd = r#"
        use std::{collections::HashMap, str::FromStr};
        use gpui::*;
        trait Paint {
            const BASE: u32;
            const FADE: f32 = 0.5;
            fn color() -> Hsla { let it: Hsla = rgb(Self::BASE).into(); Hsla { a: Self::FADE, ..it } }
        }
        struct Red;
        impl Paint for Red { const BASE: u32 = 0xff0000; }
        struct Pair(String, u8);
        impl FromStr for Pair {
            type Err = String;
            fn from_str(text: &str) -> Result<Self, String> {
                let (name, count) = text.split_once(':').ok_or("no `:`")?;
                Ok(Self(name.to_owned(), count.parse::<u8>().map_err(|_| format!("bad {count:?}"))?))
            }
        }
        fn more(times: &mut usize) { *times += 1; }
        fn painted<P: Paint>() -> Div { div().bg(P::color()) }
        #[derive(IntoElement)]
        pub struct Odd { text: SharedString }
        impl Odd {
            pub fn new(text: impl Into<SharedString>) -> Self { Self { text: text.into() } }
        }
        impl RenderOnce for Odd {
            fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
                let Pair(name, bits) = match self.text.parse::<Pair>() {
                    Ok(pair) => pair,
                    Err(error) => return div().child(error),
                };
                let mut counts: HashMap<char, usize> = HashMap::new();
                for c in name.chars() { *counts.entry(c).or_insert(0) += 1; }
                if let Some(count) = counts.get_mut(&'a') { more(count); }
                let mut counts: Vec<_> = counts.into_iter().collect();
                counts.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
                let on = (0..4).filter(|bit| bits & (1 << bit) != 0).count();
                let halves = std::iter::successors(Some(bits), |it| (*it > 1).then_some(it / 2));
                painted::<Red>()
                    .w(px(on as f32))
                    .h(px(halves.count() as f32))
                    .children(counts.into_iter().map(|(c, count)| format!("{c}{count}")))
            }
        }
    "#;
    let modules = [("components::odd", odd)];
    let (body, notes) = draw(&modules, json!({ "text": "banana:11" }));
    assert_eq!(notes, [""; 0]);
    assert_eq!(
        body["style"][0]["apply"],
        json!([{ "bg": "#ff000080" }, { "w": { "px": 3 } }, { "h": { "px": 4 } }])
    );
    assert_eq!(
        body["slots"]["children"],
        json!([{ "text": "a4" }, { "text": "n2" }, { "text": "b1" }])
    );
    let error = |text: &str| draw(&modules, json!({ "text": text })).0["slots"]["children"].clone();
    assert_eq!(error("banana"), json!([{ "text": "no `:`" }]));
    assert_eq!(error("banana:x"), json!([{ "text": "bad \"x\"" }]));
}

/// A project whose files are read, and that is as it was after a component writes in it.
#[test]
fn the_files_of_the_project_are_only_read() {
    let folder = std::env::temp_dir().join(format!("gpui-ve-project-{}", std::process::id()));
    let code = folder.join("app/src/components");
    std::fs::create_dir_all(&code).unwrap();
    std::fs::create_dir_all(folder.join("app/notes")).unwrap();
    let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
    write("secret.txt", "not of the project");
    write("app/Cargo.toml", "");
    write("app/notes/a.txt", "one");
    write("app/src/components/b.txt", "two");
    write("app/src/components/mod.rs", "pub mod part;");
    write(
        "app/src/components/part.rs",
        r#"
        use gpui::*;
        use std::{fs, path::Path};
        #[derive(IntoElement)]
        pub struct Part { of: SharedString }
        impl Part {
            pub fn new(of: impl Into<SharedString>) -> Self { Self { of: of.into() } }
        }
        impl RenderOnce for Part {
            fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
                let own = fs::read_to_string("notes/a.txt").unwrap();
                fs::write("notes/a.txt", "changed").unwrap();
                fs::write("notes/new.txt", "new").unwrap();
                let now = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("notes/a.txt"));
                div()
                    .child(own)
                    .child(now.unwrap())
                    .child(include_str!("b.txt"))
                    .child(fs::read_dir("notes").unwrap().count().to_string())
                    .child(format!("{:?}", fs::read("../secret.txt").map_err(|it| it.kind())))
                    .child(file!())
            }
        }
        "#,
    );
    let program = Program::open(&folder.join("app/src"), &[]).unwrap();
    let (components, _) = program.describe("components");
    let program = program.plain();
    let runner = Runner::new(&program, "crate::registry::init");
    let drawn = runner.draw(&components[0], &BTreeMap::new());
    let text = json!(drawn.body).to_string();
    let files = std::fs::read_dir(folder.join("app/notes")).unwrap().count();
    let kept = std::fs::read_to_string(folder.join("app/notes/a.txt")).unwrap();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!((files, &kept[..]), (1, "one"));
    for part in [
        "\"one\"",
        "\"changed\"",
        "\"two\"",
        "\"2\"",
        "Err(NotFound)",
        "part.rs",
    ] {
        assert!(
            text.contains(part),
            "{part} is not in {text} {:?}",
            drawn.notes
        );
    }
    assert!(!text.contains("not of the project"));
}
