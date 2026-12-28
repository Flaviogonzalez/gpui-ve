# The editor

`editor` is a crate that opens a window to change a view: its layers at the left, the view in the middle, drawn by GPUI from its description and without compiling it, and what the selected node says at the right.

```sh
cargo run -p gpui-ve-editor -- views/profile.json
```

The file has one component with a body, as in the [schema](schema.md). It is checked first, and if something is wrong the window is not opened.

## How the code is organized

| Path | What it has |
| --- | --- |
| `document.rs` | What is being edited: the view, its file, what is selected, undo and redo. It doesn't know how it is shown |
| `canvas/` | Draws the document and changes it with the mouse |
| `panels/` | The bar, the layers and the inspector, which are drawn from the document and keep nothing |
| `editor/` | The window that puts all together, the keyboard, and saving |
| `property.rs` | Each value that can be written in a field: how it is read and what it writes |
| `screen.rs` | The sizes a view can be made for |
| `style.rs` | Calls the style methods of GPUI by their name, and changes the ones of a node |
| `theme.rs`, `ui.rs` | The colors, and the pieces the panels are built with |

The canvas and the panels don't know each other. All changes go through `Document`, which refuses the ones that leave a view the schema says is wrong, and keeps how it was before to undo them.

## The canvas

The canvas has no end. In it there is a screen, in the screen the `div`s, one in another, and in them the texts. The screen is the window the view is made for, and the root of the body is what is in it.

- The wheel moves the canvas, and with Ctrl it gets nearer or farther, without moving what is under the pointer. Dragging with the middle button, or with the left one around the view, moves it too.
- Ctrl+0 shows it as big as it is, Ctrl+1 shows all of the screen, and Ctrl+= and Ctrl+- get nearer and farther. The bar at the bottom does the same.
- The size of the screen is saved in the view, as `screen`. It is not a style, so it is not part of the Rust of the view. A view that doesn't say it is shown in one of 1280 × 800.
- What doesn't fit in the screen is cut, as in a window.

GPUI can't draw something bigger or smaller than it is, so each length of the styles is multiplied by the zoom before drawing (`style::scale`). The sides of a node are written without it.

## How it draws

- A `div` is a `div`, with its layout, its place and its style, in that order.
- `Layout::calls` and `Place::calls` say which methods of GPUI to call. The Rust that is exported is written from the same list, so it can't be different from what is drawn.
- Style methods are called by their name. GPUI lists the ones that take nothing. The ones that take a value are in `editor/src/style.rs`, and a test calls every method of the schema that takes a length.
- A view is drawn at rest, with the default value of each property. So the rules for `hover`, `active` and `focus_visible` are not applied.
- A text property without a default is shown as `{name}`, and a slot as a dashed box with its name.

## What it doesn't draw yet

- Components of a catalog. The file has no catalog, so a view that uses one is refused.
- Values of the theme.

What is described but can't be drawn, such as a style method that GPUI doesn't have, is written to the terminal and the rest is drawn.

## Selecting

A click selects the deepest node that can be seen at that point. Its outline is blue, with the name of the element. The outline of its container is orange and dashed, and says how it places its children: `flex row`, `grid, 3 columns` or `block`. A click out of the view selects nothing, and one on the name of the screen selects the root.

- A text is not a node, so a click on it selects the `div` it is in. A double click selects the text and starts writing it, and the layers select it too.
- Escape selects the container of what is selected. It is the way to reach one that is covered by its children. From the root it selects nothing.

Each node is wrapped in an element that has the same layout as the one inside, and only writes down where it ends up (`editor/src/canvas/track.rs`). The marks are drawn over the view from that, so selecting doesn't move anything. A node is known by its path, which is its position in each of its containers: `[0, 2]` is the third child of the first child of the root.

## The inspector

It depends on what is selected. The root shows the screen, with its template (window, laptop, tablet, phone and others) or its size. A text shows what it says, because its size and its color are of the `div` it is in. A `div` shows this:

| Section | What can be changed |
| --- | --- |
| Position | In order or absolute, with its sides. In a grid, its cell and how many it takes |
| Size | Width and height: fixed, all of its container, or decided by the layout |
| Layout | Block, flex or grid, with what each one has, the gaps and the padding |
| Typography | Size, weight, color and alignment |
| Styles | Opacity, whether it is visible, fill, overflow, radius and border |

- A field takes `16`, `1rem`, `50%` or `auto`. Enter, Tab or a click somewhere else finish it, Escape leaves it as it was, and the arrows add or take one, or ten with Shift. What is not a value for it changes nothing.
- Changing the layout moves the children at once. Their cells are kept if they fit in the new one.
- What the node says and has no control, such as a shadow or a rule for `hover`, is shown under the rest, only to be read. Only the rules without conditions are changed.

There are many ways to say the same: `size` and `w`, or `text_sm` and `text_size`. The editor has no list of them. It calls the methods and looks at what they change in a style of GPUI, so it shows the value that wins, and when a new one is written it takes out what no longer does anything (`editor/src/style.rs`).

## Moving

Pressing and moving the pointer drags the node under it. If the pointer is inside what is already selected, that is what moves, so a container that is covered by its children is selected with Escape and then dragged. A text that is selected moves too, but only by order, because it has no place of its own. The root can't be moved.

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

The columns and the rows of a grid are not calculated here. While the button is pressed, each grid has an empty absolute element for each of them, and GPUI says where it is. What is absolute takes no part in the layout, so nothing moves (`editor/src/canvas/track.rs`). Where a node goes is decided in `editor/src/canvas/target.rs`, and the change to the body is `Component::move_node`, in the schema.

## Undo and saving

Ctrl+Z undoes any change, and Ctrl+Shift+Z or Ctrl+Y do it again. On a Mac they are with Cmd.

Ctrl+S, or Cmd+S on a Mac, writes the view to the file it was read from. Until then the title has a `•`, and closing the window asks what to do. The whole file is written again, so its spaces and line breaks change, and some defaults are written out.
