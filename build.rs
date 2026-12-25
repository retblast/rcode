use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo::rerun-if-changed=data/rcode.gresource.xml");
    println!("cargo::rerun-if-changed=data/style.css");
    println!("cargo::rerun-if-changed=data/ui");
    println!("cargo::rerun-if-changed=data/icons");

    let out_dir = match std::env::var_os("OUT_DIR") {
        Some(dir) => PathBuf::from(dir),
        None => panic!("OUT_DIR is not set"),
    };

    let ui_out = out_dir.join("ui");
    if let Err(err) = std::fs::create_dir_all(&ui_out) {
        panic!("failed to create {}: {err}", ui_out.display());
    }

    let blp_files = ["window.blp", "preferences.blp"];
    for name in blp_files {
        let input = PathBuf::from("data/ui").join(name);
        let output = ui_out.join(name.replace(".blp", ".ui"));
        let status = Command::new("blueprint-compiler")
            .args(["compile", "--output"])
            .arg(&output)
            .arg(&input)
            .status();

        match status {
            Ok(code) if code.success() => {}
            Ok(code) => panic!("blueprint-compiler failed for {name} with status {code}"),
            Err(err) => panic!("failed to run blueprint-compiler for {name}: {err}"),
        }
    }

    glib_build_tools::compile_resources(
        &[out_dir.as_os_str(), std::ffi::OsStr::new("data")],
        "data/rcode.gresource.xml",
        "rcode.gresource",
    );
}
