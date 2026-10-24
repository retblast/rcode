mod app;
mod editor;
mod git;
mod menu;
mod palette;
mod preferences;
mod resources;
mod rt;
mod run;
mod scan;
mod settings;
mod sidebar;
mod tabs;
mod tabstrip;
mod window;

fn main() -> glib::ExitCode {
	app::run()
}
