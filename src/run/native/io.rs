//! `std::io`, for the bytes that are in memory: what reads, what writes, and their errors.
//!
//! Everything goes through one read (`pull`) or one write (`push`), as the traits do. The ones of
//! the code are asked by their own functions, and what they don't say is done here.

use std::{
    io::{Error, ErrorKind},
    rc::Rc,
};

use crate::run::{
    eval::{Exit, Machine, Result},
    ty::{ANY, Ty, Whole},
    value::{Iter, Kind, Part, Place, Struct, Value, shared},
};

use super::{bytes, made};

/// What something of `std::io` gives: it, or an error of the code.
type Io<'a, T> = std::result::Result<T, Value<'a>>;

/// As the standard library has it.
const ROOM: usize = 8 * 1024;

const READERS: [&str; 12] = [
    "Cursor",
    "BufReader",
    "Take",
    "Chain",
    "Empty",
    "Repeat",
    "Stdin",
    "BufWriter",
    "LineWriter",
    "Sink",
    "Stdout",
    "Stderr",
];

macro_rules! kinds {
    ($($name:ident)+) => {
        fn kind_of(name: &str) -> Option<ErrorKind> {
            match name { $(stringify!($name) => Some(ErrorKind::$name),)+ _ => None }
        }
    };
}

kinds! {
    NotFound PermissionDenied ConnectionRefused ConnectionReset ConnectionAborted NotConnected
    AddrInUse AddrNotAvailable BrokenPipe AlreadyExists WouldBlock InvalidInput InvalidData
    TimedOut WriteZero Interrupted Unsupported UnexpectedEof OutOfMemory Other NotADirectory
    IsADirectory DirectoryNotEmpty StorageFull NotSeekable ResourceBusy Deadlock
    HostUnreachable NetworkUnreachable NetworkDown ReadOnlyFilesystem StaleNetworkFileHandle
    QuotaExceeded FileTooLarge ExecutableFileBusy CrossesDevices TooManyLinks InvalidFilename
    ArgumentListTooLong
}

fn kind<'a>(name: &str) -> Value<'a> {
    made("ErrorKind", name, Vec::new())
}

/// An `io::Error`: only its kind, or also a text (`Message`) or any other error (`Custom`).
fn error<'a>(how: &str, of: Value<'a>, inside: Option<Value<'a>>) -> Value<'a> {
    let inside = inside.map(|it| ("inside".to_owned(), it));
    let fields = [("kind".to_owned(), of)].into_iter().chain(inside);
    made("Error", how, fields.collect())
}

fn simple<'a>(of: &str, text: &str) -> Value<'a> {
    error("Message", kind(of), Some(Value::text(text)))
}

/// The kind, how it is made and what it has inside, of an `io::Error`.
fn parts<'a>(value: &Value<'a>) -> Option<(String, String, Option<Value<'a>>)> {
    match value {
        Value::Variant(it) if it.ty.is("Error") => {
            match (&it.fields.first()?.1, it.fields.get(1)) {
                (Value::Variant(of), inside) if of.ty.is("ErrorKind") => Some((
                    of.name.clone(),
                    it.name.clone(),
                    inside.map(|it| it.1.clone()),
                )),
                _ => None,
            }
        }
        _ => None,
    }
}

/// Its text, or what has to be asked for it.
pub fn told<'a>(value: &Value<'a>) -> Option<std::result::Result<String, Value<'a>>> {
    if let Value::Variant(it) = value
        && it.ty.is("ErrorKind")
    {
        return Some(Ok(kind_of(&it.name)?.to_string()));
    }
    let (of, _, inside) = parts(value)?;
    Some(match inside {
        Some(inside) => Err(inside),
        None => Ok(Error::from(kind_of(&of)?).to_string()),
    })
}

/// What `{:?}` writes for an error, and what is debugged inside of it.
pub fn debugged<'a>(value: &Value<'a>) -> Option<(String, Option<Value<'a>>, &'static str)> {
    if let Value::Struct(it) = value
        && let Some(ty @ ("Repeat" | "Empty" | "Sink")) = it.ty.foreign()
    {
        let is_empty = it.fields.borrow().is_empty();
        return Some((
            if is_empty {
                ty.into()
            } else {
                format!("{ty} {{ .. }}")
            },
            None,
            "",
        ));
    }
    let (of, how, inside) = parts(value)?;
    Some(match &how[..] {
        "Message" => (format!("Error {{ kind: {of}, message: "), inside, " }"),
        "Custom" => (format!("Custom {{ kind: {of}, error: "), inside, " }"),
        _ => (format!("Kind({of})"), None, ""),
    })
}

