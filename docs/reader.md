# The reader

It describes the components of a catalog by reading their code with `syn`, without compiling it. It is reflection done from outside: the catalog doesn't have to derive or depend on anything.

It relies on how builders are written in Rust, not on the names of a catalog:

| In the code | In the description |
| --- | --- |
| A public `struct` that derives `IntoElement` | A component |
| An argument of `new` | A required value or slot |
| `fn name(self, value) -> Self` | A value, by the type of its argument |
| The same, with an `enum` without data, of the catalog or of GPUI | A choice |
| The same, without an argument | A flag |
| `Pixels`, `Rems`, `AbsoluteLength`, `DefiniteLength`, `Length` | A length, with the units that fit in it |
| `Duration` | A duration |
| `Hsla`, `Rgba` | A color |
| `Vec<T>`, or an `impl` of `Into<Vec<T>>` or `IntoIterator<Item = T>` | A list. If `T` is a `struct` of the catalog, it is read like a component |
| `T` inside of `T` | A nested list |
| `Option<T>` | The same as `T`, written as `Some(..)` |
| A method that does `self.list.push(..)` | A list, whose items have the arguments of the method, or a slot that takes several |
| `impl Fn(.., &mut Window, &mut App)` | An event |
| `impl IntoElement` | A slot |
| `impl Fn(..) -> E`, with `E` an `IntoElement` or `AnyElement` | A slot, inside a closure |
| `&Entity<T>` or `&T`, with `T` in the catalog | A state, with what `T::new` and its builders take |
| `impl EventEmitter<E> for T` | An event for each variant of `E` |
| `fn name(&self, window, cx)` of a state that is not an entity | A command |

The default of a value is what `new` gives to the field that the method sets. When the method only passes it on, as in `self.base = self.base.disabled(disabled)`, it is looked for there.

The macros that the catalog writes with `macro_rules!` are expanded first, so what they make is read like the rest. No rule names a component, a macro nor anything else of a catalog.

To follow a type out of the catalog, it needs the code of the crate that has it: `gpui=<path>/src/gpui.rs` in the example. Without it, it still reads the catalog, but reports `Axis` as a type that it doesn't know.

## Compared with the descriptions written by hand

On 2026-12-27, with `cargo run --example read`:

- `Button`: the same.
- `Input`: it finds two defaults that were missing by hand, and `accessibility_label` is called `label`.
- `Select`: `accessibility_label` is called `label`.
- `Dialog`: the same difference. Also, an argument of `on_open_change` is called `value` instead of `open`, and whether it starts open is one more property, where by hand it was always closed.

`HeadlessButton` is not in `components`, so it is not read. Bodies are not in the descriptions: the [runner](runner.md) gets them.

So what needs a correction is names: `label` is the visible text in some components and the name for screen readers in others, and only the documentation tells them apart. Nothing reads corrections yet.

## In the whole catalog

It describes 53 components, with 375 properties. A view with 46 of them, written by `examples/sample.rs`, compiled against gpui-catalog; the 7 parts of `Table` came after that. That proves that the code of the descriptions is right. It doesn't prove the defaults, or that a name means what it seems.

It reports what it leaves out, 35 things:

- **2 components.** `Chart` has no `new`, but one function per type of chart. The `new` of the state of `Questionnaire` returns a `Result`, and the schema has no way to handle an error.
- **30 methods**, almost all because of the type of an argument: a time zone, a pair of numbers, a regular expression, closures that return a `bool` or a number. One of them is `disabled_tab` of `Tabs`: it adds to the same list as `tab`, and an item is written in only one way, so there are no disabled tabs.
- **3 times the same event**, `InputEditsEvent`, which is a `struct`.

Free functions, such as `tooltip` or `virtual_list`, are not components, and it doesn't report them.

It was written looking at gpui-catalog and has not been tried on gpui-kit, where several properties come from traits (`Sizable`, `Disableable`, `ButtonVariants`) that it doesn't read.

A slot inside a closure ignores what the closure receives. The content of a `Popover` could use its state to close it, and the trigger could look different while it is open, but the schema has no way to say it.
