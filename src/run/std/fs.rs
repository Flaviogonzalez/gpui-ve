use std::{
    cell::{Cell, RefCell},
    collections::BTreeMap,
    ffi::OsString,
    fmt,
    io::{self, ErrorKind, Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    rc::Rc,
    time::SystemTime,
};

/// What was written or looked at. What is not here is asked to the project, and never goes to it.
static DISK: RefCell<BTreeMap<String, Node>> = RefCell::new(BTreeMap::new());

#[derive(Clone)]
enum Node {
    File(Rc<Held>),
    Dir,
    /// It was taken out.
    Gone,
}

struct Held {
    bytes: RefCell<Vec<u8>>,
    is_fixed: Cell<bool>,
    changed: Cell<SystemTime>,
}

pub struct File {
    held: Rc<Held>,
    at: Rc<Cell<usize>>,
    reads: bool,
    writes: bool,
    appends: bool,
}

#[derive(Clone, Debug)]
pub struct OpenOptions {
    read: bool,
    write: bool,
    append: bool,
    truncate: bool,
    create: bool,
    create_new: bool,
}

#[derive(Clone)]
pub struct Metadata {
    kind: FileType,
    len: u64,
    is_fixed: bool,
    changed: SystemTime,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct FileType {
    is_dir: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Permissions {
    readonly: bool,
}

pub struct DirEntry {
    folder: PathBuf,
    name: String,
}

pub struct ReadDir {
    folder: PathBuf,
    names: std::vec::IntoIter<String>,
}

#[derive(Debug, Default)]
pub struct DirBuilder {
    recursive: bool,
}

fn failed<T>(kind: ErrorKind) -> io::Result<T> {
    Err(io::Error::from(kind))
}

fn held(bytes: Vec<u8>) -> Rc<Held> {
    Rc::new(Held {
        bytes: RefCell::new(bytes),
        is_fixed: Cell::new(false),
        changed: Cell::new(SystemTime::now()),
    })
}

/// What is in a path that `__place` cleaned.
fn look(key: &String) -> Option<Node> {
    let known = DISK.borrow().get(key).cloned();
    match known {
        Some(Node::Gone) => return None,
        Some(it) => return Some(it),
        None => {}
    }
    if __disk_is_folder(key) {
        return Some(Node::Dir);
    }
    let bytes: Vec<u8> = __disk_file(key)?;
    let node = Node::File(held(bytes));
    DISK.borrow_mut().insert(key.clone(), node.clone());
    Some(node)
}

fn put(key: String, node: Node) {
    DISK.borrow_mut().insert(key, node);
}

fn folder_of(key: &String) -> String {
    match key.rsplit_once('/') {
        Some((folder, _)) if folder.contains('/') => folder.to_string(),
        Some((folder, _)) => format!("{folder}/"),
        None => String::new(),
    }
}

fn has_folder(key: &String) -> io::Result<()> {
    match look(&folder_of(key)) {
        Some(Node::Dir) => Ok(()),
        _ => failed(ErrorKind::NotFound),
    }
}

fn file(path: impl AsRef<Path>) -> io::Result<Rc<Held>> {
    match look(&__place(path)) {
        Some(Node::File(it)) => Ok(it),
        Some(_) => failed(ErrorKind::PermissionDenied),
        None => failed(ErrorKind::NotFound),
    }
}

/// The names in a folder, in their order.
fn names(key: &String) -> Vec<String> {
    let start = if key.ends_with('/') { key.clone() } else { format!("{key}/") };
    let mut all: Vec<String> = __disk_names(key);
    for (other, node) in DISK.borrow().iter() {
        let Some(name) = other.strip_prefix(start.as_str()) else {
            continue;
        };
        if name.is_empty() || name.contains('/') {
            continue;
        }
        all.retain(|it| it != name);
        if !matches!(node, Node::Gone) {
            all.push(name.to_string());
        }
    }
    all.sort();
    all
}

pub fn read(path: impl AsRef<Path>) -> io::Result<Vec<u8>> {
    let it = file(path)?;
    let bytes = it.bytes.borrow().clone();
    Ok(bytes)
}

pub fn read_to_string(path: impl AsRef<Path>) -> io::Result<String> {
    match String::from_utf8(read(path)?) {
        Ok(it) => Ok(it),
        Err(_) => Err(io::Error::new(
            ErrorKind::InvalidData,
            "stream did not contain valid UTF-8",
        )),
    }
}

pub fn write(path: impl AsRef<Path>, bytes: impl AsRef<[u8]>) -> io::Result<()> {
    let mut to = File::create(path)?;
    to.write_all(bytes.as_ref())
}

pub fn exists(path: impl AsRef<Path>) -> io::Result<bool> {
    Ok(look(&__place(path)).is_some())
}

pub fn metadata(path: impl AsRef<Path>) -> io::Result<Metadata> {
    match look(&__place(path)) {
        Some(Node::File(it)) => Ok(about(&it)),
        Some(_) => Ok(Metadata {
            kind: FileType { is_dir: true },
            len: 0,
            is_fixed: false,
            changed: SystemTime::now(),
        }),
        None => failed(ErrorKind::NotFound),
    }
}

pub fn symlink_metadata(path: impl AsRef<Path>) -> io::Result<Metadata> {
    metadata(path)
}

fn about(it: &Rc<Held>) -> Metadata {
    Metadata {
        kind: FileType { is_dir: false },
        len: it.bytes.borrow().len() as u64,
        is_fixed: it.is_fixed.get(),
        changed: it.changed.get(),
    }
}

pub fn canonicalize(path: impl AsRef<Path>) -> io::Result<PathBuf> {
    let key = __place(path);
    match look(&key) {
        Some(_) => Ok(PathBuf::from(key)),
        None => failed(ErrorKind::NotFound),
    }
}

pub fn create_dir(path: impl AsRef<Path>) -> io::Result<()> {
    let key = __place(path);
    if look(&key).is_some() {
        return failed(ErrorKind::AlreadyExists);
    }
    has_folder(&key)?;
    put(key, Node::Dir);
    Ok(())
}

pub fn create_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    make_all(__place(path))
}

fn make_all(key: String) -> io::Result<()> {
    match look(&key) {
        Some(Node::Dir) => Ok(()),
        Some(_) => failed(ErrorKind::AlreadyExists),
        None => {
            let folder = folder_of(&key);
            if folder == key || folder.is_empty() {
                return failed(ErrorKind::NotFound);
            }
            make_all(folder)?;
            put(key, Node::Dir);
            Ok(())
        }
    }
}

pub fn remove_file(path: impl AsRef<Path>) -> io::Result<()> {
    let key = __place(path);
    match look(&key) {
        Some(Node::File(it)) if it.is_fixed.get() => failed(ErrorKind::PermissionDenied),
        Some(Node::File(_)) => {
            put(key, Node::Gone);
            Ok(())
        }
        Some(_) => failed(ErrorKind::PermissionDenied),
        None => failed(ErrorKind::NotFound),
    }
}

pub fn remove_dir(path: impl AsRef<Path>) -> io::Result<()> {
    let key = __place(path);
    match look(&key) {
        Some(Node::Dir) if !names(&key).is_empty() => failed(ErrorKind::DirectoryNotEmpty),
        Some(Node::Dir) => {
            put(key, Node::Gone);
            Ok(())
        }
        Some(_) => failed(ErrorKind::NotADirectory),
        None => failed(ErrorKind::NotFound),
    }
}

pub fn remove_dir_all(path: impl AsRef<Path>) -> io::Result<()> {
    let key = __place(path);
    match look(&key) {
        Some(Node::Dir) => {
            take_out(key);
            Ok(())
        }
        Some(_) => failed(ErrorKind::NotADirectory),
        None => failed(ErrorKind::NotFound),
    }
}

fn take_out(key: String) {
    for name in names(&key) {
        take_out(format!("{key}/{name}"));
    }
    put(key, Node::Gone);
}

pub fn rename(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<()> {
    let (from, to) = (__place(from), __place(to));
    if look(&from).is_none() {
        return failed(ErrorKind::NotFound);
    }
    has_folder(&to)?;
    moves(from, to);
    Ok(())
}

fn moves(from: String, to: String) {
    if from == to {
        return;
    }
    let Some(node) = look(&from) else {
        return;
    };
    if let Node::Dir = node {
        put(to.clone(), Node::Dir);
        for name in names(&from) {
            moves(format!("{from}/{name}"), format!("{to}/{name}"));
        }
    } else {
        put(to, node);
    }
    put(from, Node::Gone);
}

pub fn copy(from: impl AsRef<Path>, to: impl AsRef<Path>) -> io::Result<u64> {
    let bytes = read(from)?;
    let count = bytes.len() as u64;
    write(to, bytes)?;
    Ok(count)
}

pub fn read_dir(path: impl AsRef<Path>) -> io::Result<ReadDir> {
    let key = __place(&path);
    match look(&key) {
        Some(Node::Dir) => Ok(ReadDir {
            folder: path.as_ref().to_path_buf(),
            names: names(&key).into_iter(),
        }),
        Some(_) => failed(ErrorKind::NotADirectory),
        None => failed(ErrorKind::NotFound),
    }
}

pub fn set_permissions(path: impl AsRef<Path>, to: Permissions) -> io::Result<()> {
    file(path)?.is_fixed.set(to.readonly);
    Ok(())
}

impl Iterator for ReadDir {
    type Item = io::Result<DirEntry>;

    fn next(&mut self) -> Option<io::Result<DirEntry>> {
        let name = self.names.next()?;
        Some(Ok(DirEntry {
            folder: self.folder.clone(),
            name,
        }))
    }
}

impl DirEntry {
    pub fn path(&self) -> PathBuf {
        self.folder.join(&self.name)
    }

    pub fn file_name(&self) -> OsString {
        OsString::from(self.name.clone())
    }

    pub fn metadata(&self) -> io::Result<Metadata> {
        metadata(self.path())
    }

    pub fn file_type(&self) -> io::Result<FileType> {
        Ok(self.metadata()?.kind)
    }
}

impl fmt::Debug for DirEntry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("DirEntry").field(&self.path()).finish()
    }
}

impl DirBuilder {
    pub fn new() -> Self {
        Self { recursive: false }
    }

    pub fn recursive(&mut self, it: bool) -> &mut Self {
        self.recursive = it;
        self
    }

    pub fn create(&self, path: impl AsRef<Path>) -> io::Result<()> {
        if self.recursive { create_dir_all(path) } else { create_dir(path) }
    }
}

impl Metadata {
    pub fn len(&self) -> u64 {
        self.len
    }

    pub fn is_dir(&self) -> bool {
        self.kind.is_dir
    }

    pub fn is_file(&self) -> bool {
        !self.kind.is_dir
    }

    pub fn is_symlink(&self) -> bool {
        false
    }

    pub fn file_type(&self) -> FileType {
        self.kind
    }

    pub fn permissions(&self) -> Permissions {
        Permissions {
            readonly: self.is_fixed,
        }
    }

    pub fn modified(&self) -> io::Result<SystemTime> {
        Ok(self.changed)
    }

    pub fn accessed(&self) -> io::Result<SystemTime> {
        Ok(self.changed)
    }

    pub fn created(&self) -> io::Result<SystemTime> {
        Ok(self.changed)
    }
}

impl FileType {
    pub fn is_dir(&self) -> bool {
        self.is_dir
    }

    pub fn is_file(&self) -> bool {
        !self.is_dir
    }

    pub fn is_symlink(&self) -> bool {
        false
    }
}

impl Permissions {
    pub fn readonly(&self) -> bool {
        self.readonly
    }

    pub fn set_readonly(&mut self, it: bool) {
        self.readonly = it;
    }
}

impl OpenOptions {
    pub fn new() -> Self {
        Self {
            read: false,
            write: false,
            append: false,
            truncate: false,
            create: false,
            create_new: false,
        }
    }

    pub fn read(&mut self, it: bool) -> &mut Self {
        self.read = it;
        self
    }

    pub fn write(&mut self, it: bool) -> &mut Self {
        self.write = it;
        self
    }

    pub fn append(&mut self, it: bool) -> &mut Self {
        self.append = it;
        self
    }

    pub fn truncate(&mut self, it: bool) -> &mut Self {
        self.truncate = it;
        self
    }

    pub fn create(&mut self, it: bool) -> &mut Self {
        self.create = it;
        self
    }

    pub fn create_new(&mut self, it: bool) -> &mut Self {
        self.create_new = it;
        self
    }

    pub fn open(&self, path: impl AsRef<Path>) -> io::Result<File> {
        let writes = self.write || self.append;
        let makes = self.create || self.create_new;
        let is_wrong = !(self.read || writes)
            || !writes && (makes || self.truncate)
            || self.append && self.truncate && !self.create_new;
        if is_wrong {
            return failed(ErrorKind::InvalidInput);
        }
        let key = __place(path);
        let held = match look(&key) {
            Some(_) if self.create_new => return failed(ErrorKind::AlreadyExists),
            Some(Node::File(it)) => {
                if writes && it.is_fixed.get() {
                    return failed(ErrorKind::PermissionDenied);
                }
                if self.truncate {
                    it.bytes.borrow_mut().clear();
                }
                it
            }
            Some(_) => return failed(ErrorKind::PermissionDenied),
            None if makes => {
                has_folder(&key)?;
                let it = held(Vec::new());
                put(key, Node::File(it.clone()));
                it
            }
            None => return failed(ErrorKind::NotFound),
        };
        Ok(File {
            held,
            at: Rc::new(Cell::new(0)),
            reads: self.read,
            writes,
            appends: self.append,
        })
    }
}

impl File {
    pub fn open(path: impl AsRef<Path>) -> io::Result<File> {
        OpenOptions::new().read(true).open(path)
    }

    pub fn create(path: impl AsRef<Path>) -> io::Result<File> {
        OpenOptions::new().write(true).create(true).truncate(true).open(path)
    }

    pub fn create_new(path: impl AsRef<Path>) -> io::Result<File> {
        OpenOptions::new().read(true).write(true).create_new(true).open(path)
    }

    pub fn options() -> OpenOptions {
        OpenOptions::new()
    }

    pub fn metadata(&self) -> io::Result<Metadata> {
        Ok(about(&self.held))
    }

    pub fn set_len(&self, len: u64) -> io::Result<()> {
        if !self.writes {
            return failed(ErrorKind::PermissionDenied);
        }
        self.held.bytes.borrow_mut().resize(len as usize, 0u8);
        Ok(())
    }

    pub fn sync_all(&self) -> io::Result<()> {
        Ok(())
    }

    pub fn sync_data(&self) -> io::Result<()> {
        Ok(())
    }

    pub fn try_clone(&self) -> io::Result<File> {
        Ok(File {
            held: self.held.clone(),
            at: self.at.clone(),
            reads: self.reads,
            writes: self.writes,
            appends: self.appends,
        })
    }

    pub fn set_permissions(&self, to: Permissions) -> io::Result<()> {
        self.held.is_fixed.set(to.readonly);
        Ok(())
    }
}

impl Read for File {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        if !self.reads {
            return failed(ErrorKind::PermissionDenied);
        }
        let bytes = self.held.bytes.borrow();
        let start = self.at.get().min(bytes.len());
        let count = to.len().min(bytes.len() - start);
        to[..count].copy_from_slice(&bytes[start..start + count]);
        self.at.set(start + count);
        Ok(count)
    }
}

impl Write for File {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        if !self.writes {
            return failed(ErrorKind::PermissionDenied);
        }
        let mut bytes = self.held.bytes.borrow_mut();
        let start = if self.appends { bytes.len() } else { self.at.get() };
        let end = start + from.len();
        if bytes.len() < end {
            bytes.resize(end, 0u8);
        }
        bytes[start..end].copy_from_slice(from);
        self.at.set(end);
        self.held.changed.set(SystemTime::now());
        Ok(from.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Seek for File {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let (from, by) = match to {
            SeekFrom::Start(it) => (0i64, it as i64),
            SeekFrom::End(it) => (self.held.bytes.borrow().len() as i64, it),
            SeekFrom::Current(it) => (self.at.get() as i64, it),
        };
        if from + by < 0 {
            return failed(ErrorKind::InvalidInput);
        }
        self.at.set((from + by) as usize);
        Ok((from + by) as u64)
    }
}
