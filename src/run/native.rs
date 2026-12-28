//! What the code doesn't say, because it is in GPUI or in the standard library.
//!
//! Nothing here is of a catalog. A theme, for example, is only something that the code keeps in a
//! global, which is of GPUI.

use std::{cmp::Ordering, rc::Rc};

use syn::Type;

use super::{
    eval::{Exit, Machine, Result, each_length, item, measure},
    index::path_of,
    value::{At, Element, Function, Hsla, Map, Place, Shared, Value, Variant},
};
use crate::{
    Color, Condition, Content, Length, Method, Node, StyleRule, StyleValue, Text,
    read::source::{Name, segments},
};

/// The pixels in a rem, as GPUI has it when nobody changes it.
const REM: f64 = 16.;

type Values<'a> = Vec<Value<'a>>;

impl<'a> Machine<'a> {
    fn note(&mut self, note: impl Into<String>) {
        self.notes.insert(note.into());
    }

    /// A path that is not in the code, when it is not called.
    pub fn native_path(&mut self, path: Vec<String>) -> Value<'a> {
        let last = path[path.len() - 1].as_str();
        let before = path.len().checked_sub(2).map(|index| path[index].as_str());
        let weight = match last {
            "THIN" => 100.,
            "EXTRA_LIGHT" => 200.,
            "LIGHT" => 300.,
            "NORMAL" => 400.,
            "MEDIUM" => 500.,
            "SEMIBOLD" => 600.,
            "BOLD" => 700.,
            "EXTRA_BOLD" => 800.,
            "BLACK" => 900.,
            _ => 0.,
        };
        match (before, last) {
            (Some("FontWeight"), _) if weight > 0. => Value::Number(weight),
            (Some("Pixels"), "ZERO") => Value::Length(Length::Px(0.)),
            (Some("f32" | "f64"), "MAX" | "INFINITY") => Value::Number(f64::MAX),
            (Some("f32"), "EPSILON") => Value::Number(f32::EPSILON.into()),
            (Some("usize"), "MAX") => Value::Integer(i64::MAX),
            (None, "None") => Value::Option(None),
            (None, "Empty") => Value::list([]),
            (Some(ty), _) if is_type(ty) && is_type(last) => variant(ty, last, Vec::new()),
            _ if last.starts_with(char::is_lowercase) || matches!(last, "Some" | "Ok" | "Err") => {
                Value::Native(Rc::new(path))
            }
            _ => Value::Unknown,
        }
    }

    pub fn native_function(&mut self, path: &[String], mut given: Values<'a>) -> Result<'a> {
        // What takes something out of its place needs to know where it is.
        if path
            .last()
            .is_none_or(|last| last != "take" && last != "replace")
        {
            given = given.iter().map(Value::read).collect();
        }
        let last = path[path.len() - 1].as_str();
        let before = path.len().checked_sub(2).map(|index| path[index].as_str());
        let numbers: Option<Vec<f64>> = given.iter().map(Value::number).collect();
        let numbers = numbers.unwrap_or_default();
        let color = |h, s, l, a| Value::Color(Hsla::new(h, s, l, a));
        let gpui = match (last, &numbers[..]) {
            ("px", [it]) => Some(Value::Length(Length::Px(*it))),
            ("rems", [it]) => Some(Value::Length(Length::Rem(*it))),
            ("relative", [it]) => Some(Value::Length(Length::Relative(*it))),
            ("hsla", [h, s, l, a]) => Some(color(*h, *s, *l, *a)),
            ("rgb", [it]) => Some(Value::Color(Hsla::of(Color((*it as u32) << 8 | 0xff)))),
            ("rgba", [it]) => Some(Value::Color(Hsla::of(Color(*it as u32)))),
            ("opaque_grey", [l, a]) => Some(color(0., 0., *l, *a)),
            ("FontWeight", [it]) => Some(Value::Number(*it)),
            _ => None,
        };
        if let Some(value) = gpui {
            return Ok(value);
        }
        Ok(match (before, last) {
            (_, "auto") if given.is_empty() => Value::Length(Length::Auto),
            (_, "black") if given.is_empty() => color(0., 0., 0., 1.),
            (_, "white") if given.is_empty() => color(0., 0., 1., 1.),
            (_, "transparent_black") => color(0., 0., 0., 0.),
            (_, "transparent_white") => color(0., 0., 1., 0.),
            (_, "red") if given.is_empty() => color(0., 1., 0.5, 1.),
            (_, "green") if given.is_empty() => color(0.333, 1., 0.25, 1.),
            (_, "blue") if given.is_empty() => color(0.6666666667, 1., 0.5, 1.),
            (_, "yellow") if given.is_empty() => color(0.1666666667, 1., 0.5, 1.),
            (_, "div" | "anchored") if given.is_empty() => Value::element(),
            (_, "canvas") => {
                self.note("what paints itself is not drawn");
                Value::element()
            }
            (_, "img" | "svg" | "surface") => {
                self.note("the images are not drawn");
                Value::element()
            }
            (_, "deferred") if given.len() == 1 => given.remove(0),
            (_, "uniform_list") if given.len() == 3 => {
                let items = given[1].number().unwrap_or(0.) as i64;
                let range = Value::list((0..items.min(100)).map(Value::Integer));
                let arguments = vec![range, Value::Context, Value::Context];
                let items = self.call(&given[2], arguments)?;
                let list = Element::default();
                let list = Rc::new(std::cell::RefCell::new(list));
                self.put(&list, &items)?;
                Value::Element(list)
            }
            (_, "__slot") => match given.first() {
                Some(Value::Text(name)) => Value::Slot(name.clone()),
                _ => Value::Unknown,
            },
            (_, "panic") => return Err(Exit::Stop("it panics".into())),
            (None, "Some" | "Ok") if given.len() == 1 => Value::some(given.remove(0)),
            (None, "Err") if given.len() == 1 => Value::Error(Rc::new(given.remove(0))),
            (_, "once") if given.len() == 1 => Value::list(given),
            (Some("iter"), "empty") => Value::list([]),
            // The ones that don't end are only followed for a while.
            (_, "successors") if given.len() == 2 => {
                let mut all = Vec::new();
                let mut next = given[0].clone();
                while let Value::Option(Some(value)) = next
                    && all.len() < ENDLESS
                {
                    next = self.call(&given[1], vec![(*value).clone()])?.read();
                    all.push((*value).clone());
                }
                Value::list(all)
            }
            (_, "from_fn") if given.len() == 1 => {
                let mut all = Vec::new();
                while all.len() < ENDLESS
                    && let Value::Option(Some(value)) = self.call(&given[0], Vec::new())?.read()
                {
                    all.push((*value).clone());
                }
                Value::list(all)
            }
            (_, "repeat") if given.len() == 1 => Value::list((0..ENDLESS).map(|_| given[0].copy())),
            (_, "repeat_n") if given.len() == 2 => {
                let times = given[1].number().unwrap_or(0.) as usize;
                Value::list((0..times.min(ENDLESS)).map(|_| given[0].copy()))
            }
            (Some("mem"), "replace") if given.len() == 2 => {
                let old = given[0].read();
                match &given[0] {
                    Value::Place(place) => {
                        place.write(given[1].clone());
                        old
                    }
                    _ => Value::Unknown,
                }
            }
            (Some(ty @ ("HashMap" | "BTreeMap")), "from" | "from_iter") if given.len() == 1 => {
                match self.values(&given[0]) {
                    Some(entries) => Value::map(entries, ty == "BTreeMap"),
                    None => Value::Unknown,
                }
            }
            (Some("mem"), "take") => match given.first() {
                Some(Value::List(values)) => Value::list(values.take()),
                Some(Value::Style(rules)) => Value::Style(Rc::new(rules.take().into())),
                Some(Value::Place(place)) => {
                    let old = place.read();
                    place.write(Value::Default);
                    old
                }
                _ => Value::Unknown,
            },
            (Some("cmp"), "max" | "min") if given.len() == 2 => {
                let other = given.pop().expect("there are two");
                let at = At::new(&NOWHERE, None);
                self.method(given.remove(0), last, vec![other], None, &at)?
            }
            (Some(ty), "default" | "new" | "with_capacity")
                if given.is_empty() || last == "with_capacity" =>
            {
                default_of(ty).unwrap_or(match last {
                    "default" => Value::Default,
                    _ => Value::Unknown,
                })
            }
            (Some(ty), "new" | "new_static" | "from" | "from_iter")
                if given.len() == 1 && is_wrapper(ty) =>
            {
                given.remove(0)
            }
            (Some(_), "from") if given.len() == 1 => given.remove(0),
            (Some(ty), _) if is_type(ty) && is_type(last) => variant(ty, last, given),
            // A method, called as a function.
            (Some(_), _) if !given.is_empty() && last != "new" => {
                let receiver = given.remove(0);
                self.method(receiver, last, given, None, &At::new(&NOWHERE, None))?
            }
            _ => Value::Unknown,
        })
    }

    pub fn method(
        &mut self,
        receiver: Value<'a>,
        name: &str,
        given: Values<'a>,
        generic: Option<&'a Type>,
        at: &At<'a>,
    ) -> Result<'a> {
        if let Value::Place(place) = &receiver
            && let Place::Entry(map, key) = &**place
            && let Some(value) = self.entry_method(place, map, key, name, &given)?
        {
            return Ok(value);
        }
        let receiver = receiver.read();
        if let Some(value) = self.own_method(&receiver, name, &given)? {
            return Ok(value);
        }
        let given: Values = given.iter().map(Value::read).collect();
        if let Some(value) = self.any_method(&receiver, name, &given)? {
            return Ok(value);
        }
        let found = match &receiver {
            Value::Element(element) => return self.element_method(element, name, given),
            Value::Style(rules) => return self.style_method(rules, name, given),
            Value::Struct(_) => return self.struct_method(receiver, name, given),
            Value::Entity(inner) => self.entity_method(inner, name, &given)?,
            Value::Context => self.context_method(name, &given, generic, at)?,
            Value::Option(value) => self.option_method(value.as_deref(), name, &given)?,
            Value::Error(error) => self.error_method(error, name, &given)?,
            Value::Map(map) => self.map_method(map, name, &given)?,
            Value::List(values) => self.list_method(values, name, &given)?,
            Value::Default => match self.option_method(None, name, &given)? {
                Some(value) => Some(value),
                None => self.list_method(&Shared::default(), name, &given)?,
            },
            Value::Bool(value) => match (name, given.first()) {
                ("then", Some(function)) if *value => {
                    Some(Value::some(self.call(function, Vec::new())?))
                }
                ("then_some", Some(it)) if *value => Some(Value::some(it.clone())),
                ("then" | "then_some", _) => Some(Value::Option(None)),
                _ => None,
            },
            Value::Text(text) => match (name, generic) {
                ("parse", generic) => Some(self.parse(text, generic, at)?),
                _ => text_method(text, name, &given),
            },
            Value::Char(char) => char_method(*char, name, &given),
            Value::Color(color) => color_method(*color, name, &given),
            Value::Integer(_) | Value::Number(_) | Value::Length(_) => {
                number_method(&receiver, name, &given)
            }
            _ => None,
        };
        if let Some(value) = found {
            return Ok(value);
        }
        match self.of_traits(&receiver, name) {
            Some(function) => self.function(&function, [vec![receiver], given].concat()),
            None => Ok(Value::Unknown),
        }
    }

    /// A method that the code has for the type of the receiver, even if the type is not in it.
    fn own_method(
        &mut self,
        receiver: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let Some(function) = self.own_function(receiver, name) else {
            return Ok(None);
        };
        let arguments = [std::slice::from_ref(receiver), given].concat();
        Ok(Some(self.function(&function, arguments)?))
    }

    pub fn own_function(&self, receiver: &Value<'a>, name: &str) -> Option<Function<'a>> {
        types(receiver).iter().find_map(|ty| {
            let functions = self.index.functions(ty, name);
            let mut functions = functions.into_iter();
            let function = functions.find(|function| function.sig.receiver().is_some());
            function.cloned()
        })
    }

    /// Without a type, only a number can be told from a mistake.
    fn parse(&mut self, text: &str, ty: Option<&'a Type>, at: &At<'a>) -> Result<'a> {
        let path = ty.and_then(path_of).map(segments);
        let own = path.as_ref().and_then(|path| self.type_at(path, at));
        if let Some(function) = own.and_then(|own| {
            let functions = self.index.functions(&own, "from_str");
            functions.first().map(|it| (*it).clone())
        }) {
            return self.function(&function, vec![Value::text(text)]);
        }
        let error = || Value::Error(Rc::new(Value::Unknown));
        let or_error = |value: Option<Value<'a>>| value.map_or_else(error, Value::some);
        let whole = || text.parse().ok().map(Value::Integer);
        let number = || text.parse().ok().map(Value::Number);
        let name = path.as_ref().and_then(|path| path.last());
        Ok(match name.map(String::as_str) {
            Some("String" | "SharedString") => Value::some(Value::text(text)),
            Some("bool") => or_error(text.parse().ok().map(Value::Bool)),
            Some("char") => or_error(text.parse().ok().map(Value::Char)),
            Some("f32" | "f64") => or_error(number()),
            Some(name) if matches!(default_of(name), Some(Value::Integer(_))) => {
                let is_there = |it: &i64| match name {
                    "u8" => u8::try_from(*it).is_ok(),
                    "u16" => u16::try_from(*it).is_ok(),
                    "u32" => u32::try_from(*it).is_ok(),
                    "i8" => i8::try_from(*it).is_ok(),
                    "i16" => i16::try_from(*it).is_ok(),
                    "i32" => i32::try_from(*it).is_ok(),
                    name => !name.starts_with('u') || *it >= 0,
                };
                or_error(text.parse().ok().filter(is_there).map(Value::Integer))
            }
            Some(_) => Value::Unknown,
            None => whole().or_else(number).map_or(Value::Unknown, Value::some),
        })
    }

    /// `map.entry(key)`, which is a place with nothing in it, or with what there is.
    fn entry_method(
        &mut self,
        place: &Rc<Place<'a>>,
        map: &Shared<Map<'a>>,
        key: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let old = map.borrow().get(key).cloned();
        let there = || Value::Place(place.clone());
        let new = match (name, given) {
            ("or_insert" | "or_insert_with" | "or_default", _) if old.is_some() => None,
            ("or_insert", [value]) => Some(value.read()),
            ("or_insert_with", [function]) => Some(self.call(function, Vec::new())?),
            ("or_default", []) => Some(Value::Default),
            ("and_modify", [function]) => {
                if let Some(old) = old {
                    self.call(
                        function,
                        vec![old.at(|| Place::Entry(map.clone(), key.clone()))],
                    )?;
                }
                return Ok(Some(there()));
            }
            _ => return Ok(None),
        };
        if let Some(new) = new {
            place.write(new);
        }
        let value = place.read();
        Ok(Some(if value.is_shared() { value } else { there() }))
    }

    fn map_method(
        &mut self,
        map: &Shared<Map<'a>>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let entry = |key: &Value<'a>| Place::Entry(map.clone(), key.clone());
        let entries = || map.borrow().entries.clone();
        let there = |(key, value): (Value<'a>, Value<'a>)| {
            let value = value.at(|| entry(&key));
            (key, value)
        };
        let pairs = |entries: Vec<(Value<'a>, Value<'a>)>| {
            let entries = entries.into_iter();
            Value::list(entries.map(|(key, value)| Value::Tuple(Rc::new(vec![key, value]))))
        };
        Ok(Some(match (name, given) {
            ("get", [key]) => Value::option(map.borrow().get(key).cloned()),
            ("get_mut", [key]) => {
                let found = map.borrow().get(key).cloned();
                Value::option(found.map(|value| value.at(|| entry(key))))
            }
            ("contains_key", [key]) => Value::Bool(map.borrow().get(key).is_some()),
            ("insert", [key, value]) => {
                Value::option(map.borrow_mut().insert(key.clone(), value.clone()))
            }
            ("remove", [key]) => Value::option(map.borrow_mut().remove(key)),
            ("entry", [key]) => Value::Place(Rc::new(entry(key))),
            ("clear", []) => {
                map.borrow_mut().entries.clear();
                Value::Unit
            }
            ("extend", [more]) => {
                for value in self.values(more).unwrap_or_default() {
                    if let Value::Tuple(value) = value
                        && let [key, value] = &value[..]
                    {
                        map.borrow_mut().insert(key.clone(), value.clone());
                    }
                }
                Value::Unit
            }
            ("len", []) => Value::Integer(entries().len() as i64),
            ("is_empty", []) => Value::Bool(entries().is_empty()),
            ("keys" | "into_keys", []) => Value::list(entries().into_iter().map(|it| it.0)),
            ("values" | "into_values", []) => Value::list(entries().into_iter().map(|it| it.1)),
            ("values_mut", []) => Value::list(entries().into_iter().map(|it| there(it).1)),
            ("iter_mut", []) => pairs(entries().into_iter().map(there).collect()),
            ("iter" | "into_iter", []) => pairs(entries()),
            ("drain", []) => pairs(std::mem::take(&mut map.borrow_mut().entries)),
            _ => return Ok(None),
        }))
    }

    fn error_method(
        &mut self,
        error: &Rc<Value<'a>>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let error = || (**error).clone();
        Ok(Some(match (name, given) {
            ("map" | "and_then" | "inspect", _) => Value::Error(Rc::new(error())),
            ("map_err", [function]) => {
                let error = self.call(function, vec![error()])?;
                Value::Error(Rc::new(error))
            }
            ("unwrap_or_else" | "or_else", [function]) => self.call(function, vec![error()])?,
            ("map_or_else", [function, _]) => self.call(function, vec![error()])?,
            ("err", []) => Value::some(error()),
            ("unwrap_err" | "expect_err", _) => error(),
            ("ok" | "log_err", []) => Value::Option(None),
            _ => return self.option_method(None, name, given),
        }))
    }

    /// A method that a trait of the code gives to the receiver.
    fn of_traits(&self, receiver: &Value<'a>, name: &str) -> Option<Function<'a>> {
        let has = |of: &str| match receiver {
            Value::Element(_) => !matches!(of, "Render" | "RenderOnce" | "Global"),
            Value::Style(_) => of == "Styled",
            Value::Struct(_) => matches!(of, "IntoElement" | "FluentBuilder"),
            _ => false,
        };
        let function = self.index.of_traits(name, &types(receiver), has);
        function.filter(|it| it.sig.receiver().is_some()).cloned()
    }

    /// The methods that everything has, and the ones that only matter to the compiler.
    fn any_method(
        &mut self,
        receiver: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let this = || Some(receiver.clone());
        let builder = matches!(
            receiver,
            Value::Element(_) | Value::Style(_) | Value::Struct(_) | Value::Slot(_)
        );
        Ok(match (name, given) {
            ("clone" | "to_owned" | "cloned", []) => Some(receiver.copy()),
            (
                "into" | "as_ref" | "as_mut" | "as_deref" | "as_deref_mut" | "borrow"
                | "borrow_mut" | "deref" | "deref_mut" | "into_element" | "into_any_element"
                | "into_any" | "copied" | "by_ref" | "into_inner" | "as_slice" | "as_mut_slice"
                | "peekable" | "fuse" | "into_boxed_slice",
                [],
            ) => this(),
            ("cmp" | "partial_cmp" | "total_cmp", [other]) => {
                let order = receiver.compare(other).map(ordering);
                match (name, order) {
                    (_, None) => Some(Value::Unknown),
                    ("partial_cmp", Some(order)) => Some(Value::some(order)),
                    (_, order) => order,
                }
            }
            ("reverse", []) if order_of(receiver).is_some() => {
                order_of(receiver).map(|order| ordering(order.reverse()))
            }
            ("then", [other]) if order_of(receiver).is_some() => match order_of(receiver) {
                Some(Ordering::Equal) => Some(other.clone()),
                _ => this(),
            },
            ("then_with", [other]) => match order_of(receiver) {
                Some(Ordering::Equal) => Some(self.call(other, Vec::new())?),
                Some(_) => this(),
                None => None,
            },
            ("eq", [other]) => Some(receiver.equals(other).map_or(Value::Unknown, Value::Bool)),
            ("downcast_ref" | "downcast_mut" | "downcast", []) => Some(match receiver {
                Value::Text(_) => Value::some(receiver.clone()),
                _ => Value::Option(None),
            }),
            // It is the name of everything that can be built, and also of a list.
            ("map", [function]) if builder => Some(self.call(function, vec![receiver.clone()])?),
            ("when", [holds, function]) => match holds.truth() {
                Some(true) => Some(self.call(function, vec![receiver.clone()])?),
                _ => this(),
            },
            ("when_else", [holds, function, other]) => {
                let is_true = holds.truth() == Some(true);
                let function = if is_true { function } else { other };
                Some(self.call(function, vec![receiver.clone()])?)
            }
            ("when_some", [value, function]) => match value {
                Value::Option(Some(value)) => {
                    Some(self.call(function, vec![receiver.clone(), (**value).clone()])?)
                }
                _ => this(),
            },
            ("when_none", [value, function]) => match value {
                Value::Option(None) | Value::Default => {
                    Some(self.call(function, vec![receiver.clone()])?)
                }
                _ => this(),
            },
            _ => None,
        })
    }

    fn struct_method(&mut self, receiver: Value<'a>, name: &str, given: Values<'a>) -> Result<'a> {
        let ty = receiver.ty().expect("it is a struct").clone();
        let has = |method: &str| !self.index.functions(&ty, method).is_empty();
        let (is_parent, is_interactive) = (has("extend"), has("interactivity"));
        let is_styled = has("style");
        if is_parent && let ("child" | "children", [value]) = (name, &given[..]) {
            let values = match name {
                "child" => vec![value.clone()],
                _ => self.values(value).unwrap_or_default(),
            };
            self.own_method(&receiver, "extend", &[Value::list(values)])?;
            return Ok(receiver);
        }
        if let Some(function) = self.of_traits(&receiver, name) {
            return self.function(&function, [vec![receiver], given].concat());
        }
        if is_interaction(name) {
            if is_interactive
                && let Some(Value::Element(element)) =
                    self.own_method(&receiver, "interactivity", &[])?
            {
                self.element_method(&element, name, given)?;
            }
            return Ok(receiver);
        }
        if is_styled {
            if let Some(Value::Style(rules)) = self.own_method(&receiver, "style", &[])? {
                self.style_method(&rules, name, given)?;
            }
            return Ok(receiver);
        }
        Ok(Value::Unknown)
    }

    fn element_method(
        &mut self,
        element: &Shared<Element>,
        name: &str,
        given: Values<'a>,
    ) -> Result<'a> {
        let this = Value::Element(element.clone());
        let rules = element.borrow().style.clone();
        match (name, &given[..]) {
            ("child", [value]) => {
                let contents = self.contents(value)?;
                element.borrow_mut().children.extend(contents);
                return Ok(this);
            }
            ("children", [value]) => {
                self.put(element, value)?;
                return Ok(this);
            }
            ("extend", [value]) => {
                self.put(element, value)?;
                return Ok(Value::Unit);
            }
            ("style", []) => return Ok(Value::Style(rules)),
            ("interactivity", []) => return Ok(this),
            ("image_style", []) => return Ok(Value::style()),
            _ => {}
        }
        if let Some(function) = self.of_traits(&this, name) {
            return self.function(&function, [vec![this], given].concat());
        }
        let condition = match name {
            "hover" => Some(Condition::Hover),
            "active" => Some(Condition::Active),
            "focus_visible" => Some(Condition::FocusVisible),
            _ => None,
        };
        if let (Some(condition), Some(function)) = (condition, given.first()) {
            let style = self.call(function, vec![Value::style()])?;
            if let Value::Style(style) = style {
                let inside = style.borrow().clone();
                let inside = inside.into_iter().map(|mut rule| {
                    rule.conditions.insert(0, condition.clone());
                    rule
                });
                rules.borrow_mut().extend(inside);
            }
            return Ok(this);
        }
        // What doesn't fit is out of sight until someone scrolls.
        let clip = match name {
            "overflow_scroll" => Some("overflow_hidden"),
            "overflow_x_scroll" => Some("overflow_x_hidden"),
            "overflow_y_scroll" => Some("overflow_y_hidden"),
            _ => None,
        };
        if let Some(clip) = clip {
            self.style_method(&rules, clip, Vec::new())?;
        } else if !is_interaction(name) {
            self.style_method(&rules, name, given)?;
        }
        Ok(this)
    }

    fn style_method(
        &mut self,
        rules: &Shared<Vec<StyleRule>>,
        name: &str,
        given: Values<'a>,
    ) -> Result<'a> {
        let this = Value::Style(rules.clone());
        match (name, &given[..]) {
            ("refine", [Value::Style(other)]) => {
                let other = other.borrow().clone();
                rules.borrow_mut().extend(other);
                return Ok(Value::Unit);
            }
            ("refined", [Value::Style(other)]) => {
                let all = [rules.borrow().clone(), other.borrow().clone()].concat();
                return Ok(Value::Style(Rc::new(all.into())));
            }
            ("refine" | "refined", _) => return Ok(this),
            ("style", []) => return Ok(this),
            _ => {}
        }
        if let Some(function) = self.of_traits(&this, name) {
            return self.function(&function, [vec![this], given].concat());
        }
        let method = match &given[..] {
            [] => Method::Plain(name.to_owned()),
            [value] => match style_value(value) {
                Some(value) => Method::With([(name.to_owned(), value)].into()),
                None => {
                    self.note(format!("a value of `{name}` is not known"));
                    return Ok(this);
                }
            },
            _ => return Ok(this),
        };
        let mut rules = rules.borrow_mut();
        match rules.last_mut() {
            Some(rule) if rule.conditions.is_empty() => rule.apply.push(method),
            _ => rules.push(StyleRule {
                conditions: Vec::new(),
                apply: vec![method],
            }),
        }
        Ok(this)
    }

    fn entity_method(
        &mut self,
        inner: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        Ok(match (name, given) {
            ("read", [_]) => Some(inner.clone()),
            ("update" | "read_with", [_, function]) => {
                Some(self.call(function, vec![inner.clone(), Value::Context])?)
            }
            ("update_in", [_, function]) => {
                let arguments = vec![inner.clone(), Value::Context, Value::Context];
                Some(self.call(function, arguments)?)
            }
            ("downgrade", []) => Some(Value::Entity(Rc::new(inner.clone()))),
            ("upgrade", []) => Some(Value::some(Value::Entity(Rc::new(inner.clone())))),
            // The code can say some for any entity of its type.
            _ => self.own_method(inner, name, given)?,
        })
    }

    fn context_method(
        &mut self,
        name: &str,
        given: &[Value<'a>],
        generic: Option<&'a Type>,
        at: &At<'a>,
    ) -> Result<'a, Option<Value<'a>>> {
        let ty = generic.and_then(path_of).map(segments);
        let ty = ty.and_then(|path| self.type_at(&path, at));
        let kept = ty.as_ref().and_then(|ty| self.globals.get(ty)).cloned();
        Ok(Some(match (name, given) {
            ("new", [function]) => {
                let made = self.call(function, vec![Value::Context])?;
                Value::Entity(Rc::new(made))
            }
            ("use_keyed_state" | "use_state", [.., function]) => {
                let made = self.call(function, vec![Value::Context, Value::Context])?;
                Value::Entity(Rc::new(made))
            }
            ("set_global", [value]) => {
                if let Some(ty) = value.ty() {
                    self.globals.insert(ty.clone(), value.clone());
                }
                Value::Unit
            }
            ("try_global", []) => Value::option(kept),
            ("has_global", []) => Value::Bool(kept.is_some()),
            // Nobody kept it, so the program would stop here. Its default value says more.
            ("global" | "global_mut" | "default_global", []) => match (kept, ty) {
                (Some(kept), _) => kept,
                (None, Some(ty)) => {
                    let value = self.default_of(&ty)?;
                    self.globals.insert(ty, value.clone());
                    value
                }
                (None, None) => Value::Unknown,
            },
            // Nothing moves in a picture.
            ("reduce_motion", []) => Value::Bool(true),
            ("rem_size", []) => Value::Length(Length::Px(REM)),
            _ => return Ok(None),
        }))
    }

    fn option_method(
        &mut self,
        value: Option<&Value<'a>>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let nothing = || Value::Option(None);
        let this = || Value::option(value.cloned());
        Ok(Some(match (name, given, value) {
            ("is_some" | "is_ok", [], _) => Value::Bool(value.is_some()),
            ("is_none" | "is_err", [], _) => Value::Bool(value.is_none()),
            ("map", [function], Some(value)) => {
                Value::some(self.call(function, vec![value.clone()])?)
            }
            ("and_then", [function], Some(value)) => self.call(function, vec![value.clone()])?,
            ("filter", [function], Some(value)) => {
                match self.call(function, vec![value.clone()])?.truth() {
                    Some(true) => this(),
                    Some(false) => nothing(),
                    None => Value::Unknown,
                }
            }
            ("map" | "and_then" | "filter" | "flatten" | "zip", _, None) => nothing(),
            ("flatten", [], Some(value)) => value.clone(),
            ("zip", [Value::Option(other)], Some(value)) => match other {
                Some(other) => {
                    let both = vec![value.clone(), (**other).clone()];
                    Value::some(Value::Tuple(Rc::new(both)))
                }
                None => nothing(),
            },
            ("or" | "or_else" | "xor", _, Some(_)) => this(),
            ("or" | "xor", [other], None) => other.clone(),
            ("or_else", [function], None) => self.call(function, Vec::new())?,
            (
                "unwrap" | "expect" | "unwrap_or" | "unwrap_or_else" | "unwrap_or_default",
                _,
                Some(value),
            ) => value.clone(),
            ("unwrap_or", [other], None) => other.clone(),
            ("unwrap_or_else", [function], None) => self.call(function, Vec::new())?,
            ("unwrap_or_default", [], None) => Value::Default,
            ("unwrap" | "expect", _, None) => {
                return Err(Exit::Stop("it needs something that is not there".into()));
            }
            ("map_or", [_, function], Some(value)) => self.call(function, vec![value.clone()])?,
            ("map_or", [other, _], None) => other.clone(),
            ("map_or_else", [_, function], Some(value)) => {
                self.call(function, vec![value.clone()])?
            }
            ("map_or_else", [other, _], None) => self.call(other, Vec::new())?,
            ("is_some_and" | "is_ok_and", [function], Some(value)) => {
                self.call(function, vec![value.clone()])?
            }
            ("is_some_and" | "is_ok_and", _, None) => Value::Bool(false),
            ("is_none_or", [function], Some(value)) => self.call(function, vec![value.clone()])?,
            ("is_none_or", _, None) => Value::Bool(true),
            ("err", [], _) => nothing(),
            ("ok_or", [error], None) => Value::Error(Rc::new(error.clone())),
            ("ok_or_else", [function], None) => {
                Value::Error(Rc::new(self.call(function, Vec::new())?))
            }
            ("ok" | "ok_or" | "ok_or_else" | "map_err" | "log_err" | "inspect", ..) => this(),
            ("get_or_insert_with", _, Some(value)) => value.clone(),
            ("iter" | "into_iter" | "iter_mut", [], _) => Value::list(value.cloned()),
            ("chain", [other], _) => {
                let others = self.values(other).unwrap_or_default();
                Value::list(value.cloned().into_iter().chain(others))
            }
            _ => return Ok(None),
        }))
    }

    /// Whatever can be gone through.
    pub fn values(&self, value: &Value<'a>) -> Option<Values<'a>> {
        match value {
            Value::List(values) => Some(values.borrow().clone()),
            Value::Place(place) => self.values(&place.read()),
            Value::Option(value) => Some(value.iter().map(|it| (**it).clone()).collect()),
            Value::Map(map) => {
                let map = map.borrow();
                let entries = map.entries.iter();
                let pair = |(key, value): &(Value<'a>, Value<'a>)| {
                    Value::Tuple(Rc::new(vec![key.clone(), value.clone()]))
                };
                Some(entries.map(pair).collect())
            }
            Value::Default | Value::Error(_) => Some(Vec::new()),
            _ => None,
        }
    }

    fn list_method(
        &mut self,
        list: &Shared<Values<'a>>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let values = list.borrow().clone();
        let count = given.first().and_then(Value::number);
        let count = count.map(|it| it.max(0.) as usize);
        let integer = |it: usize| Value::Integer(it as i64);
        let pair = |a, b| Value::Tuple(Rc::new(vec![a, b]));
        Ok(Some(match (name, given) {
            ("iter_mut", []) => Value::list((0..values.len()).map(|index| item(list, index))),
            ("iter" | "into_iter" | "collect" | "to_vec", []) => Value::list(values),
            ("drain", [_]) => {
                list.borrow_mut().clear();
                Value::list(values)
            }
            ("len" | "count", []) => integer(values.len()),
            ("is_empty", []) => Value::Bool(values.is_empty()),
            ("push" | "push_back", [value]) => {
                list.borrow_mut().push(value.clone());
                Value::Unit
            }
            ("extend" | "append" | "extend_from_slice", [more]) => {
                let more = self.values(more).unwrap_or_default();
                list.borrow_mut().extend(more);
                Value::Unit
            }
            ("clear", []) => {
                list.borrow_mut().clear();
                Value::Unit
            }
            ("pop" | "next_back", []) => Value::option(list.borrow_mut().pop()),
            ("next" | "pop_front", []) => {
                let mut list = list.borrow_mut();
                Value::option((!list.is_empty()).then(|| list.remove(0)))
            }
            ("next_if", [function]) => {
                let first = values.first().cloned();
                let holds = match &first {
                    Some(first) => self.call(function, vec![first.clone()])?.truth(),
                    None => None,
                };
                if holds == Some(true) {
                    list.borrow_mut().remove(0);
                }
                Value::option(first.filter(|_| holds == Some(true)))
            }
            ("next_if_eq", [value]) => {
                let first = values.first().cloned();
                let found = first.filter(|it| it.equals(value) == Some(true));
                if found.is_some() {
                    list.borrow_mut().remove(0);
                }
                Value::option(found)
            }
            ("insert", [value]) => {
                // It is a set.
                let is_new = !values.iter().any(|it| it.equals(value) == Some(true));
                if is_new {
                    list.borrow_mut().push(value.clone());
                }
                Value::Bool(is_new)
            }
            ("insert", [_, value]) => {
                let index = count.unwrap_or(0).min(values.len());
                list.borrow_mut().insert(index, value.clone());
                Value::Unit
            }
            ("reverse", []) => {
                list.borrow_mut().reverse();
                Value::Unit
            }
            ("truncate", [_]) => {
                list.borrow_mut().truncate(count.unwrap_or(0));
                Value::Unit
            }
            (
                "sort"
                | "sort_unstable"
                | "sort_by"
                | "sort_unstable_by"
                | "sort_by_key"
                | "sort_unstable_by_key"
                | "sort_by_cached_key",
                _,
            ) => match self.sorted(values, name.ends_with("key"), given.first())? {
                Some(sorted) => {
                    *list.borrow_mut() = sorted;
                    Value::Unit
                }
                None => {
                    self.note("the order of a list is not known");
                    Value::Unit
                }
            },
            ("max_by_key" | "min_by_key" | "max_by" | "min_by", [_]) => {
                let sorted = self.sorted(values, name.ends_with("key"), given.first())?;
                match sorted {
                    // Of the ones that are the same, the last is the greatest.
                    Some(sorted) if name.starts_with("max") => {
                        Value::option(sorted.last().cloned())
                    }
                    Some(sorted) => Value::option(sorted.first().cloned()),
                    None => Value::Unknown,
                }
            }
            ("first_mut", []) if !values.is_empty() => Value::some(item(list, 0)),
            ("last_mut" | "back_mut", []) if !values.is_empty() => {
                Value::some(item(list, values.len() - 1))
            }
            ("get_mut", [_]) if count.is_some_and(|count| count < values.len()) => {
                Value::some(item(list, count.unwrap_or(0)))
            }
            ("first" | "peek" | "front" | "first_mut", []) => {
                Value::option(values.first().cloned())
            }
            ("last" | "last_mut" | "back", []) => Value::option(values.last().cloned()),
            ("get" | "get_mut" | "nth", [_]) => match count {
                Some(index) => Value::option(values.get(index).cloned()),
                None => return Ok(None),
            },
            ("map", [function]) => {
                let mapped = values.into_iter().map(|it| self.call(function, vec![it]));
                let mapped: Result<'a, Vec<_>> = mapped.collect();
                Value::list(mapped?)
            }
            ("for_each", [function]) => {
                for value in values {
                    self.call(function, vec![value])?;
                }
                Value::Unit
            }
            ("filter_map" | "flat_map" | "flatten", _) => {
                let mut flat = Vec::new();
                for value in values {
                    let value = match given.first() {
                        Some(function) => self.call(function, vec![value])?,
                        None => value,
                    };
                    match self.values(&value) {
                        Some(inside) => flat.extend(inside),
                        None => flat.push(value),
                    }
                }
                Value::list(flat)
            }
            ("filter" | "take_while" | "skip_while" | "find" | "position" | "any" | "all", [_]) => {
                let mut holds = Vec::new();
                for value in &values {
                    let is = self.call(&given[0], vec![value.clone()])?.truth();
                    holds.push(is == Some(true));
                }
                let first = holds.iter().position(|it| *it);
                let end = holds.iter().position(|it| !it).unwrap_or(values.len());
                match name {
                    "filter" => {
                        let kept = values.into_iter().zip(holds);
                        Value::list(kept.filter(|(_, it)| *it).map(|(value, _)| value))
                    }
                    "take_while" => Value::list(values.into_iter().take(end)),
                    "skip_while" => {
                        let start = first.map_or(0, |_| end);
                        let start = holds
                            .iter()
                            .position(|it| !it)
                            .map_or(values.len(), |_| start);
                        Value::list(values.into_iter().skip(start))
                    }
                    "find" => Value::option(first.map(|index| values[index].clone())),
                    "position" => Value::option(first.map(integer)),
                    "any" => Value::Bool(first.is_some()),
                    _ => Value::Bool(!holds.contains(&false)),
                }
            }
            ("find_map", [function]) => {
                for value in values {
                    let found = self.call(function, vec![value])?;
                    if matches!(found, Value::Option(Some(_))) {
                        return Ok(Some(found));
                    }
                }
                Value::Option(None)
            }
            ("fold", [start, function]) => {
                let mut whole = start.clone();
                for value in values {
                    whole = self.call(function, vec![whole, value])?;
                }
                whole
            }
            ("enumerate", []) => {
                let all = values.into_iter().enumerate();
                Value::list(all.map(|(index, value)| pair(integer(index), value)))
            }
            ("zip", [other]) => {
                let others = self.values(other).unwrap_or_default();
                Value::list(values.into_iter().zip(others).map(|(a, b)| pair(a, b)))
            }
            ("chain", [other]) => {
                let others = self.values(other).unwrap_or_default();
                Value::list(values.into_iter().chain(others))
            }
            ("rev", []) => Value::list(values.into_iter().rev()),
            ("take", [_]) => Value::list(values.into_iter().take(count.unwrap_or(0))),
            ("skip", [_]) => Value::list(values.into_iter().skip(count.unwrap_or(0))),
            ("step_by", [_]) => Value::list(values.into_iter().step_by(count.unwrap_or(1).max(1))),
            ("chunks", [_]) => {
                let chunks = values.chunks(count.unwrap_or(1).max(1));
                Value::list(chunks.map(|chunk| Value::list(chunk.to_vec())))
            }
            ("contains", [value]) => {
                Value::Bool(values.iter().any(|it| it.equals(value) == Some(true)))
            }
            ("sum" | "max" | "min", []) => {
                let numbers = values.iter().map(measure).collect::<Option<Vec<_>>>();
                let Some(numbers) = numbers else {
                    return Ok(None);
                };
                let all = numbers.into_iter();
                let whole = match name {
                    "sum" => Some(all.sum()),
                    "max" => all.reduce(f64::max),
                    _ => all.reduce(f64::min),
                };
                let like = |it: f64| match values.first() {
                    Some(Value::Integer(_)) => Value::Integer(it as i64),
                    Some(Value::Length(length)) => Value::Length(each_length(*length, |_| it)),
                    _ => Value::Number(it),
                };
                match name {
                    "sum" => whole.map_or(Value::Unknown, like),
                    _ => Value::option(whole.map(like)),
                }
            }
            ("join", [Value::Text(between)]) => {
                let texts = values.iter().map(|value| match value {
                    Value::Text(text) => Some(&**text),
                    _ => None,
                });
                match texts.collect::<Option<Vec<_>>>() {
                    Some(texts) => Value::text(texts.join(between)),
                    None => Value::Unknown,
                }
            }
            // What a letter turns into can be several.
            ("to_string", []) => whole(&values),
            _ => return Ok(None),
        }))
    }

    /// Nothing when two of them can't be compared.
    fn sorted(
        &mut self,
        values: Values<'a>,
        is_key: bool,
        by: Option<&Value<'a>>,
    ) -> Result<'a, Option<Values<'a>>> {
        let mut sorted: Vec<(Value<'a>, Value<'a>)> = Vec::new();
        for value in values {
            let key = match by {
                Some(by) if is_key => self.call(by, vec![value.clone()])?,
                _ => value.clone(),
            };
            let mut index = sorted.len();
            while index > 0 {
                let before = sorted[index - 1].0.clone();
                let order = match by {
                    Some(by) if !is_key => {
                        order_of(&self.call(by, vec![before, key.clone()])?.read())
                    }
                    _ => before.compare(&key),
                };
                match order {
                    Some(Ordering::Greater) => index -= 1,
                    Some(_) => break,
                    None => return Ok(None),
                }
            }
            sorted.insert(index, (key, value));
        }
        Ok(Some(sorted.into_iter().map(|it| it.1).collect()))
    }

    /// Adds to an element all that a value has.
    fn put(&mut self, element: &Shared<Element>, value: &Value<'a>) -> Result<'a, ()> {
        let Some(values) = self.values(value) else {
            self.note("some of what is in it is not known");
            return Ok(());
        };
        for value in &values {
            let contents = self.contents(value)?;
            element.borrow_mut().children.extend(contents);
        }
        Ok(())
    }

    /// What a value looks like inside of an element.
    pub fn contents(&mut self, value: &Value<'a>) -> Result<'a, Vec<Content>> {
        Ok(match value {
            Value::Element(element) => {
                let element = element.borrow();
                let mut node = Node {
                    element: "div".into(),
                    style: element.style.borrow().clone(),
                    ..Node::default()
                };
                if !element.children.is_empty() {
                    let children = element.children.clone();
                    node.slots.insert("children".into(), children);
                }
                vec![Content::Node(Box::new(node))]
            }
            Value::Text(text) => vec![Content::Text(text.to_string())],
            Value::Slot(name) => vec![Content::Slot(name.to_string())],
            Value::Unit | Value::Default => Vec::new(),
            Value::Place(place) => self.contents(&place.read())?,
            Value::Option(_) | Value::List(_) => {
                let mut contents = Vec::new();
                for value in self.values(value).unwrap_or_default() {
                    contents.extend(self.contents(&value)?);
                }
                contents
            }
            Value::Entity(inner) => self.contents(inner)?,
            Value::Struct(_) | Value::Variant(_) => {
                let ty = value.ty().expect("it has one").clone();
                let name = ty.last().cloned().unwrap_or_default();
                let Some(function) = self.render_of(&ty) else {
                    let inside = self.held(value)?;
                    if inside.is_empty() {
                        self.note(format!("`{name}` paints itself, so it is not drawn"));
                    }
                    return Ok(inside);
                };
                let mut arguments = vec![value.clone()];
                arguments.resize(function.sig.inputs.len(), Value::Context);
                let made = self.function(&function, arguments);
                match made {
                    Ok(made) => self.contents(&made)?,
                    Err(Exit::Stop(reason)) => {
                        self.note(format!("`{name}` is not drawn: {reason}"));
                        Vec::new()
                    }
                    Err(exit) => return Err(exit),
                }
            }
            _ => {
                self.note("some of what is in it is not known");
                Vec::new()
            }
        })
    }

    fn render_of(&self, ty: &Name) -> Option<Function<'a>> {
        let functions = self.index.functions(ty, "render").into_iter();
        let mut functions = functions.filter(|it| it.sig.receiver().is_some());
        functions.next().cloned()
    }

    /// The elements in the fields of one that paints itself. It is often there only to do
    /// something around them.
    fn held(&mut self, value: &Value<'a>) -> Result<'a, Vec<Content>> {
        let Value::Struct(value) = value else {
            return Ok(Vec::new());
        };
        let mut contents = Vec::new();
        let fields: Vec<_> = value.fields.borrow().values().cloned().collect();
        for field in fields {
            for value in self.values(&field).unwrap_or(vec![field]) {
                let is_element = match &value {
                    Value::Element(_) | Value::Slot(_) => true,
                    Value::Struct(it) => self.render_of(&it.ty).is_some(),
                    _ => false,
                };
                if is_element {
                    contents.extend(self.contents(&value)?);
                }
            }
        }
        Ok(contents)
    }

    /// `format!`, with its text first.
    pub fn format(&mut self, given: Values<'a>, at: &At<'a>) -> Value<'a> {
        let mut given = given.into_iter();
        let Some(Value::Text(template)) = given.next() else {
            return Value::Unknown;
        };
        let given: Vec<_> = given.collect();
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
                return Value::Unknown;
            };
            rest = after;
            let (name, how) = hole.split_once(':').unwrap_or((hole, ""));
            let value = if name.is_empty() {
                next += 1;
                given.get(next - 1).cloned()
            } else if let Ok(index) = name.parse::<usize>() {
                given.get(index).cloned()
            } else {
                at.get(name)
            };
            let Some(shown) = value.and_then(|value| shown(&value, how)) else {
                return Value::Unknown;
            };
            text += &shown;
        }
        text += rest;
        Value::text(text)
    }
}

