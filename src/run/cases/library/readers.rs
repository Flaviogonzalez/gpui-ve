use std::{
    collections::{BTreeSet, HashSet, VecDeque},
    error::Error,
    ffi::CString,
    io::{
        self, BufRead, BufReader, BufWriter, Cursor, ErrorKind, IoSlice, IoSliceMut, LineWriter,
        Read, Seek, SeekFrom, Write,
    },
    net::{
        IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6, ToSocketAddrs,
    },
    ops::{BitAnd, BitOr, Not},
};

struct Note(String);

impl std::fmt::Display for Note {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::fmt::Debug for Note {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:?}", self.0)
    }
}

impl Error for Note {}

struct Zero;

impl Write for Zero {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Ok(0)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

struct FailFlush;

impl Write for FailFlush {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Err(ErrorKind::BrokenPipe.into())
    }
}

struct Flaky {
    step: u8,
}

impl Read for Flaky {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        match self.step {
            0 => {
                self.step = 1;
                Err(ErrorKind::Interrupted.into())
            }
            1 => {
                self.step = 2;
                buf[..2].copy_from_slice(b"ok");
                Ok(2)
            }
            _ => Ok(0),
        }
    }
}

fn take_all(mut from: impl Read) -> io::Result<Vec<u8>> {
    let mut out = Vec::new();
    from.read_to_end(&mut out)?;
    Ok(out)
}

fn put_all(to: &mut dyn Write, bytes: &[u8]) -> io::Result<()> {
    to.write_all(bytes)
}

fn t_read_basic() -> Vec<String> {
    let mut from: &[u8] = b"hello";
    let mut empty = [];
    let zero = from.read(&mut empty).unwrap();
    let mut two = [0u8; 2];
    let n = from.read(&mut two).unwrap();
    let mut rest = Vec::new();
    let more = from.by_ref().read_to_end(&mut rest).unwrap();
    let eof = from.read(&mut two).unwrap();
    vec![
        format!("{zero} {n} {two:?} {}", from.len()),
        format!("{more} {rest:?}"),
        format!("{eof} {}", take_all(&b""[..]).unwrap().is_empty()),
        format!("{:?}", take_all(&b"xyz"[..]).unwrap()),
    ]
}

fn t_read_exact_end() -> Vec<String> {
    let mut from: &[u8] = b"abcd";
    let mut three = [0u8; 3];
    from.read_exact(&mut three).unwrap();
    let mut two = [0u8; 2];
    let short = from.read_exact(&mut two).unwrap_err();
    let mut none = [0u8; 0];
    from.read_exact(&mut none).unwrap();
    let mut text = String::from(">");
    let n = (&b"hi"[..]).read_to_string(&mut text).unwrap();
    let bad = (&[0xff][..]).read_to_string(&mut String::new()).unwrap_err();
    vec![
        format!("{three:?} {}", from.len()),
        format!("{:?} {short}", short.kind()),
        format!("{n} {text:?}"),
        format!("{:?} {bad}", bad.kind()),
        format!("{:?}", io::read_to_string(&b""[..]).unwrap()),
    ]
}

