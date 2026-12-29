use std::borrow::{Borrow, Cow};
use std::error::Error;
use std::ffi::{
    CStr, CString, FromBytesWithNulError, IntoStringError, NulError, OsStr, OsString,
};
use std::fmt::{self, Write};
use std::num::NonZero;
use std::path::{self, Component, Path, PathBuf};
use std::rc::Rc;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

struct Note {
    text: String,
}

impl fmt::Debug for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Note({})", self.text)
    }
}

impl fmt::Display for Note {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

impl Error for Note {}

struct Wrap {
    label: String,
    inner: Note,
}

impl fmt::Debug for Wrap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Wrap({}, {:?})", self.label, self.inner)
    }
}

impl fmt::Display for Wrap {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.label)
    }
}

impl Error for Wrap {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.inner)
    }
}

struct Count {
    n: i32,
}

impl fmt::Debug for Count {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Count({})", self.n)
    }
}

impl fmt::Display for Count {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.n)
    }
}

impl Error for Count {}

fn t_path_empty_relative() -> Vec<String> {
    let empty = Path::new("");
    let one = Path::new("a");
    let nested = Path::new("src/run/mod.rs");
    let show = |p: &Path| {
        p.components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("|")
    };
    vec![
        format!("{} {} {} {}", empty.is_empty(), one.is_empty(), nested.is_empty(), Path::new(".").is_empty()),
        format!("{} {} {}", empty.is_relative(), one.is_relative(), nested.is_relative()),
        format!("{} {} {}", empty.is_absolute(), one.is_absolute(), nested.has_root()),
        format!("{} {} {}", empty.has_root(), one.has_root(), Path::new("dir/").has_root()),
        format!("{:?} {:?}", empty.as_os_str().to_str(), nested.as_os_str().to_str()),
        format!("{} {}", show(empty), show(Path::new("dir/"))),
        format!("{} {}", path::is_separator('/'), path::is_separator('a')),
        format!("{} {}", Path::new("a/b") == "a/b", PathBuf::from("a/b") == String::from("a/b")),
    ]
}

fn t_path_file_parts() -> Vec<String> {
    let names = ["archive.tar.gz", ".hidden", "foo", "foo.", "a/b.rs", "", ".", ".."];
    names
        .iter()
        .map(|text| {
            let path = Path::new(text);
            format!(
                "{:?} {:?} {:?} {:?}",
                path.file_name(),
                path.file_stem(),
                path.file_prefix(),
                path.extension()
            )
        })
        .collect()
}

fn t_path_parent_ancestors() -> Vec<String> {
    let nested = Path::new("src/run/mod.rs");
    let one = Path::new("foo");
    let empty = Path::new("");
    let show = |p: &Path| {
        p.components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("|")
    };
    vec![
        format!("{:?} {:?}", nested.parent().map(show), one.parent().map(show)),
        format!("{:?} {:?}", empty.parent().map(show), Path::new(".").parent().map(show)),
        format!("{:?}", Path::new("..").parent().map(show)),
        format!("{}", nested.ancestors().map(show).collect::<Vec<_>>().join(" > ")),
        format!("{}", one.ancestors().map(show).collect::<Vec<_>>().join(" > ")),
        format!("{}", empty.ancestors().map(show).collect::<Vec<_>>().join(" > ")),
        format!("{}", Path::new("../x").ancestors().map(show).collect::<Vec<_>>().join(" > ")),
    ]
}

fn t_path_starts_ends() -> Vec<String> {
    let path = Path::new("src/run/mod.rs");
    vec![
        format!("{} {} {}", path.starts_with("src"), path.starts_with("sr"), path.starts_with("src/run")),
        format!("{} {} {}", path.ends_with("mod.rs"), path.ends_with("run/mod.rs"), path.ends_with("od.rs")),
        format!("{} {}", path.starts_with(""), path.ends_with("")),
        format!("{} {}", Path::new("").starts_with(""), Path::new("a").starts_with("a/b")),
        format!("{} {}", Path::new("a/b").ends_with("b"), Path::new("a/b/").ends_with("b")),
        format!("{} {}", path.starts_with(Path::new("src/run")), path.ends_with(OsStr::new("mod.rs"))),
    ]
}

