//! What GPUI has: its elements, their styles, its colors and what it keeps for the application.

use std::rc::Rc;

use crate::{
    Color, Condition, Content, Length, Method, Node, StyleRule, StyleValue, Text,
    read::source::Name,
    run::{
        eval::{Machine, Result},
        ty::{ANY, Ty},
        value::{Element, Function, Hsla, Range, Shared, Value, Values, shared},
    },
};

use super::REM;

/// The ones that are not called.
pub fn constant<'a>(before: Option<&str>, name: &str) -> Option<Value<'a>> {
    match (before, name) {
        (Some("Pixels"), "ZERO") => return Some(Value::Length(Length::Px(0.))),
        (Some("FontWeight"), _) => {}
        _ => return None,
    }
    let weight = match name {
        "THIN" => 100.,
        "EXTRA_LIGHT" => 200.,
        "LIGHT" => 300.,
        "NORMAL" => 400.,
        "MEDIUM" => 500.,
        "SEMIBOLD" => 600.,
        "BOLD" => 700.,
        "EXTRA_BOLD" => 800.,
        "BLACK" => 900.,
        _ => return None,
    };
    Some(Value::float(weight))
}

impl<'a> Machine<'a> {
    pub fn gpui_function(
        &mut self,
        before: Option<&str>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        let numbers: Option<Vec<f64>> = given.iter().map(Value::number).collect();
        let numbers = numbers.unwrap_or_default();
        let color = |h, s, l, a| Value::Color(Hsla::new(h, s, l, a));
        Ok(Some(match (name, &numbers[..]) {
            ("px", [it]) => Value::Length(Length::Px(*it)),
            ("rems", [it]) => Value::Length(Length::Rem(*it)),
            ("relative", [it]) => Value::Length(Length::Relative(*it)),
            ("hsla", [h, s, l, a]) => color(*h, *s, *l, *a),
            ("rgb", [it]) => Value::Color(Hsla::of(Color((*it as u32) << 8 | 0xff))),
            ("rgba", [it]) => Value::Color(Hsla::of(Color(*it as u32))),
            ("opaque_grey", [l, a]) => color(0., 0., *l, *a),
            ("FontWeight", [it]) => Value::float(*it),
            _ => match (name, given) {
                ("auto", []) => Value::Length(Length::Auto),
                ("black", []) => color(0., 0., 0., 1.),
                ("white", []) => color(0., 0., 1., 1.),
                ("transparent_black", []) => color(0., 0., 0., 0.),
                ("transparent_white", []) => color(0., 0., 1., 0.),
                ("red", []) => color(0., 1., 0.5, 1.),
                ("green", []) => color(0.333, 1., 0.25, 1.),
                ("blue", []) => color(0.6666666667, 1., 0.5, 1.),
                ("yellow", []) => color(0.1666666667, 1., 0.5, 1.),
                ("div" | "anchored", []) => Value::element(),
                ("canvas", _) => {
                    self.note("what paints itself is not drawn");
                    Value::element()
                }
                ("img" | "svg" | "surface", _) => {
                    self.note("the images are not drawn");
                    Value::element()
                }
                ("deferred", [element]) => element.clone(),
                ("uniform_list", [_, count, function]) => {
                    let items = count.count().unwrap_or(0).min(100);
                    let range = Value::Range(Rc::new(crate::run::value::Range {
                        start: Some(Value::size(0)),
                        end: Some(Value::size(items)),
                        is_closed: false,
                    }));
                    let arguments = vec![range, Value::Context, Value::Context];
                    let items = self.call(function, arguments, &ANY)?;
                    let list = shared(Element::default());
                    self.put(&list, &items)?;
                    Value::Element(list)
                }
                ("__slot", [Value::Text(name)]) if before.is_none() => {
                    Value::Slot(name.text.clone())
                }
                _ => return Ok(None),
            },
        }))
    }

