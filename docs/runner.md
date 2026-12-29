# The runner

It says what a component of a catalog looks like, by following its code instead of compiling it. The [reader](reader.md) says what a component can receive, and this gives it something: it takes the call that a view would have, such as `Button::new("save").variant(ButtonVariant::Outline)`, and follows it through the builder and `render`, down to the `div`s. The result is a body of the [schema](schema.md), with everything already decided, so the editor draws it like any other. It is only for drawing: the view keeps the name of the component and what it gives it.

It follows the values and not only the types. So the thumb of a `Switch` that is on is where it should, and an `Avatar` has the initials that its own function gets from the name.

## What it knows by itself

Only what is not in the code of the project, because it is of GPUI or of the standard library (`src/run/native/`): `div`, lengths and colors, the style methods, `child`, `when`, `hover`, the globals and the entities, and from the standard library the numbers, texts, collections, iterators, `Option` and `Result`, cells and locks, `Rc`, `fmt`, paths and times. What is not there, nor in the part of the standard library that is written in Rust (`src/run/std/`), is not known, and what depends on it is left out.

Nothing of a catalog is there. **A theme is not of GPUI**, so there is no rule for it. In gpui-catalog it is a `struct` that its code keeps in a global, and `Theme::read(cx)` is a function that is followed like the rest. A catalog that keeps its colors in another way, or has no theme, needs nothing else.

What is in the globals is what the application leaves there when it starts. gpui-registry writes that in `crate::registry::init`, so that function is followed first. A global that nobody set has its default value.

The macros written with `macro_rules!` are expanded before reading, for the reader too (`src/read/macros.rs`).

## How it follows Rust

These decisions are under everything else.

- **A number has its type.** `250u8.wrapping_add(10)` is 4, `7 / 2` is 3, and an `f32` is written as an `f32`. A `1` alone has none until it meets one that does. An operation that goes out of its type is a panic, as in a debug build. When the type is not known, neither is what it gives. What a method of a number does is done by the real type (`src/run/native/whole.rs` and `float.rs`), so `leading_zeros`, `rotate_left` or `to_be_bytes` are the ones of that width. One that nothing gives a type to is an `i32`, as in Rust. A `u128` is kept by its bits.
- **A text knows if it is a `&str`, a `String` or a `SharedString`.** They are the same letters for everything, except for who asks for the type: an `Any`, a `TypeId`, or which `impl` of a trait it is (`src/run/native/any.rs`). A `dyn Any` is asked by the type that its value has, and when nobody says for what type it is asked, the answer is not known.
- **A `&mut` is a place**, which is read and written where it is: a name, a field, one of a list, a key of a map or what a `Some` has. The other references are the value itself, because nothing can change while they are there. What is `Copy` is another one when it goes somewhere else, and an `Rc` is the same one.
- **An iterator is lazy.** It is asked for one value at a time, so one that doesn't end can be followed, and what a closure does happens when it would.
- **The type that is waited for goes down.** `parse`, `collect`, `into`, `sum` and `Default::default()` do one thing or another by the type that they are asked for. That comes from a `let`, a field, what a function gives or a `::<T>`. When a `let` doesn't say it, the rest of its block is read until something does: a field it goes to, an argument, what is returned, a comparison (`src/run/later.rs`). It is not an inference: it takes the first place that says it, and doesn't put together what several say.
- **Who has each thing is counted.** When nobody has a value any more, its `drop` is followed: at the end of the statement, or of the block, with the last name first (`src/run/gone.rs`). For that, a name whose value goes somewhere else stops having it. It is only done when the code has an `impl Drop` or asks how many there are of an `Rc`, because in the rest nobody would notice.
- **A hash is the one of the program.** Each value gives a hasher the same calls that Rust would make, so one that the code writes, or a `DefaultHasher`, ends in the same number (`src/run/native/hash.rs`). What changes each time that the program runs doesn't change here: a `RandomState` has always the same keys, and a `HashMap` is gone through in the order that it was filled.
- **Reading and writing is only done in memory.** All of `std::io` goes through one read or one write, and the readers and writers of the code are asked by theirs (`src/run/native/io.rs`). What the program would print goes nowhere, and the standard input is empty.
- **An `async` stops where it waits and goes on from there.** It can only wait in its own body, so only what is around the `.await` keeps where it was: the statement of a block, the turn of a loop, the arm of a `match`, and what the same expression had already (`src/run/wait.rs`). Nothing runs an `async` by itself: the code that is followed has to ask for it, and what `cx.spawn` is given is not followed.
- **A pointer is a number.** Each thing that has a pointer to it gets a room, very far from the others, and the number says which room it is and how many bytes into it (`src/run/memory.rs`). So it can be added to, compared, marked in its lowest bits or mixed with another one, as in Rust. It doesn't keep what it leads to: only `Box::into_raw`, `Rc::into_raw` and the like do. What `alloc` gives has nothing until it is written, and what is there can be asked as another type: it goes to bytes and back, with the sizes and the places of the fields that the compiler gives today on 64 bits (`src/run/layout.rs`). What can't be bytes, as a `String`, can only be asked as what it is.
- **What the standard library has that is only Rust is written in Rust** (`src/run/std/`), and it is followed with the code that uses it: the addresses of `std::net`, `Wrapping` and `Saturating`, `CString` and `CStr`, `ControlFlow`, `Backtrace`, the types of C. It is a crate called `std` that is never compiled, with less than the real one. What is not in it is what the runner knows by itself, or is not known.
- **A thread is a thread, but only one goes at a time.** It can wait inside of any function that it calls, so each one is followed in a thread of the machine with its own stack, and it goes on until it waits: then the turn is of the next one (`src/run/threads.rs`). So the order is always the same. What waits asks again each time that it has the turn, and when nobody can go on the clock goes to the first one that sleeps, so a `sleep` takes no time. When nobody sleeps either, the program would never end, and that is what is said. Channels, `Barrier`, `Condvar`, `Once` and `std::thread` are written in Rust over that.
- **A panic carries what it says** up to who catches it, with the `drop`s on its way, the hook, and the locks that it leaves poisoned. When nobody does, the component is not drawn and its note has the text. An index that a list doesn't have, a division by zero or an `unwrap` of nothing are panics with the words of Rust. A `RefCell` says that it is borrowed only in code that asks for it with `try_borrow` or `try_borrow_mut`: in the rest nobody looks at who has it.
- **Files are in memory, and beneath are those of the project, only to be read** (`src/run/disk.rs`). `fs::read_to_string("assets/list.txt")` gives what that file has. What is written, moved or removed is so for the component, each time that it is drawn, and never in the disk. Outside of the project there is nothing. `std::fs` is written in Rust over that, as `std::env` and `std::process`: a variable is only there if the code sets it, a program is never found, and a connection never gets to the network.