/// The types that the code can have methods for, by the names they have there.
fn types(receiver: &Value) -> Vec<Name> {
    let foreign: &[&str] = match receiver {
        Value::Context => &["App", "Window", "Context"],
        Value::Entity(_) => &["Entity"],
        Value::Text(_) => &["SharedString", "str", "String"],
        Value::Char(_) => &["char"],
        Value::Length(_) => &["Pixels", "Rems", "Length"],
        Value::Color(_) => &["Hsla", "Rgba"],
        Value::Number(_) => &["f32"],
        Value::Element(_) => &["Div", "Stateful"],
        Value::Style(_) => &["StyleRefinement"],
        _ => &[],
    };
    let foreign = foreign.iter().map(|name| vec![(*name).to_owned()]);
    receiver.ty().cloned().into_iter().chain(foreign).collect()
}

/// For the functions of nobody.
static NOWHERE: Vec<String> = Vec::new();

/// How long something that doesn't end is followed.
const ENDLESS: usize = 1000;

/// A list of letters and texts, as only one text.
pub fn whole<'a>(values: &[Value<'a>]) -> Value<'a> {
    let mut whole = String::new();
    for value in values {
        match value {
            Value::Text(text) => whole += text,
            Value::Char(char) => whole.push(*char),
            _ => return Value::Unknown,
        }
    }
    Value::text(whole)
}

