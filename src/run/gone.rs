//! When each thing is let go.
//!
//! Who has a value is who has it here too, so it is known when nobody does. What has a `drop` of
//! its own is left in a queue then, and the queue is followed at the end of each statement and
//! of each name.

use std::rc::Rc;

use syn::{Expr, Pat};

use super::{
    eval::{Exit, Machine, Result, bare, member},
    generic::{Open, open_names},
    index::path_of,
    value::{At, Place, Value},
};

impl<'a> Machine<'a> {
    /// A value that was just made, which will say when it goes if there is something to do.
    pub fn watched(&self, value: Value<'a>) -> Value<'a> {
        if self.index.counts {
            let watch = |gone: &super::value::Gone<'a>, ty: &super::ty::Ty| {
                let keeps = matches!(ty.foreign(), Some("BufWriter" | "LineWriter"));
                if keeps || self.index.has(&ty.name, "Drop") {
                    let _ = gone.set(self.gone.clone());
                }
            };
            match &value {
                Value::Struct(it) => watch(&it.gone, &it.ty),
                Value::Variant(it) => watch(&it.gone, &it.ty),
                _ => {}
            }
        }
        value
    }

    /// Follows the `drop` of what nobody has any more.
    pub fn sweep(&mut self) -> Result<'a, ()> {
        let gone = self.gone.take();
        for value in gone {
            let function = self.own_function(&value, "drop");
            if let Some(function) = function
                && let Err(exit @ (Exit::Stop(_) | Exit::Panic(_))) =
                    self.function(&function, vec![value.clone()], &super::ty::ANY)
            {
                return Err(exit);
            }
            // One of these writes what it still keeps.
            if let Value::Struct(it) = &value
                && it.ty.foreign().is_some()
            {
                self.empties_out(it)?.ok();
            }
            // And after it, what it had.
            drop(value);
            self.sweep()?;
        }
        Ok(())
    }

    /// The end of some names, the last one first, whatever the code gave there.
    pub fn leave<T>(&mut self, at: &At<'a>, given: Result<'a, T>) -> Result<'a, T> {
        if matches!(given, Err(Exit::Panic(_))) {
            self.threads.is_panicking.set(true);
        }
        if self.index.counts && !matches!(given, Err(Exit::Stop(_) | Exit::Wait)) {
            self.sweep()?;
            while let Some(value) = at.leave() {
                drop(value);
                self.sweep()?;
            }
        }
        given
    }

    /// A place whose value went somewhere else doesn't have it any more.
    pub fn moves_out(
        &mut self,
        expression: &'a Expr,
        value: &Value<'a>,
        at: &At<'a>,
    ) -> Result<'a, ()> {
        if self.is_owner(expression, value, at) {
            self.empties(expression, at)?;
        }
        Ok(())
    }

    /// Whether a place is the only one that has what was just read from it.
    pub fn is_owner(&mut self, expression: &'a Expr, value: &Value<'a>, at: &At<'a>) -> bool {
        // The place and who asks for it.
        self.index.counts
            && match (bare(expression), value) {
                (Expr::Path(it), Value::Counted(_)) => {
                    let name = it.path.get_ident().map(ToString::to_string);
                    name.is_some_and(|name| at.is_own(&name))
                }
                (Expr::Field(it), Value::Counted(_)) => self.has_own(it, at),
                (Expr::Path(_) | Expr::Field(_), value) => is_only(value, 2),
                _ => false,
            }
    }

    /// Whether a field is written as an `Rc`, and not as a reference to one.
    fn has_own(&mut self, it: &'a syn::ExprField, at: &At<'a>) -> bool {
        let base = self.known(&it.base, at);
        let name = member(&it.member);
        let item = self.index.structure(&base.name);
        let mut fields = item.into_iter().flat_map(|it| it.fields.iter().enumerate());
        fields.any(|(index, field)| {
            let is_it = match &field.ident {
                Some(it) => *it == name,
                None => index.to_string() == name,
            };
            let ty = path_of(&field.ty).and_then(|it| it.segments.last());
            is_it
                && matches!(field.ty, syn::Type::Path(_))
                && ty.is_some_and(|it| it.ident == "Rc" || it.ident == "Arc")
        })
    }

    pub fn empties(&mut self, expression: &'a Expr, at: &At<'a>) -> Result<'a, ()> {
        match bare(expression) {
            Expr::Path(it) => {
                let slot = it.path.get_ident().and_then(|it| at.slot(&it.to_string()));
                if let Some(slot) = slot {
                    *slot.borrow_mut() = Value::Unknown;
                }
            }
            // What the field has, even when it is a place: a lock keeps what is in it.
            Expr::Field(it) if let Value::Struct(base) = self.place(&it.base, at)?.open() => {
                base.put(&member(&it.member), Value::Unknown);
            }
            expression => {
                if let Value::Place(place) = self.place(expression, at)? {
                    place.write(Value::Unknown);
                }
            }
        }
        Ok(())
    }

    pub fn leaves(&self, name: &str, value: &Value<'a>, at: &At<'a>) {
        let is_own = match value {
            Value::Counted(_) => at.is_own(name),
            value => is_only(value, 2),
        };
        if is_own && let Some(slot) = at.slot(name) {
            *slot.borrow_mut() = Value::Unknown;
        }
    }

    /// Whether an expression gives something new, and not a reference to what someone has.
    pub fn gives_own(&mut self, expression: &'a Expr, at: &At<'a>) -> bool {
        if let Expr::Reference(_) = expression {
            return false;
        }
        match bare(expression) {
            Expr::Call(_) => true,
            Expr::Path(it) => {
                let name = it.path.get_ident().map(ToString::to_string);
                name.is_some_and(|name| at.is_own(&name))
            }
            Expr::Try(it) => self.gives_own(&it.expr, at),
            Expr::MethodCall(it) => {
                let name = it.method.to_string();
                let base = self.known(&it.receiver, at);
                if let Some(function) = self.index.functions(&base.name, &name).first() {
                    return match &function.sig.output {
                        syn::ReturnType::Type(_, ty) => {
                            !matches!(**ty, syn::Type::Reference(_))
                                && !Open::is_in(&open_names(function), ty)
                        }
                        syn::ReturnType::Default => true,
                    };
                }
                matches!(
                    &name[..],
                    "clone"
                        | "cloned"
                        | "upgrade"
                        | "pop"
                        | "pop_front"
                        | "pop_back"
                        | "remove"
                        | "swap_remove"
                        | "take"
                        | "replace"
                        | "into_inner"
                ) || matches!(&name[..], "unwrap" | "expect" | "unwrap_or_default")
                    && self.gives_own(&it.receiver, at)
            }
            _ => false,
        }
    }
}

