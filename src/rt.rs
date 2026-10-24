//! The async runtime for work that must not block the GTK main loop.

use std::future::Future;

use std::sync::OnceLock;
use tokio::runtime::Runtime;

static RUNTIME: OnceLock<Runtime> = OnceLock::new();

/// The process-wide tokio runtime.
///
/// GTK owns the main thread. Directory scans, git subprocesses and file
/// reads run on this runtime and hand their results back to the main
/// loop.
pub fn runtime() -> &'static Runtime {
	RUNTIME.get_or_init(|| {
		tokio::runtime::Builder::new_multi_thread()
			.enable_all()
			.build()
			.expect("failed to build the async runtime")
	})
}

/// Run `task` on the async runtime, then run `then` with its result on
/// the main loop.
///
/// The task may only return plain data; touching widgets belongs in
/// `then`, which runs locally on the main context.
pub fn offload<T, F, G>(task: F, then: G)
where
	T: Send + 'static,
	F: Future<Output = T> + Send + 'static,
	G: FnOnce(T) + 'static,
{
	let (sender, receiver) = tokio::sync::oneshot::channel::<T>();
	runtime().spawn(async move {
		// A dropped receiver means the window is gone; that is fine.
		let _ = sender.send(task.await);
	});
	glib::MainContext::default().spawn_local(async move {
		if let Ok(value) = receiver.await {
			then(value);
		}
	});
}
