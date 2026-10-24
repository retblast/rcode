use gtk4::prelude::*;
use glib::subclass::types::ObjectSubclassIsExt;

use crate::git::GitProvider;

mod imp {
	use gtk4::subclass::prelude::*;
	use gtk4::{glib, ApplicationWindow, CompositeTemplate};
	use std::cell::{Cell, RefCell};

	#[derive(CompositeTemplate, Default)]
	#[template(resource = "/io/github/retblast/rcode/ui/window.ui")]
	pub struct RcodeWindow {
		#[template_child]
		pub menu_button: TemplateChild<gtk4::MenuButton>,
		#[template_child]
		pub branch_icon: TemplateChild<gtk4::Image>,
		#[template_child]
		pub branch_label: TemplateChild<gtk4::Label>,
		#[template_child]
		pub tab_strip: TemplateChild<gtk4::Box>,
		#[template_child]
		pub run_button: TemplateChild<gtk4::Button>,
		#[template_child]
		pub split_button: TemplateChild<gtk4::Button>,
		#[template_child]
		pub breadcrumb: TemplateChild<gtk4::Box>,
		#[template_child]
		pub left_pane: TemplateChild<gtk4::Box>,
		#[template_child]
		pub right_pane: TemplateChild<gtk4::Box>,
		#[template_child]
		pub error_icon: TemplateChild<gtk4::Image>,
		#[template_child]
		pub error_count: TemplateChild<gtk4::Label>,
		#[template_child]
		pub warning_icon: TemplateChild<gtk4::Image>,
		#[template_child]
		pub warning_count: TemplateChild<gtk4::Label>,
		#[template_child]
		pub cursor_label: TemplateChild<gtk4::Label>,
		#[template_child]
		pub spaces_label: TemplateChild<gtk4::Label>,
		#[template_child]
		pub encoding_label: TemplateChild<gtk4::Label>,
		#[template_child]
		pub eol_label: TemplateChild<gtk4::Label>,
		#[template_child]
		pub language_button: TemplateChild<gtk4::Button>,
		#[template_child]
		pub memory_button: TemplateChild<gtk4::Button>,
		#[template_child]
		pub close_button: TemplateChild<gtk4::Button>,
		#[template_child]
		pub title_chevron: TemplateChild<gtk4::Image>,
		#[template_child]
		pub search_button: TemplateChild<gtk4::Button>,
		#[template_child]
		pub sidebar_stack: TemplateChild<gtk4::Stack>,
		#[template_child]
		pub new_file_button: TemplateChild<gtk4::Button>,
		#[template_child]
		pub options_button: TemplateChild<gtk4::Button>,
		#[template_child]
		pub sidebar_list: TemplateChild<gtk4::ListBox>,
		#[template_child]
		pub sidebar_box: TemplateChild<gtk4::Box>,
		#[template_child]
		pub plugins_dot: TemplateChild<gtk4::Image>,
		#[template_child]
		pub project_path_label: TemplateChild<gtk4::Label>,
		#[template_child]
		pub nav_files: TemplateChild<gtk4::ToggleButton>,
		#[template_child]
		pub nav_outline: TemplateChild<gtk4::ToggleButton>,
		#[template_child]
		pub nav_plugins: TemplateChild<gtk4::ToggleButton>,
		pub sidebar: RefCell<crate::sidebar::Sidebar>,
		pub tabs: RefCell<crate::tabs::Tabs>,
		pub editor: RefCell<crate::editor::Editor>,
		pub palette_state: RefCell<crate::palette::PaletteState>,
		pub alt_held: Cell<bool>,
		pub hovering_split: Cell<bool>,
		pub mode: Cell<crate::app::UsageMode>,
	}

	#[glib::object_subclass]
	impl ObjectSubclass for RcodeWindow {
		const NAME: &'static str = "RcodeWindow";
		type Type = super::RcodeWindow;
		type ParentType = ApplicationWindow;

		fn class_init(klass: &mut Self::Class) {
			klass.bind_template();
		}

		fn instance_init(item: &glib::subclass::InitializingObject<Self>) {
			item.init_template();
		}
	}

	impl ObjectImpl for RcodeWindow {}
	impl WidgetImpl for RcodeWindow {}
	impl WindowImpl for RcodeWindow {}
	impl ApplicationWindowImpl for RcodeWindow {}
}

