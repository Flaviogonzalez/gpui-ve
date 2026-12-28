use std::ascii;
use std::collections::BTreeSet;
use std::str::FromStr;

fn t_consts() -> Vec<String> {
    vec![
        format!("{:?} {}", char::MIN, char::MIN as u32),
        format!("{:?} {}", char::MAX, char::MAX as u32),
        format!("{} {}", char::MAX_LEN_UTF8, char::MAX_LEN_UTF16),
        format!("{:?} {}", char::REPLACEMENT_CHARACTER, char::REPLACEMENT_CHARACTER as u32),
        format!("{:?}", char::UNICODE_VERSION),
        format!("{} {}", char::MIN <= 'A' && 'A' <= char::MAX, char::from_u32(char::MAX as u32 + 1).is_none()),
    ]
}

fn t_from_u32() -> Vec<String> {
    [0, 0x41, 0x7f, 0x80, 0xd7ff, 0xd800, 0xdfff, 0xe000, 0x10ffff, 0x110000, u32::MAX]
        .into_iter()
        .map(|n| format!("{n:#x} {:?}", char::from_u32(n)))
        .collect()
}

fn t_from_digit() -> Vec<String> {
    vec![
        format!("{:?} {:?} {:?}", char::from_digit(0, 2), char::from_digit(1, 2), char::from_digit(2, 2)),
        format!("{:?} {:?} {:?}", char::from_digit(9, 10), char::from_digit(10, 10), char::from_digit(10, 16)),
        format!("{:?} {:?} {:?}", char::from_digit(15, 16), char::from_digit(16, 16), char::from_digit(35, 36)),
        format!("{:?} {:?}", char::from_digit(36, 36), char::from_digit(0, 36)),
        (2..=36).filter_map(|radix| char::from_digit(radix - 1, radix)).collect(),
        format!("{:?}", (0..12).map(|n| char::from_digit(n, 8)).collect::<Vec<_>>()),
    ]
}

fn t_is_digit() -> Vec<String> {
    let sample = ['0', '1', '7', '8', '9', 'a', 'A', 'f', 'F', 'g', 'z', 'Z', '٣', ' '];
    vec![
        format!("{:?}", sample.map(|c| (c, c.is_digit(10)))),
        format!("{:?}", sample.map(|c| (c, c.is_digit(16)))),
        format!("{:?}", sample.map(|c| (c, c.is_digit(8)))),
        format!("{:?}", sample.map(|c| (c, c.is_digit(2)))),
        format!("{} {} {}", '0'.is_digit(36), 'z'.is_digit(36), 'Z'.is_digit(36)),
        format!("{} {}", '١'.is_digit(10), '１'.is_digit(10)),
    ]
}

fn t_to_digit() -> Vec<String> {
    let sample = ['0', '7', '9', 'a', 'A', 'f', 'F', 'g', 'z', 'Z', '٣', '/'];
    vec![
        format!("{:?}", sample.map(|c| (c, c.to_digit(10)))),
        format!("{:?}", sample.map(|c| (c, c.to_digit(16)))),
        format!("{:?}", sample.map(|c| (c, c.to_digit(8)))),
        format!("{:?}", ['0', '1', '2'].map(|c| c.to_digit(2))),
        format!("{:?} {:?}", 'z'.to_digit(36), 'Z'.to_digit(36)),
        format!("{:?}", "7fFgz".chars().map(|c| c.to_digit(16)).collect::<Vec<_>>()),
    ]
}

fn t_len_utf() -> Vec<String> {
    ['\0', 'A', '\u{7f}', 'ñ', '€', '火', '👩', char::MAX, char::REPLACEMENT_CHARACTER]
        .into_iter()
        .map(|c| format!("{c:?} {} {}", c.len_utf8(), c.len_utf16()))
        .collect()
}

fn t_encode_utf8() -> Vec<String> {
    let encode = |c: char| {
        let mut buf = [0; char::MAX_LEN_UTF8];
        let n = c.len_utf8();
        let text = c.encode_utf8(&mut buf).to_string();
        format!("{c:?} {text} {:?}", &buf[..n])
    };
    ['A', 'ñ', '€', '火', '👩', char::MIN, char::MAX, char::REPLACEMENT_CHARACTER]
        .into_iter()
        .map(encode)
        .collect()
}

fn t_encode_utf16() -> Vec<String> {
    let encode = |c: char| {
        let mut buf = [0; char::MAX_LEN_UTF16];
        let units = c.encode_utf16(&mut buf);
        format!("{c:?} {:x?}", units)
    };
    ['A', 'ß', '€', '火', '👩', '\u{10000}', char::MAX]
        .into_iter()
        .map(encode)
        .collect()
}