    pub fn struct_method(
        &mut self,
        receiver: Value<'a>,
        name: &str,
        given: Values<'a>,
    ) -> Result<'a> {
        let ty = receiver.ty().expect("it is a struct").clone();
        let has = |method: &str| !self.index.functions(&ty.name, method).is_empty();
        let (is_parent, is_interactive) = (has("extend"), has("interactivity"));
        let is_styled = has("style");
        if is_parent && let ("child" | "children", [value]) = (name, &given[..]) {
            let values = match name {
                "child" => vec![value.clone()],
                _ => self.values(value)?.unwrap_or_default(),
            };
            self.own_method(&receiver, "extend", &[Value::list(values)])?;
            return Ok(receiver);
        }
        if let Some(function) = self.own_function(&receiver, name) {
            return self.function(&function, [vec![receiver], given].concat(), &ANY);
        }
        if is_interaction(name) {
            if is_interactive
                && let Some(element) = self.own_method(&receiver, "interactivity", &[])?
                && let Value::Element(element) = element.read()
            {
                self.element_method(&element, name, given)?;
            }
            return Ok(receiver);
        }
        if is_styled {
            if let Some(rules) = self.own_method(&receiver, "style", &[])?
                && let Value::Style(rules) = rules.read()
            {
                self.style_method(&rules, name, given)?;
            }
            return Ok(receiver);
        }
        Ok(Value::Unknown)
    }

    pub fn element_method(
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
        if let Some(function) = self.own_function(&this, name) {
            return self.function(&function, [vec![this], given].concat(), &ANY);
        }
        let condition = match name {
            "hover" => Some(Condition::Hover),
            "active" => Some(Condition::Active),
            "focus_visible" => Some(Condition::FocusVisible),
            _ => None,
        };
        if let (Some(condition), Some(function)) = (condition, given.first()) {
            let style = self.call(function, vec![Value::style()], &ANY)?;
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

    pub fn style_method(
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
                return Ok(Value::Style(shared(all)));
            }
            ("refine" | "refined", _) => return Ok(this),
            ("style", []) => return Ok(this),
            _ => {}
        }
        if let Some(function) = self.own_function(&this, name) {
            return self.function(&function, [vec![this], given].concat(), &ANY);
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

    pub fn entity_method(
        &mut self,
        inner: &Value<'a>,
        name: &str,
        given: &[Value<'a>],
    ) -> Result<'a, Option<Value<'a>>> {
        Ok(match (name, given) {
            ("read", [_]) => Some(inner.clone()),
            ("update" | "read_with", [_, function]) => {
                Some(self.call(function, vec![inner.clone(), Value::Context], &ANY)?)
            }
            ("update_in", [_, function]) => {
                let arguments = vec![inner.clone(), Value::Context, Value::Context];
                Some(self.call(function, arguments, &ANY)?)
            }
            ("downgrade", []) => Some(Value::Entity(Rc::new(inner.clone()))),
            ("upgrade", []) => Some(Value::some(Value::Entity(Rc::new(inner.clone())))),
            // The code can say some for any entity of its type.
            _ => self.own_method(inner, name, given)?,
        })
    }

    pub fn context_method(
        &mut self,
        name: &str,
        given: &[Value<'a>],
        turbofish: &Ty,
        want: &Ty,
    ) -> Result<'a, Option<Value<'a>>> {
        let ty = if turbofish.is_any() { want } else { turbofish };
        let ty = Some(ty.held().clone()).filter(|ty| self.is_own(&ty.name));
        let kept = ty
            .as_ref()
            .and_then(|ty| self.globals.get(&ty.name))
            .cloned();
        Ok(Some(match (name, given) {
            ("new", [function]) => {
                let made = self.call(function, vec![Value::Context], &ANY)?;
                Value::Entity(Rc::new(made))
            }
            ("use_keyed_state" | "use_state", [.., function]) => {
                let made = self.call(function, vec![Value::Context, Value::Context], &ANY)?;
                Value::Entity(Rc::new(made))
            }
            ("set_global", [value]) => {
                if let Some(ty) = value.ty() {
                    self.globals.insert(ty.name.clone(), value.clone());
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
                    self.globals.insert(ty.name, value.clone());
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

    /// Adds to an element all that a value has.
    fn put(&mut self, element: &Shared<Element>, value: &Value<'a>) -> Result<'a, ()> {
        let Some(values) = self.values(value)? else {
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
            Value::Option(_) | Value::List(_) | Value::Iter(_) => {
                let mut contents = Vec::new();
                for value in self.values(value)?.unwrap_or_default() {
                    contents.extend(self.contents(&value)?);
                }
                contents
            }
            Value::Entity(inner) | Value::Counted(inner) => self.contents(inner)?,
            Value::Cell(cell) => {
                let inside = self.made(cell)?;
                self.contents(&inside)?
            }
            Value::Struct(_) | Value::Variant(_) => {
                let ty = value.ty().expect("it has one").clone();
                let name = ty.name.last().cloned().unwrap_or_default();
                let Some(function) = self.render_of(&ty.name) else {
                    let inside = self.held(value)?;
                    if inside.is_empty() {
                        self.note(format!("`{name}` paints itself, so it is not drawn"));
                    }
                    return Ok(inside);
                };
                let mut arguments = vec![value.clone()];
                arguments.resize(function.sig.inputs.len(), Value::Context);
                let made = self.function(&function, arguments, &ANY);
                match made {
                    Ok(made) => self.contents(&made)?,
                    Err(exit) => match exit.reason() {
                        Some(reason) => {
                            self.note(format!("`{name}` is not drawn: {reason}"));
                            Vec::new()
                        }
                        None => return Err(exit),
                    },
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
        let fields = value.values();
        for field in fields {
            for value in self.values(&field)?.unwrap_or(vec![field]) {
                let is_element = match &value {
                    Value::Element(_) | Value::Slot(_) => true,
                    Value::Struct(it) => self.render_of(&it.ty.name).is_some(),
                    _ => false,
                };
                if is_element {
                    contents.extend(self.contents(&value)?);
                }
            }
        }
        Ok(contents)
    }
}

/// A `struct` of GPUI that is known here as something else.
/// `RangeFrom { start }` and the others, which are the same as how they are written short.
pub fn range<'a>(path: &[String], fields: &[(String, Value<'a>)]) -> Option<Value<'a>> {
    let name = path.last()?;
    let is_range = matches!(
        &name[..],
        "Range" | "RangeFrom" | "RangeTo" | "RangeInclusive" | "RangeToInclusive"
    );
    let end = |names: [&str; 2]| {
        let field = fields.iter().find(|it| names.contains(&&it.0[..]));
        field.map(|it| it.1.clone())
    };
    is_range.then(|| {
        Value::Range(Rc::new(Range {
            start: end(["start", ""]),
            end: end(["end", "last"]),
            is_closed: name.ends_with("Inclusive"),
        }))
    })
}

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

fn style_value(value: &Value) -> Option<StyleValue> {
    Some(match value {
        Value::Integer(value, _) => StyleValue::Number(*value as f64),
        Value::Number(value, _) => StyleValue::Number(*value),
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

pub fn color_method<'a>(color: Hsla, name: &str, given: &[Value<'a>]) -> Option<Value<'a>> {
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
