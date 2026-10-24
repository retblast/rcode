mod app;
mod git;
mod menu;
mod resources;
mod rt;
mod scan;
mod sidebar;
mod settings;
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