fn t_path_strip_trim() -> Vec<String> {
    let path = Path::new("src/run/mod.rs");
    let show = |p: &Path| {
        p.components()
            .map(|c| c.as_os_str().to_string_lossy().into_owned())
            .collect::<Vec<_>>()
            .join("|")
    };
    vec![
        format!("{:?}", path.strip_prefix("src").map(show)),
        format!("{:?}", path.strip_prefix("src/run").map(show)),
        format!("{:?}", path.strip_prefix("src/run/mod.rs").map(show)),
        format!("{:?}", path.strip_prefix("sr").map_err(|e| e.to_string())),
        format!("{:?}", path.strip_prefix("").map(show)),
        format!("{} {}", show(path.trim_prefix("src")), show(path.trim_prefix("nope"))),
        format!("{} {}", show(path.trim_prefix("src/run/mod.rs")), show(Path::new("").trim_prefix("a"))),
        format!("{}", path.trim_prefix("src") == Path::new("run/mod.rs")),
    ]
}

fn t_path_display_str() -> Vec<String> {
    let path = Path::new("src/run/mod.rs");
    let lossy = path.to_string_lossy();
    vec![
        format!("{}", path.display()),
        format!("{}", Path::new("").display()),
        format!("{}", Path::new("hé/файл").display()),
        format!("{:?}", path.to_str()),
        format!("{:?}", Path::new("").to_str()),
        format!("{}", matches!(lossy, Cow::Borrowed("src/run/mod.rs"))),
        format!("{}", Path::new("a/b").to_string_lossy()),
        format!("{:?}", path.to_path_buf().into_os_string().into_string()),
    ]
}

fn t_path_eq_ord() -> Vec<String> {
    vec![
        format!("{}", Path::new("a/b") == Path::new("a/b")),
        format!("{}", Path::new("a/b") == Path::new("a//b")),
        format!("{}", Path::new("a") != Path::new("b")),
        format!("{:?}", Path::new("a").cmp(Path::new("b"))),
        format!("{:?}", Path::new("b").cmp(Path::new("a/c"))),
        format!("{}", Path::new("a/b") < Path::new("a/c")),
        format!("{}", PathBuf::from("same") == Path::new("same")),
        format!("{}", "rel" == Path::new("rel")),
    ]
}

fn t_osstr_new_len() -> Vec<String> {
    let empty = OsStr::new("");
    let ascii = OsStr::new("foo");
    let uni = OsStr::new("hé");
    vec![
        format!("{} {} {}", empty.is_empty(), ascii.is_empty(), empty.len()),
        format!("{} {}", ascii.len(), uni.len()),
        format!("{:?}", ascii.to_str()),
        format!("{:?}", uni.to_str()),
        format!("{:?}", empty.to_str()),
        format!("{}", OsString::new().is_empty()),
        format!("{}", OsString::with_capacity(4).as_os_str().is_empty()),
        format!("{}", OsString::from_str("parsed").unwrap() == "parsed"),
    ]
}

fn t_osstr_ascii() -> Vec<String> {
    let mixed = OsStr::new("Name.TXT");
    let mut owned = OsString::from("AbC");
    owned.make_ascii_lowercase();
    let mut up = OsString::from("xy");
    up.make_ascii_uppercase();
    vec![
        format!("{}", mixed.eq_ignore_ascii_case("name.txt")),
        format!("{}", mixed.eq_ignore_ascii_case("name")),
        format!("{:?}", mixed.to_ascii_lowercase()),
        format!("{:?}", mixed.to_ascii_uppercase()),
        format!("{:?}", owned),
        format!("{:?}", up),
        format!("{} {}", OsStr::new("ABC").is_ascii(), OsStr::new("é").is_ascii()),
        format!("{}", OsStr::new("").is_ascii()),
    ]
}

fn t_osstr_display_str() -> Vec<String> {
    let text = OsStr::new("hello");
    let uni = OsStr::new("привет");
    vec![
        format!("{}", text.display()),
        format!("{}", uni.display()),
        format!("{}", OsStr::new("").display()),
        format!("{:?}", text.to_str()),
        format!("{}", matches!(text.to_string_lossy(), Cow::Borrowed("hello"))),
        format!("{}", uni.to_string_lossy()),
        format!("{:?}", <&str>::try_from(text)),
        format!("{}", text.to_os_string() == "hello"),
    ]
}

