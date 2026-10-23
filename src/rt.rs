//! The async runtime for work that must not block the GTK main loop.

use std::sync::OnceLock;
use tokio::runtime::Runtime;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

/// The process-wide tokio runtime.
///
/// GTK owns the main thread. Directory scans, git subprocesses and file
/// reads run on this runtime and hand their results back to the main
/// loop through glib channels.
pub fn runtime() -> &'static Runtime {
	RUNTIME.get_or_init(|| {
		tokio::runtime::Builder::new_multi_thread()
			.enable_all()
			.build()
			.expect("failed to build the async runtime")
	})
}
