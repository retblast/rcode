mod app;
mod editor;
mod git;
mod menu;
mod palette;
mod preferences;
mod resources;
mod rt;
mod scan;
mod settings;
mod sidebar;
mod tabs;
mod tabstrip;
mod window;

fn main() -> glib::ExitCode {
	resources::init();
	let args: Vec<std::path::PathBuf> = std::env::args_os()
		.skip(1)
		.map(std::path::PathBuf::from)
		.collect();
	let mode = app::detect_mode(&args);
	app::run(mode)
}
