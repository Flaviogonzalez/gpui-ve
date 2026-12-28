# The editor

`editor` is a crate that opens a window to change a view: its layers at the left, the view in the middle, drawn by GPUI from its description and without compiling it, and what the selected node says at the right.

```sh
cargo run -p gpui-ve-editor -- ../my-app
cargo run -p gpui-ve-editor -- views/profile.json
```

It opens a project or one of its views. With nothing, it asks for the folder of a project.

The file has the view, which is a component with a body as in the [schema](schema.md), or a catalog whose first component is the view and the others are around it in the canvas. It is always saved as a catalog. It is checked first, and if something is wrong the window is not opened.

## How the code is organized

| Path | What it has |
| --- | --- |
| `document/` | What is being edited: the view, its file, what is selected, undo and redo. It doesn't know how it is shown |
| `canvas/` | Draws the document and changes it with the mouse |
| `project/` | The package that has the views: what is in it, and what it takes from its catalogs |
| `panels/` | The bar, the layers, the catalogs and the inspector, which are drawn from the document and keep nothing |
| `editor/` | The window that puts all together, the keyboard, saving, and what is asked of the project |
| `property.rs` | Each value that can be written in a field: how it is read and what it writes |
| `screen.rs` | The sizes a view can be made for |
| `style.rs` | Calls the style methods of GPUI by their name, and changes the ones of a node |
| `theme.rs`, `ui.rs` | The colors, and the pieces the panels are built with |

The canvas and the panels don't know each other. All changes go through `Document`, which refuses the ones that leave a view the schema says is wrong, and keeps how it was before to undo them.

## The project

A project is a package of Cargo: a folder with a `Cargo.toml` that has a `[package]`. Of a workspace, one of its packages is opened. A view that is opened by its file has the project of the nearest `Cargo.toml`, and without one it can still be changed.

The views are the JSON files of its `views` folder. The menu at the left of the bar has them, and also makes a new one, whose file is written when it is saved, and opens another project. What is not saved is asked for before leaving a view. In the panel of the screen, "Project" lists the types of `src` that can say the states of the view, without the ones that came from a catalog.

## Catalogs

The "Catalogs" tab has a card for each catalog of the project. A click on one opens the list of its components, with the ones that are already in the project first. The components that are around the view have a card of their own, and so do the ones written by hand in `src/components`, which need no catalog.

- "Add catalog" offers gpui-catalog, or another one: `owner/repo` of GitHub, the address of a git repository, a website, or a folder from the one of the project. It is written in `gpui-registry.toml`. If it can't be read, the file stays as it was. Nothing else is copied yet.
- "Install", at the end of a component, copies its code to `src` and adds the crates it needs to `Cargo.toml`. The project is not compiled.
- A click on one that is in the project puts it in the selected `div`, or in the nearest one that takes it.

