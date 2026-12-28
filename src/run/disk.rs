//! What `std/fs.rs` and the ones around it ask to the machine.
//!
//! The files of the project are read and never written: what the code writes stays in the disk
//! that `std/fs.rs` has in memory. Outside of the project there is nothing.

use std::path::{Component, Path, PathBuf};

use super::{
    eval::{Exit, Machine, Result},
    native::path_text,
    value::Value,
};

/// What is longer is not a thing that a component would draw.
const MOST: u64 = 1024 * 1024;

/// An absolute path without what it doesn't need, with `/`.
fn cleaned(path: &Path) -> String {
    let mut all = Vec::new();
    let mut root = String::new();
    for part in path.components() {
        match part {
            Component::Prefix(it) => root = it.as_os_str().to_string_lossy().into_owned(),
            Component::RootDir | Component::CurDir => {}
            Component::ParentDir => {
                all.pop();
            }
            Component::Normal(it) => all.push(it.to_string_lossy()),
        }
    }
    format!("{root}/{}", all.join("/"))
}

impl<'a> Machine<'a> {
    fn place_on_disk(&self, path: &str) -> String {
        let path = Path::new(path);
        // One that starts with `/` is whole in here, even where it would need a disk.
        if path.has_root() {
            return cleaned(path);
        }
        let project = self.index.source.project.as_deref();
        let home = project.map_or("/project".into(), cleaned);
        let here = self.folder.as_deref().unwrap_or(&home);
        cleaned(&Path::new(here).join(path))
    }

    /// Where something of the project really is. A link that goes out of it is not of it.
    fn in_project(&self, key: &str) -> Option<PathBuf> {
        let project = self.index.source.project.as_ref()?;
        let inside = Path::new(key).strip_prefix(cleaned(project)).ok()?;
        let project = project.canonicalize().ok()?;
        let path = project.join(inside).canonicalize().ok()?;
        path.starts_with(&project).then_some(path)
    }

    pub fn disk_function(
        &mut self,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let text = || given.first().map(path_text).unwrap_or_default();
        Ok(Some(match name {
            "__place" => {
                let text = text();
                // As the system, that finds nothing there.
                Value::text(if text.is_empty() {
                    text
                } else {
                    self.place_on_disk(&text)
                })
            }
            "__go" => {
                self.folder = Some(self.place_on_disk(&text()));
                Value::Unit
            }
            "__disk_is_folder" => {
                let key = text();
                let is_root = key.ends_with('/');
                let is_folder = || self.in_project(&key).is_some_and(|it| it.is_dir());
                Value::Bool(is_root || is_folder())
            }
            "__disk_names" => {
                let folder = self.in_project(&text()).and_then(|it| it.read_dir().ok());
                let names = folder.into_iter().flatten().flatten();
                let names = names.map(|it| it.file_name().to_string_lossy().into_owned());
                Value::list(names.map(Value::text))
            }
            "__disk_file" => {
                let key = text();
                let Some(path) = self.in_project(&key).filter(|it| it.is_file()) else {
                    if self.index.source.project.is_some() {
                        self.note(format!("`{key}` is not in the project"));
                    }
                    return Ok(Some(Value::Option(None)));
                };
                if path.metadata().is_ok_and(|it| it.len() > MOST) {
                    self.note(format!("`{key}` is too long to be looked at"));
                    return Ok(Some(Value::Option(None)));
                }
                Value::option(
                    std::fs::read(path)
                        .ok()
                        .map(|it| super::native::list_of(&it)),
                )
            }
            "__machine" => {
                use std::env::consts;
                Value::str(match &text()[..] {
                    "os" => consts::OS,
                    "arch" => consts::ARCH,
                    "family" => consts::FAMILY,
                    "exe_suffix" => consts::EXE_SUFFIX,
                    _ => consts::EXE_EXTENSION,
                })
            }
            "__ends" => {
                let code = given.first().and_then(|it| it.read().whole()).unwrap_or(0);
                return Err(Exit::Stop(format!("it ends the program with {code}")));
            }
            _ => return Ok(None),
        }))
    }
}
