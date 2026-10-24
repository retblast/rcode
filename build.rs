use std::env;
use std::path::PathBuf;

fn main() {
	let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
	let data_dir = manifest_dir.join("data");
	let ui_dir = data_dir.join("ui");
	let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
	let compiled_ui_dir = out_dir.join("gresource-in");
	std::fs::create_dir_all(compiled_ui_dir.join("ui")).expect("create build dir");

	// Compile Blueprint files into GtkBuilder XML.
	for entry in std::fs::read_dir(&ui_dir).expect("read data/ui") {
		let entry = entry.expect("read ui entry");
		let path = entry.path();
		if path.extension().and_then(|e| e.to_str()) != Some("blp") {
			continue;
		}
		let output = compiled_ui_dir.join("ui").join(entry.file_name()).with_extension("ui");
		let status = std::process::Command::new("blueprint-compiler")
			.arg("compile")
			.arg("--output")
			.arg(&output)
			.arg(&path)
			.status()
			.expect("blueprint-compiler not found; enter the nix dev shell");
		assert!(status.success(), "blueprint compile failed for {}", path.display());
	}

	// Bundle the XML, the stylesheet and the icons into a gresource and
	// generate the Rust registration code. Source dirs are resolved from
	// the manifest directory, so the compiled-ui dir goes in as absolute.
	glib_build_tools::compile_resources(
		&["data", compiled_ui_dir.to_str().expect("utf-8 build dir")],
		"data/resources.gresource.xml",
		"rcode.gresource",
	);

	// Mirror the bundle to a fixed path. The dev shell's environment
	// churn can re-key the build script's OUT_DIR between builds, which
	// would leave the binary embedding a stale bundle. The app loads
	// this mirror first at runtime; the embedded bytes remain the
	// fallback for installed builds.
	let _ = std::fs::copy(
		out_dir.join("rcode.gresource"),
		manifest_dir.join("target").join("rcode-latest.gresource"),
	);

	println!("cargo:rerun-if-changed=data/ui");
	println!("cargo:rerun-if-changed=data/style.css");
	println!("cargo:rerun-if-changed=data/resources.gresource.xml");
	if let Ok(entries) = std::fs::read_dir(data_dir.join("icons")) {
		for entry in entries.flatten() {
			println!("cargo:rerun-if-changed={}", entry.path().display());
		}
	}
}
