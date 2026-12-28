use std::borrow::{Borrow, Cow, ToOwned};
use std::ffi::{CString, OsString};
use std::fmt::{self, Display, Write};
use std::num::{NonZeroU8, ParseIntError};
use std::ops::Bound;
use std::str::{self, FromStr};

struct Coord {
    x: i32,
    y: i32,
}

impl FromStr for Coord {
    type Err = String;
    fn from_str(text: &str) -> Result<Self, String> {
        let (x, y) = text.split_once(',').ok_or_else(|| "need comma".to_string())?;
        Ok(Coord {
            x: x.parse().map_err(|error: ParseIntError| error.to_string())?,
            y: y.parse().map_err(|error: ParseIntError| error.to_string())?,
        })
    }
}

impl Display for Coord {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "({},{})", self.x, self.y)
    }
}

fn t_str_chars_indices() -> Vec<String> {
    let text = "aÑ火";
    let mut chars = text.chars();
    let first = chars.next();
    let rest = chars.as_str().to_string();
    let last = chars.next_back();
    let mut indices = text.char_indices();
    let start = indices.offset();
    let pair = indices.next();
    let after = indices.offset();
    indices.next_back();
    vec![
        format!("{:?} {} {:?} {}", first, rest, last, chars.as_str()),
        format!("{} {:?} {} {} {:?}", start, pair, after, indices.offset(), indices.as_str()),
        format!("{:?}", "".chars().collect::<Vec<_>>()),
        format!("{:?}", "xy".bytes().rev().collect::<Vec<_>>()),
        format!("{:?} {:?}", "Ñ".char_indices().rev().collect::<Vec<_>>(), "z".bytes().len()),
        format!("{} {}", "ab".chars().nth(1).unwrap(), "ab".bytes().nth_back(0).unwrap()),
    ]
}

fn t_str_get_bounds() -> Vec<String> {
    let text = "aÑb";
    vec![
        format!("{:?} {:?} {:?} {:?}", text.get(..1), text.get(1..3), text.get(1..2), text.get(2..)),
        format!("{:?} {:?} {:?}", text.get(0..=0), text.get(..), text.get(9..)),
        format!("{:?} {:?}", &text[1..3], &text[..1]),
        format!("{:?} {:?}", text.split_at(0), text.split_at(text.len())),
        format!("{:?} {:?}", text.split_at(1), text.split_at_checked(2)),
        format!("{:?} {:?}", text.split_at_checked(1), "".split_at_checked(0)),
        format!("{} {} {} {}", text.floor_char_boundary(0), text.floor_char_boundary(2), text.ceil_char_boundary(2), text.ceil_char_boundary(99)),
        format!("{} {} {}", "x".floor_char_boundary(0), "x".ceil_char_boundary(0), "".floor_char_boundary(0)),
    ]
}

fn t_str_contains_affix() -> Vec<String> {
    let text = "bananas";
    let vowels: &[char] = &['a', 'e', 'i'];
    vec![
        format!("{} {} {} {}", text.contains('n'), text.contains("nan"), text.contains(""), "".contains("x")),
        format!("{} {} {} {}", text.contains(vowels), text.contains(['z', 'q']), text.contains(|c: char| c == 's'), text.contains(char::is_numeric)),
        format!("{} {} {} {}", text.starts_with('b'), text.starts_with("ban"), text.starts_with(""), text.starts_with(['a', 'b'])),
        format!("{} {} {} {}", text.starts_with(vowels), text.starts_with(char::is_uppercase), "Ñu".starts_with('Ñ'), "Ñu".starts_with("ñ")),
        format!("{} {} {} {}", text.ends_with('s'), text.ends_with("nas"), text.ends_with(""), text.ends_with(['x', 's'])),
        format!("{} {} {} {}", text.ends_with(char::is_lowercase), "file.rs".ends_with(".rs"), "file.rs".ends_with(".txt"), "".ends_with("")),
        format!("{} {}", "a-b".contains(['-', '_']), "a-b".contains(&['+', '*'][..])),
    ]
}