- **A macro of the library is never something of the code with its name.** A local called `vec` doesn't hide `vec![1]`.

The compiler is the judge of all this. The files of `src/run/cases/` are Rust that has nothing to do with an interface, and each one gives some lines. `cargo test` compiles them and also follows them, and the lines have to be the same. Those of `src/run/cases/library/` go through the standard library, a module after the other.

The clock starts at zero, and only goes on when everybody waits or gives the turn to someone else.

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
- **Who calls a `#[track_caller]`.** `Location::caller()` is the place where it is written.
- **A file of more than 1 MiB.**
- What a `Drop` does in the middle of a statement, which is followed when the statement ends.
- **The pointer to the letters of a text**, as `text.as_ptr()`. The one of `text.as_bytes()` is followed.
- **How much room there is, and where each thing falls in it.** A `VecDeque` gives all that it has as its first slice, and a slice of a list doesn't know where in the list it was.
- **A `LazyCell` or a `ManuallyDrop` seen from outside.** The first one made by `default()` already has its value, and the second one is written as what it has.
- **What `parse()` gives when its type is not written there** and the text is not a number. `text.parse::<Tree>()` is followed.

The ones of gpui-catalog have not been compared with the components compiled, only looked at. One that was written to be strange was: a knockout bracket that is made from a text, with a parser, a tree that calls itself, scores of seven segments and generic colors. In a window of GPUI and in the editor it looks the same. So does a cloth that is woven by multiplying matrices whose sizes are `const` generics, and a flame graph whose bars are written by the `Drop` of its guards, a ring that shares keys by their hash, a file of bytes with a picture inside, tasks that share a door while a clock goes on, a world whose things have parts of any type, an allocator that keeps texts and points in one piece of memory, a map of the ways that addresses of a network go, a line of stations that are threads, where one falls with the book of all in its hands, a journal that walks a folder of its project and writes in a file what it sees, and a seal that is drawn from the 128 bits of the hash of a text.

The example says for each component what was left out. With a name, it writes its body: `cargo run --example draw -- ../gpui-catalog Button variant=outline`.
