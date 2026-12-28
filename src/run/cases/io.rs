//! Reading and writing where there is no file: bytes that are in memory.

use std::io::{
    self, BufRead, BufReader, BufWriter, Cursor, ErrorKind, LineWriter, Read, Seek, SeekFrom, Write,
};

/// It changes the letters that go through it.
struct Rot<R> {
    from: R,
    by: u8,
}

impl<R: Read> Read for Rot<R> {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        let count = self.from.read(to)?;
        for byte in &mut to[..count] {
            if byte.is_ascii_lowercase() {
                *byte = b'a' + (*byte - b'a' + self.by) % 26;
            }
        }
        Ok(count)
    }
}

/// It only takes a few at a time.
#[derive(Default)]
struct Slow {
    got: Vec<Vec<u8>>,
    flushed: usize,
}

impl Write for Slow {
    fn write(&mut self, from: &[u8]) -> io::Result<usize> {
        let count = from.len().min(3);
        self.got.push(from[..count].to_vec());
        Ok(count)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flushed += 1;
        Ok(())
    }
}

/// It has its own buffer.
struct Words {
    left: String,
}

impl Read for Words {
    fn read(&mut self, to: &mut [u8]) -> io::Result<usize> {
        let count = self.fill_buf()?.read(to)?;
        self.consume(count);
        Ok(count)
    }
}

impl BufRead for Words {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        Ok(self.left.as_bytes())
    }

    fn consume(&mut self, count: usize) {
        self.left.drain(..count);
    }
}

#[derive(Debug)]
enum Trouble {
    Io(io::Error),
    Version(u8),
}

impl From<io::Error> for Trouble {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

impl std::fmt::Display for Trouble {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        match self {
            Self::Io(error) if error.kind() == ErrorKind::UnexpectedEof => write!(f, "cut: {error}"),
            Self::Io(error) => error.fmt(f),
            Self::Version(it) => write!(f, "version {it}"),
        }
    }
}

impl std::error::Error for Trouble {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Version(_) => None,
        }
    }
}

fn checked(mut from: &[u8]) -> Result<Vec<u8>, Trouble> {
    let mut version = [0];
    from.read_exact(&mut version)?;
    if let [it @ 2..=255] = version {
        return Err(Trouble::Version(it));
    }
    let mut data = vec![0; number(&mut from)?.into()];
    from.read_exact(&mut data)?;
    Ok(data)
}

struct Never;

impl Read for Never {
    fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
        Err(io::Error::new(ErrorKind::PermissionDenied, "not for you"))
    }
}

fn number(from: &mut impl Read) -> io::Result<u16> {
    let mut bytes = [0; 2];
    from.read_exact(&mut bytes)?;
    Ok(u16::from_be_bytes(bytes))
}

fn field<R: Read + Seek>(from: &mut R) -> io::Result<(u64, String)> {
    let size = number(from)?;
    let mut text = String::new();
    from.by_ref().take(size.into()).read_to_string(&mut text)?;
    if text.len() < size as usize {
        return Err(ErrorKind::UnexpectedEof.into());
    }
    Ok((from.stream_position()?, text))
}

fn table(to: &mut dyn Write) -> io::Result<()> {
    writeln!(to, "{:>4}|{:<4}|", 1, "ab")?;
    write!(to, "{:04x}", 255)?;
    to.write_all(b"\n\x00")
}