fn t_read_vectored() -> Vec<String> {
    let mut from = Cursor::new(&b"abcdef"[..]);
    let mut a = [0u8; 2];
    let mut b = [0u8; 3];
    let n = {
        let mut bufs = [IoSliceMut::new(&mut a), IoSliceMut::new(&mut b)];
        from.read_vectored(&mut bufs).unwrap()
    };
    let mut empty: [IoSliceMut<'_>; 0] = [];
    let z = from.read_vectored(&mut empty).unwrap();
    let mut one = [0u8; 4];
    let rest = from.read_vectored(&mut [IoSliceMut::new(&mut one)]).unwrap();
    vec![
        format!("{n} {a:?} {b:?}"),
        format!("{z} {rest} {:?}", &one[..rest]),
        format!("{}", from.position()),
    ]
}

fn t_read_interrupt() -> Vec<String> {
    let mut from = Flaky { step: 0 };
    let mut buf = [0u8; 2];
    from.read_exact(&mut buf).unwrap();
    let again = from.read(&mut buf).unwrap();
    vec![
        format!("{buf:?}"),
        format!("{again}"),
        format!("{:?}", Flaky { step: 2 }.bytes().next()),
    ]
}

fn t_write_vec_slice() -> Vec<String> {
    let mut out = Vec::new();
    let n = out.write(b"ab").unwrap();
    out.write_all(b"cd").unwrap();
    put_all(&mut out, b"ef").unwrap();
    let mut buf = [0u8; 3];
    let wrote = {
        let mut to = &mut buf[..];
        let n = to.write(b"wxyz").unwrap();
        let left = to.len();
        (n, left)
    };
    let mut full = &mut buf[..];
    full.write_all(b"123").unwrap();
    let zero = full.write(b"4").unwrap();
    let fail = {
        let mut tiny = [0u8; 1];
        let mut to = &mut tiny[..];
        to.write_all(b"zz").unwrap_err()
    };
    vec![
        format!("{n} {out:?}"),
        format!("{} {} {buf:?}", wrote.0, wrote.1),
        format!("{zero}"),
        format!("{:?} {fail}", fail.kind()),
    ]
}

fn t_write_vectored() -> Vec<String> {
    let mut out = Vec::new();
    let n = out
        .write_vectored(&[IoSlice::new(b"ab"), IoSlice::new(&[]), IoSlice::new(b"cd")])
        .unwrap();
    let mut buf = [0u8; 3];
    let m = {
        let mut to = &mut buf[..];
        to.write_vectored(&[IoSlice::new(b"xy"), IoSlice::new(b"z!")]).unwrap()
    };
    let mut cursor = Cursor::new([0u8; 4]);
    let k = cursor
        .write_vectored(&[IoSlice::new(b"12"), IoSlice::new(b"345")])
        .unwrap();
    vec![
        format!("{n} {out:?}"),
        format!("{m} {buf:?}"),
        format!("{k} {:?}", cursor.into_inner()),
    ]
}

fn t_write_all_zero() -> Vec<String> {
    let mut zero = Zero;
    zero.write_all(b"").unwrap();
    let fail = zero.write_all(b"x").unwrap_err();
    let n = zero.write(b"xyz").unwrap();
    zero.flush().unwrap();
    vec![
        format!("{:?} {fail}", fail.kind()),
        format!("{n}"),
        format!("{}", zero.write(&[]).unwrap()),
    ]
}

fn t_write_fmt() -> Vec<String> {
    let mut out = Vec::new();
    out.write_fmt(format_args!("{}-{}", 7, "z")).unwrap();
    write!(out, "{:02x}", 15).unwrap();
    writeln!(out, "!").unwrap();
    out.by_ref().write_all(b"end").unwrap();
    let mut sink = io::sink();
    sink.write_fmt(format_args!("ignored {}", 1)).unwrap();
    vec![
        format!("{:?}", String::from_utf8(out).unwrap()),
        format!("{}", sink.write(b"still").unwrap()),
        format!("{}", io::sink().write_all(b"").is_ok()),
    ]
}

fn t_bufread_until() -> Vec<String> {
    let mut from: &[u8] = b"ab,cd\nef";
    let seen = from.fill_buf().unwrap().to_vec();
    from.consume(1);
    let mut part = Vec::new();
    let n = from.read_until(b',', &mut part).unwrap();
    let mut line = String::from(">");
    let m = from.read_line(&mut line).unwrap();
    let parts: Vec<_> = Cursor::new(&b"x|y|"[..])
        .split(b'|')
        .map(|it| it.unwrap())
        .collect();
    let lines: Vec<_> = Cursor::new("one\r\ntwo\n")
        .lines()
        .map(|it| it.unwrap())
        .collect();
    vec![
        format!("{seen:?}"),
        format!("{n} {part:?}"),
        format!("{m} {line:?}"),
        format!("{parts:?}"),
        format!("{lines:?}"),
    ]
}

fn t_skip_until() -> Vec<String> {
    let mut from = Cursor::new(&b"ab,cd,e"[..]);
    let a = from.skip_until(b',').unwrap();
    let b = from.skip_until(b',').unwrap();
    let c = from.skip_until(b',').unwrap();
    let d = from.skip_until(b',').unwrap();
    let mut empty = Cursor::new(&b""[..]);
    let z = empty.skip_until(b'x').unwrap();
    vec![
        format!("{a} {b} {c} {d}"),
        format!("{}", from.position()),
        format!("{z}"),
    ]
}

fn t_cursor_access() -> Vec<String> {
    let mut cursor = Cursor::new(vec![1u8, 2, 3, 4]);
    cursor.set_position(2);
    cursor.get_mut()[2] = 9;
    let pos = cursor.position();
    let inner = cursor.get_ref().clone();
    cursor.rewind().unwrap();
    let mut first = [0u8; 1];
    cursor.read_exact(&mut first).unwrap();
    vec![
        format!("{pos} {inner:?}"),
        format!("{first:?} {}", cursor.position()),
        format!("{:?}", cursor.into_inner()),
        format!("{}", Cursor::new(&b"xy"[..]).get_ref().len()),
    ]
}

fn t_cursor_write_grow() -> Vec<String> {
    let mut cursor = Cursor::new(Vec::new());
    cursor.write_all(b"ab").unwrap();
    cursor.set_position(4);
    cursor.write_all(b"z").unwrap();
    let mut shared = vec![0u8; 2];
    {
        let mut view = Cursor::new(&mut shared);
        view.write_all(&[7, 8, 9]).unwrap();
        view.set_position(0);
        view.write_all(&[1]).unwrap();
    }
    vec![
        format!("{:?}", cursor.get_ref()),
        format!("{}", cursor.position()),
        format!("{shared:?}"),
        format!("{:?}", Cursor::new(vec![1u8, 2]).into_inner()),
    ]
}

fn t_cursor_fixed() -> Vec<String> {
    let mut array = Cursor::new([0u8; 4]);
    let n = array.write(b"abcdef").unwrap();
    let fail = array.write_all(b"z").unwrap_err();
    let mut boxed: Box<[u8]> = vec![0u8; 3].into_boxed_slice();
    {
        let mut cursor = Cursor::new(&mut boxed[..]);
        cursor.write_all(b"hi").unwrap();
    }
    let mut owned = Cursor::new(vec![9u8, 9, 9].into_boxed_slice());
    owned.write_all(b"xy").unwrap();
    vec![
        format!("{n} {:?}", array.into_inner()),
        format!("{:?} {fail}", fail.kind()),
        format!("{boxed:?}"),
        format!("{:?}", owned.into_inner()),
    ]
}

fn t_cursor_seek() -> Vec<String> {
    let mut cursor = Cursor::new(&b"abcdef"[..]);
    let start = cursor.seek(SeekFrom::Start(2)).unwrap();
    cursor.seek_relative(2).unwrap();
    let here = cursor.stream_position().unwrap();
    let end = cursor.seek(SeekFrom::End(-1)).unwrap();
    let past = cursor.seek(SeekFrom::End(3)).unwrap();
    let bad = cursor.seek(SeekFrom::Current(-20)).unwrap_err();
    cursor.rewind().unwrap();
    vec![
        format!("{start} {here} {end} {past}"),
        format!("{:?} {bad}", bad.kind()),
        format!("{}", cursor.position()),
        format!("{:?}", cursor.seek(SeekFrom::Start(100)).unwrap()),
    ]
}

fn t_bufreader() -> Vec<String> {
    let mut reader = BufReader::with_capacity(4, Cursor::new(b"abcdef".to_vec()));
    let empty = reader.buffer().is_empty();
    let filled = reader.fill_buf().unwrap().to_vec();
    reader.consume(2);
    let left = reader.buffer().to_vec();
    let pos = reader.get_ref().position();
    let mut rest = Vec::new();
    reader.read_to_end(&mut rest).unwrap();
    let inner = BufReader::new(&b"zz"[..]).into_inner();
    let mut again = BufReader::new(&b"qq"[..]);
    again.get_mut();
    vec![
        format!("{empty} {filled:?}"),
        format!("{left:?} {pos}"),
        format!("{rest:?}"),
        format!("{inner:?} {:?}", again.get_ref()),
    ]
}

fn t_bufreader_seek() -> Vec<String> {
    let mut reader = BufReader::with_capacity(4, Cursor::new(b"0123456789".to_vec()));
    let mut two = [0u8; 2];
    reader.read_exact(&mut two).unwrap();
    reader.seek_relative(1).unwrap();
    let mut one = [0u8; 1];
    reader.read_exact(&mut one).unwrap();
    let at = reader.seek(SeekFrom::Start(8)).unwrap();
    reader.read_exact(&mut one).unwrap();
    reader.rewind().unwrap();
    vec![
        format!("{two:?}"),
        format!("{one:?} {at}"),
        format!("{}", reader.stream_position().unwrap()),
        format!("{:?}", reader.bytes().next().unwrap().unwrap()),
    ]
}

fn t_bufwriter() -> Vec<String> {
    let mut writer = BufWriter::with_capacity(8, Vec::new());
    writer.write_all(b"ab").unwrap();
    let buffered = writer.buffer().to_vec();
    let before = writer.get_ref().len();
    writer.get_mut();
    writer.flush().unwrap();
    let after = writer.get_ref().clone();
    writer.write_all(b"cd").unwrap();
    let (inner, kept) = writer.into_parts();
    let mut seeker = BufWriter::new(Cursor::new(Vec::new()));
    seeker.write_all(b"xy").unwrap();
    let at = seeker.seek(SeekFrom::Start(1)).unwrap();
    vec![
        format!("{buffered:?} {before}"),
        format!("{after:?}"),
        format!("{inner:?} {:?}", kept.unwrap()),
        format!("{at} {:?}", seeker.into_inner().unwrap().into_inner()),
    ]
}

fn t_linewriter() -> Vec<String> {
    let mut writer = LineWriter::with_capacity(16, Vec::new());
    writer.write_all(b"ab").unwrap();
    let before = writer.get_ref().clone();
    writer.write_all(b"c\n").unwrap();
    let after = writer.get_ref().clone();
    writer.write_all(b"tail").unwrap();
    writer.get_mut();
    writer.flush().unwrap();
    let flushed = writer.get_ref().clone();
    let inner = LineWriter::new(Vec::from(&b"keep"[..])).into_inner().unwrap();
    vec![
        format!("{before:?}"),
        format!("{after:?}"),
        format!("{flushed:?}"),
        format!("{inner:?}"),
    ]
}

fn t_empty() -> Vec<String> {
    let mut empty = io::empty();
    let mut buf = [1u8; 2];
    let n = empty.read(&mut buf).unwrap();
    let wrote = empty.write(b"abc").unwrap();
    empty.write_all(b"zz").unwrap();
    empty.flush().unwrap();
    let mut borrowed = &io::empty();
    let m = borrowed.write(b"qq").unwrap();
    let at = empty.seek(SeekFrom::End(4)).unwrap();
    vec![
        format!("{n} {buf:?}"),
        format!("{wrote} {m}"),
        format!("{at} {}", empty.stream_position().unwrap()),
        format!("{:?} {:?}", io::Empty::default(), io::empty()),
    ]
}

fn t_repeat_sink() -> Vec<String> {
    let mut from = io::repeat(b'z');
    let mut four = [0u8; 4];
    from.read_exact(&mut four).unwrap();
    let mut sink = io::sink();
    let n = sink.write(&four).unwrap();
    sink.write_vectored(&[IoSlice::new(b"ab"), IoSlice::new(b"c")]).unwrap();
    let mut borrowed = &io::sink();
    let m = borrowed.write(b"xyz").unwrap();
    vec![
        format!("{four:?}"),
        format!("{n} {m}"),
        format!("{:?}", io::repeat(b'z')),
        format!("{:?} {:?}", io::Sink::default(), io::sink()),
    ]
}

fn t_chain() -> Vec<String> {
    let mut chain = Cursor::new(&b"ab"[..]).chain(Cursor::new(&b"cd"[..]));
    let first = chain.fill_buf().unwrap().to_vec();
    chain.consume(2);
    let second = chain.fill_buf().unwrap().to_vec();
    let (left, right) = chain.get_ref();
    let left_pos = left.position();
    let mut more = Cursor::new(&b"xy"[..]).chain(Cursor::new(&b"z"[..]));
    more.get_mut().0.set_position(1);
    let mut all = Vec::new();
    more.read_to_end(&mut all).unwrap();
    let (a, b) = Cursor::new(&b"12"[..]).chain(Cursor::new(&b"3"[..])).into_inner();
    vec![
        format!("{first:?} {second:?} {left_pos} {}", right.position()),
        format!("{all:?}"),
        format!("{:?} {:?}", a.get_ref(), b.get_ref()),
    ]
}

fn t_take() -> Vec<String> {
    let mut take = Cursor::new(&b"abcdef"[..]).take(3);
    let limit = take.limit();
    let mut two = [0u8; 2];
    take.read_exact(&mut two).unwrap();
    let left = take.limit();
    take.set_limit(2);
    let mut rest = Vec::new();
    take.read_to_end(&mut rest).unwrap();
    let inner_pos = take.get_ref().position();
    take.get_mut();
    let inner = Cursor::new(&b"xyz"[..]).take(1).into_inner();
    vec![
        format!("{limit} {two:?} {left}"),
        format!("{rest:?} {inner_pos}"),
        format!("{:?}", inner.get_ref()),
        format!("{}", Cursor::new(&b"ab"[..]).take(0).bytes().count()),
    ]
}

fn t_take_seek() -> Vec<String> {
    let mut take = Cursor::new(&b"abcdef"[..]).take(4);
    let mut one = [0u8; 1];
    take.read_exact(&mut one).unwrap();
    let at = take.seek(SeekFrom::Start(3)).unwrap();
    take.read_exact(&mut one).unwrap();
    take.seek_relative(-1).unwrap();
    let here = take.stream_position().unwrap();
    let bad = take.seek(SeekFrom::Start(5)).unwrap_err();
    let end = take.seek(SeekFrom::End(0)).unwrap();
    vec![
        format!("{at} {one:?}"),
        format!("{here}"),
        format!("{:?} {bad}", bad.kind()),
        format!("{end} {}", take.limit()),
    ]
}

fn t_copy() -> Vec<String> {
    let mut to = Vec::new();
    let n = io::copy(&mut &b"copy"[..], &mut to).unwrap();
    let empty = io::copy(&mut io::empty(), &mut to).unwrap();
    let repeated = io::copy(&mut io::repeat(b'-').take(3), &mut to).unwrap();
    let sunk = io::copy(&mut &to[..], &mut io::sink()).unwrap();
    vec![
        format!("{n} {to:?}"),
        format!("{empty} {repeated}"),
        format!("{sunk}"),
    ]
}

fn t_bytes() -> Vec<String> {
    let bytes: Result<Vec<u8>, _> = (&b"ab"[..]).bytes().collect();
    let chained: Result<Vec<u8>, _> = (&b"x"[..]).chain(&b"y"[..]).bytes().collect();
    let taken: Result<Vec<u8>, _> = io::repeat(b'.').take(2).bytes().collect();
    let none: Result<Vec<u8>, _> = io::empty().bytes().collect();
    vec![
        format!("{:?}", bytes.unwrap()),
        format!("{:?}", chained.unwrap()),
        format!("{:?}", taken.unwrap()),
        format!("{:?}", none.unwrap()),
    ]
}

fn t_ioslice_mut() -> Vec<String> {
    let mut a = [1u8, 2, 3];
    let mut b = [4u8, 5, 6];
    let shown = {
        let mut first = IoSliceMut::new(&mut a);
        first[0] = 9;
        first.advance(1);
        format!("{:?} {}", &*first, first.len())
    };
    let left = {
        let mut first = IoSliceMut::new(&mut a);
        let mut second = IoSliceMut::new(&mut b);
        let mut bufs = &mut [first, second][..];
        IoSliceMut::advance_slices(&mut bufs, 4);
        format!("{} {:?}", bufs.len(), &*bufs[0])
    };
    vec![shown, left, format!("{a:?} {b:?}")]
}

fn t_error_new() -> Vec<String> {
    let custom = io::Error::new(ErrorKind::InvalidInput, "bad field");
    let other = io::Error::other("strange");
    let simple = io::Error::from(ErrorKind::NotFound);
    let nested = io::Error::new(ErrorKind::Other, custom);
    vec![
        format!("{custom_text}", custom_text = io::Error::new(ErrorKind::InvalidInput, "bad field")),
        format!("{:?} {}", other.kind(), other),
        format!("{simple} {:?}", simple.kind()),
        format!("{nested} {:?}", nested.get_ref().map(|it| it.to_string())),
        format!("{:?}", io::Error::other("x").raw_os_error()),
    ]
}

fn t_error_inner() -> Vec<String> {
    let mut err = io::Error::new(ErrorKind::InvalidData, Note("nope".into()));
    let seen = err.get_ref().map(|it| it.to_string());
    if let Some(inner) = err.get_mut() {
        inner.downcast_mut::<Note>().unwrap().0.push('!');
    }
    let source = Error::source(&err).map(|it| it.to_string());
    let owned = err.into_inner().map(|it| it.to_string());
    let none = io::Error::from(ErrorKind::TimedOut).into_inner();
    vec![
        format!("{seen:?}"),
        format!("{source:?}"),
        format!("{owned:?}"),
        format!("{}", none.is_none()),
        format!("{:?}", io::Error::from(ErrorKind::Other).get_ref().is_none()),
    ]
}

fn t_error_from() -> Vec<String> {
    let note = io::Error::new(ErrorKind::Other, Note("keep".into()));
    let kept = note.downcast::<Note>().unwrap();
    let missed = io::Error::from(ErrorKind::NotFound).downcast::<Note>().unwrap_err();
    let nul = io::Error::from(CString::new("a\0b").unwrap_err());
    let mut bytes = Vec::<u8>::new();
    let oom = io::Error::from(bytes.try_reserve(usize::MAX).unwrap_err());
    vec![
        format!("{}", kept.0),
        format!("{:?}", missed.kind()),
        format!("{:?} {nul}", nul.kind()),
        format!("{:?} {oom}", oom.kind()),
        format!("{}", ErrorKind::from(ErrorKind::WriteZero)),
    ]
}

fn t_errorkind_net() -> Vec<String> {
    let kinds = [
        ErrorKind::ConnectionRefused,
        ErrorKind::ConnectionReset,
        ErrorKind::HostUnreachable,
        ErrorKind::NetworkUnreachable,
        ErrorKind::ConnectionAborted,
        ErrorKind::NotConnected,
        ErrorKind::AddrInUse,
        ErrorKind::AddrNotAvailable,
        ErrorKind::NetworkDown,
        ErrorKind::BrokenPipe,
    ];
    kinds
        .into_iter()
        .map(|kind| format!("{kind:?} {kind} {}", io::Error::from(kind)))
        .collect()
}

fn t_errorkind_fs() -> Vec<String> {
    let kinds = [
        ErrorKind::NotFound,
        ErrorKind::PermissionDenied,
        ErrorKind::AlreadyExists,
        ErrorKind::WouldBlock,
        ErrorKind::NotADirectory,
        ErrorKind::IsADirectory,
        ErrorKind::DirectoryNotEmpty,
        ErrorKind::ReadOnlyFilesystem,
        ErrorKind::StaleNetworkFileHandle,
        ErrorKind::InvalidFilename,
    ];
    kinds
        .into_iter()
        .map(|kind| format!("{kind} {}", kind == ErrorKind::NotFound))
        .collect()
}

fn t_errorkind_rest() -> Vec<String> {
    let kinds = [
        ErrorKind::InvalidInput,
        ErrorKind::InvalidData,
        ErrorKind::TimedOut,
        ErrorKind::WriteZero,
        ErrorKind::StorageFull,
        ErrorKind::NotSeekable,
        ErrorKind::QuotaExceeded,
        ErrorKind::FileTooLarge,
        ErrorKind::ResourceBusy,
        ErrorKind::ExecutableFileBusy,
    ];
    let mut lines: Vec<_> = kinds.into_iter().map(|kind| format!("{kind}")).collect();
    lines.push(format!(
        "{} {} {} {}",
        ErrorKind::Deadlock,
        ErrorKind::CrossesDevices,
        ErrorKind::TooManyLinks,
        ErrorKind::ArgumentListTooLong
    ));
    lines.push(format!(
        "{} {} {} {}",
        ErrorKind::Interrupted,
        ErrorKind::Unsupported,
        ErrorKind::UnexpectedEof,
        ErrorKind::OutOfMemory
    ));
    lines.push(format!("{} {}", ErrorKind::Other, ErrorKind::Other == ErrorKind::Other));
    lines
}

fn t_ipv4_make() -> Vec<String> {
    let addr = Ipv4Addr::new(192, 0, 2, 1);
    let from_bits = Ipv4Addr::from_bits(addr.to_bits());
    let from_octets = Ipv4Addr::from_octets([10, 0, 0, 1]);
    let from_u32 = Ipv4Addr::from(0x7f00_0001);
    vec![
        format!("{addr} {} {from_bits}", Ipv4Addr::BITS),
        format!("{from_octets} {:?}", from_octets.octets()),
        format!("{from_u32} {}", u32::from(from_u32)),
        format!("{} {}", Ipv4Addr::from([1, 2, 3, 4]), addr.to_bits()),
        format!("{} {}", Ipv4Addr::LOCALHOST, Ipv4Addr::UNSPECIFIED),
    ]
}

fn t_ipv4_kind() -> Vec<String> {
    let samples = [
        Ipv4Addr::UNSPECIFIED,
        Ipv4Addr::LOCALHOST,
        Ipv4Addr::new(10, 0, 0, 1),
        Ipv4Addr::new(169, 254, 1, 1),
        Ipv4Addr::new(224, 0, 0, 1),
        Ipv4Addr::BROADCAST,
        Ipv4Addr::new(192, 0, 2, 1),
        Ipv4Addr::new(8, 8, 8, 8),
    ];
    samples
        .into_iter()
        .map(|ip| {
            format!(
                "{ip} {} {} {} {} {}",
                ip.is_unspecified(),
                ip.is_loopback(),
                ip.is_multicast(),
                ip.is_documentation(),
                ip.is_broadcast()
            )
        })
        .take(8)
        .collect()
}

fn t_ipv6_make() -> Vec<String> {
    let addr = Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1);
    let from_bits = Ipv6Addr::from_bits(addr.to_bits());
    let from_octets = Ipv6Addr::from_octets(addr.octets());
    let from_segments = Ipv6Addr::from_segments(addr.segments());
    vec![
        format!("{addr} {} {from_bits}", Ipv6Addr::BITS),
        format!("{from_octets} {from_segments}"),
        format!("{:?}", addr.octets()),
        format!("{}", Ipv6Addr::from(1u128)),
        format!("{} {}", Ipv6Addr::LOCALHOST, Ipv6Addr::UNSPECIFIED),
    ]
}

