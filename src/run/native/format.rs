//! `format!`, `Display` and `Debug`.

use syn::Expr;

use crate::run::{
    call::Target,
    eval::{Machine, Result},
    ty::{ANY, Float, Whole},
    value::{At, Formatter, Iter, Kind, Spec, Value, shared},
};

type Shown<'a> = Result<'a, Option<String>>;

impl<'a> Machine<'a> {
    /// `format!`, with its text first.
    pub fn format(
        &mut self,
        expressions: impl Iterator<Item = &'a Expr>,
        at: &At<'a>,
    ) -> Result<'a> {
        let (mut given, mut named) = (Vec::new(), Vec::new());
        for expression in expressions {
            match expression {
                Expr::Assign(it) => {
                    let name = match &*it.left {
                        Expr::Path(it) => it.path.get_ident().map(ToString::to_string),
                        _ => None,
                    };
                    named.push((name.unwrap_or_default(), self.eval(&it.right, at)?));
                }
                _ => given.push(self.eval(expression, at)?),
            }
        }
        if given.is_empty() {
            return Ok(Value::Unknown);
        }
        let Value::Text(template) = given.remove(0).read() else {
            return Ok(Value::Unknown);
        };
        // `{START}` can be a constant.
        for name in template.split(['{', '}', ':', '.', '$']) {
            let is_known = named.iter().any(|it| it.0 == name) || at.get(name).is_some();
            if !is_known
                && syn::parse_str::<syn::Ident>(name).is_ok()
                && let Target::Constant(constant) = self.target(&[name.to_owned()], at)
            {
                let value = self.constant(constant)?;
                named.push((name.to_owned(), value));
            }
        }
        let find = |name: &str| match name.parse::<usize>() {
            Ok(index) => given.get(index).cloned(),
            Err(_) => {
                let named = named.iter().find(|it| it.0 == name);
                named.map(|it| it.1.clone()).or_else(|| at.get(name))
            }
        };
        let mut text = String::new();
        let mut next = 0;
        let mut rest = &*template;
        while let Some(index) = rest.find(['{', '}']) {
            text += &rest[..index];
            let mark = &rest[index..];
            if mark.starts_with("{{") || mark.starts_with("}}") {
                text += &mark[..1];
                rest = &mark[2..];
                continue;
            }
            let Some((hole, after)) = mark[1..].split_once('}') else {
                return Ok(Value::Unknown);
            };
            rest = after;
            let (name, how) = hole.split_once(':').unwrap_or((hole, ""));
            let Some(spec) = spec(how, |it| match it {
                "*" => {
                    next += 1;
                    given.get(next - 1)?.count()
                }
                name => find(name)?.count(),
            }) else {
                return Ok(Value::Unknown);
            };
            let value = match name.trim() {
                "" => {
                    next += 1;
                    given.get(next - 1).cloned()
                }
                name => find(name),
            };
            let shown = match value {
                Some(value) => self.shown(&value, &spec)?,
                None => None,
            };
            let Some(shown) = shown else {
                return Ok(Value::Unknown);
            };
            text += &shown;
        }
        text += rest;
        Ok(Value::text(text))
    }

    pub fn shown(&mut self, value: &Value<'a>, spec: &Spec) -> Shown<'a> {
        if spec.how.ends_with('?') {
            return self.debugged(value, spec);
        }
        let value = value.open();
        if value.ty().is_some() {
            match super::io::told(&value) {
                Some(Ok(text)) => return Ok(Some(pad(text, spec, false))),
                Some(Err(inside)) => return self.shown(&inside, spec),
                None => {}
            }
            if let Some(text) = fault_text(&value) {
                return Ok(Some(pad(text, spec, false)));
            }
            return self.written_by(&value, trait_of(&spec.how), spec);
        }
        Ok(match &value {
            Value::Text(text) => Some(pad(cut(text, spec), spec, false)),
            Value::Char(char) => Some(pad(char.to_string(), spec, false)),
            Value::Pointer(at, _) => Some(pad(format!("{at:#x}"), spec, false)),
            Value::Bool(value) => Some(pad(value.to_string(), spec, false)),
            Value::Integer(value, whole) => Some(integer(*value, *whole, spec)),
            Value::Number(value, float) => Some(number(*value, *float, spec)),
            Value::Length(crate::Length::Px(it)) => {
                Some(format!("{}px", number(*it, Float::F32, spec)))
            }
            Value::Length(crate::Length::Rem(it)) => {
                Some(format!("{}rem", number(*it, Float::F32, spec)))
            }
            Value::Default => Some(String::new()),
            // `to_uppercase` of a letter, and what is escaped.
            Value::Iter(it) => match &*it.borrow() {
                Iter::Items(all) if all.iter().all(|it| matches!(it, Value::Char(_))) => {
                    Some(pad(all.iter().map(super::text_of).collect(), spec, false))
                }
                _ => None,
            },
            _ => None,
        })
    }

    /// `fmt::Display::fmt(&value, f)`, of something that the code doesn't write.
    pub fn told_to(
        &mut self,
        value: &Value<'a>,
        formatter: &super::Shared<Formatter>,
        of: Option<&str>,
    ) -> Result<'a, Value<'a>> {
        let mut spec = formatter.borrow().spec.clone();
        if let Some(of) = of {
            let hows = ["?", "x", "X", "b", "o", "e", "E", "p", ""];
            let how = hows.into_iter().find(|it| trait_of(it) == of);
            if how != Some("?") || !spec.how.ends_with('?') {
                spec.how = how.unwrap_or_default().to_owned();
            }
        }
        let text = self.shown(value, &spec)?;
        formatter.borrow_mut().text += &text.unwrap_or(UNKNOWN.to_string());
        Ok(Value::good(Value::Unit))
    }

    /// Through the `fmt` that the code has.
    fn written_by(&mut self, value: &Value<'a>, of: &str, spec: &Spec) -> Shown<'a> {
        let Some(ty) = value.ty() else {
            return Ok(None);
        };
        let functions = self.index.functions(&ty.name, "fmt");
        let mut functions = functions.into_iter();
        let Some(function) = functions.find(|it| it.of.as_deref() == Some(of)) else {
            return Ok(None);
        };
        let function = function.clone();
        let formatter = shared(Formatter {
            text: String::new(),
            spec: spec.clone(),
        });
        let given = vec![value.clone(), Value::Formatter(formatter.clone())];
        self.function(&function, given, &ANY)?;
        let text = formatter.borrow().text.clone();
        // Something in it was not known, and it was left there.
        Ok((!text.contains(UNKNOWN)).then_some(text))
    }

    /// What `{:?}` writes, for what derives it.
    fn debugged(&mut self, value: &Value<'a>, spec: &Spec) -> Shown<'a> {
        let value = match value.read() {
            it @ Value::Variant(_) => it.open(),
            it => it,
        };
        let all = |machine: &mut Self, values: &[Value<'a>]| -> Result<'a, Option<Vec<String>>> {
            let mut texts = Vec::new();
            for value in values {
                match machine.debugged(value, spec)? {
                    Some(text) => texts.push(text),
                    None => return Ok(None),
                }
            }
            Ok(Some(texts))
        };
        let around = |start: &str, texts: Vec<String>, end: &str| {
            Some(joined(start, texts, end, spec.alternate))
        };
        if let Some((start, inside, end)) = super::io::debugged(&value) {
            let inside = match inside {
                Some(inside) => self.debugged(&inside, spec)?,
                None => Some(String::new()),
            };
            return Ok(inside.map(|it| start + &it + end));
        }
        if value.ty().is_some()
            && let Some(text) = self.written_by(&value, "Debug", spec)?
        {
            return Ok(Some(text));
        }
        Ok(match &value {
            Value::Unit => Some("()".into()),
            Value::Text(text) if text.ty.ends_with("Arguments") => Some(text.to_string()),
            Value::Text(text) => Some(pad(format!("{:?}", &**text), spec, false)),
            Value::Char(char) => Some(pad(format!("{char:?}"), spec, false)),
            Value::Number(value, float) if spec.places.is_none() => {
                let text = match float {
                    Float::F32 => format!("{:?}", *value as f32),
                    _ => format!("{value:?}"),
                };
                Some(signed(text, spec))
            }
            Value::Duration(it) => Some(match spec.places {
                Some(places) => format!("{it:.places$?}"),
                None => format!("{it:?}"),
            }),
            Value::Option(None) => Some("None".into()),
            Value::Option(Some(it)) => {
                all(self, &[(**it).clone()])?.and_then(|it| around("Some(", it, ")"))
            }
            Value::Good(it) => all(self, &[(**it).clone()])?.and_then(|it| around("Ok(", it, ")")),
            Value::Error(it) => {
                all(self, &[(**it).clone()])?.and_then(|it| around("Err(", it, ")"))
            }
            Value::List(list) => {
                let (start, end) = match list.kind {
                    Kind::Set | Kind::Sorted => ("{", "}"),
                    _ => ("[", "]"),
                };
                all(self, &list.all())?.and_then(|it| around(start, it, end))
            }
            Value::Map(map) => {
                let entries = map.borrow().entries.clone();
                let mut texts = Vec::new();
                for (key, value) in entries {
                    match all(self, &[key, value])? {
                        Some(both) => texts.push(both.join(": ")),
                        None => return Ok(None),
                    }
                }
                around("{", texts, "}")
            }
            Value::Tuple(values) => {
                let mut texts = all(self, values)?;
                if let Some([one]) = texts.as_deref_mut()
                    && !spec.alternate
                {
                    one.push(',');
                }
                texts.and_then(|it| around("(", it, ")"))
            }
            Value::Range(range) => {
                let mut ends = Vec::new();
                for end in [&range.start, &range.end] {
                    ends.push(match end {
                        Some(end) => self.debugged(end, spec)?.unwrap_or_default(),
                        None => String::new(),
                    });
                }
                Some(ends.join(if range.is_closed { "..=" } else { ".." }))
            }
            Value::Counted(it) => return self.debugged(it, spec),
            Value::Weak(_) => Some("(Weak)".into()),
            Value::Cell(cell) => {
                let inside = cell.value.borrow().clone();
                let is_taken = cell.lock.writer.get().is_some();
                let is_poisoned = cell.lock.is_poisoned.get();
                match (cell.ty, self.debugged(&inside, spec)?) {
                    ("RefCell", _) if is_taken => Some("RefCell { value: <borrowed> }".into()),
                    (ty @ ("Mutex" | "RwLock"), _) if is_taken => Some(format!(
                        "{ty} {{ data: <locked>, poisoned: {is_poisoned}, .. }}"
                    )),
                    (_, None) => None,
                    (ty, Some(text)) if ty.starts_with("Atomic") => Some(text),
                    ("OnceCell" | "OnceLock", Some(text)) => {
                        let text = match inside {
                            Value::Option(Some(it)) => self.debugged(&it, spec)?,
                            _ => (!text.is_empty()).then(|| "<uninit>".into()),
                        };
                        text.and_then(|it| around(&format!("{}(", cell.ty), vec![it], ")"))
                    }
                    (ty, _) if ty.starts_with("Lazy") && cell.make.borrow().is_some() => {
                        Some(format!("{ty}(<uninit>)"))
                    }
                    (ty, Some(text)) if ty.starts_with("Lazy") => {
                        around(&format!("{ty}("), vec![text], ")")
                    }
                    (ty @ ("Mutex" | "RwLock"), Some(text)) => Some(format!(
                        "{ty} {{ data: {text}, poisoned: {is_poisoned}, .. }}"
                    )),
                    (ty, Some(text)) => {
                        around(&format!("{ty} {{ "), vec![format!("value: {text}")], " }")
                    }
                }
            }
            Value::Struct(it) => {
                let is_tuple = is_tuple(&it.fields.borrow());
                let fields = it.fields.borrow().clone();
                let name = it.ty.name.last().cloned().unwrap_or_default();
                return self.debugged_fields(&name, &fields, is_tuple, spec);
            }
            Value::Variant(it) => {
                if let Some(kind) = fault_debug(&value) {
                    return Ok(Some(kind));
                }
                return self.debugged_fields(&it.name, &it.fields, is_tuple(&it.fields), spec);
            }
            _ => {
                let how = Spec {
                    how: spec.how.trim_end_matches('?').into(),
                    ..spec.clone()
                };
                return self.shown(&value, &how);
            }
        })
    }

    fn debugged_fields(
        &mut self,
        name: &str,
        fields: &[(String, Value<'a>)],
        is_tuple: bool,
        spec: &Spec,
    ) -> Shown<'a> {
        if fields.is_empty() {
            return Ok(Some(pad(name.to_owned(), spec, false)));
        }
        let mut texts = Vec::new();
        for (field, value) in fields {
            let Some(text) = self.debugged(value, spec)? else {
                return Ok(None);
            };
            texts.push(if is_tuple {
                text
            } else {
                format!("{field}: {text}")
            });
        }
        Ok(Some(match is_tuple {
            true => joined(&format!("{name}("), texts, ")", spec.alternate),
            false => joined(&format!("{name} {{ "), texts, " }", spec.alternate),
        }))
    }

    /// What a `Formatter` can do, for who writes its own `fmt`.
    pub fn formatter_method(
        &mut self,
        formatter: &super::Shared<Formatter>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let spec = formatter.borrow().spec.clone();
        let done = || Some(Value::good(Value::Unit));
        let size = |it: Option<usize>| Some(Value::option(it.map(Value::size)));
        Ok(match (name, given) {
            ("write_str" | "write_char" | "write_fmt" | "push_str" | "push", [text]) => {
                let text = match self.shown(text, &Spec::default())? {
                    Some(text) => text,
                    None => UNKNOWN.to_string(),
                };
                formatter.borrow_mut().text += &text;
                done()
            }
            ("pad", [Value::Text(text)]) => {
                let text = pad(cut(text, &spec), &spec, false);
                formatter.borrow_mut().text += &text;
                done()
            }
            ("pad_integral", [is_positive, Value::Text(prefix), Value::Text(digits)]) => {
                let sign = match is_positive.truth() {
                    Some(false) => "-",
                    _ if spec.plus => "+",
                    _ => "",
                };
                let prefix = if spec.alternate { prefix } else { "" };
                let text = match spec.zeros {
                    true => zeroed(sign, prefix, digits, &spec),
                    false => pad(format!("{sign}{prefix}{digits}"), &spec, true),
                };
                formatter.borrow_mut().text += &text;
                done()
            }
            ("alternate", []) => Some(Value::Bool(spec.alternate)),
            ("sign_plus", []) => Some(Value::Bool(spec.plus)),
            ("sign_minus", []) => Some(Value::Bool(spec.minus)),
            ("sign_aware_zero_pad", []) => Some(Value::Bool(spec.zeros)),
            ("align", []) => Some(Value::option(spec.align.map(|it| {
                let name = match it {
                    '<' => "Left",
                    '^' => "Center",
                    _ => "Right",
                };
                super::made("Alignment", name, Vec::new())
            }))),
            ("width", []) => size(spec.width),
            ("precision", []) => size(spec.places),
            ("fill", []) => Some(Value::Char(spec.fill.unwrap_or(' '))),
            ("debug_struct" | "debug_tuple" | "debug_list" | "debug_set" | "debug_map", _) => {
                let start = match given.first() {
                    Some(Value::Text(name)) => name.to_string(),
                    _ => String::new(),
                };
                let fields = vec![
                    ("to".to_owned(), Value::Formatter(formatter.clone())),
                    ("name".to_owned(), Value::text(start)),
                    ("texts".to_owned(), Value::list([])),
                ];
                Some(Value::structure(super::Ty::new(name, Vec::new()), fields))
            }
            _ => None,
        })
    }

    /// `f.debug_struct("Name").field("a", &1).finish()`.
    pub fn builder_method(
        &mut self,
        builder: &super::Rc<super::Struct<'a>>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let this = || Some(Value::Struct(builder.clone()));
        let (Some(Value::Formatter(to)), Some(Value::List(texts)), Some(Value::Text(start))) =
            (builder.get("to"), builder.get("texts"), builder.get("name"))
        else {
            return Ok(None);
        };
        let spec = Spec {
            how: "?".into(),
            ..to.borrow().spec.clone()
        };
        // Who writes it, for the ones that end with `_with`.
        let (name, by_hand) = match name.strip_suffix("_with") {
            Some(name) => (name, true),
            None => (name, false),
        };
        let add = |machine: &mut Self, value: &Value<'a>, before: &str| -> Result<'a, ()> {
            let text = if by_hand {
                let to = shared(Formatter {
                    text: String::new(),
                    spec: spec.clone(),
                });
                machine.call(value, vec![Value::Formatter(to.clone())], &ANY)?;
                to.take().text
            } else {
                let text = machine.debugged(value, &spec)?;
                text.unwrap_or(UNKNOWN.to_string())
            };
            texts.change(|texts| texts.push(Value::text(format!("{before}{text}"))));
            Ok(())
        };
        match (name, given) {
            ("field", [Value::Text(name), value]) => add(self, value, &format!("{name}: "))?,
            // It goes with the key that was said before.
            ("value", [value]) => {
                let key = texts.change(Vec::pop).as_ref().map(super::text_of);
                add(self, value, &format!("{}: ", key.unwrap_or_default()))?;
            }
            ("field" | "entry" | "key", [value]) => add(self, value, "")?,
            ("entry", [key, value]) => {
                let key = self.debugged(key, &spec)?.unwrap_or(UNKNOWN.to_string());
                add(self, value, &format!("{key}: "))?;
            }
            ("entries", [values]) => {
                for value in self.values(values)?.unwrap_or_default() {
                    match &value {
                        Value::Tuple(it) if builder.ty.is("debug_map") => {
                            let key = self.debugged(&it[0], &spec)?;
                            let key = key.unwrap_or(UNKNOWN.to_string());
                            add(self, &it[1], &format!("{key}: "))?;
                        }
                        _ => add(self, &value, "")?,
                    }
                }
            }
            ("finish" | "finish_non_exhaustive", []) => {
                let texts = texts.all().into_iter().filter_map(|it| match it {
                    Value::Text(text) => Some(text.to_string()),
                    _ => None,
                });
                let mut texts: Vec<_> = texts.collect();
                if name != "finish" {
                    texts.push("..".into());
                }
                // Without a name it is a tuple, which says that it is one.
                if let (Some("debug_tuple"), true, [one], false) = (
                    builder.ty.foreign(),
                    start.is_empty(),
                    &mut texts[..],
                    spec.alternate,
                ) {
                    one.push(',');
                }
                let ends = match builder.ty.foreign() {
                    _ if texts.is_empty() && !start.is_empty() => (start.to_string(), ""),
                    Some("debug_struct") => (format!("{start} {{ "), " }"),
                    Some("debug_tuple") => (format!("{start}("), ")"),
                    Some("debug_list") => ("[".into(), "]"),
                    _ => ("{".into(), "}"),
                };
                let text = joined(&ends.0, texts, ends.1, spec.alternate);
                to.borrow_mut().text += &text;
                return Ok(Some(Value::good(Value::Unit)));
            }
            _ => return Ok(None),
        }
        Ok(this())
    }
}

/// What is left in a text that can't be known. It is not a letter of any.
const UNKNOWN: char = '\u{fdd0}';

fn is_tuple(fields: &[(String, Value)]) -> bool {
    fields.first().is_some_and(|it| it.0 == "0")
}

fn joined(start: &str, texts: Vec<String>, end: &str, is_pretty: bool) -> String {
    if !is_pretty || texts.is_empty() {
        return format!("{start}{}{end}", texts.join(", "));
    }
    let mut text = format!("{}\n", start.trim_end());
    for it in texts {
        for line in it.lines() {
            text += &format!("    {line}\n");
        }
        // The comma goes before the end of the line.
        if it != ".." {
            text.insert(text.len() - 1, ',');
        }
    }
    text + end.trim_start()
}

fn cut(text: &str, spec: &Spec) -> String {
    match spec.places {
        Some(places) => text.chars().take(places).collect(),
        None => text.to_owned(),
    }
}

fn pad(text: String, spec: &Spec, is_number: bool) -> String {
    let missing = spec.width.unwrap_or(0).saturating_sub(text.chars().count());
    if missing == 0 {
        return text;
    }
    let fill = |count: usize| spec.fill.unwrap_or(' ').to_string().repeat(count);
    match spec.align.unwrap_or(if is_number { '>' } else { '<' }) {
        '<' => text + &fill(missing),
        '^' => fill(missing / 2) + &text + &fill(missing - missing / 2),
        _ => fill(missing) + &text,
    }
}

/// A number with the sign and the zeros that were asked for.
fn signed(text: String, spec: &Spec) -> String {
    let (sign, digits) = match text.strip_prefix('-') {
        Some(digits) => ("-", digits),
        None if spec.plus => ("+", &text[..]),
        None => ("", &text[..]),
    };
    if !spec.zeros {
        return pad(format!("{sign}{digits}"), spec, true);
    }
    let prefix = ["0x", "0b", "0o"]
        .into_iter()
        .find(|it| digits.starts_with(it));
    let prefix = prefix.filter(|_| spec.alternate).unwrap_or("");
    zeroed(sign, prefix, &digits[prefix.len()..], spec)
}

/// The zeros go after what is before the digits.
fn zeroed(sign: &str, prefix: &str, digits: &str, spec: &Spec) -> String {
    let width = spec
        .width
        .unwrap_or(0)
        .saturating_sub(sign.len() + prefix.len());
    format!("{sign}{prefix}{digits:0>width$}")
}

fn integer(value: i128, whole: Whole, spec: &Spec) -> String {
    // The negative ones are written with the bits of their type.
    let bits = match whole.bits() {
        128 => value as u128,
        bits => value as u128 & ((1 << bits) - 1),
    };
    let text = match (&spec.how[..], spec.alternate) {
        ("x", false) => format!("{bits:x}"),
        ("x", true) => format!("{bits:#x}"),
        ("X", false) => format!("{bits:X}"),
        ("X", true) => format!("{bits:#X}"),
        ("b", false) => format!("{bits:b}"),
        ("b", true) => format!("{bits:#b}"),
        ("o", false) => format!("{bits:o}"),
        ("o", true) => format!("{bits:#o}"),
        ("e", _) => format!("{value:e}"),
        ("E", _) => format!("{value:E}"),
        _ => whole.write(value),
    };
    signed(text, spec)
}

fn number(value: f64, float: Float, spec: &Spec) -> String {
    let small = value as f32;
    let text = match (&spec.how[..], spec.places, float) {
        ("e", Some(places), _) => format!("{value:.places$e}"),
        ("e", None, Float::F32) => format!("{small:e}"),
        ("e", None, _) => format!("{value:e}"),
        ("E", Some(places), _) => format!("{value:.places$E}"),
        ("E", None, _) => format!("{value:E}"),
        (_, Some(places), _) => format!("{value:.places$}"),
        (_, None, Float::F32) => small.to_string(),
        (_, None, _) => value.to_string(),
    };
    signed(text, spec)
}

/// Reads what goes after the `:`. `count` says how much is what has a name.
fn spec(how: &str, mut count: impl FnMut(&str) -> Option<usize>) -> Option<Spec> {
    let mut spec = Spec::default();
    let mut rest = how.trim_end();
    let is_align = |it: char| matches!(it, '<' | '^' | '>');
    let mut chars = rest.chars();
    match (chars.next(), chars.next()) {
        (Some(fill), Some(align)) if is_align(align) => {
            (spec.fill, spec.align) = (Some(fill), Some(align));
            rest = &rest[fill.len_utf8() + 1..];
        }
        (Some(align), _) if is_align(align) => {
            spec.align = Some(align);
            rest = &rest[1..];
        }
        _ => {}
    }
    let take = |rest: &mut &str, mark: &str| match rest.strip_prefix(mark) {
        Some(after) => {
            *rest = after;
            true
        }
        None => false,
    };
    spec.plus = take(&mut rest, "+");
    spec.minus = take(&mut rest, "-");
    spec.alternate = take(&mut rest, "#");
    spec.zeros = !rest.starts_with("0$") && take(&mut rest, "0");
    let size = |rest: &mut &str, count: &mut dyn FnMut(&str) -> Option<usize>| {
        if let Some((name, after)) = rest.split_once('$')
            && name.chars().all(|it| it.is_alphanumeric() || it == '_')
        {
            *rest = after;
            return count(name).map(Some);
        }
        let end = rest
            .find(|it: char| !it.is_ascii_digit())
            .unwrap_or(rest.len());
        let number = rest[..end].parse().ok();
        *rest = &rest[end..];
        Some(number)
    };
    spec.width = size(&mut rest, &mut count)?;
    if take(&mut rest, ".") {
        spec.places = match take(&mut rest, "*") {
            true => Some(count("*")?),
            false => size(&mut rest, &mut count)?,
        };
    }
    spec.how = rest.to_owned();
    Some(spec)
}

/// An error of the standard library, with what it says.
pub fn fault<'a>(ty: &str, kind: &str, text: &str) -> Value<'a> {
    let fields = vec![("text".to_owned(), Value::text(text))];
    super::made(ty, kind, fields)
}

fn fault_text(value: &Value) -> Option<String> {
    match value {
        Value::Variant(it) if it.ty.foreign().is_some() => match &it.fields[..] {
            [(name, Value::Text(text)), ..] if name == "text" => Some(text.to_string()),
            _ => None,
        },
        _ => None,
    }
}

fn fault_debug(value: &Value) -> Option<String> {
    fault_text(value)?;
    let Value::Variant(it) = value else {
        return None;
    };
    let ty = it.ty.foreign()?;
    let part = |name: &str| {
        it.fields
            .iter()
            .find(|it| it.0 == name)
            .map(|it| it.1.clone())
    };
    if let (Some(at), Some(Value::Option(short))) = (part("valid_up_to"), part("error_len")) {
        let short = short.map(|it| it.whole().unwrap_or_default());
        let at = at.whole()?;
        let error = format!("Utf8Error {{ valid_up_to: {at}, error_len: {short:?} }}");
        let Some(Value::List(bytes)) = part("bytes") else {
            return Some(error);
        };
        let bytes = super::bytes(&bytes.all())?;
        return Some(format!("{ty} {{ bytes: {bytes:?}, error: {error} }}"));
    }
    if let Some(Value::Text(debug)) = part("debug") {
        return Some(debug.to_string());
    }
    if let Some(code) = part("code") {
        return Some(format!("{ty} {{ code: {} }}", code.whole()?));
    }
    Some(match &it.name[..] {
        "" => format!("{ty}(())"),
        "Address" => fault_text(value)?,
        kind => format!("{ty} {{ kind: {kind} }}"),
    })
}

/// `{:?}`.
pub fn debug() -> Spec {
    Spec {
        how: "?".into(),
        ..Spec::default()
    }
}

/// Which trait writes what is asked as `{:x}`.
fn trait_of(how: &str) -> &'static str {
    match how {
        "x" => "LowerHex",
        "X" => "UpperHex",
        "b" => "Binary",
        "o" => "Octal",
        "e" => "LowerExp",
        "E" => "UpperExp",
        "p" => "Pointer",
        it if it.ends_with('?') => "Debug",
        _ => "Display",
    }
}