fn t_str_find_rfind() -> Vec<String> {
    let text = "banana";
    let needle: &str = "an";
    let twice: &&str = &needle;
    vec![
        format!("{:?} {:?} {:?} {:?}", text.find('a'), text.find("an"), text.find(""), "".find("x")),
        format!("{:?} {:?} {:?}", text.find(['n', 'x']), text.find(|c: char| c == 'b'), text.find(twice)),
        format!("{:?} {:?} {:?} {:?}", text.rfind('a'), text.rfind("an"), text.rfind(""), "xyz".rfind('a')),
        format!("{:?} {:?} {:?}", "a-b-c".rfind(['-', '+']), "a1b2".rfind(char::is_numeric), "ÑaÑ".find('Ñ')),
        format!("{:?} {:?}", "aaaa".find("aa"), "aaaa".rfind("aa")),
        format!("{:?} {:?}", "火水".find("水"), "火水".rfind('火')),
    ]
}

fn t_str_split_char() -> Vec<String> {
    vec![
        format!("{:?}", "".split(',').collect::<Vec<_>>()),
        format!("{:?}", "a,b,c".split(',').collect::<Vec<_>>()),
        format!("{:?}", "a,b,".split(',').collect::<Vec<_>>()),
        format!("{:?}", "a,b,".split_terminator(',').collect::<Vec<_>>()),
        format!("{:?}", "a,b,c".rsplit(',').collect::<Vec<_>>()),
        format!("{:?}", "a,b,".rsplit_terminator(',').collect::<Vec<_>>()),
        format!("{:?}", "a,b,c".split_inclusive(',').collect::<Vec<_>>()),
        format!("{:?}", "abc".split(',').rev().collect::<Vec<_>>()),
        format!("{:?}", "Ñ,火".split(',').collect::<Vec<_>>()),
    ]
}

fn t_str_split_text() -> Vec<String> {
    vec![
        format!("{:?}", "ab".split("").collect::<Vec<_>>()),
        format!("{:?}", "one::two::three".split("::").collect::<Vec<_>>()),
        format!("{:?}", "one::two::".split_terminator("::").collect::<Vec<_>>()),
        format!("{:?}", "one::two::three".rsplit("::").collect::<Vec<_>>()),
        format!("{:?}", "one::two::".rsplit_terminator("::").collect::<Vec<_>>()),
        format!("{:?}", "ab--cd--".split_inclusive("--").collect::<Vec<_>>()),
        format!("{:?}", "aaa".split("aa").collect::<Vec<_>>()),
        format!("{:?}", "xyz".rsplit("").collect::<Vec<_>>()),
    ]
}

fn t_str_split_slice() -> Vec<String> {
    let seps = ['-', '_'];
    let slice: &[char] = &seps;
    vec![
        format!("{:?}", "a-b_c".split(seps).collect::<Vec<_>>()),
        format!("{:?}", "a-b_c".split(slice).collect::<Vec<_>>()),
        format!("{:?}", "a-b_c-".split_terminator(&['-', '_'][..]).collect::<Vec<_>>()),
        format!("{:?}", "a-b_c".rsplit(['-', '_']).collect::<Vec<_>>()),
        format!("{:?}", "-a-".split_inclusive(['-']).collect::<Vec<_>>()),
        format!("{:?}", "abc".split(['x', 'y']).collect::<Vec<_>>()),
        format!("{:?}", "Ñ-火_z".rsplit(&['-', '_'][..]).collect::<Vec<_>>()),
    ]
}