fn t_ipv6_kind() -> Vec<String> {
    let samples = [
        Ipv6Addr::UNSPECIFIED,
        Ipv6Addr::LOCALHOST,
        Ipv6Addr::new(0xfc00, 0, 0, 0, 0, 0, 0, 1),
        Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1),
        Ipv6Addr::new(0xff02, 0, 0, 0, 0, 0, 0, 1),
        Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1),
    ];
    samples
        .into_iter()
        .map(|ip| {
            format!(
                "{ip} {} {} {} {} {}",
                ip.is_unspecified(),
                ip.is_loopback(),
                ip.is_unique_local(),
                ip.is_unicast_link_local(),
                ip.is_multicast()
            )
        })
        .collect()
}

fn t_ipv6_map() -> Vec<String> {
    let mapped = Ipv4Addr::new(192, 0, 2, 9).to_ipv6_mapped();
    let compat = Ipv4Addr::new(192, 0, 2, 9).to_ipv6_compatible();
    vec![
        format!("{mapped} {:?}", mapped.to_ipv4_mapped()),
        format!("{compat} {:?}", compat.to_ipv4()),
        format!("{:?}", Ipv6Addr::LOCALHOST.to_ipv4()),
        format!("{}", mapped.to_canonical()),
        format!("{}", Ipv6Addr::LOCALHOST.to_canonical()),
        format!("{}", IpAddr::V6(mapped).to_canonical()),
    ]
}

