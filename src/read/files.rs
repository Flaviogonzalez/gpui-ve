//! The files of the crate the user is writing. They are read again only when they change.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use syn::Item;

use super::source::{Declared, Name, Source};

#[derive(Default)]
pub struct Files {
    read: BTreeMap<PathBuf, File>,
    /// The modules of the crate, as they were the last time.
    modules: Vec<(Name, PathBuf)>,
}

#[derive(Default)]
struct File {
    /// When it was written, and its size.
    stamp: Option<(SystemTime, u64)>,
    /// The last ones that could be read, because it can be half written.
    items: Option<Vec<Item>>,
    declared: Vec<Declared>,
    error: Option<String>,
}

impl Files {
    /// Looks at the crate that `file` is in. Returns the module it is, and whether anything is not
    /// as it was the last time.
    pub fn look(&mut self, file: &Path) -> (Name, bool) {
        let mut is_new = false;
        let mut modules = Vec::new();
        let is_it = |(_, path): &&(Name, PathBuf)| path == file;
        let roots = file.ancestors().skip(1);
        let roots = roots.flat_map(|folder| ["lib.rs", "main.rs"].map(|root| folder.join(root)));
        // The nearest one that gets to it.
        for root in roots.filter(|root| root.is_file()) {
            modules.clear();
            self.walk(Vec::new(), root, &mut modules, &mut is_new);
            if modules.iter().any(|module| is_it(&module)) {
                break;
            }
        }
        // It is not declared anywhere, so nothing else is known of its crate.
        if !modules.iter().any(|module| is_it(&module)) {
            modules.clear();
            self.walk(Vec::new(), file.to_owned(), &mut modules, &mut is_new);
        }
        let name = modules.iter().find(is_it).map(|(name, _)| name.clone());
        is_new |= modules != self.modules;
        self.modules = modules;
        (name.unwrap_or_default(), is_new)
    }

    fn walk(
        &mut self,
        name: Name,
        path: PathBuf,
        modules: &mut Vec<(Name, PathBuf)>,
        is_new: &mut bool,
    ) {
        // With `#[path]` a file can lead to itself.
        if modules.iter().any(|(_, known)| *known == path) {
            return;
        }
        let file = self.read.entry(path.clone()).or_default();
        *is_new |= file.refresh(&path);
        let declared = file.declared.clone();
        modules.push((name.clone(), path.clone()));
        for module in declared {
            if let Some(file) = module.find(&path, name.is_empty()) {
                let name = [&name[..], &[module.name]].concat();
                self.walk(name, file, modules, is_new);
            }
        }
    }

    /// Why this file could not be read now.
    pub fn error(&self, file: &Path) -> Option<&str> {
        self.read.get(file)?.error.as_deref()
    }

    /// The first file of the crate that could never be read, and why.
    pub fn unknown(&self) -> Option<(&Path, &str)> {
        self.modules.iter().find_map(|(_, path)| {
            let file = self.read.get(path)?;
            let error = file.error.as_deref().filter(|_| file.items.is_none())?;
            Some((path.as_path(), error))
        })
    }

    /// What was written in a file the last time it could be read.
    pub fn items(&self, file: &Path) -> &[Item] {
        let file = self.read.get(file);
        file.and_then(|file| file.items.as_deref()).unwrap_or(&[])
    }

    pub fn source(&self) -> Source {
        let mut source = Source::default();
        for (name, path) in &self.modules {
            source.add(name.clone(), self.items(path).to_vec());
        }
        source
    }
}

impl File {
    /// True when it is not as it was.
    fn refresh(&mut self, path: &Path) -> bool {
        let stamp = fs::metadata(path).and_then(|data| Ok((data.modified()?, data.len())));
        let stamp = stamp.ok();
        // Without it there is no way to know, so it is read each time.
        if stamp.is_some() && stamp == self.stamp {
            return false;
        }
        self.stamp = stamp;
        let text = fs::read_to_string(path).map_err(|error| error.to_string());
        let parsed = text.and_then(|text| {
            syn::parse_file(&text).map_err(|error| format!("is not Rust: {error}"))
        });
        match parsed {
            Ok(parsed) => {
                self.declared = parsed
                    .items
                    .iter()
                    .filter_map(|item| match item {
                        Item::Mod(item) => Declared::of(item),
                        _ => None,
                    })
                    .collect();
                self.items = Some(parsed.items);
                self.error = None;
            }
            Err(error) => self.error = Some(error),
        }
        true
    }
}