pub fn list<'a>(bytes: &[u8]) -> Value<'a> {
    let bytes = bytes.iter();
    Value::list(bytes.map(|it| Value::Integer((*it).into(), Whole::U8)))
}

fn structure<'a>(ty: &str, fields: Vec<(&str, Value<'a>)>) -> Value<'a> {
    let fields = fields.into_iter().map(|(name, it)| (name.to_owned(), it));
    Value::structure(Ty::new(ty, Vec::new()), fields.collect())
}

fn number<'a>(it: usize) -> Value<'a> {
    Value::Integer(it as i128, Whole::U64)
}

fn field<'a>(of: &Rc<Struct<'a>>, name: &str) -> Value<'a> {
    Value::Place(Rc::new(Place::Field(of.clone(), name.to_owned())))
}

fn count_in(of: &Struct, name: &str) -> usize {
    of.get(name).and_then(|it| it.count()).unwrap_or(0)
}

fn not_known<'a>() -> Exit<'a> {
    Exit::Stop("some bytes are not known".into())
}

/// A slice that goes forward, or something that remembers where it is.
fn source<'a>(value: &Value<'a>) -> Value<'a> {
    match (value, value.read()) {
        (Value::Place(_), _) => value.clone(),
        (_, it @ Value::List(_)) => Value::Place(Rc::new(Place::Slot(shared(it)))),
        (_, it) => it,
    }
}

fn is_io(it: &Struct) -> bool {
    it.ty.foreign().is_some_and(|it| READERS.contains(&it))
}