glib::wrapper! {
	pub struct RcodeWindow(ObjectSubclass<imp::RcodeWindow>)
		@extends gtk4::ApplicationWindow, gtk4::Window, gtk4::Widget,
		@implements gio::ActionGroup, gio::ActionMap, gtk4::Native, gtk4::Root;
}

impl RcodeWindow {
	/// The usage mode this window was opened in.
	pub fn mode(&self) -> crate::app::UsageMode {
		self.imp().mode.get()
	}

	/// Build the main window for the given usage mode.
	///
	/// The layout comes from the Blueprint template. The mode is applied
	/// as a CSS class so style rules can differ between modes.
	pub fn build(app: &gtk4::Application, mode: crate::app::UsageMode) -> Self {
		let settings = crate::settings::Settings::load();
		let window: Self = glib::Object::builder()
			.property("application", app)
			.property("default-width", settings.window_width())
			.property("default-height", settings.window_height())
			.build();
		window.imp().mode.set(mode);
		window.add_css_class(match mode {
			crate::app::UsageMode::Simple => "simple-mode",
			crate::app::UsageMode::Complex => "complex-mode",
		});
		// Simple mode is one document, no project chrome: the sidebar
		// hides and the editor takes the full window.
		window
			.imp()
			.sidebar_box
			.get()
			.set_visible(mode == crate::app::UsageMode::Complex);

		let menu_button = window.imp().menu_button.get();
		menu_button.set_child(Some(&design_icon("hamburger", 13)));
		menu_button.set_popover(Some(&crate::menu::popover()));

		window
			.imp()
			.branch_icon
			.get()
			.set_paintable(Some(&design_paintable("git-branch", 13)));

		crate::sidebar::init(&window);
		crate::editor::init(&window);
		crate::tabstrip::init_strip_hover(&window);
		crate::palette::init(&window);
		crate::run::wire(&window);
		window.load_git_status();

		// Split editor toggle.
		let split_button = window.imp().split_button.get();
		split_button.set_child(Some(&design_icon("split", 14)));
		{
			let weak = window.downgrade();
			split_button.connect_clicked(move |_| {
				if let Some(window) = weak.upgrade() {
					crate::editor::toggle_split(&window);
				}
			});
		}

		// Run button: content and enabled state from the project type.
		let run_button = window.imp().run_button.get();
		{
			let icon = gtk4::Image::from_paintable(Some(&design_paintable("play", 13)));
			let label = gtk4::Label::new(Some("Run"));
			label.add_css_class("run-label");
			let row = gtk4::Box::new(gtk4::Orientation::Horizontal, 6);
			row.append(&icon);
			row.append(&label);
			run_button.set_child(Some(&row));
		}
		{
			let weak = window.downgrade();
			run_button.connect_clicked(move |_| {
				if let Some(window) = weak.upgrade() {
					crate::run::launch_clicked(&window);
				}
			});
		}

		// Track ALT globally: the split tab shows its red close-both
		// button while ALT is held during hover.
		let controller = gtk4::EventControllerKey::new();
		controller.set_propagation_phase(gtk4::PropagationPhase::Capture);
		{
			let weak = window.downgrade();
			controller.connect_key_pressed(move |_, key, _, _| {
				if matches!(key, gtk4::gdk::Key::Alt_L | gtk4::gdk::Key::Alt_R) {
					if let Some(window) = weak.upgrade() {
						window.imp().alt_held.set(true);
						crate::tabstrip::rebuild_later(&window);
					}
				}
				glib::Propagation::Proceed
			});
		}
		{
			let weak = window.downgrade();
			controller.connect_key_released(move |_, key, _, _| {
				if matches!(key, gtk4::gdk::Key::Alt_L | gtk4::gdk::Key::Alt_R) {
					if let Some(window) = weak.upgrade() {
						window.imp().alt_held.set(false);
						crate::tabstrip::rebuild_later(&window);
					}
				}
			});
		}
		window.add_controller(controller);

		// Ctrl+P opens the file palette.
		{
			let weak = window.downgrade();
			let shortcut = gtk4::Shortcut::new(
				Some(
					gtk4::KeyvalTrigger::new(
						gtk4::gdk::Key::p,
						gtk4::gdk::ModifierType::CONTROL_MASK,
					)
					.upcast::<gtk4::ShortcutTrigger>(),
				),
				Some(gtk4::CallbackAction::new(move |_widget, _args| {
					if let Some(window) = weak.upgrade() {
						crate::palette::toggle(&window);
					}
					glib::Propagation::Proceed
				})),
			);
			let shortcuts = gtk4::ShortcutController::new();
			shortcuts.add_shortcut(shortcut);
			window.add_controller(shortcuts);
		}

		// Ctrl+, opens preferences.
		{
			let weak = window.downgrade();
			let shortcut = gtk4::Shortcut::new(
				Some(
					gtk4::KeyvalTrigger::new(
						gtk4::gdk::Key::comma,
						gtk4::gdk::ModifierType::CONTROL_MASK,
					)
					.upcast::<gtk4::ShortcutTrigger>(),
				),
				Some(gtk4::CallbackAction::new(move |_widget, _args| {
					if let Some(window) = weak.upgrade() {
						crate::preferences::open(&window);
					}
					glib::Propagation::Proceed
				})),
			);
			let shortcuts = gtk4::ShortcutController::new();
			shortcuts.add_shortcut(shortcut);
			window.add_controller(shortcuts);
		}

		// Remember the window size in dconf when the window closes.
		{
			let window = window.clone();
			window.connect_close_request(move |window| {
				let size = window.default_size();
				crate::settings::Settings::load().set_window_size(size.0, size.1);
				glib::Propagation::Proceed
			});
		}

		// Debug layout dump for UI inspection.
		if std::env::var_os("RCODE_DUMP_LAYOUT").is_some() {
			dump_layout(window.upcast_ref::<gtk4::Widget>(), 0);
		}

		window
	}

