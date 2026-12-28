//! Files, the environment, programs, and the panics of a number and of a `RefCell`.

use std::{
    cell::{Ref, RefCell, RefMut},
    collections::BTreeMap,
    env,
    fs::{self, File, OpenOptions},
    fmt,
    hint::black_box,
    io::{self, BufRead, BufReader, BufWriter, ErrorKind, Read, Seek, SeekFrom, Write},
    net::TcpListener,
    panic::{self, AssertUnwindSafe, Location},
    path::{Path, PathBuf},
    process::{Command, ExitCode},
};

/// A folder that goes when nobody has it.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> io::Result<Self> {
        let path = env::temp_dir().join(format!("gpui-ve-{name}"));
        if path.exists() {
            fs::remove_dir_all(&path)?;
        }
        fs::create_dir_all(&path)?;
        Ok(Self(path))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn names(path: &Path) -> io::Result<Vec<String>> {
    let mut all = Vec::new();
    for entry in fs::read_dir(path)? {
        let entry = entry?;
        let sign = if entry.file_type()?.is_dir() { "/" } else { "" };
        all.push(format!("{}{sign}", entry.file_name().to_string_lossy()));
    }
    all.sort();
    Ok(all)
}

/// How long each one is, with all that is inside of it.
fn sizes(path: &Path, start: &Path, all: &mut BTreeMap<String, u64>) -> io::Result<u64> {
    let about = path.metadata()?;
    let size = if about.is_dir() {
        let mut whole = 0;
        for entry in path.read_dir()? {
            whole += sizes(&entry?.path(), start, all)?;
        }
        whole
    } else {
        about.len()
    };
    let name = path.strip_prefix(start).map_err(io::Error::other)?;
    all.insert(name.to_string_lossy().replace('\\', "/"), size);
    Ok(size)
}

fn files(lines: &mut Vec<String>) -> io::Result<()> {
    let folder = Folder::new("files")?;
    let at = |name: &str| folder.0.join(name);
    fs::create_dir_all(at("a/b/c"))?;
    lines.push(format!("{:?}", fs::create_dir(at("a")).map_err(|it| it.kind())));
    lines.push(format!("{:?}", fs::create_dir(at("x/y")).map_err(|it| it.kind())));
    fs::write(at("a/one.txt"), "the first\nand the last")?;
    fs::write(at("a/b/two.bin"), [1u8, 2, 255])?;
    lines.push(format!("{:?} {:?}", names(&at("a"))?, names(&at("a/b"))?));
    lines.push(format!("{:?}", fs::read_to_string(at("a/one.txt"))?));
    lines.push(format!("{:?}", fs::read(at("a/b/two.bin"))?));
    let wrong = fs::read_to_string(at("a/b/two.bin")).unwrap_err();
    lines.push(format!("{:?} {wrong}", wrong.kind()));
    lines.push(format!("{:?}", File::open(at("none")).map_err(|it| it.kind()).err()));

    let mut out = BufWriter::new(File::create(at("log"))?);
    for index in 0..4 {
        writeln!(out, "line {index}")?;
    }
    lines.push(at("log").metadata()?.len().to_string());
    drop(out);
    lines.push(at("log").metadata()?.len().to_string());
    OpenOptions::new().append(true).open(at("log"))?.write_all(b"more")?;
    let all = BufReader::new(File::open(at("log"))?).lines();
    lines.push(format!("{:?}", all.map_while(Result::ok).collect::<Vec<_>>()));

    let mut file = OpenOptions::new().read(true).write(true).open(at("log"))?;
    file.seek(SeekFrom::Start(5))?;
    file.write_all(b"X")?;
    let mut four = [0; 4];
    file.read_exact(&mut four)?;
    lines.push(format!("{:?} {}", four.escape_ascii().to_string(), file.stream_position()?));
    lines.push(format!("{:?}", file.seek(SeekFrom::End(-4))?));
    let mut rest = String::new();
    file.read_to_string(&mut rest)?;
    lines.push(rest);
    lines.push(format!("{:?}", file.seek(SeekFrom::Current(-99)).map_err(|it| it.kind())));
    file.set_len(2)?;
    lines.push(format!("{:?}", fs::read_to_string(at("log"))?));
    let made = OpenOptions::new().write(true).create_new(true).open(at("log"));
    lines.push(format!("{:?}", made.map_err(|it| it.kind()).err()));
    lines.push(format!("{:?}", OpenOptions::new().open(at("log")).map_err(|it| it.kind()).err()));
    drop(file);

    lines.push(format!("{}", fs::copy(at("a/one.txt"), at("a/b/c/copy"))?));
    fs::rename(at("a/b"), at("moved"))?;
    lines.push(format!("{} {:?}", at("a/b").exists(), names(&at("moved/c"))?));
    let mut all = BTreeMap::new();
    sizes(&folder.0, &folder.0, &mut all)?;
    lines.push(format!("{all:?}"));
    lines.push(format!("{:?}", fs::remove_dir(at("moved")).map_err(|it| it.kind())));
    fs::remove_file(at("a/one.txt"))?;
    fs::remove_dir(at("a"))?;
    lines.push(format!("{:?}", names(&folder.0)?));
    let there = folder.0.clone();
    drop(folder);
    lines.push(format!("{} {:?}", there.is_dir(), names(&there).map_err(|it| it.kind())));
    Ok(())
}