fn t_ipaddr() -> Vec<String> {
    let v4 = IpAddr::from(Ipv4Addr::new(1, 2, 3, 4));
    let v6 = IpAddr::from(Ipv6Addr::LOCALHOST);
    vec![
        format!("{v4} {} {} {}", v4.is_ipv4(), v4.is_ipv6(), v4.is_loopback()),
        format!("{v6} {} {} {}", v6.is_ipv4(), v6.is_ipv6(), v6.is_loopback()),
        format!("{}", IpAddr::from([9u8, 8, 7, 6])),
        format!("{}", IpAddr::from([0u8; 16])),
        format!("{}", IpAddr::from([1u16, 2, 3, 4, 5, 6, 7, 8])),
        format!("{} {}", v4.to_canonical(), IpAddr::V6(Ipv4Addr::LOCALHOST.to_ipv6_mapped()).to_canonical()),
    ]
}

fn t_ip_ops() -> Vec<String> {
    let a = Ipv4Addr::new(192, 168, 0, 1);
    let mask = Ipv4Addr::new(255, 255, 255, 0);
    let mut both = a;
    both &= mask;
    let mut any = a;
    any |= Ipv4Addr::new(0, 0, 0, 255);
    let v6 = Ipv6Addr::new(0x2001, 0, 0, 0, 0, 0, 0, 1);
    let mut set: BTreeSet<_> = [a, Ipv4Addr::LOCALHOST, a].into_iter().collect();
    set.insert(Ipv4Addr::BROADCAST);
    let mut hashed = HashSet::new();
    hashed.insert(v6);
    vec![
        format!("{} {}", a & mask, a | mask),
        format!("{both} {any} {}", !a),
        format!("{} {}", v6 & Ipv6Addr::from(u128::MAX), !Ipv6Addr::UNSPECIFIED),
        format!("{set:?} {}", hashed.contains(&v6)),
        format!("{} {}", IpAddr::V4(a) == a, IpAddr::V6(v6) == Ipv4Addr::LOCALHOST),
        format!("{} {}", a < Ipv4Addr::BROADCAST, IpAddr::V4(a) < IpAddr::V6(v6)),
    ]
}

