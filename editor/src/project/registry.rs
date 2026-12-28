//! The catalogs of a project, which `gpui-registry` copies components from. What it writes is
//! read here, and what changes the code of the project is done by it.

use std::collections::BTreeMap;
use std::io::ErrorKind;
use std::path::Path;
use std::process::{Command, Stdio};
use std::{env, fs};

use toml_edit::{DocumentMut, InlineTable, Table, Value};

/// The kind that `gpui-registry` looks in first when a name has none.
pub(super) const COMPONENTS: &str = "components";

const CONFIG: &str = "gpui-registry.toml";
const LOCK: &str = "gpui-registry.lock";
/// The module that `gpui-registry` writes, and its function that prepares what is installed.
pub(super) const START: (&str, &str) = ("registry", "crate::registry::init");
pub(super) const FILES: [&str; 2] = [CONFIG, LOCK];
const PROGRAM: &str = "gpui-registry";

/// A catalog of the project, and where it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    pub name: String,
    pub address: String,
}

/// Something that a catalog has.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub catalog: String,
    /// `kind/name`.
    pub id: String,
    pub description: String,
}

impl Item {
    /// Empty when it doesn't say it.
    pub fn kind(&self) -> &str {
        self.id.split_once('/').map_or("", |(kind, _)| kind)
    }

    pub fn name(&self) -> &str {
        self.id.rsplit('/').next().unwrap_or_default()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// `gpui-registry` is not installed.
    NoProgram,
    Said(String),
}

fn said(error: impl ToString) -> Failure {
    Failure::Said(error.to_string())
}

fn read(root: &Path, file: &str) -> Result<Option<DocumentMut>, String> {
    match fs::read_to_string(root.join(file)) {
        Ok(text) => match text.parse() {
            Ok(document) => Ok(Some(document)),
            Err(error) => Err(format!("{file}: {error}")),
        },
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("{file}: {error}")),
    }
}

/// The catalogs, in the order of the file.
pub(super) fn sources(root: &Path) -> Result<Vec<Source>, String> {
    let config = read(root, CONFIG)?;
    let catalogs = config.as_ref().and_then(|it| it.get("catalogs"));
    let catalogs = catalogs.and_then(|catalogs| catalogs.as_table_like());
    let sources = catalogs.into_iter().flat_map(|catalogs| catalogs.iter());
    let sources = sources.map(|(name, address)| {
        let url = address.get("url").unwrap_or(address);
        Source {
            name: name.to_owned(),
            address: url.as_str().unwrap_or_default().to_owned(),
        }
    });
    Ok(sources.collect())
}

/// The catalog of each item that is installed.
pub(super) fn installed(root: &Path) -> Result<BTreeMap<String, String>, String> {
    let Some(lock) = read(root, LOCK)? else {
        return Ok(BTreeMap::new());
    };
    let items = lock.get("items").and_then(|items| items.as_table_like());
    let items = items.into_iter().flat_map(|items| items.iter());
    let items = items.filter_map(|(id, from)| Some((id.to_owned(), from.as_str()?.to_owned())));
    Ok(items.collect())
}

pub(super) fn items(root: &Path) -> Result<Vec<Item>, Failure> {
    if sources(root).map_err(said)?.is_empty() {
        return Ok(Vec::new());
    }
    Ok(listed(&run(root, &["list"])?))
}

/// What `gpui-registry list` says: the name of a catalog, and under it an item in each line.
fn listed(text: &str) -> Vec<Item> {
    let mut catalog = "";
    let mut items = Vec::new();
    for line in text.lines().filter(|line| !line.trim().is_empty()) {
        let Some(item) = line.strip_prefix("  ") else {
            catalog = line.trim();
            continue;
        };
        let (id, description) = item.split_once(' ').unwrap_or((item, ""));
        items.push(Item {
            catalog: catalog.to_owned(),
            id: id.to_owned(),
            description: description.trim().to_owned(),
        });
    }
    items
}

pub(super) fn add_catalog(root: &Path, address: &str) -> Result<Vec<Item>, Failure> {
    let file = root.join(CONFIG);
    let before = match fs::read(&file) {
        Ok(before) => Some(before),
        Err(error) if error.kind() == ErrorKind::NotFound => None,
        Err(error) => return Err(said(error)),
    };
    let config = declared(root, address).map_err(Failure::Said)?;
    fs::write(&file, config).map_err(said)?;
    // It is read at once, so one that can't be used doesn't stay.
    items(root).inspect_err(|_| {
        match before {
            Some(before) => fs::write(&file, before),
            None => fs::remove_file(&file),
        }
        .ok();
    })
}

/// The file of the catalogs with one more.
fn declared(root: &Path, address: &str) -> Result<String, String> {
    let location = location(root, address)?;
    let known = sources(root)?;
    let url = match &location {
        Value::InlineTable(table) => table.get("url").and_then(Value::as_str),
        location => location.as_str(),
    };
    if let Some(same) = known.iter().find(|it| Some(&it.address[..]) == url) {
        return Err(format!("It is already here, as {}", same.name));
    }
    let name = if known.is_empty() {
        "base".to_owned()
    } else {
        let last = address
            .trim_end_matches('/')
            .rsplit(['/', '\\', ':'])
            .next();
        let last = last.unwrap_or_default();
        let last = last.split('#').next().unwrap_or_default();
        let last = last.trim_end_matches(".git").to_lowercase();
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        let name = last.replace(|c| !is_name(c), "-");
        let name = name.trim_matches('-');
        if name.is_empty() { "catalog" } else { name }.to_owned()
    };
    let names = std::iter::once(name.clone()).chain((2..).map(|n| format!("{name}-{n}")));
    let mut free = names.filter(|name| known.iter().all(|it| it.name != *name));
    let name = free.next().expect("there is always another number");

    let mut config = read(root, CONFIG)?.unwrap_or_default();
    let catalogs = config
        .entry("catalogs")
        .or_insert_with(|| Table::new().into());
    let catalogs = catalogs.as_table_like_mut();
    let catalogs = catalogs.ok_or_else(|| format!("`catalogs` in {CONFIG} is not a table"))?;
    catalogs.insert(&name, location.into());
    Ok(config.to_string())
}