/// A `struct` of GPUI that is known here as something else.
pub fn structure<'a>(
    path: &[String],
    fields: &[(String, Value<'a>)],
    rest: &Value<'a>,
) -> Option<Value<'a>> {
    let rest = match rest {
        Value::Color(color) => *color,
        _ => Hsla::default(),
    };
    let field = |name: &str, or: f64| {
        let field = fields.iter().find(|field| field.0 == name);
        field.map_or(Some(or), |field| field.1.number())
    };
    match path.last()?.as_str() {
        "Hsla" => {
            let (h, s) = (field("h", rest.h)?, field("s", rest.s)?);
            let (l, a) = (field("l", rest.l)?, field("a", rest.a)?);
            Some(Value::Color(Hsla::new(h, s, l, a)))
        }
        "Rgba" => {
            let old = rest.color().0.to_be_bytes().map(|it| f64::from(it) / 255.);
            let channels = [("r", old[0]), ("g", old[1]), ("b", old[2]), ("a", old[3])];
            let mut color = [0; 4];
            for (channel, (name, old)) in color.iter_mut().zip(channels) {
                *channel = (field(name, old)?.clamp(0., 1.) * 255.).round() as u8;
            }
            Some(Value::Color(Hsla::of(Color(u32::from_be_bytes(color)))))
        }
        _ => None,
    }
}

