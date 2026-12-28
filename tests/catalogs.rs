use gpui_ve::{Catalog, Kind, Write};

const GPUI_CATALOG: &str = include_str!("../catalogs/gpui-catalog.json");
const GPUI_KIT: &str = include_str!("../catalogs/gpui-kit.json");

fn catalog(json: &str) -> Catalog {
    Catalog::from_json(json).unwrap()
}

/// The messages after changing the `Button`, `Input`, `Select` or `Dialog` of gpui-kit.
fn problems(component: &str, change: impl FnOnce(&mut gpui_ve::Component)) -> Vec<String> {
    let mut catalog = catalog(GPUI_KIT);
    let found = catalog.components.iter_mut().find(|c| c.name == component);
    change(found.unwrap());
    catalog.check().into_iter().map(|p| p.message).collect()
}

#[test]
fn both_catalogs_describe_the_four_components() {
    for json in [GPUI_CATALOG, GPUI_KIT] {
        let catalog = catalog(json);
        assert_eq!(catalog.check(), []);
        for name in ["Button", "Input", "Select", "Dialog"] {
            assert!(
                catalog.component(name).is_some(),
                "{name} in {}",
                catalog.name
            );
        }
    }
}

#[test]
fn writing_a_catalog_and_reading_it_gives_the_same() {
    for json in [GPUI_CATALOG, GPUI_KIT] {
        let written = serde_json::to_value(catalog(json)).unwrap();
        let read: Catalog = serde_json::from_value(written.clone()).unwrap();
        assert_eq!(serde_json::to_value(read).unwrap(), written);
    }
}

#[test]
fn a_property_without_code_is_found() {
    let messages = problems("Button", |button| {
        button.code.as_mut().unwrap().write.remove("label");
    });
    assert_eq!(messages, ["nothing says how to write `label`"]);
}

#[test]
fn an_option_without_code_is_found() {
    let messages = problems("Button", |button| {
        let write = &mut button.code.as_mut().unwrap().write;
        let Some(Write::Options { code, .. }) = write.get_mut("variant") else {
            panic!("the variant is written by option");
        };
        code.remove("ghost");
    });
    assert_eq!(messages, ["nothing says how to write `ghost` in `variant`"]);
}

#[test]
fn a_default_of_another_type_is_found() {
    let messages = problems("Button", |button| {
        let size = button
            .properties
            .iter_mut()
            .find(|p| p.name == "size")
            .unwrap();
        let Kind::Value { default, .. } = &mut size.kind else {
            panic!("the size is a value");
        };
        *default = Some("huge".into());
    });
    assert_eq!(messages, ["the default of `size` is not of its type"]);
}

#[test]
fn an_argument_that_can_be_missing_needs_something_in_its_place() {
    let messages = problems("Select", |select| {
        let write = &mut select.code.as_mut().unwrap().write;
        let Some(Write::Argument { absent, .. }) = write.get_mut("default_index") else {
            panic!("the index is an argument");
        };
        *absent = None;
    });
    assert_eq!(
        messages,
        ["`default_index` is an argument, but nothing goes there without a value"]
    );
}

#[test]
fn a_body_with_names_that_lead_nowhere_is_found() {
    let json = GPUI_CATALOG
        .replacen(r#""theme": "color.ring""#, r#""theme": "color.rings""#, 1)
        .replacen(
            r#"{ "is": ["size", "sm"] }"#,
            r#"{ "is": ["size", "xs"] }"#,
            1,
        );
    let messages: Vec<_> = catalog(&json)
        .check()
        .into_iter()
        .map(|p| p.message)
        .collect();
    assert_eq!(
        messages,
        [
            "the body compares `size` with \"xs\", which it can't be",
            "the body uses `color.rings`, which is not in the theme",
        ]
    );
}