[gpui-registry](https://github.com/Flaviogonzalez/gpui-registry) does what changes the project, so it has to be installed: `cargo install gpui-registry`. `GPUI_REGISTRY` can say where it is. The catalogs are only asked when the tab is opened, because they can be in another computer.

What a component can receive comes from the [reader](reader.md), which reads the code that is in the project, so a component that was changed there is described as it is now. It is read when the project is opened, and again when that code changes, or `gpui-registry.toml` or its lock. So a color that is changed in the theme of the project is seen at once in the canvas. A view only has the name of the component and what it gives it. Its panel has the texts, the options of a list and the ones that are yes or no, and names the rest. If the code stops having something the view uses, the view can still be opened and changed.

## The canvas

The canvas has no end. In it there are components: the view, which has a screen, and the ones that are around it. For the view, in the canvas there is a screen, in the screen the `div`s, one in another, and in them the texts. The screen is the window the view is made for, and the root of the body is what is in it.

- The wheel moves the canvas, and with Ctrl it gets nearer or farther, without moving what is under the pointer. Dragging with the middle button, or with the left one around the view, moves it too.
- Ctrl+0 shows it as big as it is, Ctrl+1 shows all of the screen, and Ctrl+= and Ctrl+- get nearer and farther. The bar at the bottom does the same.
- The size of the screen is saved in the view, as `screen`. It is not a style, so it is not part of the Rust of the view. A view that doesn't say it is shown in one of 1280 × 800.
- What doesn't fit in the screen is cut, as in a window.

What is around the screen is not part of the view. Each thing is a component of its own, with a name, and `at` says where it is, from the corner of the screen. Its text is light when it doesn't say its color, because the canvas is dark. The view can have copies of it, as said below. While it has none, dragging it into the screen puts there what it is made of, and it stops being apart.

## Components and their copies

"Make component", in the panel of a `div`, puts it under the screens as a component, and leaves a copy where it was. A copy only says the name of its component and what is different in it, so changing the component changes all of them.

- A component that has copies is dragged into the view as one more, and it stays where it was. "Put a copy in the view" does the same, after what there is, and it is how to make the first copy of something drawn in the canvas. Ctrl+D makes another one like the copy that is selected.
- A copy is one thing: what is in it can't be selected there. "Go to component" shows where it is changed.
- What the panel of a copy says is only of that copy, and it wins: its place, its size, its colors and the rest of its style. A `–` means that it is as in the component. What is in it is the same in all the copies, except for some texts.
- A text of a component can be of each copy: "Of each one", in its panel. Then the panel of a copy has a field for it, and the copies that don't say theirs have the one of the component. It is a property of the component, with a name from its first words. "The same" takes it out, with what the copies said.
- When a text goes out of its component, or a copy is detached, it is written as it was seen.
- "Detach" leaves a copy as a `div` like the others. Deleting the component does it with all of its copies, so nothing disappears from the view.
- A new name is written in all the copies. Two components can't have the same one.
- A component can have copies of others, but nothing goes in a copy of itself, however deep.
- A component doesn't know the state of the view. The data that the `div` used for its own style stays in the copy. If something in it uses data, or changes with the state, it can't be made a component, and the panel says why.

## States

A view is not always the same: it can be loading, ready or failed. In Rust that is an `enum`, so the editor reads it from the user's code and draws a screen for each variant, in the order of the code. It never writes that file, so a new state is written in Rust first.

```json
"states": { "file": "src/profile.rs", "type": "Profile" }
```

The file and the type are chosen in the panel of the view. The file is looked for from the folder of the view, and then from each one that has it, so it can be written from the root of the project. Another name for a `Result` or an `Option`, such as `type Saved = Result<(), Error>`, has two states.

All the screens are the same body, not copies of it. A `div` can be marked as changing by state, and then each thing in it is of one state. The rest is the same in all: changing it in one screen changes it in the others, which is why what is selected has an outline in each. What changes has a dashed violet one.

- What is put in a marked `div` is only of the state of its screen. Out of it, it is in all of them.
- Where a state has nothing yet, its name takes the space that another state has there. It can start from what another one has.
- The file is read again every second. A new variant is a new screen. One that is not in the code any more keeps its screen, at the end, until its design is deleted. One that was renamed is a new one and one that is gone, and the new one can start from the other.
- If the file can't be read, for example because it is half written, the panel says why and the states are the ones of the last time. When it could not be read since the view was opened, only the ones that have a design are drawn.

What is of a state can use its data. The `+` at the side of a property opens the data of the state that has its type, and the property is then connected to it: it shows `user.name` in place of a value, and the `×` takes it out.

| Property | Data |
| --- | --- |
| What a text says | A `String`, a number, a `bool` or a `char` |
| Visible | A `bool`. When it is false the element is not seen, and it still takes its space |
| Opacity | An `f32`, from 0 to 1 |
| Fill, and the color of the text and of the border | An `Hsla` or an `Rgba` |

- Nothing is converted: an `f64` is not offered for the opacity, and an `Option` or a date is not a text.
- What has no name in the variant is called as its type: `user` in `Ready(User)`, and `value` when it is a `String` or a number.
- What is in a `struct` is known when it is in the same crate. It is followed through its modules, `use`, re-exports and other names for a type, from the nearest `lib.rs` or `main.rs` that gets to the file. A `struct` of another crate, also of the same workspace, is only a name, and so is what a macro writes.
- A file that is half written says what it said the last time it was whole. If it never was since the view was opened, the panel says which one it is, and no data is marked as missing.
- A reference, a `Box`, an `Rc` or an `Arc` is the same as what it leads to.
- A private field is listed in the state, but the view can't use it.

The value is only known when the view is used. In the canvas a text is `{user.name}`, a color is purple, and what depends on a `bool` or an opacity is seen as if it had none.

When the code changes and the data is not there any more, or it has another type, or the element is moved to where it isn't, it is red and the panel says why. The rest of the view stays as it is.

What is around the view has no states, and is drawn over the screens if it is where one of them goes.

## Creating

| Key | Tool |
| --- | --- |
| F | A frame, which is a `div` with a color. A click makes one of 100 × 100, and dragging draws its size |
| T | A text, which can be written at once |
| V | Selecting, as usual |

What is created goes in the `div` that was pressed, in the place where something dropped there would go, or in the canvas if it is out of the screen. Ctrl+D makes another one like what is selected, and Delete takes it out. The view can't be deleted.

GPUI can't draw something bigger or smaller than it is, so each length of the styles is multiplied by the zoom before drawing (`style::scale`). The sides of a node are written without it.

## Locks

The padlock of a `div`, in the layers, says whether something else can be put in it. It is also "Children", in its panel. A locked one is closed; an open one is only seen under the pointer.

- What is dropped or drawn on a locked `div` goes in the nearest one around it that is open. If there is none, it can't be dropped there.
- What is in it can still be changed, put in another order, taken out or deleted.
- Each `div` has its own: the ones in a locked one can be open.
- It is saved in the view, as `locked`, and it is not part of the Rust.

## How it draws

- A `div` is a `div`, with its layout, its place and its style, in that order.
- `Layout::calls` and `Place::calls` say which methods of GPUI to call. The Rust that is exported is written from the same list, so it can't be different from what is drawn.
- Style methods are called by their name. GPUI lists the ones that take nothing. The ones that take a value are in `editor/src/style.rs`, and a test calls every method of the schema that takes a length.
- A view is drawn at rest, with the default value of each property. So the rules for `hover`, `active` and `focus_visible` are not applied.
- A component of a catalog is drawn by following its code with the values that the view gives it, as the [runner](runner.md) does. That is done in another thread, once for each set of values, and until it ends it is as it was before.
- A text property without a default is shown as `{name}`, and a slot as a dashed box with its name.

## What it doesn't draw yet

- What is put in a component of a catalog. Nothing can be put in them yet, so a `Button` has no text.
- Some of what those components have, such as the icons. The [runner](runner.md) says what and why, and the panel of the view names the components. When there is nothing to see in one, as in a `Popover` that is closed, there is a box with its name.
- Values of the theme in the style of a view.

What is described but can't be drawn, such as a style method that GPUI doesn't have, is written to the terminal and the rest is drawn.

## Selecting

A click selects the deepest node that can be seen at that point. Its outline is blue, with the name of the element. The outline of its container is orange and dashed, and says how it places its children: `flex row`, `grid, 3 columns` or `block`. A click out of the view selects nothing, and one on the name of the screen selects the root.

- A text is not a node, so a click on it selects the `div` it is in. A double click selects the text and starts writing it, and the layers select it too.
- Escape selects the container of what is selected. It is the way to reach one that is covered by its children. From the root of a component it selects nothing.

Each node is wrapped in an element that has the same layout as the one inside, and only writes down where it ends up (`editor/src/canvas/track.rs`). The marks are drawn over the view from that, so selecting doesn't move anything. A node is known by its path, which is its component and then its position in each of its containers: `[0, 0, 2]` is the third child of the first child of the view.

## The inspector

It depends on what is selected. The view shows the screen, with its template (window, laptop, tablet, phone and others) or its size. What is around it shows its name and where it is. A text shows what it says, because its size and its color are of the `div` it is in. A `div` shows its place, and after it all have the same sections:

| Section | What can be changed |
| --- | --- |
| Position | In order or absolute, with its sides. In a grid, its cell and how many it takes |
| Typography | Font, size, weight, italic, line height, alignment and decoration |
| Color | The one of the text |
| Background | Its color |
| Layout | Block, flex or grid, with what each one has. The width and the height: fixed, all of its container, or decided by the layout. The gaps, the margin and the padding |
| Border | Color, solid or dashed, and width |
| Appearance | Opacity, whether it is visible, overflow and corners |
| Shadow | One of the shadows of GPUI |

- A field takes `16`, `1rem`, `50%` or `auto`. Enter, Tab or a click somewhere else finish it, Escape leaves it as it was, and the arrows add or take one, or ten with Shift. What is not a value for it changes nothing.
- A color can be `#2c2c3f`, `rgb(44, 44, 63)` or `rgba(44, 44, 63, 0.5)`. It is shown as `rgba` when it has an opacity, and saved as `#rrggbbaa`.
- A line height without a unit is how many times the size of the text.
- Changing the layout moves the children at once. Their cells are kept if they fit in the new one.
- What the node says and has no control, such as a rule for `hover`, is shown under the rest, only to be read. Only the rules without conditions are changed.

There are many ways to say the same: `size` and `w`, or `text_sm` and `text_size`. The editor has no list of them. It calls the methods and looks at what they change in a style of GPUI, so it shows the value that wins, and when a new one is written it takes out what no longer does anything (`editor/src/style.rs`).

## Moving

Pressing and moving the pointer drags the node under it. If the pointer is inside what is already selected, that is what moves, so a container that is covered by its children is selected with Escape and then dragged. A text that is selected moves too, but only by order, because it has no place of its own. The view can't be moved.

While it is dragged, the container where it would go has the orange outline, and a blue guide shows the place. When there is no guide, dropping it changes nothing. Escape cancels it.

| Container | Guide | What is written |
| --- | --- | --- |
| Flex or block | A line between two children, across the direction | Its position in the order |
| Grid, over a free cell | The cells it takes | The column and the row |
| Grid, over a child | A line before or after it | Its position in the order, and the grid gives it the next free cell |
| Empty flex or block | All of it | Its position in the order |

- The pointer in the middle of a `div` means in it. Near one of its sides, along the direction of its container, it means beside it.
- A cell that is written stays where it is, and what has none flows around it. So a node can't be dropped on one that says its cell.
- What a node said about its cell is dropped when it leaves the grid, except for how many columns and rows it takes when it goes to another one.
- A node with an absolute place is not put in the order. It goes where it is dropped, at a distance in pixels from the same sides it already had.

Dropped out of the screen, a node becomes a component of its own. If its size came from its container, it keeps the one it had. A component is moved by its name too, and dropped in a `div` it goes back in.

The right side, the bottom and the corner of what is selected change its size, in pixels (`editor/src/canvas/resize.rs`).

The columns and the rows of a grid are not calculated here. While the button is pressed, each grid has an empty absolute element for each of them, and GPUI says where it is. What is absolute takes no part in the layout, so nothing moves (`editor/src/canvas/track.rs`). Where a node goes is decided in `editor/src/canvas/target.rs`, and the change to the body is `Component::move_node`, in the schema.

## Undo and saving

Ctrl+Z undoes any change, and Ctrl+Shift+Z or Ctrl+Y do it again. On a Mac they are with Cmd.

Ctrl+S, or Cmd+S on a Mac, writes the view to the file it was read from. Until then the title has a `•`, and closing the window asks what to do. The whole file is written again, so its spaces and line breaks change, and some defaults are written out.
