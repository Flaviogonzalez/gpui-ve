//! A project: its views, what it has of its catalogs, and using it in a view.

use std::fs;
use std::path::{Path, PathBuf};

use gpui::{Entity, Modifiers, TestAppContext, VisualTestContext, px, size};
use gpui_ve::Input;
use gpui_ve_editor::{Document, Editor, Project, Tab};
use serde_json::{json, to_value};

/// It is deleted at the end.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let folder = format!("gpui-ve-project-{name}-{}", std::process::id());
        let folder = std::env::temp_dir().join(folder);
        fs::remove_dir_all(&folder).ok();
        fs::create_dir_all(&folder).unwrap();
        Self(folder)
    }

    fn write(&self, file: &str, text: &str) -> &Self {
        let file = self.0.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
        self
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

const PACKAGE: &str = "[package]\nname = \"my-app\"\n";

/// As `gpui-registry` leaves it.
fn project(name: &str) -> Folder {
    let folder = Folder::new(name);
    folder
        .write("Cargo.toml", PACKAGE)
        .write("gpui-registry.toml", "[catalogs]\nbase = \"../catalog\"\n")
        .write(
            "gpui-registry.lock",
            "[items]\n\"components/tag\" = \"base\"\n\"headless/tag\" = \"base\"\n",
        )
        .write("src/main.rs", "fn main() {}")
        .write(
            "src/login.rs",
            "pub enum Login { Out, In { name: String } }",
        )
        .write("src/components/mod.rs", "pub mod tag;")
        .write("src/headless/mod.rs", "pub enum Inner { A }")
        .write(
            "src/components/tag.rs",
            r"
            use gpui::*;
            #[derive(Clone, Copy, Default)]
            pub enum TagSize { #[default] Small, Large }
            /// A short text over a color.
            #[derive(IntoElement)]
            pub struct Tag { label: SharedString, size: TagSize, round: bool }
            impl Tag {
                pub fn new(label: impl Into<SharedString>) -> Self {
                    Self { label: label.into(), size: TagSize::default(), round: false }
                }
                pub fn size(mut self, size: TagSize) -> Self { self.size = size; self }
                pub fn round(mut self, round: bool) -> Self { self.round = round; self }
            }
            impl RenderOnce for Tag {
                fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement { div() }
            }
            ",
        );
    folder
}

fn open<'a>(
    path: &Path,
    cx: &'a mut TestAppContext,
) -> (Entity<Editor>, &'a mut VisualTestContext) {
    let document = Document::open_any(path).unwrap();
    let (editor, cx) = cx.add_window_view(|window, cx| Editor::new(document, window, cx));
    cx.simulate_resize(size(px(1200.), px(1800.)));
    cx.run_until_parked();
    (editor, cx)
}

fn click(selector: &'static str, cx: &mut VisualTestContext) {
    let bounds = cx.debug_bounds(selector);
    let bounds = bounds.unwrap_or_else(|| panic!("{selector} is not there"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.run_until_parked();
}

#[test]
fn a_project_is_a_package() {
    let folder = Folder::new("package");
    assert!(Project::find(&folder.0).is_err());
    folder.write("Cargo.toml", "[workspace]\nmembers = [\"app\"]\n");
    let error = Project::find(&folder.0).unwrap_err();
    assert!(error.contains("workspace"), "{error}");
    folder.write("app/Cargo.toml", PACKAGE);
    let found = Project::find(&folder.0.join("app/views/home.json")).unwrap();
    assert_eq!(found.root(), folder.0.join("app"));
    assert_eq!(found.name(), "my-app");
}

#[test]
fn it_says_what_it_has() {
    let folder = project("shelf");
    let shelf = Project::find(&folder.0).unwrap().shelf().unwrap();
    let names: Vec<_> = shelf.components.iter().map(|it| &it.name[..]).collect();
    assert_eq!(names, ["Tag"]);
    assert_eq!(shelf.sources[0].address, "../catalog");
    // Not the ones of the catalogs.
    assert_eq!(
        shelf.states,
        [("src/login.rs".to_owned(), "Login".to_owned())]
    );
}

#[test]
fn a_project_with_no_views_begins_with_a_new_one() {
    let folder = Folder::new("new");
    folder.write("Cargo.toml", PACKAGE);
    let mut document = Document::open_any(&folder.0).unwrap();
    assert!(!document.is_changed());
    let file = folder.0.join("views/view.json");
    assert_eq!(document.file(), Some(&*file));
    assert!(!file.exists());
    document.save().unwrap();
    let again = Document::open_any(&folder.0).unwrap();
    assert_eq!(again.component().name, "View");
    let project = Project::find(&folder.0).unwrap();
    assert_eq!(project.free_view().0, "View2");
}

#[test]
fn a_view_that_can_t_be_read_doesn_t_hide_the_others() {
    let folder = project("broken");
    folder.write("views/a.json", "{");
    let error = Document::open_any(&folder.0).err().unwrap();
    assert!(error.contains("a.json"), "{error}");
    let view = json!({ "name": "Home", "properties": [], "body": { "element": "div" } });
    folder.write("views/b.json", &view.to_string());
    let document = Document::open_any(&folder.0).unwrap();
    assert_eq!(document.component().name, "Home");
}

#[gpui::test]
fn a_component_of_the_project_is_used_and_changed(cx: &mut TestAppContext) {
    let folder = project("use");
    let (editor, cx) = open(&folder.0, cx);
    // Without the catalog, what is installed is still there.
    click("Catalogs tab", cx);
    assert!(cx.debug_bounds("Add Tag").is_none());
    click("catalog card", cx);
    click("Add Tag", cx);
    let document = editor.read_with(cx, |editor, _| editor.document().clone());
    let given = |cx: &mut VisualTestContext| {
        document.read_with(cx, |document, _| {
            assert_eq!(document.selected(), Some(&[0, 0][..]));
            let node = document.selected_node().unwrap();
            assert_eq!(node.element, "Tag");
            to_value(&node.properties).unwrap()
        })
    };
    assert_eq!(given(cx), json!({}));

    click("TextOfCopy(0) field", cx);
    cx.simulate_input("New");
    cx.simulate_keystrokes("enter");
    click("property size", cx);
    click("large", cx);
    let expected = json!({ "label": { "literal": "New" }, "size": { "literal": "large" } });
    assert_eq!(given(cx), expected);

    // The next one goes in the view, because this one takes nothing.
    click("Add Tag", cx);
    document.read_with(cx, |document, _| {
        assert_eq!(document.selected(), Some(&[0, 1][..]));
    });
    document.update(cx, |document, _| document.save().unwrap());
    let saved = Document::open_any(&folder.0).unwrap();
    // Only its name goes in the file.
    assert_eq!(saved.components().len(), 1);
    let body = document.read_with(cx, |it, _| to_value(&it.component().body).unwrap());
    assert_eq!(to_value(&saved.component().body).unwrap(), body);
}

/// The code of the component says it, with what the application keeps when it starts.
#[gpui::test]
fn a_component_of_the_project_looks_as_its_code_says(cx: &mut TestAppContext) {
    let folder = project("look");
    let code = |height: u32| {
        format!(
            r"
            use gpui::*;
            #[derive(Default)]
            pub struct Unit(pub Pixels);
            impl Global for Unit {{}}
            #[derive(Clone, Copy, Default)]
            pub enum TagSize {{ #[default] Small, Large }}
            #[derive(IntoElement)]
            pub struct Tag {{ size: TagSize }}
            impl Tag {{
                pub fn new() -> Self {{ Self {{ size: TagSize::default() }} }}
                pub fn size(mut self, size: TagSize) -> Self {{ self.size = size; self }}
            }}
            impl RenderOnce for Tag {{
                fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {{
                    let unit = cx.global::<Unit>().0;
                    let tag = div().h(px({height}.)).bg(rgb(0xff0000)).tab_index(0);
                    match self.size {{
                        TagSize::Small => tag.w(unit * 2.),
                        TagSize::Large => tag.w(unit * 5.),
                    }}
                }}
            }}"
        )
    };
    let start = "pub fn init(cx: &mut gpui::App) {
        cx.set_global(crate::components::tag::Unit(gpui::px(20.)));
    }";
    let tag = json!({ "node": { "element": "Tag", "place": { "absolute": {} } } });
    let body = json!({ "element": "div", "slots": { "children": [tag] } });
    let view = json!({ "name": "Home", "properties": [], "body": body });
    folder
        .write("src/registry.rs", start)
        .write("src/components/tag.rs", &code(30))
        .write("views/home.json", &view.to_string());
    let (editor, cx) = open(&folder.0, cx);
    let size = |cx: &mut VisualTestContext| {
        cx.run_until_parked();
        editor.read_with(cx, |editor, cx| {
            let canvas = editor.canvas().read(cx);
            let area = canvas.area(&[0, 0], cx).expect("it is drawn");
            let zoom = canvas.look().expect("it was drawn").zoom;
            let side = |side: gpui::Pixels| (f32::from(side) / zoom).round();
            [side(area.bounds.size.width), side(area.bounds.size.height)]
        })
    };
    assert_eq!(size(cx), [40., 30.]);

    let document = editor.read_with(cx, |editor, _| editor.document().clone());
    document.update(cx, |document, cx| {
        document.select(Some(vec![0, 0]));
        assert!(document.edit(|component, _| {
            let large = Input::Literal("large".into());
            let tag = component.node_mut(&[0])?;
            tag.properties.insert("size".into(), large);
            Some(())
        }));
        cx.notify();
    });
    assert_eq!(size(cx), [100., 30.]);

    // Someone changes it in another program.
    std::thread::sleep(std::time::Duration::from_millis(50));
    folder.write("src/components/tag.rs", &code(50));
    cx.executor()
        .advance_clock(std::time::Duration::from_secs(2));
    assert_eq!(size(cx), [100., 50.]);
}

/// Nothing says where it came from, because nobody else made it.
#[gpui::test]
fn a_component_written_by_hand_needs_no_catalog(cx: &mut TestAppContext) {
    let folder = Folder::new("own");
    let code = "
        use gpui::*;
        #[derive(IntoElement)]
        pub struct Mine;
        impl Mine { pub fn new() -> Self { Self } }
        impl RenderOnce for Mine {
            fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
                div().size(px(20.)).bg(red())
            }
        }";
    folder
        .write("Cargo.toml", PACKAGE)
        .write("src/components/mod.rs", "pub mod mine;")
        .write("src/components/mine.rs", code);
    let (editor, cx) = open(&folder.0, cx);
    click("Catalogs tab", cx);
    click("In the project card", cx);
    click("Add Mine", cx);
    let document = editor.read_with(cx, |editor, _| editor.document().clone());
    document.read_with(cx, |document, _| {
        assert_eq!(document.selected_node().unwrap().element, "Mine");
        assert!(gpui_ve_editor::notes(document).is_empty());
    });
}

#[gpui::test]
fn a_component_that_is_gone_doesn_t_stop_the_rest(cx: &mut TestAppContext) {
    let folder = project("gone");
    let given = json!({ "label": { "literal": "a" }, "old": { "literal": true } });
    let tag = json!({ "node": { "element": "Tag", "properties": given } });
    let other = json!({ "node": { "element": "Gone" } });
    let body = json!({ "element": "div", "slots": { "children": [tag, other] } });
    let view = json!({ "name": "Home", "properties": [], "body": body });
    folder.write("views/home.json", &view.to_string());
    let (editor, cx) = open(&folder.0, cx);
    editor.update(cx, |editor, cx| {
        editor.document().update(cx, |document, _| {
            document.select(Some(vec![0, 1]));
            assert!(document.duplicate());
            // But nothing else can be wrong.
            assert!(!document.edit(|component, _| {
                let tag = component.node_mut(&[0])?;
                tag.properties
                    .insert("new".into(), Input::Literal(true.into()));
                Some(())
            }));
        });
    });
}

#[gpui::test]
fn the_name_of_a_component_in_use_is_taken(cx: &mut TestAppContext) {
    let folder = project("names");
    let (editor, cx) = open(&folder.0, cx);
    editor.update(cx, |editor, cx| {
        editor.use_installed("Tag", cx);
        editor.document().update(cx, |document, _| {
            document.select(Some(vec![0]));
            let rename = |component: &mut gpui_ve::Component, _: &[usize]| {
                component.name = "Tag".into();
                Some(())
            };
            assert!(!document.edit(rename));
        });
    });
}

#[gpui::test]
fn without_catalogs_it_offers_one(cx: &mut TestAppContext) {
    let folder = Folder::new("empty");
    folder.write("Cargo.toml", PACKAGE);
    let (editor, cx) = open(&folder.0, cx);
    click("Catalogs tab", cx);
    click("Add catalog", cx);
    // What is typed is of the dialog, and not a tool nor a shortcut.
    cx.simulate_input("nowhere/at/all");
    assert!(cx.debug_bounds("Add gpui-catalog").is_some());
    click("Add", cx);
    assert!(cx.debug_bounds("catalog address").is_some());
    assert!(!folder.0.join("gpui-registry.toml").exists());
    cx.simulate_keystrokes("escape");
    cx.run_until_parked();
    assert!(cx.debug_bounds("catalog address").is_none());
    editor.update(cx, |editor, cx| editor.show_tab(Tab::Layers, cx));
}

#[gpui::test]
fn another_view_opens_in_the_same_window(cx: &mut TestAppContext) {
    let folder = project("views");
    for name in ["Home", "Other"] {
        let view = json!({ "name": name, "properties": [], "body": { "element": "div" } });
        folder.write(&format!("views/{name}.json"), &view.to_string());
    }
    let (editor, cx) = open(&folder.0, cx);
    let name = |cx: &mut VisualTestContext| {
        editor.read_with(cx, |editor, cx| {
            editor.document().read(cx).component().name.clone()
        })
    };
    assert_eq!(name(cx), "Home");
    click("project", cx);
    click("Other", cx);
    assert_eq!(name(cx), "Other");

    // What is not saved is asked for.
    editor.update(cx, |editor, cx| editor.use_installed("Tag", cx));
    click("project", cx);
    click("Home", cx);
    assert_eq!(name(cx), "Other");
    cx.simulate_prompt_answer("Don't save");
    cx.run_until_parked();
    assert_eq!(name(cx), "Home");
}