fn t_str_split_pred() -> Vec<String> {
    vec![
        format!("{:?}", "a1b22c".split(char::is_numeric).collect::<Vec<_>>()),
        format!("{:?}", "a1b22c".rsplit(|c: char| c.is_ascii_digit()).collect::<Vec<_>>()),
        format!("{:?}", "a, b;c".split(|c: char| !c.is_alphanumeric()).filter(|part| !part.is_empty()).collect::<Vec<_>>()),
        format!("{:?}", "ab".split(|_: char| true).collect::<Vec<_>>()),
        format!("{:?}", "hi".split(|_: char| false).collect::<Vec<_>>()),
        format!("{:?}", "aXbXc".split_inclusive(|c: char| c == 'X').collect::<Vec<_>>()),
        format!("{:?}", "12ab34".split_terminator(char::is_numeric).collect::<Vec<_>>()),
    ]
}

fn t_str_words_lines() -> Vec<String> {
    vec![
        format!("{:?}", "".split_whitespace().collect::<Vec<_>>()),
        format!("{:?}", "  a\tb\nc  ".split_whitespace().collect::<Vec<_>>()),
        format!("{:?}", "a\u{a0}b".split_whitespace().collect::<Vec<_>>()),
        format!("{:?}", "a\u{a0}b".split_ascii_whitespace().collect::<Vec<_>>()),
        format!("{:?}", " \t\r\n".split_ascii_whitespace().collect::<Vec<_>>()),
        format!("{:?}", "".lines().collect::<Vec<_>>()),
        format!("{:?}", "a\nb\r\nc\n".lines().collect::<Vec<_>>()),
        format!("{:?}", "\n".lines().collect::<Vec<_>>()),
        format!("{:?}", "one\ntwo".lines().rev().collect::<Vec<_>>()),
    ]
}

fn t_str_matches() -> Vec<String> {
    vec![
        format!("{:?}", "banana".matches("an").collect::<Vec<_>>()),
        format!("{:?}", "banana".rmatches("an").collect::<Vec<_>>()),
        format!("{:?}", "aaaa".matches("aa").collect::<Vec<_>>()),
        format!("{:?}", "ab".matches("").collect::<Vec<_>>()),
        format!("{:?}", "banana".match_indices('a').collect::<Vec<_>>()),
        format!("{:?}", "banana".rmatch_indices('a').collect::<Vec<_>>()),
        format!("{:?}", "a1b2".matches(char::is_numeric).collect::<Vec<_>>()),
        format!("{:?}", "a-b_c".match_indices(['-', '_']).collect::<Vec<_>>()),
        format!("{:?}", "xyz".matches("q").count()),
    ]
}

fn t_str_trim_ascii() -> Vec<String> {
    vec![
        format!("{:?}", " \t hi \n ".trim_ascii()),
        format!("{:?} {:?}", " \t hi \n ".trim_ascii_start(), " \t hi \n ".trim_ascii_end()),
        format!("{:?}", "".trim_ascii()),
        format!("{:?}", "\u{a0}keep\u{a0}".trim_ascii()),
        format!("{:?} {:?}", "  Ñ  ".trim_ascii(), "\u{b}x\u{c}".trim_ascii()),
        format!("{} {}", " a ".trim_ascii().len(), "a".trim_ascii_start()),
    ]
}

fn t_str_strip_trim_affix() -> Vec<String> {
    vec![
        format!("{:?} {:?}", "Hello.rs".strip_suffix(".rs"), "Hello.rs".strip_suffix(".txt")),
        format!("{:?} {:?}", "Hello.rs".strip_prefix("He"), "Hello.rs".strip_prefix("xx")),
        format!("{:?} {:?}", "111abc111".strip_prefix(char::is_numeric), "abc.rs".strip_suffix(['s', 'x'])),
        format!("{:?} {:?}", "<hi>".strip_circumfix('<', '>'), "<hi>".strip_circumfix('[', ']')),
        format!("{:?} {:?}", "preMIDpost".strip_circumfix("pre", "post"), "same".strip_circumfix("same", "same")),
        format!("{:?} {:?}", "foo:bar".trim_prefix("foo:"), "foo:bar".trim_prefix("bar")),
        format!("{:?} {:?}", "bar:foo".trim_suffix(":foo"), "bar:foo".trim_suffix("bar")),
        format!("{:?} {:?}", "<https://ex/>".trim_prefix('<').trim_suffix('>'), "###x".trim_prefix('#')),
        format!("{:?} {:?}", "file.rs".trim_suffix(".rs"), "file.rs".trim_suffix(".txt")),
    ]
}