fn t_socket_v4() -> Vec<String> {
    let mut addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 80);
    addr.set_port(81);
    addr.set_ip(Ipv4Addr::new(10, 0, 0, 1));
    let parsed: SocketAddrV4 = "127.0.0.1:9".parse().unwrap();
    vec![
        format!("{addr} {} {}", addr.ip(), addr.port()),
        format!("{parsed}"),
        format!("{}", SocketAddr::from(addr)),
        format!("{:?}", "127.0.0.1".parse::<SocketAddrV4>().map_err(|it| it.to_string())),
    ]
}

fn t_socket_v6() -> Vec<String> {
    let mut addr = SocketAddrV6::new(Ipv6Addr::LOCALHOST, 443, 7, 2);
    addr.set_port(444);
    addr.set_ip(Ipv6Addr::new(0xfe80, 0, 0, 0, 0, 0, 0, 1));
    addr.set_flowinfo(9);
    addr.set_scope_id(3);
    let parsed: SocketAddrV6 = "[::1]:9".parse().unwrap();
    vec![
        format!("{addr} {} {}", addr.ip(), addr.port()),
        format!("{} {}", addr.flowinfo(), addr.scope_id()),
        format!("{parsed} {}", parsed.scope_id()),
        format!("{}", SocketAddr::from(addr)),
        format!("{:?}", "[::1]".parse::<SocketAddrV6>().map_err(|it| it.to_string())),
    ]
}