fn t_osstring_push_write() -> Vec<String> {
    let mut s = OsString::new();
    s.push("ab");
    s.push(OsStr::new("cd"));
    s.push("é");
    let mut written = OsString::new();
    write!(written, "{}-{}", 7, "z").unwrap();
    written.write_str("!").unwrap();
    let collected: OsString = [OsStr::new("x"), OsStr::new("y")].into_iter().collect();
    let mut extended = OsString::from("p");
    extended.extend([OsString::from("q"), OsString::from("r")]);
    s.reserve(2);
    s.reserve_exact(1);
    let reserved = s.try_reserve(1).is_ok() && s.try_reserve_exact(1).is_ok();
    s.shrink_to_fit();
    s.shrink_to(0);
    let kept = s == "abcdé";
    s.clear();
    vec![
        format!("{} {}", kept, reserved),
        format!("{}", written == "7-z!"),
        format!("{}", collected == "xy"),
        format!("{}", extended == "pqr"),
        format!("{}", s.is_empty()),
        format!("{}", OsString::default() == ""),
    ]
}

fn t_osstr_encoded() -> Vec<String> {
    vec![
        format!("{:?}", OsStr::new("abc").as_encoded_bytes()),
        format!("{:?}", OsStr::new("").as_encoded_bytes()),
        format!("{:?}", OsStr::new("hé").as_encoded_bytes()),
        format!("{}", OsString::from("xy").into_encoded_bytes() == [b'x', b'y']),
        format!("{}", OsStr::new("A").as_encoded_bytes().len()),
        format!("{}", OsStr::new("ok").as_encoded_bytes() == b"ok"),
    ]
}

fn t_cstr_from_bytes() -> Vec<String> {
    let until = CStr::from_bytes_until_nul(b"one\0two\0");
    let with = CStr::from_bytes_with_nul(b"one\0");
    let missing = CStr::from_bytes_until_nul(b"none");
    let no_nul = CStr::from_bytes_with_nul(b"one");
    let interior = CStr::from_bytes_with_nul(b"a\0b\0");
    vec![
        format!("{:?} {:?}", until.map(CStr::to_str), with.map(|c| c.count_bytes())),
        format!("{:?}", missing.map_err(|e| e.to_string())),
        format!("{:?}", no_nul.map_err(|e| e.to_string())),
        format!("{}", matches!(interior, Err(FromBytesWithNulError::InteriorNul { position: 1 }))),
        format!("{:?}", CStr::from_bytes_with_nul(b"\0").map(CStr::is_empty)),
        format!("{}", c"lit".count_bytes()),
        format!("{}", <&CStr>::default().is_empty()),
        format!("{:?}", CStr::from_bytes_until_nul(b"\0").map(|c| c.to_bytes().len())),
    ]
}

fn t_cstr_bytes_str() -> Vec<String> {
    let ascii = c"hello";
    let uni = c"hé";
    let bad = CStr::from_bytes_with_nul(b"\xff\0").unwrap();
    vec![
        format!("{:?} {}", ascii.to_bytes(), ascii.to_bytes_with_nul().len()),
        format!("{:?}", ascii.to_str()),
        format!("{:?}", uni.to_str()),
        format!("{}", bad.to_str().is_err()),
        format!("{}", ascii.is_empty()),
        format!("{}", c"".is_empty()),
        format!("{}", matches!(ascii.to_string_lossy(), Cow::Borrowed("hello"))),
        format!("{}", bad.to_string_lossy()),
    ]
}

fn t_cstr_index_display() -> Vec<String> {
    let text = c"hello";
    vec![
        format!("{:?}", text[0..].to_str()),
        format!("{:?}", text[1..].to_str()),
        format!("{:?}", text[5..].to_str()),
        format!("{}", text.display()),
        format!("{}", c"".display()),
        format!("{}", c"hé".display()),
        format!("{}", CStr::from_bytes_with_nul(b"a\xffb\0").unwrap().display()),
        format!("{}", text[2..].count_bytes()),
    ]
}