fn t_str_replace_repeat() -> Vec<String> {
    vec![
        format!("{} {}", "ab".repeat(0), "ab".repeat(3)),
        format!("{} {}", "".repeat(5), "Ñ".repeat(2)),
        format!("{} {}", "this is old".replace("old", "new"), "aaa".replace('a', "b")),
        format!("{} {}", "a-b_c".replace(['-', '_'], "+"), "a1b2".replace(char::is_numeric, "#")),
        format!("{} {}", "aaaa".replacen('a', "b", 0), "aaaa".replacen('a', "b", 2)),
        format!("{} {}", "aaaa".replacen("aa", "x", 5), "hello".replacen("z", "q", 1)),
        format!("{} {}", "one two".replace(' ', ""), "x".replace("", "-")),
    ]
}

fn t_str_case() -> Vec<String> {
    let mut ascii = String::from("aBÑc");
    ascii.make_ascii_uppercase();
    let mut lower = String::from("aBÑc");
    lower.make_ascii_lowercase();
    vec![
        format!("{} {} {}", "ß".to_uppercase(), "İ".to_lowercase(), "Hello".to_lowercase()),
        format!("{} {}", "Grüße".to_ascii_uppercase(), "Grüße".to_ascii_lowercase()),
        format!("{} {}", ascii, lower),
        format!("{} {} {}", "Rust".eq_ignore_ascii_case("rUsT"), "Ñ".eq_ignore_ascii_case("ñ"), "".eq_ignore_ascii_case("")),
        format!("{} {}", "abc".eq_ignore_ascii_case("ABD"), "A".eq_ignore_ascii_case("a")),
        format!("{} {}", "Σσς".to_lowercase(), "ﬃ".to_uppercase()),
    ]
}

fn t_utf8_chunks() -> Vec<String> {
    let mixed = b"a\xffb\xf0\x9f";
    let chunks: Vec<_> = mixed.utf8_chunks().map(|chunk| (chunk.valid().to_string(), chunk.invalid().to_vec())).collect();
    let empty: Vec<_> = b"".utf8_chunks().map(|chunk| chunk.valid().to_string()).collect();
    let valid: Vec<_> = "Ñ".as_bytes().utf8_chunks().map(|chunk| (chunk.valid().to_string(), chunk.invalid().len())).collect();
    let only_bad: Vec<_> = [0xff, 0xfe].utf8_chunks().map(|chunk| (chunk.valid().to_string(), chunk.invalid().to_vec())).collect();
    vec![
        format!("{chunks:?}"),
        format!("{empty:?}"),
        format!("{valid:?}"),
        format!("{only_bad:?}"),
        format!("{:?}", mixed.utf8_chunks().count()),
        format!("{:?}", [0xe2, 0x82].utf8_chunks().map(|chunk| chunk.invalid().to_vec()).collect::<Vec<_>>()),
    ]
}

fn t_string_build() -> Vec<String> {
    let empty = String::new();
    let grown = String::with_capacity(0);
    let default = String::default();
    let mut built = String::from("hi");
    built.push('!');
    built.push_str(" there");
    built += "?";
    let added = String::from("a") + "b";
    vec![
        format!("{} {} {} {}", empty.is_empty(), grown.len(), default.len(), built),
        format!("{} {}", added, String::from('Ñ')),
        format!("{} {}", built.as_str(), built.as_bytes().len()),
        format!("{} {}", String::from("ab").len(), String::from("").is_empty()),
        format!("{:?}", String::from("火").as_bytes()),
        format!("{}", {
            let mut text = String::from("x");
            text.as_mut_str().make_ascii_uppercase();
            text
        }),
    ]
}

