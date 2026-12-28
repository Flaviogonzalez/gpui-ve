# The schema

Catalogs differ in names, in how a property is written and in where state lives. The editor should not know any of that. It knows one structure, and each catalog is described with it.

A component has up to three parts:

| Part | What it says | Who needs it |
| --- | --- | --- |
| Contract (`properties`, `commands`) | What the component is | The editor's panels |
| `code` | How each property is written in Rust | The export |
| `body` | The elements it is made of | The canvas |

A component of a catalog has `code`. A view made in the editor has a `body`, and its code is generated. A component can have both: then it is exported as a call, and can also be drawn. With `code` alone it is opaque: it can be used and exported, but drawing it needs its compiled version, or a box in its place.

## Contract

Each property is one of five kinds, and the editor has one way to edit each:

| Kind | What it is | Examples |
| --- | --- | --- |
| `value` | Data that goes in | `disabled`, `variant`, `options` |
| `event` | Something reported out | `on_click`, `on_change` |
| `slot` | A place for other elements | `children`, `trigger` |
| `style` | GPUI's style methods | |
| `state` | What the view has to keep between renders | `Entity<TextInput>`, `DialogHandle` |

A `value` is an `id`, `text`, `bool`, `integer`, `number`, `length`, `duration`, `color`, a `choice` of a closed list, or a `list`.

A length keeps its unit: `{ "px": 200 }`, `{ "rem": 1.5 }`, `{ "relative": 0.5 }` (half of the container) or `"auto"`. The type says which ones fit, as GPUI does: a property that takes `Pixels` is `{ "length": ["px"] }`, and one that takes `Length` accepts the four. A duration is `{ "ms": 300 }`, and a color is `"#rrggbb"`, or `"#rrggbbaa"` with its opacity. In a style, the font is a text: `{ "font_family": { "text": "Inter" } }`.

An item of a list is described like a component, with its own properties, but it only has values and slots. So the label of a tab can be any element. A property of type `nested` is a list of more items like the one it is in, to any depth, as in a tree:

```json
{ "name": "items", "kind": "value", "type": { "list": [
  { "name": "label", "kind": "value", "type": "text", "required": true },
  { "name": "icon", "kind": "slot" },
  { "name": "children", "kind": "value", "type": "nested" }
] } }
```

A list of plain values, such as colors, has items with one property, `value`.

`commands` are what a handler can ask of the component, such as `open`.

A view made in the editor also has `screen`, the size in pixels of the window it is made for: `{"width": 1280, "height": 800}`. It is only for the editor, and the Rust of the view doesn't have it. A component that is around the view in the canvas has `at`, its distance from the corner of the screen: `{"x": 1400, "y": 200}`.

It can also have `states`, the type of the user's code that says in which state it is: `{"file": "src/profile.rs", "type": "Profile"}`. The variants are not saved, because the code already says them. In the body, a `div` with `"by_state": true` has children that are only of one state, with the condition `{ "state": "Ready" }`, or of all, without it. Nothing else can have that condition, and what changes with the state can't be inside something that already does. What is of a state can use its data, by its path from the variant: a text is `{ "data": "user.name" }`, a style method takes `{ "bg": { "data": "user.color" } }`, and a condition is `{ "data": "user.is_admin" }`, or `{ "not": … }` for when it doesn't hold. `check` can't tell if it exists, because that is said by the code. These states are not the properties of the kind `state`, which are what a component asks the view to keep.

The contract does not try to make the `Button` of two catalogs the same. What they share is the kinds, so a catalog keeps everything that is its own.

## Code

`create` is the expression that creates the component, and `write` says how each property is added to it:

| `as` | For | Example |
| --- | --- | --- |
| `argument` | value, slot | `Button::new({id})` |
| `method` | value, event | `.disabled({value})`, `.on_click({handler})` |
| `options` | choice | `primary` is `.variant(ButtonVariant::Primary)` in one catalog and `.primary()` in the other |
| `flag` | bool | `.outline()`, only when it is true |
| `items` | list | `.option({item})` for each one, or `.items(vec![{items}])` for all |
| `nested` | nested list | The same, inside of an item |
| `child` | slot | `.child({element})` |
| `builder` | slot | `.content(move \|content, _, _\| content{children})` |
| `subscribe` | event | `InputEvent::Change`, emitted by a state |
| `keep` | state | The type of the field, and the expression that creates it |

An option or a list can also be an argument, when `create` has a place for it.

