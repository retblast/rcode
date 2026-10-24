//! Project run support: detect how a project runs and expose a
//! command for the Run button.
//!
//! The button greys out when no known project file exists
//! (features.md item 8 design: "Run" is inactive unless wired up).

use std::path::Path;

use gtk4::prelude::*;
use glib::subclass::types::ObjectSubclassIsExt;

/// How a project at a root runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunCommand {
	pub program: String,
	pub args: Vec<String>,
}

/// Detect the run command for a project root. None when the project
/// type is not supported yet and the button must grey out.
pub fn detect(root: &Path) -> Option<RunCommand> {
	let files = [
		"Cargo.toml",
		"meson.build",
		"pyproject.toml",
		"package.json",
	];
	for name in files {
		if root.join(name).is_file() {
			return Some(match name {
				"Cargo.toml" => RunCommand {
					program: "cargo".to_string(),
					args: vec!["run".to_string()],
				},
				"meson.build" => RunCommand {
					program: "meson".to_string(),
					args: vec![
						"compile".to_string(),
						"-C".to_string(),
						"build".to_string(),
					],
				},
				"pyproject.toml" => RunCommand {
					program: "python".to_string(),
					args: vec!["-m".to_string(), "app".to_string()],
				},
				"package.json" => RunCommand {
					program: "npm".to_string(),
					args: vec!["start".to_string()],
				},
				_ => unreachable!("matched from the list above"),
			});
		}
	}
	None
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::fs;
	use std::path::PathBuf;

	fn temp_project(name: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!("rcode-run-test-{}-{}", std::process::id(), name));
		let _ = fs::remove_dir_all(&dir);
		fs::create_dir_all(&dir).unwrap();
		dir
	}

	#[test]
	fn cargo_project_runs_with_cargo_run() {
		let dir = temp_project("cargo");
		fs::write(dir.join("Cargo.toml"), b"[package]\n").unwrap();
		let command = detect(&dir).expect("cargo project");
		assert_eq!(command.program, "cargo");
		assert_eq!(command.args, ["run"]);
		let _ = fs::remove_dir_all(&dir);
	}

	#[test]
	fn meson_project_runs_with_meson_compile() {
		let dir = temp_project("meson");
		fs::write(dir.join("meson.build"), b"project('x')\n").unwrap();
		let command = detect(&dir).expect("meson project");
		assert_eq!(command.program, "meson");
		let _ = fs::remove_dir_all(&dir);
	}

	#[test]
	fn pyproject_runs_with_python() {
		let dir = temp_project("pyproject");
		fs::write(dir.join("pyproject.toml"), b"[project]\n").unwrap();
		let command = detect(&dir).expect("pyproject project");
		assert_eq!(command.program, "python");
		let _ = fs::remove_dir_all(&dir);
	}

	#[test]
	fn unknown_project_greys_the_button_out() {
		let dir = temp_project("unknown");
		fs::write(dir.join("README.md"), b"nothing here\n").unwrap();
		assert_eq!(detect(&dir), None);
		let _ = fs::remove_dir_all(&dir);
	}

	#[test]
	fn empty_directory_greys_the_button_out() {
		let dir = temp_project("empty-run");
		assert_eq!(detect(&dir), None);
		let _ = fs::remove_dir_all(&dir);
	}
}

/// Sync the Run button with the project type and spawn the command on
/// click. The button is insensitive when nothing is detected.
pub fn wire(window: &crate::window::RcodeWindow) {
	let imp = window.imp();
	let root = imp.sidebar.borrow().state.root.clone();
	let command = detect(&root);
	let button = imp.run_button.get();
	gtk4::prelude::WidgetExt::set_sensitive(&button, command.is_some());

	let weak = window.downgrade();
	button.connect_clicked(move |_| {
		if let Some(window) = weak.upgrade() {
			launch_clicked(&window);
		}
	});
}

/// Spawn the run command for the window's project root.
pub fn launch_clicked(window: &crate::window::RcodeWindow) {
	let root = window.imp().sidebar.borrow().state.root.clone();
	let Some(command) = detect(&root) else {
		return;
	};
	crate::rt::runtime().spawn(async move {
		let status = tokio::process::Command::new(&command.program)
			.args(&command.args)
			.current_dir(root)
			.status()
			.await;
		if let Err(error) = status {
			eprintln!("rcode-run: {} failed: {error}", command.program);
		}
	});
}