fn t_string_edit() -> Vec<String> {
    let mut text = String::from("abcd");
    text.insert(0, '>');
    text.insert(text.len(), '<');
    text.insert_str(1, "Ñ");
    let removed = text.remove(1);
    let popped = text.pop();
    text.truncate(3);
    text.truncate(99);
    let mut empty = String::new();
    let none = empty.pop();
    empty.clear();
    let mut gone = String::from("xyz");
    gone.clear();
    vec![
        format!("{} {} {:?}", text, removed, popped),
        format!("{:?} {} {}", none, empty.is_empty(), gone.len()),
        format!("{}", {
            let mut one = String::from("Q");
            one.remove(0);
            one
        }),
        format!("{}", {
            let mut wide = String::from("aÑb");
            wide.insert(1, '火');
            wide.remove(1);
            wide
        }),
        format!("{}", {
            let mut cut = String::from("hello");
            cut.truncate(0);
            cut
        }),
    ]
}

fn t_string_drain_retain() -> Vec<String> {
    let mut text = String::from("héllo");
    let (seen, kept) = {
        let mut drain = text.drain(1..3);
        let view = drain.as_str().to_string();
        let first = drain.next();
        let last = drain.next_back();
        (format!("{} {:?} {:?}", view, first, last), drain.as_str().to_string())
    };
    let mut letters = String::from("a1b2c");
    letters.retain(|c| c.is_ascii_alphabetic());
    let mut all = String::from("xyz");
    let drained: String = all.drain(..).collect();
    vec![
        format!("{} {} {}", seen, kept, text),
        format!("{}", letters),
        format!("{} {}", drained, all.is_empty()),
        format!("{}", {
            let mut s = String::from("abc");
            s.retain(|_| false);
            s
        }),
        format!("{:?}", {
            let mut s = String::from("ab");
            let mut d = s.drain(1..1);
            (d.as_str().to_string(), d.next())
        }),
    ]
}

fn t_string_split_extend() -> Vec<String> {
    let mut text = String::from("abcdef");
    let tail = text.split_off(3);
    let mut empty_head = String::from("xy");
    let rest = empty_head.split_off(0);
    let mut whole = String::from("xy");
    let none = whole.split_off(2);
    let mut replaced = String::from("hello");
    replaced.replace_range(1..4, "i");
    replaced.replace_range(..0, ">");
    let mut doubled = String::from("abc");
    doubled.extend_from_within(..);
    doubled.extend_from_within(3..5);
    vec![
        format!("{} {}", text, tail),
        format!("{} {}", empty_head, rest),
        format!("{} {}", whole, none),
        format!("{}", replaced),
        format!("{}", doubled),
        format!("{}", {
            let mut s = String::from("αβ");
            s.replace_range(0..2, "A");
            s
        }),
    ]
}

fn t_string_reserve() -> Vec<String> {
    let mut text = String::from("hi");
    text.reserve(8);
    text.reserve_exact(2);
    let try_ok = text.try_reserve(4).is_ok();
    let try_exact = text.try_reserve_exact(1).is_ok();
    text.push_str("!!");
    text.shrink_to(2);
    text.shrink_to_fit();
    vec![
        format!("{} {} {}", text, text.len(), try_ok),
        format!("{}", try_exact),
        format!("{}", {
            let mut s = String::with_capacity(4);
            s.reserve(0);
            s.push_str("ok");
            s
        }),
        format!("{}", {
            let mut s = String::from("abc");
            s.clear();
            s.shrink_to_fit();
            s.len()
        }),
    ]
}

