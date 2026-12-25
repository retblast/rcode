use std::path::PathBuf;

use gio::prelude::*;
use gtk::prelude::*;
use gtk4 as gtk;

use crate::app::window::build_window;
use crate::config::settings::AppSettings;
use crate::error::Result;

pub const APP_ID: &str = "io.github.retblast.rcode";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchMode {
    Simple { file: PathBuf },
    Complex { root: Option<PathBuf> },
}

pub fn parse_launch_mode(arg: Option<PathBuf>) -> LaunchMode {
    let Some(path) = arg else {
        return LaunchMode::Complex { root: None };
    };
    if path.is_file() {
        LaunchMode::Simple { file: path }
    } else if path.is_dir() {
        LaunchMode::Complex { root: Some(path) }
    } else {
        LaunchMode::Simple { file: path }
    }
}

pub fn run() -> Result<()> {
    gio::resources_register_include!("rcode.gresource")
        .map_err(|err| crate::error::Error::resource(err.to_string()))?;

    let app = gtk::Application::builder()
        .application_id(APP_ID)
        .flags(gio::ApplicationFlags::HANDLES_COMMAND_LINE)
        .build();

    app.connect_command_line(|application, cmd| {
        let args = cmd.arguments();
        let target = args.get(1).map(PathBuf::from);
        let mode = parse_launch_mode(target);
        let settings = AppSettings::load();
        let window = build_window(application, settings, mode);
        window.present();
        glib::ExitCode::SUCCESS.into()
    });

    let _code = app.run();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_launch_parse_mode_for_none_dir_and_file() {
        assert_eq!(parse_launch_mode(None), LaunchMode::Complex { root: None });

        let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
        assert_eq!(
            parse_launch_mode(Some(cwd.clone())),
            LaunchMode::Complex { root: Some(cwd) }
        );

        let cargo = PathBuf::from("Cargo.toml");
        assert_eq!(
            parse_launch_mode(Some(cargo.clone())),
            LaunchMode::Simple { file: cargo }
        );
    }
}