fn t_decode_utf16() -> Vec<String> {
    let show = |units: &[u16]| {
        char::decode_utf16(units.iter().copied())
            .map(|it| match it {
                Ok(c) => format!("{c:?}"),
                Err(err) => format!("err:{:x}", err.unpaired_surrogate()),
            })
            .collect::<Vec<_>>()
            .join(",")
    };
    vec![
        show(&[]),
        show(&[0x41]),
        show(&[0xd834, 0xdd1e]),
        show(&[0xd834, 0x006d, 0xdd1e]),
        show(&[0xd834]),
        show(&[0xdd1e]),
        show(&[0xd834, 0xd834, 0xdd1e]),
        show("a👩".encode_utf16().collect::<Vec<_>>().as_slice()),
        format!("{:?}", char::decode_utf16([0x20, 0xd800, 0x21]).map(|it| it.unwrap_or(char::REPLACEMENT_CHARACTER)).collect::<String>()),
    ]
}

fn t_escape_unicode() -> Vec<String> {
    ['\0', 'A', '\'', '\\', 'ñ', '❤', '👩', char::MAX]
        .into_iter()
        .map(|c| format!("{c:?} {}", c.escape_unicode()))
        .collect()
}

fn t_escape_debug() -> Vec<String> {
    ['\0', '\t', '\n', '\r', '\'', '"', '\\', ' ', 'A', '\u{7f}', 'ñ', '❤', '\u{301}', '👩']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.escape_debug()))
        .collect()
}

fn t_escape_default() -> Vec<String> {
    ['\0', '\t', '\n', '\r', '\'', '"', '\\', ' ', '~', '\u{7f}', 'ñ', '❤', '👩']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.escape_default()))
        .collect()
}

fn t_escape_iters() -> Vec<String> {
    let mut uni = '❤'.escape_unicode();
    let uni_len = uni.len();
    let uni_first = uni.next();
    let mut dbg = '\n'.escape_debug();
    let cloned = dbg.clone();
    let mut def = '👩'.escape_default();
    let last = def.clone().last();
    def.next();
    vec![
        format!("{uni_len} {uni_first:?} {} {:?}", uni.len(), uni.size_hint()),
        format!("{} {}", cloned.collect::<String>(), dbg.collect::<String>()),
        format!("{last:?} {}", def.collect::<String>()),
        format!("{} {}", 'A'.escape_unicode().count(), '\0'.escape_default().count()),
        format!("{:?}", 'z'.escape_debug().nth(0)),
        format!("{}", {
            let mut it = '\t'.escape_default();
            it.next();
            it.next();
            format!("{:?} {:?}", it.next(), it.next())
        }),
        format!("{}", 'Q'.escape_unicode().chain('!'.escape_unicode()).collect::<String>()),
    ]
}

fn t_alphabetic() -> Vec<String> {
    ['a', 'Z', 'Ñ', 'ß', '京', '٣', '½', '_', ' ', '👩', '\u{301}', 'ǅ']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.is_alphabetic()))
        .collect()
}

fn t_lowercase_flag() -> Vec<String> {
    ['a', 'A', 'ñ', 'Ñ', 'ß', '京', '٣', 'ǅ', 'ǆ', 'Ǆ', 'µ']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.is_lowercase()))
        .collect()
}

fn t_uppercase_flag() -> Vec<String> {
    ['a', 'A', 'ñ', 'Ñ', 'ß', '京', '٣', 'ǅ', 'ǆ', 'Ǆ', 'İ']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.is_uppercase()))
        .collect()
}

fn t_numeric() -> Vec<String> {
    ['0', '9', '٣', '½', '①', 'Ⅷ', '京', 'a', ' ', '²']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.is_numeric()))
        .collect()
}

fn t_alphanumeric() -> Vec<String> {
    ['a', 'Z', '0', '٣', '½', '京', '_', ' ', '👩', 'ß']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.is_alphanumeric()))
        .collect()
}

fn t_whitespace() -> Vec<String> {
    [' ', '\t', '\n', '\r', '\u{0c}', '\u{0b}', '\u{85}', '\u{a0}', '\u{2003}', '\u{200b}', 'a', '\0']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.is_whitespace()))
        .collect()
}

fn t_control() -> Vec<String> {
    ['\0', '\t', '\n', '\u{1f}', ' ', '\u{7f}', '\u{80}', '\u{9f}', '\u{a0}', 'A', 'ñ']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.is_control()))
        .collect()
}