fn t_string_utf8() -> Vec<String> {
    let ok = String::from_utf8(b"hi".to_vec());
    let lossy_ok = String::from_utf8_lossy(b"hi");
    let lossy_bad = String::from_utf8_lossy(&[b'a', 0xff, b'b']);
    let owned = String::from_utf8_lossy_owned(vec![0xff, b'x']);
    let err = String::from_utf8(vec![b'z', 0x80]).unwrap_err();
    let bytes = err.as_bytes().to_vec();
    let utf8 = err.utf8_error();
    let recovered = String::from_utf8(vec![b'z', 0x80]).unwrap_err().into_utf8_lossy();
    let back = String::from_utf8(vec![1, 200]).unwrap_err().into_bytes();
    vec![
        format!("{:?} {}", ok, matches!(lossy_ok, Cow::Borrowed(_))),
        format!("{} {}", lossy_bad, matches!(String::from_utf8_lossy(&[0xff]), Cow::Owned(_))),
        format!("{} {:?}", owned, String::from_utf8_lossy(b"")),
        format!("{:?} {} {:?}", bytes, utf8.valid_up_to(), utf8.error_len()),
        format!("{} {:?}", recovered, back),
        format!("{}", String::from_utf8(vec![]).unwrap()),
    ]
}

fn t_string_utf16() -> Vec<String> {
    let units = [0x0041, 0x00d1, 0xd83d, 0xdc69];
    let le = [0x41, 0x00, 0xd1, 0x00];
    let be = [0x00, 0x41, 0x00, 0xd1];
    vec![
        format!("{:?}", String::from_utf16(&units)),
        format!("{:?}", String::from_utf16(&[0xd800])),
        format!("{}", String::from_utf16_lossy(&[0x0041, 0xd800, 0x0042])),
        format!("{:?}", String::from_utf16le(&le)),
        format!("{:?}", String::from_utf16be(&be)),
        format!("{} {}", String::from_utf16le_lossy(&[0x41]), String::from_utf16be_lossy(&[0x00, 0x41, 0xd8])),
        format!("{}", String::from_utf16le(&[0x41]).unwrap_err()),
        format!("{}", String::from_utf16(&[0xdc00]).unwrap_err()),
        format!("{:?}", String::from_utf16(&[])),
    ]
}

fn t_string_into() -> Vec<String> {
    let bytes = String::from("hi").into_bytes();
    let boxed = String::from("box").into_boxed_str();
    let back = boxed.clone().into_string();
    let boxed_bytes = String::from("raw").into_boxed_str().into_boxed_bytes();
    let leaked = String::from("leak").leak();
    leaked.make_ascii_uppercase();
    vec![
        format!("{:?}", bytes),
        format!("{} {}", back, boxed),
        format!("{:?}", boxed_bytes),
        format!("{}", leaked),
        format!("{:?}", String::new().into_bytes()),
        format!("{}", String::from("").into_boxed_str()),
    ]
}

fn t_string_into_chars() -> Vec<String> {
    let mut chars = String::from("aÑb").into_chars();
    let first = chars.next();
    let rest = chars.as_str().to_string();
    let last = chars.next_back();
    let leftover = chars.into_string();
    let empty = String::new().into_chars().into_string();
    let collected: String = String::from("xy").into_chars().rev().collect();
    vec![
        format!("{:?} {} {:?}", first, rest, last),
        format!("{}", leftover),
        format!("{}", empty),
        format!("{}", collected),
        format!("{:?}", String::from("z").into_chars().count()),
        format!("{}", String::from("ab").into_chars().as_str()),
    ]
}

