//! Writes every style method that takes a length with each unit it accepts, and every layout and
//! place, to compile them against GPUI. Each is a function that adds it to a `div`.
//!
//! `cargo run --example measures > measures.rs`

use gpui_ve::{
    Absolute, Align, Cell, Direction, Flex, Grid, Justify, LENGTH_METHODS, Layout, Length, Place,
    Unit,
};

fn main() {
    println!("// Written by `cargo run --example measures`.");
    println!("use gpui::{{prelude::*, *}};");
    for (units, methods) in LENGTH_METHODS {
        for method in *methods {
            let calls = units.iter().map(|unit| match unit {
                Unit::Px => Length::Px(12.0),
                Unit::Rem => Length::Rem(1.5),
                Unit::Relative => Length::Relative(0.5),
                Unit::Auto => Length::Auto,
            });
            let calls: String = calls
                .map(|length| format!(".{method}({})", length.code()))
                .collect();
            write(&format!("style_{method}"), &calls);
        }
    }

    let gap = Some(Length::Px(10.0));
    use Direction::*;
    for direction in [Row, Column, RowReverse, ColumnReverse] {
        let flex = Flex {
            direction,
            gap_x: gap,
            gap_y: gap,
            ..Flex::default()
        };
        write(
            &format!("flex_{direction:?}").to_lowercase(),
            &Layout::Flex(flex).code(),
        );
    }
    use Justify::{Around, Between, Evenly};
    for justify in [
        Justify::Start,
        Justify::Center,
        Justify::End,
        Between,
        Around,
        Evenly,
    ] {
        let flex = Flex {
            justify: Some(justify),
            wrap: true,
            gap_x: gap,
            ..Flex::default()
        };
        write(
            &format!("justify_{justify:?}").to_lowercase(),
            &Layout::Flex(flex).code(),
        );
    }
    use Align::{Baseline, Stretch};
    for align in [Align::Start, Align::Center, Align::End, Baseline, Stretch] {
        let flex = Flex {
            align: Some(align),
            gap_y: gap,
            ..Flex::default()
        };
        write(
            &format!("align_{align:?}").to_lowercase(),
            &Layout::Flex(flex).code(),
        );
    }
    let grid = Grid {
        columns: 3,
        rows: Some(2),
        gap_x: gap,
        gap_y: gap,
    };
    write("grid", &Layout::Grid(grid).code());

    let cell = Cell {
        column: Some(2),
        row: Some(2),
        column_span: 2,
        row_span: 1,
    };
    write("cell", &Place::Cell(cell).code());
    let (top, left) = (Some(Length::Px(20.0)), Some(Length::Relative(0.5)));
    write(
        "absolute",
        &Place::Absolute(Absolute {
            top,
            left,
            ..Absolute::default()
        })
        .code(),
    );
}

fn write(name: &str, calls: &str) {
    println!("pub fn {name}(element: Div) -> Div {{ element{calls} }}");
}