/// Whether something in it has to be let go, and nobody else has it.
pub fn is_only(value: &Value, count: usize) -> bool {
    match value {
        Value::Struct(it) => {
            Rc::strong_count(it) <= count
                && (it.gone.get().is_some()
                    || it.fields.borrow().iter().any(|it| is_only(&it.1, 1)))
        }
        Value::Variant(it) => {
            Rc::strong_count(it) <= count
                && (it.gone.get().is_some()
                    || it.ty.foreign() == Some("Waker")
                    || it.fields.iter().any(|it| is_only(&it.1, 1)))
        }
        Value::Option(Some(it)) | Value::Good(it) | Value::Error(it) => {
            Rc::strong_count(it) <= count && is_only(it, 1)
        }
        Value::Tuple(it) => Rc::strong_count(it) <= count && it.iter().any(|it| is_only(it, 1)),
        Value::List(it) => Rc::strong_count(it) <= count && it.any(|it| is_only(it, 1)),
        Value::Map(it) => {
            Rc::strong_count(it) <= count
                && it
                    .borrow()
                    .entries
                    .iter()
                    .any(|it| is_only(&it.1, 1) || is_only(&it.0, 1))
        }
        Value::Place(it) if matches!(**it, Place::Guard(..)) => Rc::strong_count(it) <= count,
        Value::Cell(it) => Rc::strong_count(it) <= count && is_only(&it.value.borrow(), 1),
        // One that only took what is `Copy` is `Copy` too.
        Value::Closure(it) => {
            Rc::strong_count(it) <= count
                && it.code.capture.is_some()
                && it.at.any(|it| is_only(it, 1))
        }
        // It is never `Copy`.
        Value::Task(it) => Rc::strong_count(it) <= count,
        // Of an `Rc`, the ones that it has inside.
        Value::Counted(it) => count == 1 && (Rc::strong_count(it) == 1 || is_only(it, 1)),
        Value::Weak(_) => count == 1,
        _ => false,
    }
}

/// The methods that take what they are called on, and not a reference to it.
pub fn takes_it(name: &str) -> bool {
    name.starts_with("into_")
        || name.starts_with("unwrap")
        || matches!(
            name,
            "expect"
                | "wake"
                | "map"
                | "and_then"
                | "ok"
                | "err"
                | "ok_or"
                | "ok_or_else"
                | "map_or"
                | "map_or_else"
                | "or"
                | "or_else"
                | "xor"
                | "zip"
                | "flatten"
                | "is_some_and"
        )
}

/// Whether a pattern takes all that there is, without leaving a part where it was.
pub fn takes_all(pattern: &Pat) -> bool {
    match pattern {
        Pat::Ident(it) => it.by_ref.is_none(),
        Pat::Paren(it) => takes_all(&it.pat),
        Pat::Reference(_) | Pat::Wild(_) | Pat::Rest(_) => false,
        Pat::TupleStruct(it) => !it.elems.is_empty() && it.elems.iter().all(takes_all),
        Pat::Tuple(it) => !it.elems.is_empty() && it.elems.iter().all(takes_all),
        Pat::Struct(it) => {
            it.rest.is_none()
                && !it.fields.is_empty()
                && it.fields.iter().all(|it| takes_all(&it.pat))
        }
        Pat::Or(it) => it.cases.iter().all(takes_all),
        _ => false,
    }
}