fn t_string_collect() -> Vec<String> {
    let from_chars: String = ['a', 'Ñ'].into_iter().collect();
    let from_refs: String = ['x', 'y'].iter().collect();
    let from_slices: String = ["he", "llo"].into_iter().collect();
    let from_strings: String = [String::from("A"), String::from("B")].into_iter().collect();
    let from_boxes: String = [String::from("p").into_boxed_str(), String::from("q").into_boxed_str()].into_iter().collect();
    let from_cows: String = [Cow::Borrowed("m"), Cow::Owned(String::from("n"))].into_iter().collect();
    let mut extended = String::from(">");
    extended.extend(['a', 'b']);
    extended.extend(["c", "d"]);
    extended.extend([String::from("e")]);
    extended.extend([Cow::Borrowed("f")]);
    extended.extend(['g'].iter());
    extended.extend([String::from("h").into_boxed_str()]);
    vec![
        format!("{} {} {}", from_chars, from_refs, from_slices),
        format!("{} {} {}", from_strings, from_boxes, from_cows),
        format!("{}", extended),
        format!("{}", String::from_iter(std::iter::empty::<char>())),
        format!("{}", ['火'].into_iter().collect::<String>()),
    ]
}

fn t_str_owned_join() -> Vec<String> {
    let mut target = String::from("old");
    "new".clone_into(&mut target);
    let owned = "hi".to_owned();
    vec![
        format!("{} {}", target, owned),
        format!("{}", ["x", "y"].concat()),
        format!("{}", ["a", "b", "c"].join("-")),
        format!("{}", [String::from("p"), String::from("q")].join("")),
        format!("{}", Vec::<&str>::new().concat()),
        format!("{}", ["only"].join(",")),
        format!("{}", ["", "z"].concat()),
    ]
}

fn t_fromstr_ints() -> Vec<String> {
    vec![
        format!("{:?} {:?}", "0".parse::<i32>(), "-0".parse::<i32>()),
        format!("{:?} {:?}", "-12".parse::<i8>(), "+7".parse::<u8>()),
        format!("{:?} {:?}", "".parse::<i32>().map_err(|e| e.to_string()), "x".parse::<i32>().map_err(|e| e.to_string())),
        format!("{:?} {:?}", "256".parse::<u8>().map_err(|e| e.to_string()), "-129".parse::<i8>().map_err(|e| e.to_string())),
        format!("{:?} {:?}", i32::from_str("42"), u128::from_str("9")),
        format!("{:?} {:?}", "0".parse::<NonZeroU8>().map_err(|e| e.to_string()), "5".parse::<NonZeroU8>()),
        format!("{:?}", " 1".parse::<i32>().map_err(|e| e.to_string())),
    ]
}

fn t_fromstr_floats() -> Vec<String> {
    let nan = "NaN".parse::<f64>().unwrap();
    vec![
        format!("{:?} {:?}", "1.5".parse::<f32>(), "-0.0".parse::<f64>()),
        format!("{} {} {}", "inf".parse::<f64>().unwrap(), "-inf".parse::<f32>().unwrap(), nan.is_nan()),
        format!("{:?} {:?}", "1e2".parse::<f64>(), ".5".parse::<f64>()),
        format!("{}", "".parse::<f64>().unwrap_err()),
        format!("{}", "x".parse::<f32>().unwrap_err()),
        format!("{:?}", "NaN".parse::<f32>().map(|n| n.is_nan())),
        format!("{:?}", "+7".parse::<f64>()),
    ]
}

fn t_fromstr_bool_char() -> Vec<String> {
    vec![
        format!("{:?} {:?}", "true".parse::<bool>(), "false".parse::<bool>()),
        format!("{}", "True".parse::<bool>().unwrap_err()),
        format!("{}", "".parse::<bool>().unwrap_err()),
        format!("{:?} {:?}", "Q".parse::<char>(), "Ñ".parse::<char>()),
        format!("{}", "".parse::<char>().unwrap_err()),
        format!("{}", "ab".parse::<char>().unwrap_err()),
        format!("{:?}", bool::from_str("true")),
        format!("{:?}", char::from_str("🔥")),
    ]
}