	/// Fill the status bar with the git branch and hand the per-file
	/// change letters to the tree badges.
	///
	/// The subprocess runs on the async runtime; the result is delivered
	/// locally on the main context. No repository: the widgets stay
	/// hidden and the tree shows no badges.
	fn load_git_status(&self) {
		let icon = self.imp().branch_icon.get();
		let label = self.imp().branch_label.get();
		let window = self.clone();
		let Ok(directory) = std::env::current_dir() else {
			return;
		};
		crate::rt::offload(
			async move { crate::git::CliGit::new().status(&directory).await },
			move |status| match status {
				Some(status) => {
					let has_branch = status.branch.is_some();
					if let Some(branch) = &status.branch {
						label.set_text(branch);
					}
					icon.set_visible(has_branch);
					label.set_visible(has_branch);
					crate::sidebar::set_git(&window, status.files);
				}
				None => {
					icon.set_visible(false);
					label.set_visible(false);
				}
			},
		)
	}
}

/// Debug: print the widget tree with allocation and style info.
fn dump_layout(widget: &gtk4::Widget, depth: usize) {
	let indent = "  ".repeat(depth);
	let name = widget.type_().name();
	let classes = widget.css_classes().join(",");
	let allocation = widget.allocation();
	let size_request = widget.preferred_size();
	let extra = if let Some(label) = widget.downcast_ref::<gtk4::Label>() {
		format!(" text={:?}", label.text())
	} else {
		String::new()
	};
	eprintln!(
		"layout: {indent}{name} [{classes}] alloc=({},{},{},{}) min=({},{}) nat=({},{}){}",
		allocation.x(), allocation.y(), allocation.width(), allocation.height(),
		size_request.0.width(), size_request.0.height(),
		size_request.1.width(), size_request.1.height(),
		extra,
		indent = indent,
	);
	let mut child = widget.first_child();
	while let Some(current) = child {
		dump_layout(&current, depth + 1);
		child = current.next_sibling();
	}
}

/// A design icon paintable, rendered straight from the gresource.
pub(crate) fn design_paintable(name: &str, size: i32) -> gtk4::IconPaintable {
	let uri = format!("resource:///io/github/retblast/rcode/icons/{name}.svg");
	let file = gio::File::for_uri(&uri);
	gtk4::IconPaintable::for_file(&file, size, 1)
}

/// A design icon as an image.
pub(crate) fn design_icon(name: &str, size: i32) -> gtk4::Image {
	gtk4::Image::from_paintable(Some(&design_paintable(name, size)))
}

/// Open a new window with the same mode as an existing one.
pub fn open_new(app: &gtk4::Application, mode: crate::app::UsageMode) {
	let window = RcodeWindow::build(app, mode);
	window.present();
}
