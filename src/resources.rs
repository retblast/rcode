//! The gresource bundle: Blueprint-compiled UI, stylesheet and icons.
//!
//! Registration must happen before the first template instantiation, so
//! main() calls `init()` before running the app.
//!
//! In development the bundle is loaded from `target/rcode-latest.gresource`,
//! which the build script refreshes on every run. The embedded bytes are
//! the fallback for installed builds (and cover the rare case of running
//! the binary from outside the build tree).

static GRESOURCE_BYTES: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/rcode.gresource"));

pub fn init() {
	// The manifest dir is baked in at compile time and never changes,
	// so this path cannot go stale between builds.
	if let Some(manifest_dir) = option_env!("CARGO_MANIFEST_DIR") {
		let dev_bundle = std::path::Path::new(manifest_dir).join("target/rcode-latest.gresource");
		if let Ok(bytes) = std::fs::read(&dev_bundle) {
			if let Ok(resource) = gio::Resource::from_data(&glib::Bytes::from(&bytes[..])) {
				gio::resources_register(&resource);
				return;
			}
		}
	}
	let bytes = glib::Bytes::from(GRESOURCE_BYTES);
	let resource = gio::Resource::from_data(&bytes).expect("invalid gresource bundle");
	gio::resources_register(&resource);
}
