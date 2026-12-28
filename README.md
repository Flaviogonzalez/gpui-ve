# gpui-ve

A visual editor for [GPUI](https://github.com/zed-industries/gpui). The goal is to build an interface by hand on a canvas and get readable Rust out of it.

There is no editor yet. What exists is the [schema](docs/schema.md): the one structure the editor will know, with which any catalog of components can be described. It is tried on `Button`, `Input`, `Select` and `Dialog` of two catalogs that are written very differently, [gpui-catalog](https://github.com/Flaviogonzalez/gpui-catalog) and [gpui-kit](https://github.com/longbridge/gpui-kit).

Descriptions don't have to be written by hand: the [reader](docs/reader.md) gets them from the code of gpui-catalog.

| Path | What it has |
| --- | --- |
| `src` | The schema, and the checks a description has to pass |
| `src/read` | The reader, which describes a catalog from its code |
| `catalogs` | The descriptions |
| `examples/read.rs` | Runs the reader, or compares it with a description written by hand |
| `examples/measures.rs` | Writes every length and layout, to compile them against GPUI |
| `examples/sample.rs` | Writes Rust from a description, to compile it against the real crates |

```sh
cargo test
cargo run --example sample -- catalogs/gpui-kit.json
cargo run --example measures
cargo run --example read -- ../gpui-catalog catalogs/gpui-catalog.json
```
