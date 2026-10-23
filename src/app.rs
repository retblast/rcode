use std::path::PathBuf;

use gtk4::prelude::*;

use crate::settings;
use crate::window;

/// The usage mode of the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum UsageMode {
	/// One document, no project chrome.
	Simple,
	/// Full project workspace.
	#[default]
	Complex,
}

/// Decide the usage mode from the command line arguments.
///
/// The first argument that exists decides. A file opens in Simple mode.
/// A directory opens in Complex mode. No usable argument falls back to
/// Complex. The fallback will come from the dconf setting once the
/// settings are wired into the mode switch.
pub fn detect_mode(args: &[PathBuf]) -> UsageMode {
	for arg in args {
		if arg.is_file() {
			return UsageMode::Simple;
		}
		if arg.is_dir() {
			return UsageMode::Complex;
		}
	}
	UsageMode::Complex
}

pub fn run(mode: UsageMode) -> glib::ExitCode {
	let application = gtk4::Application::builder()
		.application_id(settings::APP_ID)
		.build();
	application.connect_activate(move |app| {
		load_style();
		let window = window::RcodeWindow::build(app, mode);
		window.present();
	});
	application.run()
}

/// Load the design stylesheet once per process.
fn load_style() {
	static ONCE: std::sync::Once = std::sync::Once::new();
	ONCE.call_once(|| {
		let provider = gtk4::CssProvider::new();
		provider.load_from_resource("/io/github/retblast/rcode/style.css");
		gtk4::style_context_add_provider_for_display(
			&gtk4::gdk::Display::default().expect("no display"),
			&provider,
			gtk4::STYLE_PROVIDER_PRIORITY_APPLICATION,
		);
	});
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::fs;
	use std::path::PathBuf;

	fn temp_path(name: &str) -> PathBuf {
		let base = std::env::temp_dir();
		let unique = format!("rcode-test-{}-{}", std::process::id(), name);
		let path = base.join(unique);
		let _ = fs::remove_dir_all(&path);
		path
	}

	#[test]
	fn no_args_defaults_to_complex() {
		assert_eq!(detect_mode(&[]), UsageMode::Complex);
	}

	#[test]
	fn missing_path_defaults_to_complex() {
		let missing = temp_path("missing");
		assert_eq!(detect_mode(&[missing]), UsageMode::Complex);
	}

	#[test]
	fn file_arg_selects_simple() {
		let dir = temp_path("file-arg");
		fs::create_dir_all(&dir).unwrap();
		let file = dir.join("main.py");
		fs::write(&file, b"x = 1\n").unwrap();
		assert_eq!(detect_mode(&[file]), UsageMode::Simple);
		let _ = fs::remove_dir_all(&dir);
	}

	#[test]
	fn dir_arg_selects_complex() {
		let dir = temp_path("dir-arg");
		fs::create_dir_all(&dir).unwrap();
		assert_eq!(detect_mode(&[dir.clone()]), UsageMode::Complex);
		let _ = fs::remove_dir_all(&dir);
	}

	#[test]
	fn first_existing_path_wins() {
		let dir = temp_path("first-wins");
		fs::create_dir_all(&dir).unwrap();
		let file = dir.join("a.txt");
		fs::write(&file, b"").unwrap();
		let file_first = vec![file, dir.clone()];
		assert_eq!(detect_mode(&file_first), UsageMode::Simple);
		let dir_first = vec![dir.clone(), dir.join("a.txt")];
		assert_eq!(detect_mode(&dir_first), UsageMode::Complex);
		let _ = fs::remove_dir_all(&dir);
	}
}