`items` also has an `item`, which is the code of each one: its own `create` and `write`, with the same rules as a component.

`on` names the state that receives a property, for those that are not written on the component. This is what absorbs the largest difference between the two catalogs: the options of a `Select` are methods of the component in gpui-catalog, and arguments of its state in gpui-kit.

## Body

A tree of nodes. Each one is a `div` or a component of the catalog, with its properties, layout, place, style and slots. Style rules use the names of GPUI's methods and apply in order, each under its conditions:

```json
{ "if": [{ "is": ["variant", "primary"] }, "hover"], "apply": [{ "bg": { "theme": "color.primary", "opacity": 0.9 } }] }
```

The style that the user gives to the component goes on the root, after these rules.

### Layout and place

`layout` is how a `div` places its children, and `place` is where a node goes when the order doesn't decide it:

```json
{
  "element": "div",
  "layout": { "grid": { "columns": 3, "gap_x": { "px": 8 } } },
  "slots": { "children": [
    { "node": { "element": "div", "place": { "cell": { "column": 2, "column_span": 2 } } } }
  ] }
}
```

- `layout` is `flex` or `grid`. Without it, the `div` is a block.
- `place` is a `cell` of a grid, or `absolute`, with the distance to the sides of the container.

GPUI writes all of this as style methods, but here they are apart, because the canvas needs them to know which guides to show and what to write when something is dropped. So `check` reports a `flex`, `gap_2` or `left` in the style of a `div`. A component decides its own layout, so it can't have one, but its style can still have a `gap`.

What is not here is where an element ends up. That depends on the window, on its siblings and on the text, so the canvas has to ask GPUI after each render. The position of something loose on the canvas, outside of any view, is data of the editor and doesn't belong here either.

## How it is checked

`Catalog::check` finds names that lead nowhere: a property with no code, an option that doesn't exist, a hole in a template that nothing fills. It also finds a length in a unit that the method doesn't take, a cell that is not in a grid or doesn't fit in it, and a component that is made of itself.

It can't tell whether the Rust in the templates is true. For that, `examples/sample.rs` writes a view with every property, option, event, slot and command, which has to compile against the real crates. It did on 2026-12-27, with gpui-kit 1.1.0 and the commit of gpui-catalog in its description. This is done by hand: no test runs it yet.

`examples/measures.rs` does the same for every style method that takes a length, with each of its units, and for the layouts and places. It compiles with gpui 0.3.0. In a render of a row, a column, a grid cell and an absolute element, each one was where it should.

The body is not covered by that. Only one is written, the `Button` of gpui-catalog, and only its names are checked. Nothing has compared it with the real one. The editor doesn't use it: it gets the bodies from the code, with the [runner](runner.md).

## Where it bends

What the eight components showed:

- **Five kinds were not enough.** Opening a dialog is not a property, so `commands` was added.
- **What a state receives is only a starting value.** The state is created once. If the placeholder of an `Input` depends on something that changes, the change is not seen. The editor has to forbid it, or call a setter that the schema doesn't describe.
- **A `builder` slot can't borrow the view.** The content of gpui-kit's `Dialog` is a closure that outlives the render. The states used inside have to be cloned before it, and its handlers need a weak reference to the view. The schema marks these slots, but the sample only puts text in them.
- **Two components can use different types with one name.** gpui-catalog has two `InputEvent`, one for `Input` and one for `Textarea`. A view with both needs an alias for one of them, which the export will have to add.
- **The same style method can mean something else.** `Dialog::w` in gpui-kit replaces GPUI's and only takes pixels. The schema assumes that style methods are always GPUI's.

## What it can't describe

- Events that return something, such as `on_ok` of gpui-kit's `Dialog`, whose `bool` decides whether it closes.
- Components that are opened from code instead of being in the tree, such as `window.open_dialog`.
- Properties with a type of the catalog or of GPUI: icons, a `FocusHandle`, custom variants.
- Options with a value other than their label in gpui-kit's `Select`, which need a type that implements a trait.
- A layout that depends on a property, such as a toolbar that can be vertical. It takes two `div`, each with its `if`.
- Columns of different sizes in a grid. GPUI's methods only give their number, so that is a `flex`.
- An optional value whose `None` means something, such as a timeout that never ends.
- In a body, a value that is computed. The `Button` of gpui-catalog takes its accessible name from the text of its children, and that is missing from its body.

These are left out of the descriptions, along with less used properties of gpui-kit.
