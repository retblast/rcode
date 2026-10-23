//! The gresource bundle, compiled at build time by glib-build-tools.
//!
//! The binary bundle holds the Blueprint-compiled UI, the stylesheet and
//! the design icons. Registration must happen before the first template
//! instantiation, so main() calls `init()` before running the app.

static GRESOURCE_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rcode.gresource"));

pub fn init() {
	let bytes = glib::Bytes::from(GRESOURCE_BYTES);
	let resource = gio::Resource::from_data(&bytes).expect("invalid gresource bundle");
	gio::resources_register(&resource);
}