fn t_to_lowercase() -> Vec<String> {
    ['A', 'a', 'Ñ', 'Σ', 'ß', 'İ', 'ǅ', '京', '👩', 'Ǆ']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.to_lowercase()))
        .collect()
}

fn t_to_uppercase() -> Vec<String> {
    ['a', 'A', 'ñ', 'ß', 'ﬃ', 'ǅ', '京', 'µ', 'ı', '👩']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.to_uppercase()))
        .collect()
}

fn t_case_iters() -> Vec<String> {
    let mut lower = 'İ'.to_lowercase();
    let lower_len = lower.len();
    let lower_back = lower.next_back();
    let mut upper = 'ß'.to_uppercase();
    let cloned = upper.clone();
    vec![
        format!("{lower_len} {lower_back:?} {:?}", lower.next()),
        format!("{} {}", cloned.collect::<String>(), upper.rev().collect::<String>()),
        format!("{} {}", 'A'.to_lowercase().len(), 'ß'.to_uppercase().len()),
        format!("{:?}", 'İ'.to_lowercase().collect::<Vec<_>>()),
        format!("{}", 'ﬃ'.to_uppercase().rfold(String::new(), |mut all, c| {
            all.push(c);
            all
        })),
        format!("{} {}", 'Σ'.to_lowercase(), 'σ'.to_uppercase()),
        format!("{:?}", 'x'.to_lowercase().chain('Y'.to_uppercase()).collect::<String>()),
    ]
}

fn t_is_ascii() -> Vec<String> {
    ['\0', 'A', '\u{7f}', '\u{80}', 'ñ', '€', '👩', char::MAX]
        .into_iter()
        .map(|c| format!("{c:?} {}", c.is_ascii()))
        .collect()
}

fn t_ascii_letters() -> Vec<String> {
    ['A', 'Z', 'a', 'z', '0', '@', '[', '`', '{', 'Ñ', ' ']
        .into_iter()
        .map(|c| format!("{c:?} {} {} {}", c.is_ascii_alphabetic(), c.is_ascii_uppercase(), c.is_ascii_lowercase()))
        .collect()
}

fn t_ascii_digits() -> Vec<String> {
    ['0', '9', 'a', 'A', 'f', 'F', 'g', '/', ':', '٣', ' ']
        .into_iter()
        .map(|c| format!("{c:?} {} {} {}", c.is_ascii_digit(), c.is_ascii_hexdigit(), c.is_ascii_alphanumeric()))
        .collect()
}

fn t_ascii_punct() -> Vec<String> {
    ['!', '/', ':', '@', '[', '`', '{', '~', ' ', 'A', '0', 'ñ']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.is_ascii_punctuation()))
        .collect()
}

fn t_ascii_graphic() -> Vec<String> {
    ['\u{1f}', ' ', '!', 'A', '~', '\u{7f}', '\u{80}', 'ñ']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.is_ascii_graphic()))
        .collect()
}

fn t_ascii_space() -> Vec<String> {
    [' ', '\t', '\n', '\u{0c}', '\r', '\u{0b}', '\u{a0}', 'A', '\0']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.is_ascii_whitespace()))
        .collect()
}

fn t_ascii_control() -> Vec<String> {
    ['\0', '\t', '\u{1f}', ' ', '\u{7f}', '\u{80}', 'A', 'ñ']
        .into_iter()
        .map(|c| format!("{c:?} {}", c.is_ascii_control()))
        .collect()
}

fn t_ascii_case() -> Vec<String> {
    let mut up = 'a';
    let mut down = 'Z';
    let mut keep = 'ñ';
    up.make_ascii_uppercase();
    down.make_ascii_lowercase();
    keep.make_ascii_uppercase();
    vec![
        format!("{} {} {}", 'a'.to_ascii_uppercase(), 'Z'.to_ascii_lowercase(), 'ñ'.to_ascii_uppercase()),
        format!("{} {} {}", 'A'.to_ascii_uppercase(), 'z'.to_ascii_lowercase(), 'ß'.to_ascii_lowercase()),
        format!("{up:?} {down:?} {keep:?}"),
        format!("{} {}", '!'.to_ascii_uppercase(), '0'.to_ascii_lowercase()),
        ('a'..='e').map(|c| c.to_ascii_uppercase()).collect(),
        format!("{:?}", ['A', 'b', 'Ñ'].map(|c| (c.to_ascii_lowercase(), c.to_ascii_uppercase()))),
    ]
}

