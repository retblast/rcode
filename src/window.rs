use gtk4::prelude::*;
use glib::subclass::types::ObjectSubclassIsExt;

mod imp {
	use gtk4::subclass::prelude::*;
	use gtk4::{glib, ApplicationWindow, CompositeTemplate};
	use std::cell::Cell;

	#[derive(CompositeTemplate, Default)]
	#[template(resource = "/io/github/retblast/rcode/ui/window.ui")]
	pub struct RcodeWindow {
		#[template_child]
		pub menu_button: TemplateChild<gtk4::MenuButton>,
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

		let menu_button = window.imp().menu_button.get();
		menu_button.set_child(Some(&hamburger_icon()));
		menu_button.set_popover(Some(&crate::menu::popover()));

		window
	}
}

/// The hamburger icon, rendered straight from the gresource.
///
/// IconPaintable::for_file scales the design SVG to the requested size
/// without going through an icon theme or a pixbuf SVG loader.
fn hamburger_icon() -> gtk4::Image {
	let file = gio::File::for_uri("resource:///io/github/retblast/rcode/icons/hamburger.svg");
	let paintable = gtk4::IconPaintable::for_file(&file, 13, 1);
	gtk4::Image::from_paintable(Some(&paintable))
}

/// Open a new window with the same mode as an existing one.
pub fn open_new(app: &gtk4::Application, mode: crate::app::UsageMode) {
	let window = RcodeWindow::build(app, mode);
	window.present();
}