pub fn lines() -> Vec<String> {
    let mut lines = Vec::new();

    let mut from: &[u8] = b"hello world";
    let mut to = [0u8; 4];
    let count = from.read(&mut to).unwrap();
    lines.push(format!("{count} {to:?} {}", from.len()));
    let mut rest = String::new();
    let count = from.read_to_string(&mut rest).unwrap();
    lines.push(format!("{count} {rest:?} {}", from.is_empty()));

    let mut out = Vec::new();
    out.write_all(&[1, 2]).unwrap();
    let count = out.write(&[3, 4, 5]).unwrap();
    table(&mut out).unwrap();
    lines.push(format!("{count} {out:?}"));

    let mut cursor = Cursor::new(vec![0, 2, b'h', b'i', 0, 9, b'n', b'o']);
    lines.push(format!("{:?}", field(&mut cursor).unwrap()));
    let error = field(&mut cursor).unwrap_err();
    lines.push(format!("{error} {:?} {}", error.kind(), cursor.position()));
    lines.push(format!("{:?}", number(&mut cursor).map_err(|it| it.to_string())));

    let at = cursor.seek(SeekFrom::Start(2)).unwrap();
    let mut two = [0; 2];
    cursor.read_exact(&mut two).unwrap();
    let back = cursor.seek(SeekFrom::Current(-3)).unwrap();
    let end = cursor.seek(SeekFrom::End(-1)).unwrap();
    lines.push(format!("{at} {two:?} {back} {end}"));
    let error = cursor.seek(SeekFrom::Current(-20)).unwrap_err();
    lines.push(format!("{:?} {error}", error.kind()));
    cursor.write_all(&[7, 8, 9]).unwrap();
    cursor.set_position(1);
    cursor.write_all(&[1]).unwrap();
    lines.push(format!("{} {:?}", cursor.position(), cursor.get_ref()));
    cursor.rewind().unwrap();
    lines.push(format!("{} {:?}", cursor.position(), cursor.into_inner()));

    let mut small = [0u8; 4];
    let mut fixed = Cursor::new(&mut small[..]);
    let count = fixed.write(&[1, 2, 3]).unwrap();
    let error = fixed.write_all(&[4, 5]).unwrap_err();
    lines.push(format!("{count} {:?} {error}", error.kind()));
    lines.push(format!("{small:?}"));

    let text = "one\ntwo\r\n\nlast";
    let all: Vec<_> = text.as_bytes().lines().map(|it| it.unwrap()).collect();
    lines.push(format!("{all:?}"));
    let mut reader = BufReader::new(text.as_bytes());
    let mut line = String::new();
    while reader.read_line(&mut line).unwrap() > 0 {
        lines.push(format!("{line:?}"));
        line.clear();
    }
    let mut reader = BufReader::with_capacity(4, &b"k=v;x=y;end"[..]);
    let mut key = Vec::new();
    let count = reader.read_until(b'=', &mut key).unwrap();
    lines.push(format!("{count} {:?}", String::from_utf8_lossy(&key)));
    let parts: Vec<_> = reader.split(b';').map(|it| it.unwrap().len()).collect();
    lines.push(format!("{parts:?}"));

    let mut cursor = Cursor::new("abcdef");
    let seen = cursor.fill_buf().unwrap().len();
    cursor.consume(2);
    let mut rest = String::new();
    cursor.read_to_string(&mut rest).unwrap();
    lines.push(format!("{seen} {rest}"));

    let mut rot = Rot { from: "uryyb, jbeyq!".as_bytes(), by: 13 };
    let mut plain = String::new();
    rot.read_to_string(&mut plain).unwrap();
    lines.push(plain);
    let rot = Rot { from: Cursor::new("nop\nqrs\n"), by: 13 };
    lines.push(BufReader::new(rot).lines().map_while(Result::ok).collect::<Vec<_>>().join("+"));

    let bytes: Result<Vec<u8>, _> = (&b"xyz"[..]).chain(&b"12"[..]).bytes().collect();
    lines.push(format!("{:?}", bytes.unwrap()));
    let mut chained = "ab".as_bytes().chain(io::repeat(b'-').take(3)).chain(io::empty());
    let mut all = Vec::new();
    lines.push(format!("{} {all:?}", chained.read_to_end(&mut all).unwrap()));
    let mut to = Vec::new();
    let count = io::copy(&mut "copied".as_bytes(), &mut to).unwrap();
    lines.push(format!("{count} {to:?} {}", io::copy(&mut &to[..], &mut io::sink()).unwrap()));

    let mut slow = Slow::default();
    slow.write_all(b"abcdefgh").unwrap();
    write!(slow, "{}-{}", 10, 20).unwrap();
    slow.flush().unwrap();
    lines.push(format!("{:?} {}", slow.got, slow.flushed));
    let mut buffered = BufWriter::new(Slow::default());
    buffered.write_all(b"ab").unwrap();
    buffered.write_all(b"cd").unwrap();
    let before = buffered.get_ref().got.len();
    buffered.flush().unwrap();
    lines.push(format!("{before} {:?}", buffered.get_ref().got));
    let inner = BufWriter::new(vec![1u8]).into_inner().unwrap();
    lines.push(format!("{inner:?}"));

    let error = number(&mut Never).unwrap_err();
    lines.push(format!("{error} / {error:?} / {:?}", error.kind()));
    let mut text = String::new();
    let error = (&[0xff, 0xfe][..]).read_to_string(&mut text).unwrap_err();
    lines.push(format!("{:?} {error}", error.kind()));
    let error = io::Error::other("strange");
    lines.push(format!("{error} {:?} {}", error.kind(), ErrorKind::NotFound));
    let kinds = [ErrorKind::InvalidData, ErrorKind::TimedOut, ErrorKind::WriteZero];
    lines.push(kinds.map(|it| io::Error::from(it).to_string()).join(", "));
    lines.push(format!("{:?}", io::read_to_string("whole".as_bytes()).unwrap()));

    let mut out = Vec::new();
    {
        let mut to = BufWriter::new(&mut out);
        for part in ["it ", "is ", "kept"] {
            to.write_all(part.as_bytes()).unwrap();
        }
    }
    lines.push(String::from_utf8(out).unwrap());
    let mut to = LineWriter::new(Vec::new());
    to.write_all(b"a line\nand more").unwrap();
    lines.push(format!("{}", to.get_ref().len()));
    lines.push(format!("{}", to.into_inner().unwrap().len()));

    let mut words = Words { left: "a bc".into() };
    let mut first = Vec::new();
    words.read_until(b' ', &mut first).unwrap();
    lines.push(format!("{first:?} {:?}", words.lines().map(|it| it.unwrap()).collect::<Vec<_>>()));

    let mut reader = BufReader::new(Cursor::new(b"0123456789".to_vec()));
    let mut two = [0; 2];
    reader.read_exact(&mut two).unwrap();
    reader.seek(SeekFrom::Current(3)).unwrap();
    let mut rest = Vec::new();
    let at = reader.stream_position().unwrap();
    Read::by_ref(&mut reader).take(3).read_to_end(&mut rest).unwrap();
    lines.push(format!("{two:?} {at} {rest:?} {}", reader.stream_position().unwrap()));

    let mut boxed: Vec<Box<dyn Read>> = vec![Box::new(&b"one"[..]), Box::new(Cursor::new("two"))];
    let mut all = String::new();
    for from in &mut boxed {
        from.read_to_string(&mut all).unwrap();
    }
    lines.push(all);
    let found = checked(&[1, 0, 3, b'a', b'b', b'c']);
    lines.push(format!("{found:?} {:?}", checked(&[1, 0, 9]).map_err(|it| it.to_string())));
    lines.push(checked(&[7]).unwrap_err().to_string());
    let source = checked(&[]).unwrap_err();
    lines.push(format!("{:?}", std::error::Error::source(&source).map(|it| it.to_string())));
    lines
}
