//! Opens a project or a view in the editor: `cargo run -p gpui-ve-editor -- my-app`. Without one,
//! it asks for the folder of a project.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use gpui::{
    App, AppContext, AsyncApp, Bounds, PathPromptOptions, TitlebarOptions, WindowBounds,
    WindowOptions, px, size,
};
use gpui_ve_editor::{Document, Editor, notes};

fn main() -> ExitCode {
    let path = std::env::args_os().nth(1).map(PathBuf::from);
    let document = match path.as_deref().map(open).transpose() {
        Ok(document) => document,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };

    gpui_platform::application().run(move |cx: &mut App| {
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.spawn(async move |cx| {
            let shown = match document {
                Some(document) => Ok(Some(document)),
                None => choose(cx).await,
            };
            let shown = match shown {
                Ok(Some(document)) => show(document, cx).await,
                Ok(None) => cx.update(|cx| {
                    cx.quit();
                    Ok(())
                }),
                Err(error) => Err(error),
            };
            if let Err(error) = shown {
                eprintln!("{error}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
    ExitCode::SUCCESS
}

fn open(path: &Path) -> Result<Document, String> {
    let document = Document::open_any(path);
    let document = document.map_err(|error| format!("{}: {error}", path.display()))?;
    for note in notes(document.components()) {
        eprintln!("{}: {note}", path.display());
    }
    Ok(document)
}

/// Nothing when the user doesn't choose one.
async fn choose(cx: &mut AsyncApp) -> Result<Option<Document>, String> {
    let chosen = cx.update(|cx| {
        cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Open project".into()),
        })
    });
    let Ok(chosen) = chosen.await else {
        return Ok(None);
    };
    let paths = chosen.map_err(|error| error.to_string())?;
    let path = paths.and_then(|paths| paths.into_iter().next());
    path.as_deref().map(open).transpose()
}

async fn show(document: Document, cx: &mut AsyncApp) -> Result<(), String> {
    let window = cx.update(|cx| {
        let bounds = Bounds::centered(None, size(px(1280.), px(760.)), cx);
        let title = document.component().name.clone();
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            titlebar: Some(TitlebarOptions {
                title: Some(title.into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        cx.open_window(options, |window, cx| {
            cx.new(|cx| Editor::new(document, window, cx))
        })
    });
    let window = window.await;
    window.map_err(|error| format!("the window didn't open: {error:#}"))?;
    Ok(())
}