fn t_eq_ignore_ascii() -> Vec<String> {
    vec![
        format!("{}", 'a'.eq_ignore_ascii_case(&'A')),
        format!("{}", 'A'.eq_ignore_ascii_case(&'a')),
        format!("{}", 'a'.eq_ignore_ascii_case(&'a')),
        format!("{}", 'a'.eq_ignore_ascii_case(&'b')),
        format!("{}", 'ñ'.eq_ignore_ascii_case(&'Ñ')),
        format!("{}", 'ß'.eq_ignore_ascii_case(&'S')),
        format!("{}", '!'.eq_ignore_ascii_case(&'!')),
        format!("{}", '0'.eq_ignore_ascii_case(&'0')),
    ]
}

fn t_from_u8() -> Vec<String> {
    [0u8, 9, 65, 127, 128, 255]
        .into_iter()
        .map(|b| format!("{b} {:?}", char::from(b)))
        .collect()
}

fn t_into_ints() -> Vec<String> {
    ['\0', 'A', 'ñ', '火', '👩', char::MAX]
        .into_iter()
        .map(|c| format!("{c:?} {} {} {}", u32::from(c), u64::from(c), u128::from(c)))
        .collect()
}

fn t_try_from_char() -> Vec<String> {
    let show = |c: char| {
        format!(
            "{c:?} {:?} {:?} {:?}",
            u8::try_from(c).map_err(|e| e.to_string()),
            u16::try_from(c).map_err(|e| e.to_string()),
            usize::try_from(c).map(|n| n as u32).map_err(|e| e.to_string())
        )
    };
    ['\0', 'A', 'ÿ', 'Ā', '€', '火', '\u{ffff}', '👩']
        .into_iter()
        .map(show)
        .collect()
}

fn t_try_from_u32() -> Vec<String> {
    [0u32, 0x41, 0xd7ff, 0xd800, 0xdfff, 0xe000, 0x10ffff, 0x110000]
        .into_iter()
        .map(|n| match char::try_from(n) {
            Ok(c) => format!("{n:#x} {c:?}"),
            Err(err) => format!("{n:#x} {err}"),
        })
        .collect()
}

fn t_from_str() -> Vec<String> {
    ["a", "ñ", "👩", "\0", "", "ab", " ", "ß"]
        .into_iter()
        .map(|s| match char::from_str(s) {
            Ok(c) => format!("{s:?} {c:?}"),
            Err(err) => format!("{s:?} {err}"),
        })
        .collect()
}

fn t_parse_errors() -> Vec<String> {
    let empty = "".parse::<char>().unwrap_err();
    let many = "ab".parse::<char>().unwrap_err();
    let cloned = empty.clone();
    let range = char::try_from(0xd800u32).unwrap_err();
    let wide = u8::try_from('Ā').unwrap_err();
    vec![
        format!("{empty} {empty:?}"),
        format!("{many} {many:?}"),
        format!("{} {}", empty == cloned, empty == many),
        format!("{range} {range:?} {}", range == char::try_from(0x110000u32).unwrap_err()),
        format!("{wide} {wide:?} {}", wide == u16::try_from('👩').unwrap_err()),
        format!("{:?}", "x".parse::<char>().ok()),
    ]
}

fn t_default_copy() -> Vec<String> {
    let blank = char::default();
    let copied = 'ñ';
    let cloned = copied.clone();
    let mut slot = 'a';
    slot.clone_from(&'Z');
    vec![
        format!("{blank:?} {}", blank as u32),
        format!("{copied:?} {cloned:?} {}", copied == cloned),
        format!("{slot:?}"),
        format!("{:?}", ['x'; 3]),
        format!("{}", matches!(Some('q'), Some(c) if c.is_ascii_lowercase())),
    ]
}

fn t_ord() -> Vec<String> {
    let mut set = BTreeSet::from(['z', 'a', 'ñ', 'A', '0', '👩', char::MIN]);
    set.insert('m');
    vec![
        format!("{}", 'a' < 'b'),
        format!("{}", 'A' < 'a'),
        format!("{:?}", 'm'.cmp(&'n')),
        format!("{:?}", set.iter().copied().collect::<Vec<_>>()),
        format!("{:?} {:?}", set.first(), set.last()),
        format!("{} {}", set.contains(&'ñ'), set.range('A'..='z').count()),
        format!("{:?}", ['b', 'a', 'c'].into_iter().max()),
    ]
}

fn t_fmt() -> Vec<String> {
    vec![
        format!("{} {:?}", 'A', 'A'),
        format!("{} {:?}", 'ñ', 'ñ'),
        format!("{:?}", '\n'),
        format!("{:?}", '\0'),
        format!("{} {:?}", '👩', '👩'),
        format!("{:?}", char::REPLACEMENT_CHARACTER),
        format!("{}", 'ß'.to_uppercase()),
        format!("{}", '\t'.escape_debug()),
    ]
}