fn ordering<'a>(order: Ordering) -> Value<'a> {
    variant("Ordering", &format!("{order:?}"), Vec::new())
}

fn order_of(value: &Value) -> Option<Ordering> {
    match value {
        Value::Variant(it) => match &it.name[..] {
            "Less" => Some(Ordering::Less),
            "Equal" => Some(Ordering::Equal),
            "Greater" => Some(Ordering::Greater),
            _ => None,
        },
        // `partial_cmp` gives it inside of a `Some`.
        Value::Option(Some(it)) => order_of(it),
        _ => None,
    }
}

/// What `{:?}` writes, for what derives it.
fn debugged(value: &Value) -> Option<String> {
    let all = |values: &[Value]| -> Option<String> {
        let texts: Option<Vec<_>> = values.iter().map(debugged).collect();
        Some(texts?.join(", "))
    };
    Some(match value {
        Value::Place(place) => debugged(&place.read())?,
        Value::Unit => "()".into(),
        Value::Text(text) => format!("{text:?}"),
        Value::Char(char) => format!("{char:?}"),
        Value::Number(value) => format!("{value:?}"),
        Value::Option(None) => "None".into(),
        Value::Option(Some(value)) => format!("Some({})", debugged(value)?),
        Value::Error(value) => format!("Err({})", debugged(value)?),
        Value::List(values) => format!("[{}]", all(&values.borrow())?),
        Value::Tuple(values) => format!("({})", all(values)?),
        Value::Variant(value) if value.fields.is_empty() => value.name.clone(),
        _ => shown(value, "")?,
    })
}

