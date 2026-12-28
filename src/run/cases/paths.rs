//! Paths and the texts of the system, that are only names here.

use std::{
    borrow::Cow,
    ffi::{CStr, CString, OsStr, OsString},
    path::{Component, Path, PathBuf},
};

/// `a/./b/../c` without what it doesn't need.
fn clean(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            Component::CurDir => {}
            Component::ParentDir if out.file_name().is_some() => {
                out.pop();
            }
            Component::Normal(name) => out.push(name),
            other => out.push(other),
        }
    }
    out
}

fn shown(path: &Path) -> String {
    path.components()
        .map(|it| it.as_os_str().to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join("|")
}

pub fn lines() -> Vec<String> {
    let mut lines = Vec::new();
    for text in ["src/run/mod.rs", "a/./b/../c", "../x", "/etc/hosts", "archive.tar.gz", ".hidden", "dir/", "", "a//b"] {
        let path = Path::new(text);
        lines.push(format!("{} {:?} {:?} {:?}", path.display(), path.file_name(), path.extension(), path.file_stem()));
        lines.push(format!("{:?} {} {}", path.parent(), path.has_root(), path.components().count()));
        lines.push(format!("{} {}", shown(path), shown(&clean(path))));
    }
    let path = Path::new("src/run/mod.rs");
    lines.push(format!("{} {} {}", path.starts_with("src"), path.starts_with("sr"), path.ends_with("run/mod.rs")));
    lines.push(format!("{:?} {:?}", path.strip_prefix("src").map(shown), path.strip_prefix("x").map_err(|it| it.to_string())));
    lines.push(shown(&path.with_extension("txt")));
    lines.push(shown(&path.with_file_name("a.b")));
    lines.push(path.ancestors().map(shown).collect::<Vec<_>>().join(" > "));
    lines.push(format!("{:?}", path.iter().collect::<Vec<_>>()));
    lines.push(format!("{:?}", path.to_str().map(str::len)));
    let mut own = PathBuf::from("a");
    own.push("b.c");
    lines.push(format!("{} {} {}", shown(&own), own.set_extension("d"), shown(&own)));
    own.set_file_name("e");
    lines.push(format!("{} {}", shown(&own), own.pop()));
    own.push("/root");
    lines.push(shown(&own));
    let all: PathBuf = ["x", "y", "z"].iter().collect();
    lines.push(format!("{} {}", shown(&all), all == Path::new("x").join("y").join("z")));
    lines.push(format!("{:?}", Path::new("b").cmp(Path::new("a/c"))));
    lines.push(format!("{:?}", all.components().next_back()));

    let name: &OsStr = OsStr::new("Name.TXT");
    lines.push(format!("{name:?} {} {:?} {}", name.len(), name.to_str(), name.eq_ignore_ascii_case("name.txt")));
    let mut name: OsString = name.to_ascii_lowercase();
    name.push(".bak");
    lines.push(format!("{name:?} {} {:?}", name == "name.txt.bak", name.clone().into_string()));
    lines.push(match name.to_string_lossy() {
        Cow::Borrowed(it) => format!("borrowed {it}"),
        Cow::Owned(it) => format!("owned {it}"),
    });

    let text = CString::new("héy").unwrap();
    lines.push(format!("{text:?} {:?} {:?}", text.as_bytes(), text.as_bytes_with_nul().len()));
    lines.push(format!("{:?}", CString::new("a\0b").map_err(|it| (it.nul_position(), it.to_string()))));
    let raw = CStr::from_bytes_until_nul(b"one\0two\0").unwrap();
    lines.push(format!("{:?} {} {}", raw.to_str(), raw.count_bytes(), raw == c"one"));
    lines.push(format!("{:?}", CStr::from_bytes_with_nul(b"one").is_err()));
    lines.push(format!("{}", raw.to_owned().into_string().unwrap()));
    lines
}