fn t_cstring_new_default() -> Vec<String> {
    let from_str = CString::new("hi");
    let from_vec = CString::new(b"hi".to_vec());
    let from_string = CString::new(String::from("hi"));
    let nul = CString::new("a\0b");
    let empty = CString::default();
    let parsed = "ok".parse::<CString>();
    vec![
        format!("{:?}", from_str.as_ref().map(|c| c.as_bytes())),
        format!("{}", from_vec.as_ref().ok() == from_string.as_ref().ok()),
        format!("{:?}", nul.as_ref().map_err(|e: &NulError| (e.nul_position(), e.to_string()))),
        format!("{:?}", empty.as_bytes()),
        format!("{:?}", empty.as_bytes_with_nul()),
        format!("{:?}", parsed.as_ref().map(|c| c.as_c_str().to_str())),
        format!("{:?}", CString::new("").map(|c| c.as_bytes().len())),
        format!("{}", CString::new("hé").unwrap().as_c_str() == c"hé"),
    ]
}

fn t_cstring_into_bytes() -> Vec<String> {
    let text = CString::new("ab").unwrap();
    let bytes = text.clone().into_bytes();
    let with_nul = text.clone().into_bytes_with_nul();
    let recovered = CString::new("z\0z").unwrap_err();
    vec![
        format!("{:?}", bytes),
        format!("{:?}", with_nul),
        format!("{:?}", text.as_bytes()),
        format!("{:?}", text.as_bytes_with_nul()),
        format!("{:?}", CString::new(vec![b'x', 0, b'y']).unwrap_err().into_vec()),
        format!("{}", recovered.nul_position() == 0 || CString::new("a\0").unwrap_err().nul_position() == 1),
        format!("{}", Vec::<u8>::from(CString::new("q").unwrap()) == b"q"),
        format!("{:?}", CString::new("").unwrap().into_bytes_with_nul()),
    ]
}

fn t_cstring_boxed_cow() -> Vec<String> {
    let owned = CString::new("cow").unwrap();
    let boxed = owned.clone().into_boxed_c_str();
    let back = boxed.into_c_string();
    let from_ref: Box<CStr> = Box::from(c"cow");
    let cow_b: Cow<'_, CStr> = Cow::Borrowed(c"cow");
    let cow_o: Cow<'_, CStr> = Cow::Owned(owned.clone());
    let arc: Arc<CStr> = Arc::from(owned.clone());
    let rc: Rc<CStr> = Rc::from(c"cow");
    vec![
        format!("{:?} {:?}", back.as_bytes(), from_ref.to_str()),
        format!("{} {}", matches!(cow_b, Cow::Borrowed(_)), cow_o.into_owned().as_bytes() == b"cow"),
        format!("{:?} {}", arc.to_bytes(), rc.count_bytes()),
        format!("{}", CString::from(Box::<CStr>::from(c"z")).as_bytes() == b"z"),
        format!("{}", matches!(Cow::from(CString::new("m").unwrap()), Cow::Owned(_))),
        format!("{}", CString::new("n").unwrap() == c"n"),
    ]
}

fn t_duration_construct() -> Vec<String> {
    let carried = Duration::new(1, 1_500_000_000);
    vec![
        format!("{} {}", Duration::ZERO.is_zero(), Duration::from_secs(0).is_zero()),
        format!("{} {}", Duration::from_secs(2).as_secs(), Duration::from_millis(1500).as_millis()),
        format!("{} {}", Duration::from_micros(2_000_000).as_secs(), Duration::from_nanos(3).as_nanos()),
        format!("{} {}", carried.as_secs(), carried.subsec_nanos()),
        format!("{}", Duration::from_nanos_u128(1_000_000_001).as_nanos()),
        format!("{} {}", Duration::from_hours(1).as_secs(), Duration::from_mins(2).as_secs()),
        format!("{} {}", Duration::MAX.as_secs() == u64::MAX, Duration::MAX.subsec_nanos()),
        format!("{} {}", Duration::from_hours(0).is_zero(), Duration::new(0, 0) == Duration::ZERO),
    ]
}

fn t_duration_accessors() -> Vec<String> {
    let d = Duration::new(2, 345_678_901);
    vec![
        format!("{} {}", d.as_secs(), d.subsec_millis()),
        format!("{} {}", d.subsec_micros(), d.subsec_nanos()),
        format!("{} {} {}", d.as_millis(), d.as_micros(), d.as_nanos()),
        format!("{} {}", Duration::ZERO.as_millis(), Duration::from_millis(1).subsec_millis()),
        format!("{}", Duration::from_secs(1).abs_diff(Duration::from_millis(250)).as_millis()),
        format!("{}", Duration::from_millis(250).abs_diff(Duration::from_secs(1)).as_millis()),
        format!("{}", Duration::ZERO.abs_diff(Duration::ZERO).is_zero()),
        format!("{:.1} {:.1}", Duration::from_millis(1500).as_secs_f64(), Duration::from_millis(1500).as_secs_f32()),
    ]
}