fn shown(value: &Value, how: &str) -> Option<String> {
    if how.ends_with('?') {
        return debugged(value);
    }
    if let Value::Place(place) = value {
        return shown(&place.read(), how);
    }
    let decimals = how.split_once('.').and_then(|(_, it)| it.parse().ok());
    let width = how.split('.').next().unwrap_or("");
    let zeros = width.strip_prefix('0').and_then(|it| it.parse().ok());
    let text = match (value, decimals) {
        (Value::Text(text), _) => text.to_string(),
        (Value::Char(char), _) => char.to_string(),
        (Value::Bool(value), _) => value.to_string(),
        (Value::Integer(value), _) => value.to_string(),
        (Value::Number(value), Some(decimals)) => format!("{value:.decimals$}"),
        (Value::Number(value), None) => value.to_string(),
        _ => return None,
    };
    Some(match zeros {
        Some(width) => format!("{text:0>width$}"),
        None => text,
    })
}

fn variant<'a>(ty: &str, name: &str, values: Values<'a>) -> Value<'a> {
    let fields = values.into_iter().enumerate();
    Value::Variant(Rc::new(Variant {
        ty: vec![ty.to_owned()],
        name: name.to_owned(),
        fields: fields
            .map(|(index, value)| (index.to_string(), value))
            .collect(),
    }))
}

