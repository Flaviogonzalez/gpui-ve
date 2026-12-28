//! Reads the components of the project, and follows their code to know what they look like.
//!
//! It has a thread of its own, because what is read of the code can't go to another one, and
//! reading it again each time would be slow.

use std::io;
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::thread;

use gpui_ve::{Component, Drawn, Program, Runner};

use super::registry;
use crate::document::Wanted;

/// The thread ends with the last one of these.
#[derive(Clone, Debug)]
pub struct Painter(Sender<Ask>);

struct Ask {
    wanted: Vec<Wanted>,
    painted: Sender<(Wanted, Drawn)>,
}

impl Painter {
    /// `code` is the folder of the code, and `kinds` the folders in it that have components.
    pub(super) fn open(code: PathBuf, kinds: Vec<String>) -> io::Result<(Vec<Component>, Self)> {
        let (ask, asked) = channel();
        let (tell, told) = channel();
        let thread = thread::Builder::new()
            .name("painter".into())
            .stack_size(Runner::STACK);
        thread.spawn(move || {
            let program = match Program::open(&code, &[registry::START.0]) {
                Ok(program) => program,
                Err(error) => {
                    tell.send(Err(error)).ok();
                    return;
                }
            };
            let mut components: Vec<Component> = Vec::new();
            for kind in kinds {
                for component in program.describe(&kind).0 {
                    if !components.iter().any(|it| it.name == component.name) {
                        components.push(component);
                    }
                }
            }
            tell.send(Ok(components)).ok();
            paint(program, asked);
        })?;
        let ended = || io::Error::other("the reader stopped");
        let components = told.recv().map_err(|_| ended())??;
        Ok((components, Self(ask)))
    }

    /// It waits until all of them are known.
    pub fn paint(&self, wanted: Vec<Wanted>) -> Vec<(Wanted, Drawn)> {
        let (painted, all) = channel();
        // If the thread is not there any more, nothing is painted.
        self.0.send(Ask { wanted, painted }).ok();
        all.iter().collect()
    }
}

fn paint(program: Program, asked: Receiver<Ask>) {
    let program = program.plain();
    let runner = Runner::new(&program, registry::START.1);
    for Ask { wanted, painted } in asked {
        for wanted in wanted {
            let drawn = runner.draw(&wanted.component, &wanted.given);
            painted.send((wanted, drawn)).ok();
        }
    }
}
