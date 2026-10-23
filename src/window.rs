use gtk4::prelude::*;

mod imp {
	use gtk4::subclass::prelude::*;
	use gtk4::{glib, ApplicationWindow, CompositeTemplate};

	#[derive(CompositeTemplate, Default)]
	#[template(resource = "/io/github/retblast/rcode/ui/window.ui")]
	pub struct RcodeWindow {}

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
		@implements gio::ActionGroup, gio::ActionMap;
}

impl RcodeWindow {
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
		window.add_css_class(match mode {
			crate::app::UsageMode::Simple => "simple-mode",
			crate::app::UsageMode::Complex => "complex-mode",
		});
		window
	}
}