/// By how Rust writes them: `Axis`, and not `axis` nor `AXIS`.
fn is_type(name: &str) -> bool {
    let has_lower = name.len() == 1 || name.contains(char::is_lowercase);
    name.starts_with(char::is_uppercase) && has_lower
}

/// It only holds what it is given.
fn is_wrapper(ty: &str) -> bool {
    matches!(
        ty,
        "Rc" | "Arc"
            | "Box"
            | "Cell"
            | "RefCell"
            | "Mutex"
            | "RwLock"
            | "String"
            | "SharedString"
            | "Vec"
            | "VecDeque"
            | "SmallVec"
            | "HashSet"
            | "BTreeSet"
            | "Hsla"
            | "Rgba"
            | "AnyView"
            | "FontWeight"
            | "Some"
    )
}

/// The default value of a type that is not in the code.
pub fn default_of<'a>(ty: &str) -> Option<Value<'a>> {
    Some(match ty {
        "bool" => Value::Bool(false),
        "f32" | "f64" => Value::Number(0.),
        "usize" | "isize" | "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "i64" => {
            Value::Integer(0)
        }
        "String" | "SharedString" => Value::text(""),
        "Option" => Value::Option(None),
        "Vec" | "SmallVec" | "VecDeque" | "HashSet" | "BTreeSet" => Value::list([]),
        "HashMap" | "BTreeMap" => Value::map([], ty == "BTreeMap"),
        "char" => Value::Char('\0'),
        "Pixels" => Value::Length(Length::Px(0.)),
        "Hsla" | "Rgba" => Value::Color(Hsla::default()),
        "StyleRefinement" => Value::style(),
        _ => return None,
    })
}

