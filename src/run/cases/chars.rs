use std::{borrow::Cow, char, collections::BTreeMap, str::{self, Chars, FromStr}};

/// The words and their places, one piece at a time.
struct Pieces<'a> { from: Chars<'a>, whole: &'a str }

impl<'a> Iterator for Pieces<'a> {
    type Item = (usize, &'a str);

    fn next(&mut self) -> Option<Self::Item> {
        let rest = self.from.as_str().trim_start();
        let first = rest.chars().next()?;
        let is_word = first.is_alphanumeric();
        let end = rest.find(|it: char| it.is_whitespace() || it.is_alphanumeric() != is_word).unwrap_or(rest.len());
        let (piece, left) = rest.split_at(end);
        self.from = left.chars();
        Some((self.whole.len() - rest.len(), piece))
    }
}

fn squeezed(text: &str) -> Cow<'_, str> {
    match text.contains("  ") {
        true => text.split("  ").filter(|it| !it.is_empty()).collect::<Vec<_>>().join(" ").into(),
        false => text.into(),
    }
}

fn script(it: char) -> &'static str {
    match it {
        '\u{0}'..='\u{7f}' => "ascii",
        '\u{370}'..='\u{3ff}' => "greek",
        '\u{400}'..='\u{4ff}' => "cyrillic",
        '\u{1f300}'..='\u{1faff}' => "emoji",
        '\u{300}'..='\u{36f}' => "mark",
        _ if it.is_alphabetic() => "letter",
        _ => "other",
    }
}