fn t_socket() -> Vec<String> {
    let mut addr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 22);
    addr.set_ip(IpAddr::V6(Ipv6Addr::LOCALHOST));
    addr.set_port(23);
    let from_pair = SocketAddr::from((Ipv4Addr::new(1, 2, 3, 4), 5));
    vec![
        format!("{addr} {} {} {}", addr.ip(), addr.port(), addr.is_ipv6()),
        format!("{from_pair} {}", from_pair.is_ipv4()),
        format!("{}", SocketAddr::from((IpAddr::V6(Ipv6Addr::LOCALHOST), 7))),
        format!("{}", SocketAddr::from((Ipv6Addr::LOCALHOST, 8))),
        format!("{:?}", "127.0.0.1:99999".parse::<SocketAddr>().map_err(|it| it.to_string())),
    ]
}

fn t_parse() -> Vec<String> {
    let cases = [
        "127.0.0.1".parse::<Ipv4Addr>().map(|it| it.to_string()),
        "01.2.3.4".parse::<Ipv4Addr>().map(|it| it.to_string()),
        "::1".parse::<Ipv6Addr>().map(|it| it.to_string()),
        "1::2::3".parse::<Ipv6Addr>().map(|it| it.to_string()),
        "::ffff:192.0.2.1".parse::<IpAddr>().map(|it| it.to_string()),
        "not-an-ip".parse::<IpAddr>().map(|it| it.to_string()),
    ];
    let mut lines: Vec<_> = cases
        .into_iter()
        .map(|it| match it {
            Ok(text) => text,
            Err(err) => format!("{err} {err:?}"),
        })
        .collect();
    let a = "x".parse::<Ipv4Addr>().unwrap_err();
    let b = "y".parse::<Ipv4Addr>().unwrap_err();
    lines.push(format!("{} {}", a == b, Error::source(&a).is_none()));
    lines.push(format!("{}", "256.0.0.1".parse::<Ipv4Addr>().unwrap_err()));
    lines
}