impl<'a> Machine<'a> {
    fn bytes_of(&mut self, value: &Value<'a>) -> Result<'a, Vec<u8>> {
        if let Value::Text(text) = value.open() {
            return Ok(text.as_bytes().to_vec());
        }
        let values = self.values(&value.open())?.ok_or_else(not_known)?;
        bytes(&values).ok_or_else(not_known)
    }

    /// What a function of the code gave.
    fn answer(&mut self, given: Value<'a>) -> Result<'a, Io<'a, Value<'a>>> {
        match given.read() {
            Value::Good(it) => Ok(Ok((*it).clone())),
            Value::Error(it) => Ok(Err((*it).clone())),
            _ => Err(not_known()),
        }
    }

    /// One read, of as many as there are and no more than those.
    fn pull(&mut self, from: &Value<'a>, most: usize) -> Result<'a, Io<'a, Vec<u8>>> {
        self.step()?;
        let read = from.read();
        let it = match &read {
            Value::List(it) => {
                let mut all = self.bytes_of(&read)?;
                let rest = all.split_off(most.min(all.len()));
                if let Value::Place(place) = from {
                    place.write(Value::of_kind(
                        it.kind,
                        self.values(&list(&rest))?.unwrap_or_default(),
                    ));
                }
                return Ok(Ok(all));
            }
            Value::Struct(it) if is_io(it) => it.clone(),
            Value::Struct(_) | Value::Variant(_) => {
                // Its place, because an array would be copied.
                let to = vec![Value::Integer(0, Whole::U8); most];
                let to = source(&Value::of_kind(Kind::Array, to));
                let gave = self.method(from.clone(), "read", vec![to.clone()], &ANY, &ANY)?;
                return Ok(match self.answer(gave)? {
                    Ok(count) => {
                        let mut all = self.bytes_of(&to)?;
                        all.truncate(count.count().ok_or_else(not_known)?);
                        Ok(all)
                    }
                    Err(error) => Err(error),
                });
            }
            _ => return Err(not_known()),
        };
        match it.ty.foreign().unwrap_or_default() {
            "Take" => {
                let limit = count_in(&it, "limit");
                if limit == 0 {
                    return Ok(Ok(Vec::new()));
                }
                let got = self.pull(&field(&it, "inner"), most.min(limit))?;
                if let Ok(got) = &got {
                    it.put("limit", number(limit - got.len()));
                }
                Ok(got)
            }
            "Chain" => {
                if it.get("done").is_none() {
                    match self.pull(&field(&it, "first"), most)? {
                        Ok(got) if got.is_empty() && most > 0 => it.put("done", Value::Unit),
                        got => return Ok(got),
                    }
                }
                self.pull(&field(&it, "second"), most)
            }
            "Repeat" => {
                let byte = it
                    .get("byte")
                    .and_then(|it| it.whole())
                    .ok_or_else(not_known)?;
                Ok(Ok(vec![byte as u8; most]))
            }
            "BufReader"
                if most >= count_in(&it, "room")
                    && self.bytes_of(&field(&it, "ahead"))?.is_empty() =>
            {
                self.pull(&field(&it, "inner"), most)
            }
            "Cursor" | "BufReader" => {
                let mut got = match self.ahead(from)? {
                    Ok(got) => got,
                    Err(error) => return Ok(Err(error)),
                };
                got.truncate(most);
                self.passes(from, got.len())?;
                Ok(Ok(got))
            }
            "Stdin" => {
                self.note("what the machine has is not looked at");
                Ok(Ok(Vec::new()))
            }
            _ => Ok(Ok(Vec::new())),
        }
    }

    /// `fill_buf`: what can be seen without taking it.
    fn ahead(&mut self, from: &Value<'a>) -> Result<'a, Io<'a, Vec<u8>>> {
        let read = from.read();
        let it = match &read {
            Value::List(_) => return Ok(Ok(self.bytes_of(&read)?)),
            Value::Struct(it) if is_io(it) => it.clone(),
            _ => {
                let gave = self.method(from.clone(), "fill_buf", Vec::new(), &ANY, &ANY)?;
                return Ok(match self.answer(gave)? {
                    Ok(it) => Ok(self.bytes_of(&it)?),
                    Err(error) => Err(error),
                });
            }
        };
        match it.ty.foreign().unwrap_or_default() {
            "Cursor" => {
                let mut all = self.bytes_of(&field(&it, "inner"))?;
                let at = count_in(&it, "at").min(all.len());
                Ok(Ok(all.split_off(at)))
            }
            "BufReader" => {
                let ahead = self.bytes_of(&field(&it, "ahead"))?;
                if !ahead.is_empty() {
                    return Ok(Ok(ahead));
                }
                let got = self.pull(&field(&it, "inner"), count_in(&it, "room"))?;
                if let Ok(got) = &got {
                    it.put("ahead", list(got));
                }
                Ok(got)
            }
            "Take" => {
                let limit = count_in(&it, "limit");
                if limit == 0 {
                    return Ok(Ok(Vec::new()));
                }
                let got = self.ahead(&field(&it, "inner"))?;
                Ok(got.map(|mut got| {
                    got.truncate(limit);
                    got
                }))
            }
            "Chain" => {
                if it.get("done").is_none() {
                    match self.ahead(&field(&it, "first"))? {
                        Ok(got) if got.is_empty() => it.put("done", Value::Unit),
                        got => return Ok(got),
                    }
                }
                self.ahead(&field(&it, "second"))
            }
            _ => Ok(Ok(Vec::new())),
        }
    }

    /// `consume`: some of the ones that were seen are taken.
    fn passes(&mut self, from: &Value<'a>, count: usize) -> Result<'a, ()> {
        let read = from.read();
        match &read {
            Value::List(_) => {
                self.pull(from, count)?.ok();
            }
            Value::Struct(it) if is_io(it) => match it.ty.foreign().unwrap_or_default() {
                "Cursor" => it.put("at", number(count_in(it, "at") + count)),
                "BufReader" => {
                    let ahead = self.bytes_of(&field(it, "ahead"))?;
                    it.put("ahead", list(&ahead[count.min(ahead.len())..]));
                }
                "Take" => {
                    it.put("limit", number(count_in(it, "limit").saturating_sub(count)));
                    self.passes(&field(it, "inner"), count)?;
                }
                "Chain" => {
                    let part = if it.get("done").is_none() {
                        "first"
                    } else {
                        "second"
                    };
                    self.passes(&field(it, part), count)?;
                }
                _ => {}
            },
            _ => {
                let count = vec![Value::size(count)];
                self.method(from.clone(), "consume", count, &ANY, &ANY)?;
            }
        }
        Ok(())
    }

    /// Until there is no more, or until one byte, that also goes.
    fn pull_until(&mut self, from: &Value<'a>, last: Option<u8>) -> Result<'a, Io<'a, Vec<u8>>> {
        let mut all = Vec::new();
        loop {
            if all.len() > super::ENDLESS {
                return Err(Exit::Stop("it reads without end".into()));
            }
            let got = match last {
                None => self.pull(from, ROOM.min(32.max(all.len())))?,
                Some(last) => match self.ahead(from)? {
                    Ok(mut got) => {
                        let end = got.iter().position(|it| *it == last);
                        got.truncate(end.map_or(got.len(), |it| it + 1));
                        self.passes(from, got.len())?;
                        all.extend(&got);
                        match end.is_some() || got.is_empty() {
                            true => return Ok(Ok(all)),
                            false => continue,
                        }
                    }
                    Err(error) => Err(error),
                },
            };
            match got {
                Ok(got) if got.is_empty() => return Ok(Ok(all)),
                Ok(got) => all.extend(got),
                Err(error) if is_interrupted(&error) => {}
                Err(error) => return Ok(Err(error)),
            }
        }
    }

    /// One write, that can take less than what it is given.
    fn push(&mut self, to: &Value<'a>, from: &[u8]) -> Result<'a, Io<'a, usize>> {
        self.step()?;
        let read = to.read();
        let it = match &read {
            Value::Default => {
                if let Value::Place(place) = to {
                    place.write(list(from));
                }
                return Ok(Ok(from.len()));
            }
            Value::List(it) if it.kind.grows() || it.kind == Kind::Loose => {
                let more = self.values(&list(from))?.unwrap_or_default();
                it.change(|all| all.extend(more));
                return Ok(Ok(from.len()));
            }
            Value::List(it) => {
                let count = from.len().min(it.len());
                self.put_bytes(&read, 0, &from[..count]);
                if let Value::Place(place) = to {
                    let rest = it.change(|all| all[count..].to_vec());
                    place.write(Value::of_kind(it.kind, rest));
                }
                return Ok(Ok(count));
            }
            Value::Struct(it) if is_io(it) => it.clone(),
            Value::Struct(_) | Value::Variant(_) => {
                let gave = self.method(to.clone(), "write", vec![list(from)], &ANY, &ANY)?;
                return Ok(match self.answer(gave)? {
                    Ok(count) => Ok(count.count().ok_or_else(not_known)?),
                    Err(error) => Err(error),
                });
            }
            _ => return Err(not_known()),
        };
        Ok(match it.ty.foreign().unwrap_or_default() {
            "Cursor" => {
                let inner = field(&it, "inner").read();
                let Value::List(all) = &inner else {
                    return Err(not_known());
                };
                let at = count_in(&it, "at");
                let count = match all.kind {
                    Kind::Vec | Kind::Loose => {
                        let zero = Value::Integer(0, Whole::U8);
                        let size = all.len().max(at + from.len());
                        all.change(|all| all.resize(size, zero));
                        from.len()
                    }
                    _ => from.len().min(all.len().saturating_sub(at)),
                };
                self.put_bytes(&inner, at, &from[..count]);
                it.put("at", number(at + count));
                Ok(count)
            }
            "BufWriter" | "LineWriter" => {
                let mut ahead = self.bytes_of(&field(&it, "ahead"))?;
                let room = count_in(&it, "room");
                if ahead.len() + from.len() > room {
                    if let Err(error) = self.empties_out(&it)? {
                        return Ok(Err(error));
                    }
                    if from.len() >= room {
                        return self.push(&field(&it, "inner"), from);
                    }
                    ahead.clear();
                }
                ahead.extend(from);
                it.put("ahead", list(&ahead));
                let line = ahead.iter().rposition(|it| *it == b'\n');
                if let (true, Some(line)) = (it.ty.is("LineWriter"), line) {
                    it.put("ahead", list(&ahead[..=line]));
                    if let Err(error) = self.empties_out(&it)? {
                        return Ok(Err(error));
                    }
                    it.put("ahead", list(&ahead[line + 1..]));
                }
                Ok(from.len())
            }
            _ => Ok(from.len()),
        })
    }

    fn put_bytes(&mut self, to: &Value<'a>, at: usize, bytes: &[u8]) {
        if let Value::List(list) = to {
            for (index, byte) in bytes.iter().enumerate() {
                list.put(at + index, Value::Integer((*byte).into(), Whole::U8));
            }
        }
    }

    fn push_all(&mut self, to: &Value<'a>, mut from: &[u8]) -> Result<'a, Io<'a, ()>> {
        while !from.is_empty() {
            match self.push(to, from)? {
                Ok(0) => {
                    let text = "failed to write whole buffer";
                    return Ok(Err(simple("WriteZero", text)));
                }
                Ok(count) => from = &from[count.min(from.len())..],
                Err(error) if is_interrupted(&error) => {}
                Err(error) => return Ok(Err(error)),
            }
        }
        Ok(Ok(()))
    }

    /// What a `BufWriter` keeps goes to who it is for.
    pub fn empties_out(&mut self, it: &Rc<Struct<'a>>) -> Result<'a, Io<'a, ()>> {
        let ahead = self.bytes_of(&field(it, "ahead"))?;
        it.put("ahead", list(&[]));
        self.push_all(&field(it, "inner"), &ahead)
    }

    fn flush(&mut self, to: &Value<'a>) -> Result<'a, Io<'a, ()>> {
        match to.read() {
            Value::Struct(it) if matches!(it.ty.foreign(), Some("BufWriter" | "LineWriter")) => {
                if let Err(error) = self.empties_out(&it)? {
                    return Ok(Err(error));
                }
                self.flush(&field(&it, "inner"))
            }
            Value::Struct(it) if is_io(&it) => Ok(Ok(())),
            Value::Struct(_) | Value::Variant(_) => {
                let gave = self.method(to.clone(), "flush", Vec::new(), &ANY, &ANY)?;
                Ok(self.answer(gave)?.map(|_| ()))
            }
            _ => Ok(Ok(())),
        }
    }

    fn seek(&mut self, of: &Value<'a>, to: &Value<'a>) -> Result<'a, Io<'a, u64>> {
        let it = match of.read() {
            Value::Struct(it) if is_io(&it) => it,
            _ => {
                let gave = self.method(of.clone(), "seek", vec![to.clone()], &ANY, &ANY)?;
                return Ok(match self.answer(gave)? {
                    Ok(at) => Ok(at.count().ok_or_else(not_known)? as u64),
                    Err(error) => Err(error),
                });
            }
        };
        let Value::Variant(how) = to.read() else {
            return Err(not_known());
        };
        let by = how.fields.first().and_then(|it| it.1.whole());
        let mut by = by.ok_or_else(not_known)?;
        match it.ty.foreign().unwrap_or_default() {
            "Cursor" => {
                let from = match &how.name[..] {
                    "Start" => 0,
                    "End" => self.bytes_of(&field(&it, "inner"))?.len(),
                    _ => count_in(&it, "at"),
                };
                match u64::try_from(from as i128 + by) {
                    Ok(at) => {
                        it.put("at", number(at as usize));
                        Ok(Ok(at))
                    }
                    Err(_) => {
                        let text = "invalid seek to a negative or overflowing position";
                        Ok(Err(simple("InvalidInput", text)))
                    }
                }
            }
            "BufReader" => {
                // Who is inside went further than what was taken.
                if how.name == "Current" {
                    by -= self.bytes_of(&field(&it, "ahead"))?.len() as i128;
                }
                it.put("ahead", list(&[]));
                let by = Value::Integer(by, Whole::I64);
                let to = made("SeekFrom", &how.name, vec![("0".into(), by)]);
                self.seek(&field(&it, "inner"), &to)
            }
            "BufWriter" => {
                if let Err(error) = self.empties_out(&it)? {
                    return Ok(Err(error));
                }
                self.seek(&field(&it, "inner"), to)
            }
            "Take" => {
                let (limit, length) = (count_in(&it, "limit"), count_in(&it, "length"));
                let here = (length - limit) as i128;
                let to = match &how.name[..] {
                    "Start" => by,
                    "End" => length as i128 + by,
                    _ => here + by,
                };
                if !(0..=length as i128).contains(&to) {
                    return Ok(Err(error("Kind", kind("InvalidInput"), None)));
                }
                let by = Value::Integer(to - here, Whole::I64);
                let by = made("SeekFrom", "Current", vec![("0".into(), by)]);
                Ok(match self.seek(&field(&it, "inner"), &by)? {
                    Ok(_) => {
                        it.put("limit", number(length - to as usize));
                        Ok(to as u64)
                    }
                    Err(error) => Err(error),
                })
            }
            _ => Ok(Ok(0)),
        }
    }

    /// One after the other, until one is not whole.
    fn vectored(
        &mut self,
        receiver: &Value<'a>,
        name: &str,
        all: &Value<'a>,
    ) -> Result<'a, Value<'a>> {
        let mut count = 0;
        let receiver = source(receiver);
        for it in self.values(all)?.unwrap_or_default() {
            let bytes = match it.read() {
                Value::Struct(it) => it.get("0").unwrap_or(Value::Unknown),
                _ => it,
            };
            let Value::List(room) = bytes.read() else {
                return Err(not_known());
            };
            if room.is_empty() {
                continue;
            }
            match self
                .method(receiver.clone(), name, vec![bytes], &ANY, &ANY)?
                .read()
            {
                Value::Good(more) => {
                    let more = more.count().ok_or_else(not_known)?;
                    count += more;
                    if more < room.len() {
                        break;
                    }
                }
                error => return Ok(error),
            }
        }
        Ok(Value::good(Value::size(count)))
    }

    /// What the readers and the writers can do, if it is one of them.
    pub fn io_method(
        &mut self,
        receiver: &Value<'a>,
        read: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let has = |machine: &Self, name: &str| machine.own_function(read, name).is_some();
        // The names that only make sense here, and the ones that others have too.
        let (reads, writes, looks, seeks) = match read {
            Value::List(it) => {
                let is_bytes = matches!(it.get(0), Some(Value::Integer(_, Whole::U8)));
                (is_bytes, true, is_bytes, false)
            }
            Value::Default => (false, true, false, false),
            Value::Struct(it) if is_io(it) => (true, true, true, true),
            Value::Struct(_) | Value::Variant(_) => {
                if let Some(found) = self.error_method(read, name, given)? {
                    return Ok(Some(found));
                }
                let is_iter = has(self, "next");
                let reads = !is_iter && has(self, "read");
                (
                    reads,
                    has(self, "write"),
                    has(self, "fill_buf"),
                    has(self, "seek"),
                )
            }
            _ => return Ok(None),
        };
        let is_list = matches!(read, Value::List(_) | Value::Default);
        let unit = |it: Io<'a, ()>| result(it, |()| Value::Unit);
        Ok(Some(match (name, given) {
            ("by_ref", []) if reads || writes && !is_list => source(receiver),
            ("read", [to]) if reads || is_list => {
                let Value::List(room) = to.read() else {
                    return Ok(None);
                };
                let got = self.pull(&source(receiver), room.len())?;
                if let Ok(got) = &got {
                    self.put_bytes(&to.read(), 0, got);
                }
                result(got, |it| Value::size(it.len()))
            }
            ("read_exact", [to]) if reads || is_list => {
                let Value::List(room) = to.read() else {
                    return Ok(None);
                };
                let from = source(receiver);
                let mut at = 0;
                while at < room.len() {
                    match self.pull(&from, room.len() - at)? {
                        Ok(got) if got.is_empty() => {
                            let text = "failed to fill whole buffer";
                            return Ok(Some(Value::error(simple("UnexpectedEof", text))));
                        }
                        Ok(got) => {
                            self.put_bytes(&to.read(), at, &got);
                            at += got.len();
                        }
                        Err(error) if is_interrupted(&error) => {}
                        Err(error) => return Ok(Some(Value::error(error))),
                    }
                }
                Value::good(Value::Unit)
            }
            ("read_to_end" | "read_to_string" | "read_line" | "read_until", [.., to])
                if reads || looks || is_list =>
            {
                let last = match (name, given) {
                    ("read_line", _) => Some(b'\n'),
                    ("read_until", [last, _]) => Some(last.whole().ok_or_else(not_known)? as u8),
                    _ => None,
                };
                let got = self.pull_until(&source(receiver), last)?;
                match got {
                    Ok(got) if matches!(name, "read_to_string" | "read_line") => {
                        self.adds_text(to, got)
                    }
                    Ok(got) => {
                        self.push(to, &got)?.ok();
                        Value::good(Value::size(got.len()))
                    }
                    Err(error) => Value::error(error),
                }
            }
            ("read_vectored", [all]) if reads || is_list => self.vectored(receiver, "read", all)?,
            ("write_vectored", [all]) if writes => self.vectored(receiver, "write", all)?,
            ("skip_until", [last]) if looks || is_list => {
                let last = last.whole().ok_or_else(not_known)? as u8;
                result(self.pull_until(&source(receiver), Some(last))?, |it| {
                    Value::size(it.len())
                })
            }
            ("fill_buf", []) if looks || is_list => {
                result(self.ahead(&source(receiver))?, |it| list(&it))
            }
            ("consume", [count]) if looks || is_list => {
                let count = count.count().ok_or_else(not_known)?;
                self.passes(receiver, count)?;
                Value::Unit
            }
            ("chain", [other]) if reads => structure(
                "Chain",
                vec![("first", source(receiver)), ("second", source(other))],
            ),
            ("take", [limit]) if reads => {
                let limit = number(limit.count().ok_or_else(not_known)?);
                let fields = [
                    ("inner", source(receiver)),
                    ("limit", limit.clone()),
                    ("length", limit),
                ];
                structure("Take", fields.into())
            }
            ("bytes", []) if reads => Value::iter(Iter::Read(source(receiver), Part::Byte)),
            ("lines", []) if looks => Value::iter(Iter::Read(source(receiver), Part::Line)),
            ("split", [last]) if looks && last.whole().is_some() => {
                let last = last.whole().unwrap_or_default() as u8;
                Value::iter(Iter::Read(source(receiver), Part::Until(last)))
            }
            ("write", [from]) if writes => {
                let from = self.bytes_of(from)?;
                result(self.push(receiver, &from)?, Value::size)
            }
            ("write_all" | "write_fmt", [from]) if writes => {
                let from = self.bytes_of(from)?;
                unit(self.push_all(receiver, &from)?)
            }
            ("flush", []) if writes => unit(self.flush(receiver)?),
            ("seek", [to]) if seeks => {
                let at = self.seek(receiver, to)?;
                result(at, |it| number(it as usize))
            }
            ("rewind" | "stream_position" | "seek_relative", _) if seeks => {
                let (how, by) = match given {
                    [by] => ("Current", by.clone()),
                    _ if name == "rewind" => ("Start", number(0)),
                    _ => ("Current", Value::Integer(0, Whole::I64)),
                };
                let to = made("SeekFrom", how, vec![("0".into(), by)]);
                let at = self.seek(receiver, &to)?;
                result(at, |it| match name {
                    "stream_position" => number(it as usize),
                    _ => Value::Unit,
                })
            }
            _ => {
                let Value::Struct(it) = read else {
                    return Ok(None);
                };
                if !is_io(it) {
                    return Ok(None);
                }
                return self.part_method(it, name, given);
            }
        }))
    }

    /// The methods that only one of them has.
    fn part_method(
        &mut self,
        it: &Rc<Struct<'a>>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let ty = it.ty.foreign().unwrap_or_default();
        let is_writer = matches!(ty, "BufWriter" | "LineWriter");
        Ok(Some(match (name, given) {
            ("position", []) => number(count_in(it, "at")),
            ("set_position", [at]) => {
                it.put("at", at.read());
                Value::Unit
            }
            ("limit", []) => number(count_in(it, "limit")),
            ("set_limit", [limit]) => {
                let gone = count_in(it, "length") - count_in(it, "limit");
                it.put(
                    "length",
                    number(gone + limit.count().ok_or_else(not_known)?),
                );
                it.put("limit", limit.read());
                Value::Unit
            }
            ("capacity", []) => Value::size(count_in(it, "room")),
            ("buffer", []) => it.get("ahead").unwrap_or(Value::Unknown),
            ("get_ref" | "into_inner" | "get_mut", []) if ty == "Chain" => {
                Value::tuple(["first", "second"].map(|it_is| match name {
                    "get_mut" => field(it, it_is),
                    _ => field(it, it_is).read(),
                }))
            }
            ("get_mut", []) => field(it, "inner"),
            ("get_ref", []) => field(it, "inner").read(),
            ("into_inner", []) => {
                if is_writer && let Err(error) = self.empties_out(it)? {
                    return Ok(Some(Value::error(error)));
                }
                let inner = it.get("inner").unwrap_or(Value::Unknown);
                if is_writer { Value::good(inner) } else { inner }
            }
            ("into_parts", []) if is_writer => {
                let ahead = it.get("ahead").unwrap_or(Value::Unknown);
                it.put("ahead", list(&[]));
                Value::tuple([
                    it.get("inner").unwrap_or(Value::Unknown),
                    Value::good(ahead),
                ])
            }
            // The ones of the machine are only one.
            ("lock", []) => Value::Struct(it.clone()),
            _ => return Ok(None),
        }))
    }

    fn adds_text(&mut self, to: &Value<'a>, got: Vec<u8>) -> Value<'a> {
        let count = got.len();
        let Ok(got) = String::from_utf8(got) else {
            return Value::error(simple("InvalidData", "stream did not contain valid UTF-8"));
        };
        if let Value::Place(place) = to {
            let old = match place.read().open() {
                Value::Text(old) => old.to_string(),
                _ => String::new(),
            };
            place.write(Value::text(old + &got));
        }
        Value::good(Value::size(count))
    }

    fn error_method(
        &mut self,
        this: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let Some((of, how, inside)) = parts(this) else {
            return Ok(None);
        };
        Ok(Some(match (name, given) {
            ("kind", []) => kind(&of),
            ("raw_os_error", []) => Value::Option(None),
            // It goes on with where that one comes from.
            ("source", []) => match inside.filter(|_| how == "Custom") {
                Some(inside) => self.method(inside, "source", Vec::new(), &ANY, &ANY)?,
                None => Value::Option(None),
            },
            ("get_ref" | "into_inner" | "get_mut", []) => {
                Value::option(inside.filter(|_| how == "Custom"))
            }
            _ => return Ok(None),
        }))
    }

    /// One more of what goes through a reader.
    pub fn next_read(&mut self, from: &Value<'a>, part: Part) -> Result<'a, Option<Value<'a>>> {
        let (got, last) = match part {
            Part::Byte => (self.pull(from, 1)?, None),
            Part::Line => (self.pull_until(from, Some(b'\n'))?, Some(b'\n')),
            Part::Until(last) => (self.pull_until(from, Some(last))?, Some(last)),
        };
        let mut got = match got {
            Ok(got) if got.is_empty() => return Ok(None),
            Ok(got) => got,
            Err(error) => return Ok(Some(Value::error(error))),
        };
        if last.is_some() && got.last() == last.as_ref() {
            got.pop();
            if part == Part::Line && got.last() == Some(&b'\r') {
                got.pop();
            }
        }
        Ok(Some(match part {
            Part::Byte => Value::good(Value::Integer(got[0].into(), Whole::U8)),
            Part::Until(_) => Value::good(list(&got)),
            Part::Line => match String::from_utf8(got) {
                Ok(text) => Value::good(Value::text(text)),
                Err(_) => Value::error(simple("InvalidData", "stream did not contain valid UTF-8")),
            },
        }))
    }

    /// The functions of `std::io`, and the ones that make its types.
    pub fn io_function(
        &mut self,
        of: &str,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let room = || Value::size(ROOM);
        Ok(Some(match (of, name, given) {
            ("Cursor", "new", [inner]) => {
                structure("Cursor", vec![("inner", inner.clone()), ("at", number(0))])
            }
            ("BufReader" | "BufWriter" | "LineWriter", "new" | "with_capacity", [.., inner]) => {
                let room = match given {
                    [room, _] => room.read(),
                    _ if of == "LineWriter" => Value::size(1024),
                    _ => room(),
                };
                let inner = if of == "BufReader" {
                    source(inner)
                } else {
                    inner.clone()
                };
                let fields = vec![("inner", inner), ("ahead", list(&[])), ("room", room)];
                self.watched(structure(of, fields))
            }
            ("Empty" | "Sink", "default", []) => structure(of, Vec::new()),
            ("io", "empty", []) => structure("Empty", Vec::new()),
            ("io", "sink", []) => structure("Sink", Vec::new()),
            ("io", "repeat", [byte]) => structure("Repeat", vec![("byte", byte.read())]),
            ("io", "stdin", []) => structure("Stdin", Vec::new()),
            ("io", "stdout", []) => structure("Stdout", Vec::new()),
            ("io", "stderr", []) => structure("Stderr", Vec::new()),
            ("io", "copy", [from, to]) => {
                let got = match self.pull_until(&source(from), None)? {
                    Ok(got) => got,
                    Err(error) => return Ok(Some(Value::error(error))),
                };
                result(self.push_all(to, &got)?, |()| number(got.len()))
            }
            ("io", "read_to_string", [from]) => match self.pull_until(&source(from), None)? {
                Ok(got) => match String::from_utf8(got) {
                    Ok(text) => Value::good(Value::text(text)),
                    Err(_) => {
                        Value::error(simple("InvalidData", "stream did not contain valid UTF-8"))
                    }
                },
                Err(error) => Value::error(error),
            },
            ("Error", "new", [of, inside]) => error("Custom", of.read(), Some(inside.read())),
            ("Error", "other", [inside]) => error("Custom", kind("Other"), Some(inside.read())),
            ("Error", "from", [of]) => match made_error(&of.read()) {
                Some(error) => error,
                None => return Ok(None),
            },
            _ => return Ok(None),
        }))
    }
}

/// `io::Error::from(kind)`.
pub fn made_error<'a>(of: &Value<'a>) -> Option<Value<'a>> {
    match of {
        Value::Variant(it) if it.ty.is("ErrorKind") => Some(error("Kind", of.clone(), None)),
        Value::Variant(it) if it.ty.is("TryReserveError") => {
            Some(error("Kind", kind("OutOfMemory"), None))
        }
        Value::Struct(it) if it.ty.name.last().is_some_and(|it| it == "NulError") => {
            Some(simple("InvalidInput", "data provided contains a nul byte"))
        }
        _ => None,
    }
}

/// The error of another that an `io::Error` was made with.
pub fn made_with<'a>(error: &Value<'a>) -> Option<Value<'a>> {
    let (_, how, inside) = parts(error)?;
    inside.filter(|_| how == "Custom")
}

fn is_interrupted(error: &Value) -> bool {
    parts(error).is_some_and(|it| it.0 == "Interrupted")
}

fn result<'a, T>(it: Io<'a, T>, good: impl FnOnce(T) -> Value<'a>) -> Value<'a> {
    match it {
        Ok(it) => Value::good(good(it)),
        Err(error) => Value::error(error),
    }
}