pub fn lines() -> Vec<String> {
    let mut lines = Vec::new();
    let text = "Ñandú ß λόγος 火 é\u{301} 👩‍🚀 z9_";
    lines.push(format!("{} {} {}", text.len(), text.chars().count(), text.encode_utf16().count()));
    lines.push(text.chars().map(|it| format!("{:x}:{}{}", it as u32, it.len_utf8(), it.len_utf16())).collect::<Vec<_>>().join(" "));
    lines.push(format!("{} | {} | {}", text.to_uppercase(), text.to_lowercase(), text.to_ascii_uppercase()));
    lines.push(format!("{} | {} | {}", text.escape_unicode(), text.escape_debug(), text.escape_default()));
    lines.push(format!("{:?} {:?}", 'ß'.to_uppercase().collect::<String>(), 'İ'.to_lowercase().map(|it| it as u32).collect::<Vec<_>>()));
    lines.push(format!("{} {} {}", 'ñ'.to_uppercase(), '\''.escape_debug(), '\u{1}'.escape_default()));
    lines.push(text.chars().filter(|it| !it.is_whitespace()).map(script).collect::<Vec<_>>().join(","));
    let mut counts = BTreeMap::new();
    for it in text.chars() { *counts.entry(script(it)).or_insert(0) += 1; }
    lines.push(format!("{counts:?}"));
    lines.push(format!("{:?}", Pieces { from: text.chars(), whole: text }.collect::<Vec<_>>()));

    let checks: [(&str, fn(char) -> bool); 8] = [
        ("alphabetic", char::is_alphabetic), ("numeric", char::is_numeric), ("upper", char::is_uppercase), ("lower", char::is_lowercase),
        ("control", char::is_control), ("space", char::is_whitespace), ("alphanumeric", char::is_alphanumeric), ("ascii", |it| it.is_ascii()),
    ];
    for it in ['a', 'Ñ', '٣', '½', '\n', '\u{a0}', '_', '火'] {
        let names: Vec<_> = checks.iter().filter(|(_, is)| is(it)).map(|(name, _)| *name).collect();
        lines.push(format!("{it:?} {names:?}"));
    }
    lines.push(('0'..='~').filter(|it| it.is_ascii_punctuation()).collect());
    lines.push(('\0'..='\u{7f}').filter(|it| it.is_ascii_hexdigit() || it.is_ascii_control() && it.is_ascii_whitespace()).map(|it| it.escape_default().to_string()).collect());
    lines.push(format!("{:?} {:?} {:?} {:?}", 'f'.to_digit(16), 'g'.to_digit(16), 'z'.to_digit(36), char::from_digit(11, 16)));
    lines.push(format!("{:?} {:?} {}", char::from_u32(0x1F600), char::from_u32(0xD800), char::from(65u8)));
    lines.push(format!("{} {:?} {}", 'a'.eq_ignore_ascii_case(&'A'), ('a'..'e').rev().step_by(2).collect::<String>(), ('a'..='z').nth(5).unwrap()));
    lines.push(format!("{} {} {}", ('a' as u8 + 2) as char, 'é' as u8, char::MAX as u32));
    lines.push(format!("{:?} {:?}", char::REPLACEMENT_CHARACTER, u8::try_from('a').ok().zip(u8::try_from('火').ok())));
    let mut buffer = [0; 4];
    lines.push(format!("{:?}", '火'.encode_utf8(&mut buffer).as_bytes()));
    lines.push(format!("{buffer:?}"));
    let mut units = [0; 2];
    lines.push(format!("{:x?}", '👩'.encode_utf16(&mut units)));
    let wide: Vec<u16> = "a👩".encode_utf16().chain([0xD800]).collect();
    lines.push(format!("{:?} {}", char::decode_utf16(wide.iter().copied()).map(|it| it.map_err(|it| it.unpaired_surrogate())).collect::<Vec<_>>(), String::from_utf16_lossy(&wide)));
    lines.push(format!("{:?} {}", String::from_utf16(&wide[..3]), String::from_utf16(&wide).is_err()));

    let line = "  key = some value ; other=2;;last ";
    lines.push(format!("{:?} {:?}", line.split_once('='), line.rsplit_once(" = ")));
    lines.push(format!("{:?}", line.split(';').map(str::trim).collect::<Vec<_>>()));
    lines.push(format!("{:?} {:?}", line.splitn(2, ';').last(), line.rsplitn(2, ';').collect::<Vec<_>>()));
    lines.push(format!("{:?}", line.split_terminator([';', '=']).collect::<Vec<_>>()));
    lines.push(format!("{:?}", line.split_inclusive(';').collect::<Vec<_>>()));
    lines.push(format!("{:?}", line.split(|it: char| !it.is_alphanumeric()).filter(|it| !it.is_empty()).collect::<Vec<_>>()));
    lines.push(format!("{:?} {:?}", line.match_indices("e").collect::<Vec<_>>(), line.rmatch_indices(char::is_numeric).collect::<Vec<_>>()));
    lines.push(format!("{:?} {:?} {:?}", line.find("other"), line.rfind(';'), line.find(['z', 'v'])));
    lines.push(format!("{:?} {:?}", line.matches("e ").count(), line.rmatches([' ', ';']).count()));
    lines.push(format!("{:?} {:?}", "##a#".trim_start_matches('#'), "12ab34".trim_matches(char::is_numeric)));
    lines.push(format!("{:?} {:?}", "ab.rs".strip_suffix(".rs"), "ab.rs".strip_prefix("x")));
    lines.push(format!("{:?} {:?}", "a-b_c".replace(['-', '_'], "+"), "aaa".replacen("a", "b", 2)));
    lines.push(format!("{:?} {:?} {:?}", "ñu".char_indices().collect::<Vec<_>>(), "ñu".is_char_boundary(1), "ñu".get(..1)));
    lines.push(format!("{:?} {:?} {:?}", "ñu".get(2..), "ñu".bytes().rev().collect::<Vec<_>>(), "ab".chars().rev().collect::<String>()));
    lines.push(format!("{:?} {:?}", "one\r\ntwo\n\nend".lines().collect::<Vec<_>>(), "a b\tc".split_ascii_whitespace().rev().collect::<Vec<_>>()));
    lines.push(format!("{:?} {:?}", "Héllo".eq_ignore_ascii_case("hÉLLO"), "Hé".eq_ignore_ascii_case("hé")));
    lines.push(format!("{:?} {:?}", "b".cmp("á"), "abc" < "abd"));
    lines.push(format!("{} {}", squeezed("a  b    c"), matches!(squeezed("a b"), Cow::Borrowed(_))));
    lines.push(format!("{:?} {:?}", str::from_utf8(b"ok"), String::from_utf8_lossy(&[72, 0xf0, 0x9f, 105])));
    let mut own = String::with_capacity(8);
    own.extend(['a', 'b']);
    own.extend(["cd", "ef"]);
    own.insert(1, 'ñ');
    own.insert_str(0, "<>");
    own.replace_range(..1, "[[");
    let gone = own.remove(2);
    let cut: String = own.drain(1..3).collect();
    own.retain(|it| it != 'c');
    lines.push(format!("{own} {gone} {cut} {:?} {}", own.pop(), own.len()));
    let mut half = own.split_off(1);
    half.make_ascii_uppercase();
    half.truncate(2);
    lines.push(format!("{own} {:?}", half.into_bytes()));
    lines.push(format!("{:?}", "3,4,x".split(',').map(i32::from_str).filter_map(Result::ok).sum::<i32>()));
    lines.push(format!("{:?} {:?}", "a,b,c".split(',').rev().collect::<Vec<_>>(), "abc".char_indices().rev().next()));
    let mut chars = "hello".chars();
    chars.next();
    chars.next_back();
    lines.push(format!("{} {:?}", chars.as_str(), "x=1".split_at_checked(1)));
    lines.push(format!("{:?} {:?}", "tic-tac".chars().max(), "tic-tac".chars().position(|it| it == '-')));
    lines.push(format!("{:?} {:?}", b"by\x00te\xff".escape_ascii().to_string(), b"Ab".to_ascii_lowercase()));
    lines.push(format!("{} {:?}", "a\u{200b}b".chars().any(|it| it.is_control()), "\u{7f}\t\"q\"\u{301}"));
    lines
}