/// As it goes in the file: `owner/repo` is of GitHub, unless there is a folder with that name.
fn location(root: &Path, address: &str) -> Result<Value, String> {
    let address = address.trim();
    if address.is_empty() || address.contains(char::is_control) {
        return Err("Write where the catalog is".into());
    }
    if let Some(rest) = address.strip_prefix("https://") {
        let host = rest.split('/').next().unwrap_or_default();
        let of_git = ["github.com", "gitlab.com", "codeberg.org", "bitbucket.org"];
        let repository = address.split('#').next().unwrap_or_default();
        if of_git.contains(&host) || repository.ends_with(".git") {
            return Ok(address.into());
        }
        // Any other one is a website that has the files.
        let mut web = InlineTable::new();
        web.insert("url", address.trim_end_matches('/').into());
        return Ok(web.into());
    }
    let is_name = |part: &str| {
        !part.is_empty()
            && part
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
    };
    let repository = address.split('#').next().unwrap_or_default();
    let is_repository = matches!(
        repository.split('/').collect::<Vec<_>>()[..],
        [owner, name] if is_name(owner) && is_name(name) && !owner.starts_with('.')
    );
    if is_repository && !root.join(address).is_dir() {
        return Ok(format!("github:{address}").into());
    }
    if ["github:", "ssh://", "file://", "git@"]
        .iter()
        .any(|it| address.starts_with(it))
    {
        return Ok(address.into());
    }
    if !root.join(address).is_dir() {
        return Err(format!("{address} is not a folder, nor a repository"));
    }
    Ok(address.replace('\\', "/").into())
}

pub(super) fn install(root: &Path, item: &Item) -> Result<(), Failure> {
    // One of GitHub can be called as its repository, and then it goes without the `@`.
    let mark = if item.catalog.contains('/') { "" } else { "@" };
    let name = format!("{mark}{}/{}", item.catalog, item.id);
    // Checking compiles all of the project, which is not needed to read it.
    run(root, &["add", &name, "--no-check"]).map(drop)
}

fn run(root: &Path, arguments: &[&str]) -> Result<String, Failure> {
    let program = env::var_os("GPUI_REGISTRY").unwrap_or_else(|| PROGRAM.into());
    let mut command = Command::new(program);
    command
        .args(arguments)
        .current_dir(root)
        .env("NO_COLOR", "1")
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // Without it, a console opens over the editor.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        command.creation_flags(CREATE_NO_WINDOW);
    }
    let output = command.output().map_err(|error| match error.kind() {
        ErrorKind::NotFound => Failure::NoProgram,
        _ => said(error),
    })?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let errors = String::from_utf8_lossy(&output.stderr);
    let errors = errors.trim().trim_start_matches("Error: ");
    Err(said(if errors.is_empty() {
        "gpui-registry failed, and it didn't say why"
    } else {
        errors
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(name: &str) -> std::path::PathBuf {
        let folder = env::temp_dir().join(format!("gpui-ve-{name}-{}", std::process::id()));
        fs::remove_dir_all(&folder).ok();
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn the_list_is_read_with_the_catalog_of_each_item() {
        let text = "base\n  components/button   Button with sizes.\n  crates/a-long-one Crate.\n\
                    acme\n  card\n";
        let read = listed(text);
        let read: Vec<_> = read
            .iter()
            .map(|it| (&it.catalog[..], it.kind(), it.name(), &it.description[..]))
            .collect();
        let expected = [
            ("base", "components", "button", "Button with sizes."),
            ("base", "crates", "a-long-one", "Crate."),
            ("acme", "", "card", ""),
        ];
        assert_eq!(read, expected);
    }

    #[test]
    fn a_catalog_is_declared_after_the_others() {
        let root = folder("declared");
        fs::create_dir_all(root.join("local/ui")).unwrap();
        let add = |address: &str| {
            let config = declared(&root, address)?;
            fs::write(root.join(CONFIG), &config).unwrap();
            Ok::<_, String>(config)
        };
        assert_eq!(
            add("acme/ui").unwrap(),
            "[catalogs]\nbase = \"github:acme/ui\"\n"
        );
        // What the user wrote stays.
        let config = "# Ours\n[catalogs]\nbase = \"github:acme/ui\" # the first\n";
        fs::write(root.join(CONFIG), config).unwrap();
        add("https://github.com/other/ui.git").unwrap();
        add("local/ui").unwrap();
        let written = add("https://example.com/ui/").unwrap();
        assert_eq!(
            written,
            format!(
                "{config}ui = \"https://github.com/other/ui.git\"\nui-2 = \"local/ui\"\n\
                 ui-3 = {{ url = \"https://example.com/ui\" }}\n"
            )
        );
        assert_eq!(sources(&root).unwrap().len(), 4);
        assert!(add("acme/ui").unwrap_err().contains("already"));
        for wrong in ["", "nowhere", "../nowhere/at/all"] {
            assert!(add(wrong).is_err(), "{wrong}");
        }
        fs::remove_dir_all(root).unwrap();
    }
}
