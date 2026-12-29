//! Rust that has nothing to do with the interface. The compiler says what it gives, and the
//! runner has to give the same.
//!
//! Each file has a function that gives lines, so what is wrong can be told from the rest.

// It is written as anyone could, and not as clippy would.
#![allow(clippy::all, dead_code, deprecated, unused, invalid_nan_comparisons)]

use super::{
    Runner,
    eval::{Exit, Machine},
    index::Index,
    native::NOWHERE,
    tests::program,
    value::At,
    value::Value,
};

/// What is of the whole process, as the hook of the panics, is only of one at a time.
static COMPILED: std::sync::Mutex<()> = std::sync::Mutex::new(());

macro_rules! cases {
    ($($name:ident),+ $(,)?) => {
        $(mod $name;)+
        $(
            #[test]
            fn $name() {
                let turn = COMPILED.lock().unwrap_or_else(|it| it.into_inner());
                let lines = $name::lines();
                drop(turn);
                compare(include_str!(concat!(stringify!($name), ".rs")), lines);
            }
        )+
    };
}

mod library;

cases!(
    any,
    cells,
    chars,
    parts,
    pointers,
    layouts,
    heaps,
    nets,
    paths,
    wraps,
    collections,
    convert,
    drops,
    format,
    hash,
    io,
    items,
    iterators,
    names,
    later,
    loom,
    numbers,
    operators,
    options,
    slices,
    tasks,
    text,
    threads,
    files,
    time,
    values,
);

/// The lines that the code of a case gives when it is followed.
fn followed(code: &str) -> Result<Vec<String>, String> {
    let program = program(&[("case", code)]).plain();
    let index = Index::new(&program.source);
    let call = syn::parse_str("crate::case::lines()").unwrap();
    let mut machine = Machine::new(&index);
    let found = machine.eval(&call, &At::new(&NOWHERE, None));
    let found = match found.and_then(|it| machine.values(&it)) {
        Ok(Some(found)) => found,
        Err(exit) => return Err(exit.reason().unwrap_or("it goes out".into())),
        _ => return Err("it is not known".into()),
    };
    let found = found.iter().map(|line| match line.read() {
        Value::Text(line) => line.to_string(),
        _ => "?".into(),
    });
    Ok(found.collect())
}

fn compare(code: &'static str, lines: Vec<String>) {
    let thread = std::thread::Builder::new().stack_size(Runner::STACK);
    let thread = thread.spawn(move || {
        let found = followed(code).unwrap();
        let mut wrong = Vec::new();
        for (index, line) in lines.iter().enumerate() {
            let found = found.get(index).map_or("nothing", |it| it);
            if found != line {
                wrong.push(format!("{index}: {line:?}, and not {found:?}"));
            }
        }
        let count = lines.len();
        assert!(
            wrong.is_empty(),
            "{} of {count}\n{}",
            wrong.len(),
            wrong.join("\n")
        );
    });
    if let Err(panic) = thread.unwrap().join() {
        std::panic::resume_unwind(panic);
    }
}

/// Prints the lines that a file gives, to look at one thing alone: `CASE=path cargo test one --
/// --ignored --nocapture`.
#[test]
#[ignore]
fn one() {
    let code = std::fs::read_to_string(std::env::var("CASE").unwrap()).unwrap();
    for line in followed(&code).unwrap() {
        println!("| {line}");
    }
}
