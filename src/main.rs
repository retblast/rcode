mod accent;
mod app;
mod config;
mod editor;
mod error;
mod tabs;
mod terminal;
mod ui;
mod workspace;

fn main() -> std::process::ExitCode {
    match app::launch::run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("rcode: {err}");
            std::process::ExitCode::FAILURE
        }
    }
}