fn style_value(value: &Value) -> Option<StyleValue> {
    Some(match value {
        Value::Integer(value) => StyleValue::Number(*value as f64),
        Value::Number(value) => StyleValue::Number(*value),
        Value::Length(value) => StyleValue::Length(*value),
        Value::Color(value) => StyleValue::Color(format!("#{:08x}", value.color().0)),
        Value::Text(value) => StyleValue::Text(Text {
            text: value.to_string(),
        }),
        _ => return None,
    })
}

/// What an element has for the mouse, the keyboard and the readers of screens, which is not seen.
fn is_interaction(name: &str) -> bool {
    let starts = [
        "on_",
        "capture_",
        "aria_",
        "a11y_",
        "block_mouse",
        "tab_",
        "group",
        "focus",
        "window_",
    ];
    starts.iter().any(|start| name.starts_with(start))
        || matches!(
            name,
            "id" | "role"
                | "hover"
                | "active"
                | "in_focus"
                | "track_focus"
                | "key_context"
                | "occlude"
                | "track_scroll"
                | "anchor_scroll"
                | "anchor"
                | "snap_to_window"
                | "snap_to_window_with_margin"
                | "position_mode"
                | "tooltip"
                | "hoverable_tooltip"
                | "debug_selector"
                | "drag_over"
                | "can_drop"
                | "with_animation"
                | "with_animations"
                | "with_priority"
                | "overflow_scroll"
                | "overflow_x_scroll"
                | "overflow_y_scroll"
        )
}