fn t_to_socket_addrs() -> Vec<String> {
    let one = SocketAddr::from((Ipv4Addr::LOCALHOST, 80));
    let from_addr: Vec<_> = one.to_socket_addrs().unwrap().collect();
    let from_v4: Vec<_> = SocketAddrV4::new(Ipv4Addr::LOCALHOST, 81)
        .to_socket_addrs()
        .unwrap()
        .collect();
    let from_pair: Vec<_> = (Ipv6Addr::LOCALHOST, 82).to_socket_addrs().unwrap().collect();
    let from_ip: Vec<_> = (IpAddr::V4(Ipv4Addr::LOCALHOST), 83)
        .to_socket_addrs()
        .unwrap()
        .collect();
    let from_text: Vec<_> = "127.0.0.1:84".to_socket_addrs().unwrap().collect();
    let from_host: Vec<_> = ("::1", 85).to_socket_addrs().unwrap().collect();
    let from_string: Vec<_> = String::from("[::1]:86").to_socket_addrs().unwrap().collect();
    let list = [one, from_pair[0]];
    let from_slice: Vec<_> = list.as_slice().to_socket_addrs().unwrap().collect();
    let from_ref: Vec<_> = (&one).to_socket_addrs().unwrap().collect();
    vec![
        format!("{from_addr:?} {from_v4:?}"),
        format!("{from_pair:?} {from_ip:?}"),
        format!("{from_text:?} {from_host:?}"),
        format!("{from_string:?}"),
        format!("{from_slice:?} {from_ref:?}"),
    ]
}

