# gpui-ve

A visual editor for [GPUI](https://github.com/zed-industries/gpui). The goal is to build an interface by hand on a canvas and get readable Rust out of it.

The editor is just starting: a [window](docs/editor.md) opens the views of a project, where the elements can be dragged to another place and their layout and style changed, and components of a catalog can be added. Under it is the [schema](docs/schema.md): the one structure the editor will know, with which any catalog of components can be described. It is tried on `Button`, `Input`, `Select` and `Dialog` of two catalogs that are written very differently, [gpui-catalog](https://github.com/Flaviogonzalez/gpui-catalog) and [gpui-kit](https://github.com/longbridge/gpui-kit).

Descriptions don't have to be written by hand: the [reader](docs/reader.md) gets them from the code of gpui-catalog. The [runner](docs/runner.md) follows that code to know what each component looks like, without compiling it.

| Path | What it has |
| --- | --- |
| `src` | The schema, and the checks a description has to pass |
| `src/read` | The reader, which describes a catalog from its code |
| `src/run` | The runner, which follows the code of a component to draw it |
| `catalogs` | The descriptions |
| `editor` | The window |
| `views` | Views to try it with |
| `examples/read.rs` | Runs the reader, or compares it with a description written by hand |
| `examples/draw.rs` | Runs the runner, and says what it had to leave out |
| `examples/measures.rs` | Writes every length and layout, to compile them against GPUI |
| `examples/sample.rs` | Writes Rust from a description, to compile it against the real crates |

```sh
cargo test --workspace
cargo run -p gpui-ve-editor -- views/profile.json
cargo run --example sample -- catalogs/gpui-kit.json
cargo run --example measures
cargo run --example read -- ../gpui-catalog catalogs/gpui-catalog.json
cargo run --example draw -- ../gpui-catalog
```
