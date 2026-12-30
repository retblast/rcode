use std::path::PathBuf;

use gpui::{AppContext, Bounds, WindowBounds, WindowOptions, px, size};

use crate::app::workspace::Workspace;
use crate::config::settings::AppSettings;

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

pub fn run() {
    let arg = std::env::args_os().nth(1).map(PathBuf::from);
    let mode = parse_launch_mode(arg);
    let settings = AppSettings::load();

    gpui_platform::application()
        .with_assets(meniscus_ui::icons::Assets)
        .run(move |cx| {
            let bounds = Bounds::centered(None, size(px(1360.0), px(860.0)), cx);
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: None,
                window_min_size: Some(size(px(560.0), px(400.0))),
                ..Default::default()
            };
            let mode_for_win = mode.clone();
            let settings_for_win = settings.clone();
            cx.open_window(options, move |window, cx| {
                cx.new(|cx| Workspace::new(window, settings_for_win, mode_for_win, cx))
            })
            .detach();
        });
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
