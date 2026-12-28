# The runner

It says what a component of a catalog looks like, by following its code instead of compiling it. The [reader](reader.md) says what a component can receive, and this gives it something: it takes the call that a view would have, such as `Button::new("save").variant(ButtonVariant::Outline)`, and follows it through the builder and `render`, down to the `div`s. The result is a body of the [schema](schema.md), with everything already decided, so the editor draws it like any other. It is only for drawing: the view keeps the name of the component and what it gives it.

It follows the values and not only the types. So the thumb of a `Switch` that is on is where it should, and an `Avatar` has the initials that its own function gets from the name.

## What it knows by itself

Only what is not in the code of the project, because it is of GPUI or of the standard library (`src/run/native.rs`): `div`, lengths and colors, the style methods, `child`, `when`, `hover`, the globals, the entities, `Option` and `Result`, lists, maps, texts and numbers. What is not there is not known, and what depends on it is left out.

Nothing of a catalog is there. **A theme is not of GPUI**, so there is no rule for it. In gpui-catalog it is a `struct` that its code keeps in a global, and `Theme::read(cx)` is a function that is followed like the rest. A catalog that keeps its colors in another way, or has no theme, needs nothing else.

What is in the globals is what the application leaves there when it starts. gpui-registry writes that in `crate::registry::init`, so that function is followed first. A global that nobody set has its default value.

The macros written with `macro_rules!` are expanded before reading, for the reader too (`src/read/macros.rs`).

## A picture at rest

- Nobody points at it, and it has no focus.
- What moves is where it ends, as for someone who asked for less motion.
- What can't be known without running, such as the size of the window, is not there: a condition that depends on it doesn't hold, and a style with it is left out.
- When a component needs a value that nobody gave yet, a text is the name of its property, and the rest is zero or the first option.

## What it doesn't draw

It gives a body for the 53 components of gpui-catalog that are read, tried on 2026-12-28 with `cargo run --example draw -- ../gpui-catalog`. That is not the same as drawing all of each one:

- **What paints itself.** An element that calls `window.paint_path` or lays out its own text has no `div`s. So the icons are missing, and with them the mark of a `Checkbox` and the arrows of a `Calendar`. So is what is written in an `Input`. If it holds other elements, those are drawn.
- **Images.**
- **Shadows** that are a list of `BoxShadow`, as the ones of a theme. The schema can't write them.
- What depends on the clock or on what a crate that is not read does, such as the days of a `Calendar`.

- **What `parse()` gives when its type is not written there** and the text is not a number. `text.parse::<Tree>()` is followed.

The ones of gpui-catalog have not been compared with the components compiled, only looked at. One that was written to be strange was: a knockout bracket that is made from a text, with a parser, a tree that calls itself, scores of seven segments and generic colors. In a window of GPUI and in the editor it looks the same.

The example says for each component what was left out. With a name, it writes its body: `cargo run --example draw -- ../gpui-catalog Button variant=outline`.