fn t_range() -> Vec<String> {
    vec![
        ('a'..='e').collect(),
        ('A'..'D').collect(),
        format!("{:?}", ('0'..='9').step_by(3).collect::<Vec<_>>()),
        format!("{:?}", ('a'..='z').nth(5)),
        format!("{:?}", ('x'..='z').rev().collect::<String>()),
        format!("{}", ('α'..='γ').collect::<String>()),
        format!("{:?}", ('\u{d7ff}'..='\u{e000}').collect::<Vec<_>>()),
        format!("{}", ('a'..'a').count()),
    ]
}

fn t_pattern() -> Vec<String> {
    let text = "banana,band";
    vec![
        format!("{:?}", text.split('a').collect::<Vec<_>>()),
        format!("{:?}", text.splitn(3, 'a').collect::<Vec<_>>()),
        format!("{:?}", text.find('n')),
        format!("{:?}", text.rfind('a')),
        format!("{:?}", text.matches('a').count()),
        format!("{:?}", text.trim_matches('b')),
        format!("{:?}", "aaabaaa".trim_start_matches('a')),
        format!("{:?}", text.replace('a', "A")),
        format!("{:?}", text.contains('z')),
    ]
}

fn t_string_from() -> Vec<String> {
    let from_one = String::from('ñ');
    let collected: String = ['a', 'b', 'c'].into_iter().collect();
    let from_refs: String = ['x', 'y'].iter().collect();
    let boxed: Box<str> = ['p', 'q'].into_iter().collect();
    let mut grown = String::new();
    grown.extend(['h', 'i']);
    grown.extend(['!'].iter());
    vec![
        format!("{from_one} {}", from_one.len()),
        format!("{collected} {from_refs}"),
        format!("{boxed} {grown}"),
        format!("{:?}", Vec::from_iter(['k', 'l'])),
        format!("{}", String::from_iter(std::iter::empty::<char>()).is_empty()),
        format!("{:?}", ['m', 'n'].into_iter().collect::<std::borrow::Cow<str>>()),
    ]
}

fn t_ascii_escape() -> Vec<String> {
    [b'0', b'\t', b'\n', b'\r', b'\'', b'"', b'\\', b' ', b'~', 0, 0x7f, 0xff]
        .into_iter()
        .map(|b| format!("{b} {}", ascii::escape_default(b)))
        .collect()
}

fn t_ascii_escape_iter() -> Vec<String> {
    let mut tab = ascii::escape_default(b'\t');
    let tab_len = tab.len();
    let first = tab.next();
    let cloned = tab.clone();
    let mut hex = ascii::escape_default(0xff);
    let back = hex.next_back();
    vec![
        format!("{tab_len} {first:?} {}", cloned.collect::<Vec<_>>().len()),
        format!("{back:?} {:?}", hex.collect::<Vec<_>>()),
        format!("{:?}", ascii::escape_default(b'A').collect::<Vec<_>>()),
        format!("{:?}", ascii::escape_default(0).size_hint()),
        format!("{}", ascii::escape_default(b'\n').last().unwrap()),
        format!("{:?}", {
            let mut it = ascii::escape_default(b'\\');
            (it.next(), it.next(), it.next())
        }),
        format!("{}", ascii::escape_default(b'"')),
    ]
}

pub fn lines() -> Vec<String> {
    [
        t_consts(),
        t_from_u32(),
        t_from_digit(),
        t_is_digit(),
        t_to_digit(),
        t_len_utf(),
        t_encode_utf8(),
        t_encode_utf16(),
        t_decode_utf16(),
        t_escape_unicode(),
        t_escape_debug(),
        t_escape_default(),
        t_escape_iters(),
        t_alphabetic(),
        t_lowercase_flag(),
        t_uppercase_flag(),
        t_numeric(),
        t_alphanumeric(),
        t_whitespace(),
        t_control(),
        t_to_lowercase(),
        t_to_uppercase(),
        t_case_iters(),
        t_is_ascii(),
        t_ascii_letters(),
        t_ascii_digits(),
        t_ascii_punct(),
        t_ascii_graphic(),
        t_ascii_space(),
        t_ascii_control(),
        t_ascii_case(),
        t_eq_ignore_ascii(),
        t_from_u8(),
        t_into_ints(),
        t_try_from_char(),
        t_try_from_u32(),
        t_from_str(),
        t_parse_errors(),
        t_default_copy(),
        t_ord(),
        t_fmt(),
        t_range(),
        t_pattern(),
        t_string_from(),
        t_ascii_escape(),
        t_ascii_escape_iter(),
    ]
    .concat()
}