fn t_tostring() -> Vec<String> {
    vec![
        format!("{} {}", 12.to_string(), (-3i8).to_string()),
        format!("{} {}", true.to_string(), 'Ñ'.to_string()),
        format!("{} {}", "hi".to_string(), String::from("ab").to_string()),
        format!("{} {}", 1.5f64.to_string(), f32::NAN.to_string()),
        format!("{}", ToString::to_string(&Coord { x: 1, y: 2 })),
        format!("{}", format_args!("{}{}", 'a', 9).to_string()),
        format!("{}", "".to_string()),
        format!("{}", u128::MAX.to_string()),
    ]
}

fn t_str_parse() -> Vec<String> {
    vec![
        format!("{:?}", "10".parse::<u16>()),
        format!("{:?}", "no".parse::<u16>().map_err(|e| e.to_string())),
        format!("{:?}", "false".parse::<bool>()),
        format!("{:?}", "".parse::<String>()),
        format!("{:?}", "2.25".parse::<f32>()),
        format!("{:?}", "z".parse::<char>()),
        format!("{:?}", "-1".parse::<isize>()),
        format!("{:?}", "0".parse::<u8>()),
    ]
}

fn t_string_froms() -> Vec<String> {
    let from_char = String::from('火');
    let from_mut = {
        let mut raw = String::from("mut");
        String::from(raw.as_mut_str())
    };
    let from_ref = String::from(&String::from("ref"));
    let from_box = String::from(String::from("bx").into_boxed_str());
    let from_cow = String::from(Cow::Borrowed("cow"));
    let from_owned_cow = String::from(Cow::<str>::Owned(String::from("own")));
    let tried = String::try_from(b"ok".to_vec());
    let failed = String::try_from(vec![0xff]).is_err();
    let vec = Vec::from(String::from("vb"));
    vec![
        format!("{} {} {}", from_char, from_mut, from_ref),
        format!("{} {} {}", from_box, from_cow, from_owned_cow),
        format!("{:?} {} {:?}", tried, failed, vec),
        format!("{}", String::from("")),
        format!("{:?}", Cow::from(&String::from("c"))),
        format!("{:?}", Cow::from(String::from("d"))),
    ]
}

fn t_str_index_ranges() -> Vec<String> {
    let text = "abcd";
    vec![
        format!("{:?}", text.get(std::range::Range { start: 1, end: 3 })),
        format!("{:?}", text.get((Bound::Included(1), Bound::Excluded(3)))),
        format!("{:?}", text.get((Bound::Unbounded, Bound::Included(1)))),
        format!("{:?}", &text[std::range::RangeFrom { start: 2 }]),
        format!("{:?}", text.get(1..=2)),
        format!("{:?}", "".get(..)),
        format!("{:?}", "Ña".get(0..2)),
        format!("{:?}", "Ña".get(0..1)),
    ]
}

pub fn lines() -> Vec<String> {
    [
        t_str_chars_indices(),
        t_str_get_bounds(),
        t_str_contains_affix(),
        t_str_find_rfind(),
        t_str_split_char(),
        t_str_split_text(),
        t_str_split_slice(),
        t_str_split_pred(),
        t_str_words_lines(),
        t_str_matches(),
        t_str_trim_ascii(),
        t_str_strip_trim_affix(),
        t_str_replace_repeat(),
        t_str_case(),
        t_utf8_chunks(),
        t_string_build(),
        t_string_edit(),
        t_string_drain_retain(),
        t_string_split_extend(),
        t_string_reserve(),
        t_string_utf8(),
        t_string_utf16(),
        t_string_into(),
        t_string_into_chars(),
        t_string_collect(),
        t_str_owned_join(),
        t_fromstr_ints(),
        t_fromstr_floats(),
        t_fromstr_bool_char(),
        t_tostring(),
        t_str_parse(),
        t_string_froms(),
        t_str_index_ranges(),
    ]
    .concat()
}