fn color_method<'a>(color: Hsla, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    let number = given.first().and_then(Value::number);
    let with = |a: f64| {
        let a = a.clamp(0., 1.);
        Some(Value::Color(Hsla { a, ..color }))
    };
    match (name, number) {
        ("opacity", Some(by)) => with(color.a * by),
        ("alpha", Some(a)) => with(a),
        ("fade_out", Some(by)) => with(color.a * (1. - by.clamp(0., 1.))),
        ("to_rgb", None) => Some(Value::Color(color)),
        ("is_transparent", None) => Some(Value::Bool(color.a == 0.)),
        ("is_opaque", None) => Some(Value::Bool(color.a == 1.)),
        _ => None,
    }
}

fn number_method<'a>(value: &Value<'a>, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    let number = measure(value)?;
    let like = |it: f64| {
        Some(match value {
            Value::Integer(_) => Value::Integer(it as i64),
            Value::Length(length) => Value::Length(each_length(*length, |_| it)),
            _ => Value::Number(it),
        })
    };
    let given: Option<Vec<_>> = given.iter().map(measure).collect();
    match (name, &given?[..]) {
        ("max", [other]) => like(number.max(*other)),
        ("min", [other]) => like(number.min(*other)),
        ("clamp", [least, most]) if least <= most => like(number.clamp(*least, *most)),
        ("abs", []) => like(number.abs()),
        ("round", []) => like(number.round()),
        ("floor", []) => like(number.floor()),
        ("ceil", []) => like(number.ceil()),
        ("half", []) => like(number / 2.),
        ("sqrt", []) => like(number.sqrt()),
        ("signum", []) => like(number.signum()),
        ("fract", []) => like(number.fract()),
        ("powi" | "powf" | "pow", [by]) => like(number.powf(*by)),
        ("rem_euclid", [by]) => like(number.rem_euclid(*by)),
        ("saturating_sub", [by]) => like((number - by).max(0.)),
        ("saturating_add" | "wrapping_add", [by]) => like(number + by),
        ("div_ceil", [by]) if *by > 0. => like((number / by).ceil()),
        ("is_nan", []) => Some(Value::Bool(number.is_nan())),
        ("is_finite", []) => Some(Value::Bool(number.is_finite())),
        ("is_zero", []) => Some(Value::Bool(number == 0.)),
        ("as_f32" | "to_f64" | "as_f64", []) => Some(Value::Number(number)),
        ("to_pixels", [_]) => match value {
            Value::Length(Length::Rem(it)) => Some(Value::Length(Length::Px(it * REM))),
            _ => Some(value.clone()),
        },
        ("to_string", []) => shown(value, "").map(Value::text),
        _ => None,
    }
}

fn char_method<'a>(char: char, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    let is = |it: bool| Some(Value::Bool(it));
    let base = given.first().and_then(Value::number).unwrap_or(10.) as u32;
    match name {
        "is_alphabetic" => is(char.is_alphabetic()),
        "is_alphanumeric" => is(char.is_alphanumeric()),
        "is_numeric" => is(char.is_numeric()),
        "is_whitespace" => is(char.is_whitespace()),
        "is_uppercase" => is(char.is_uppercase()),
        "is_lowercase" => is(char.is_lowercase()),
        "is_ascii_digit" => is(char.is_ascii_digit()),
        "is_ascii_alphabetic" => is(char.is_ascii_alphabetic()),
        "is_ascii_punctuation" => is(char.is_ascii_punctuation()),
        "to_digit" if (2..=36).contains(&base) => {
            let digit = char.to_digit(base);
            Some(Value::option(digit.map(|it| Value::Integer(it.into()))))
        }
        "len_utf8" => Some(Value::Integer(char.len_utf8() as i64)),
        "to_uppercase" => Some(Value::list(char.to_uppercase().map(Value::Char))),
        "to_lowercase" => Some(Value::list(char.to_lowercase().map(Value::Char))),
        "to_ascii_uppercase" => Some(Value::Char(char.to_ascii_uppercase())),
        "to_ascii_lowercase" => Some(Value::Char(char.to_ascii_lowercase())),
        "to_string" => Some(Value::text(char.to_string())),
        _ => None,
    }
}

fn text_method<'a>(text: &str, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
    let mut letter = [0; 4];
    let other = match given.first() {
        Some(Value::Text(other)) => Some(&**other),
        Some(Value::Char(other)) => Some(&*other.encode_utf8(&mut letter)),
        // What it is given is not known here, which is not the same as nothing.
        Some(Value::Integer(times)) if name == "repeat" => {
            return Some(Value::text(text.repeat((*times).clamp(0, 1000) as usize)));
        }
        Some(_) => return None,
        None => None,
    };
    let both = |it: Option<(&str, &str)>| {
        let both = it.map(|(a, b)| Value::Tuple(Rc::new(vec![Value::text(a), Value::text(b)])));
        Some(Value::option(both))
    };
    let list = |texts: Vec<&str>| Some(Value::list(texts.into_iter().map(Value::text)));
    match (name, other) {
        ("len", None) => Some(Value::Integer(text.len() as i64)),
        ("is_empty", None) => Some(Value::Bool(text.is_empty())),
        ("as_str" | "to_string" | "as_bytes" | "into_string", None) => Some(Value::text(text)),
        ("trim", None) => Some(Value::text(text.trim())),
        ("to_uppercase" | "to_ascii_uppercase", None) => Some(Value::text(text.to_uppercase())),
        ("to_lowercase" | "to_ascii_lowercase", None) => Some(Value::text(text.to_lowercase())),
        ("chars", None) => Some(Value::list(text.chars().map(Value::Char))),
        ("char_indices", None) => {
            let chars = text.char_indices().map(|(index, char)| {
                let both = vec![Value::Integer(index as i64), Value::Char(char)];
                Value::Tuple(Rc::new(both))
            });
            Some(Value::list(chars))
        }
        ("trim_start", None) => Some(Value::text(text.trim_start())),
        ("trim_end", None) => Some(Value::text(text.trim_end())),
        ("split_once", Some(by)) => both(text.split_once(by)),
        ("rsplit_once", Some(by)) => both(text.rsplit_once(by)),
        ("strip_prefix", Some(it)) => Some(Value::option(text.strip_prefix(it).map(Value::text))),
        ("strip_suffix", Some(it)) => Some(Value::option(text.strip_suffix(it).map(Value::text))),
        ("replace", Some(it)) => match given.get(1) {
            Some(Value::Text(with)) => Some(Value::text(text.replace(it, with))),
            _ => None,
        },
        ("lines", None) => list(text.lines().collect()),
        ("split_whitespace", None) => list(text.split_whitespace().collect()),
        ("split", Some(by)) => list(text.split(by).collect()),
        ("contains", Some(it)) => Some(Value::Bool(text.contains(it))),
        ("starts_with", Some(it)) => Some(Value::Bool(text.starts_with(it))),
        ("ends_with", Some(it)) => Some(Value::Bool(text.ends_with(it))),
        _ => None,
    }
}