fn t_duration_checked_sat() -> Vec<String> {
    let a = Duration::from_secs(5);
    let b = Duration::from_secs(2);
    vec![
        format!("{:?}", a.checked_add(b).map(|d| d.as_secs())),
        format!("{:?}", Duration::MAX.checked_add(Duration::from_nanos(1)).map(|d| d.as_secs())),
        format!("{:?}", a.checked_sub(b).map(|d| d.as_secs())),
        format!("{:?}", b.checked_sub(a).map(|d| d.as_secs())),
        format!("{:?}", a.checked_mul(3).map(|d| d.as_secs())),
        format!("{:?}", Duration::MAX.checked_mul(2).map(|d| d.as_secs())),
        format!("{:?} {:?}", a.checked_div(2).map(|d| d.as_secs()), a.checked_div(0).map(|d| d.as_secs())),
        format!("{} {} {}", a.saturating_add(b).as_secs(), b.saturating_sub(a).as_secs(), Duration::MAX.saturating_mul(2) == Duration::MAX),
        format!("{}", Duration::MAX.saturating_add(Duration::from_secs(1)) == Duration::MAX),
    ]
}

fn t_duration_float() -> Vec<String> {
    let one = Duration::from_secs_f64(1.5);
    let half = Duration::from_secs_f32(0.5);
    vec![
        format!("{} {}", one.as_millis(), half.as_millis()),
        format!("{}", Duration::from_secs(2).mul_f64(1.5).as_millis()),
        format!("{}", Duration::from_secs(2).mul_f32(0.5).as_millis()),
        format!("{}", Duration::from_secs(3).div_f64(2.0).as_millis()),
        format!("{}", Duration::from_secs(3).div_f32(2.0).as_millis()),
        format!("{:.1} {:.1}", Duration::from_secs(3).div_duration_f64(Duration::from_secs(2)), Duration::from_secs(3).div_duration_f32(Duration::from_secs(2))),
        format!("{}", Duration::from_secs_f64(0.0).is_zero()),
        format!("{}", Duration::from_secs_f32(2.0).as_secs()),
    ]
}

fn t_duration_ops_sum() -> Vec<String> {
    let mut d = Duration::from_secs(1);
    d += Duration::from_millis(500);
    d -= Duration::from_millis(250);
    d *= 2;
    d /= 2;
    let summed: Duration = [Duration::from_secs(1), Duration::from_secs(2)].into_iter().sum();
    let summed_ref: Duration = [&Duration::from_millis(10), &Duration::from_millis(15)].into_iter().sum();
    vec![
        format!("{}", (Duration::from_secs(1) + Duration::from_secs(2)).as_secs()),
        format!("{}", (Duration::from_secs(3) - Duration::from_secs(1)).as_secs()),
        format!("{}", (Duration::from_millis(10) * 3).as_millis()),
        format!("{}", (Duration::from_millis(10) / 2).as_millis()),
        format!("{}", d.as_millis()),
        format!("{} {}", summed.as_secs(), summed_ref.as_millis()),
        format!("{}", Duration::from_secs(1) < Duration::from_secs(2)),
        format!("{:?}", Duration::from_secs(1).cmp(&Duration::from_millis(1000))),
    ]
}

fn t_duration_try_float() -> Vec<String> {
    vec![
        format!("{:?}", Duration::try_from_secs_f64(1.25).map(|d| d.as_millis())),
        format!("{:?}", Duration::try_from_secs_f32(0.5).map(|d| d.as_millis())),
        format!("{:?}", Duration::try_from_secs_f64(0.0).map(|d| d.is_zero())),
        format!("{:?}", Duration::try_from_secs_f64(-1.0).map_err(|e| e.to_string())),
        format!("{:?}", Duration::try_from_secs_f32(-0.5).map_err(|e| e.to_string())),
        format!("{:?}", Duration::try_from_secs_f64(f64::NAN).map_err(|e| e.to_string())),
        format!("{:?}", Duration::try_from_secs_f64(f64::INFINITY).map_err(|e| e.to_string())),
        format!("{:?}", Duration::try_from_secs_f32(f32::NEG_INFINITY).map_err(|e| e.to_string())),
        format!("{}", Duration::try_from_secs_f64(-2.0).unwrap_err().source().is_none()),
    ]
}