pub fn lines() -> Vec<String> {
    [
        t_read_basic(),
        t_read_exact_end(),
        t_read_vectored(),
        t_read_interrupt(),
        t_write_vec_slice(),
        t_write_vectored(),
        t_write_all_zero(),
        t_write_fmt(),
        t_bufread_until(),
        t_skip_until(),
        t_cursor_access(),
        t_cursor_write_grow(),
        t_cursor_fixed(),
        t_cursor_seek(),
        t_bufreader(),
        t_bufreader_seek(),
        t_bufwriter(),
        t_linewriter(),
        t_empty(),
        t_repeat_sink(),
        t_chain(),
        t_take(),
        t_take_seek(),
        t_copy(),
        t_bytes(),
        t_ioslice_mut(),
        t_error_new(),
        t_error_inner(),
        t_error_from(),
        t_errorkind_net(),
        t_errorkind_fs(),
        t_errorkind_rest(),
        t_ipv4_make(),
        t_ipv4_kind(),
        t_ipv6_make(),
        t_ipv6_kind(),
        t_ipv6_map(),
        t_ipaddr(),
        t_ip_ops(),
        t_socket_v4(),
        t_socket_v6(),
        t_socket(),
        t_parse(),
        t_to_socket_addrs(),
    ]
    .concat()
}