fn around(lines: &mut Vec<String>) {
    lines.push(format!("{:?}", env::var("GPUI_VE_NOBODY_SETS_IT")));
    let port = env::var("GPUI_VE_NOBODY_SETS_IT").ok().and_then(|it| it.parse().ok());
    lines.push(format!("{}", port.unwrap_or(8080u16)));
    lines.push(format!("{} {}", env::consts::OS, env::consts::EXE_SUFFIX));
    lines.push(format!("{} {}", env::args().count() > 0, env::current_dir().is_ok()));
    let mut command = Command::new("gpui-ve-is-not-a-program");
    command.arg("--one").args(["two", "a b"]);
    lines.push(format!("{command:?}"));
    lines.push(format!("{:?}", command.output().map_err(|it| it.kind()).err()));
    lines.push(format!("{}", ExitCode::from(0) == ExitCode::SUCCESS));
    lines.push(format!("{}", TcpListener::bind("none.invalid:0").is_err()));
}

fn said(run: impl FnOnce() -> u32) -> String {
    match panic::catch_unwind(AssertUnwindSafe(run)) {
        Ok(it) => it.to_string(),
        Err(it) => match it.downcast_ref::<&str>() {
            Some(it) => it.to_string(),
            None => it.downcast_ref::<String>().cloned().unwrap_or_default(),
        },
    }
}

fn wrongs(lines: &mut Vec<String>) {
    let (some, none) = (black_box(200u8), black_box(0u32));
    lines.push(said(|| u32::from(some + 100)));
    lines.push(said(|| none - 1));
    lines.push(said(|| u32::from(some * 2)));
    lines.push(said(|| u32::from(some << black_box(9))));
    lines.push(said(|| u32::from(some >> 3) + none));
    lines.push(said(|| {
        let mut all = i8::MIN;
        all -= black_box(1);
        all as u32
    }));

    let cell = RefCell::new((1, vec![2]));
    let first = cell.borrow_mut();
    lines.push(format!("{:?}", cell.try_borrow().map(|it| it.0)));
    lines.push(cell.try_borrow_mut().map(|_| ()).unwrap_err().to_string());
    lines.push(said(|| cell.borrow().0));
    drop(first);
    let (one, two) = (cell.borrow(), cell.borrow());
    lines.push(said(|| cell.borrow_mut().0));
    lines.push(format!("{} {}", one.0 + two.0, cell.try_borrow_mut().is_err()));
    drop((one, two));
    RefMut::map(cell.borrow_mut(), |it| &mut it.1).push(3);
    lines.push(format!("{:?}", Ref::map(cell.borrow(), |it| &it.1)));
    cell.borrow_mut().0 += 1;
    lines.push(format!("{cell:?}"));
    let taken = cell.borrow_mut();
    lines.push(format!("{cell:?} {}", taken.0));
}

fn places(lines: &mut Vec<String>) {
    let (one, line) = (Location::caller(), line!());
    lines.push(format!("{} {}", line - one.line(), one.column()));
    lines.push(format!("{} {}", column!(), module_path!().contains("::")));
    lines.push(format!("{:?}", fmt::from_fn(|f| write!(f, "{}", 1 + 1))));
}

fn lists(lines: &mut Vec<String>) {
    let all = [1, 2, 3, 4, 5];
    lines.push(format!("{:?}", all.array_windows::<3>().map(|[a, b, c]| a * b - c).collect::<Vec<_>>()));
    lines.push(format!("{:?} {:?}", all.as_chunks::<2>(), all.as_rchunks::<3>()));
    lines.push(format!("{:?} {:?}", all.split_first_chunk::<2>(), all.split_last_chunk::<9>()));
    lines.push(format!("{:?} {:?}", [[1, 2], [3, 4]].as_flattened(), b" a b\n".trim_ascii()));
    let mut own = all.to_vec();
    lines.push(format!("{:?}", own.extract_if(1.., |it| *it % 2 == 0).collect::<Vec<_>>()));
    own.copy_within(..2, 1);
    lines.push(format!("{own:?} {:?}", own.clone().select_nth_unstable(1)));
    if let Ok([first, last]) = own.get_disjoint_mut([0, 2]) {
        std::mem::swap(first, last);
    }
    lines.push(format!("{own:?}"));
    lines.push(format!("{:?}", own.get_disjoint_mut([1, 1])));
}

pub fn lines() -> Vec<String> {
    panic::set_hook(Box::new(|_| {}));
    let mut lines = Vec::new();
    if let Err(it) = files(&mut lines) {
        lines.push(format!("{:?} {}", it.kind(), it.kind() == ErrorKind::NotFound));
    }
    around(&mut lines);
    wrongs(&mut lines);
    places(&mut lines);
    lists(&mut lines);
    let _ = panic::take_hook();
    lines
}