fn t_error_source() -> Vec<String> {
    let leaf = Note { text: "leaf".into() };
    let wrap = Wrap { label: "wrap".into(), inner: Note { text: "leaf".into() } };
    let boxed: Box<dyn Error> = Box::new(wrap);
    vec![
        format!("{} {:?}", leaf, leaf.source().is_none()),
        format!("{}", boxed),
        format!("{:?}", boxed.source().map(ToString::to_string)),
        format!("{:?}", boxed.source().and_then(Error::source).map(ToString::to_string)),
        format!("{}", fmt::Error.source().is_none()),
        format!("{}", fmt::Error),
        format!("{}", CString::new(vec![0xff]).unwrap().into_string().unwrap_err().source().unwrap()),
        format!("{}", Path::new("a").strip_prefix("b").unwrap_err().source().is_none()),
    ]
}

fn t_error_downcast() -> Vec<String> {
    let boxed: Box<dyn Error> = Box::new(Note { text: "down".into() });
    let as_ref: &dyn Error = boxed.as_ref();
    let send: Box<dyn Error + Send> = Box::new(Note { text: "send".into() });
    let both: Box<dyn Error + Send + Sync> = Box::new(Note { text: "both".into() });
    let mut counted: Box<dyn Error> = Box::new(Count { n: 1 });
    if let Some(count) = counted.downcast_mut::<Count>() {
        count.n += 4;
    }
    vec![
        format!("{} {}", as_ref.is::<Note>(), as_ref.is::<Count>()),
        format!("{:?}", as_ref.downcast_ref::<Note>().map(|n| n.text.clone())),
        format!("{}", as_ref.downcast_ref::<Count>().is_none()),
        format!("{:?}", boxed.downcast::<Note>().ok().map(|n| n.text)),
        format!("{}", send.downcast::<Note>().is_ok()),
        format!("{}", both.downcast::<Count>().is_err()),
        format!("{}", counted),
        format!("{:?}", {
            let fail: Box<dyn Error> = Box::new(Note { text: "keep".into() });
            fail.downcast::<Count>().err().map(|e| e.to_string())
        }),
    ]
}

fn t_error_part_types() -> Vec<String> {
    let strip = Path::new("a/b").strip_prefix("z").unwrap_err();
    let until = CStr::from_bytes_until_nul(b"abc").unwrap_err();
    let with = CStr::from_bytes_with_nul(b"abc").unwrap_err();
    let nul = CString::new("a\0b").unwrap_err();
    let vec_err = CString::from_vec_with_nul(b"ab".to_vec()).unwrap_err();
    let float = Duration::try_from_secs_f64(-1.0).unwrap_err();
    let boxed_note: Box<Note> = Box::new(Note { text: "boxed".into() });
    let as_err: &dyn Error = &strip;
    vec![
        format!("{} {}", strip, strip.source().is_none()),
        format!("{} {}", until, with),
        format!("{} {}", nul, vec_err),
        format!("{} {}", float, float.source().is_none()),
        format!("{}", boxed_note),
        format!("{}", as_err),
        format!("{}", (&nul as &dyn Error).to_string()),
        format!("{}", Duration::try_from_secs_f32(f32::NAN).unwrap_err()),
    ]
}

pub fn lines() -> Vec<String> {
    [
        t_path_empty_relative(),
        t_path_file_parts(),
        t_path_parent_ancestors(),
        t_path_starts_ends(),
        t_path_strip_trim(),
        t_path_display_str(),
        t_path_eq_ord(),
        t_osstr_new_len(),
        t_osstr_ascii(),
        t_osstr_display_str(),
        t_osstring_push_write(),
        t_osstr_encoded(),
        t_cstr_from_bytes(),
        t_cstr_bytes_str(),
        t_cstr_index_display(),
        t_cstring_new_default(),
        t_cstring_into_bytes(),
        t_cstring_boxed_cow(),
        t_duration_construct(),
        t_duration_accessors(),
        t_duration_checked_sat(),
        t_duration_float(),
        t_duration_ops_sum(),
        t_duration_try_float(),
        t_error_source(),
        t_error_downcast(),
        t_error_part_types(),
    ]
    .concat()
}
