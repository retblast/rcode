//! Directory scanning for the project tree.
//!
//! One level per call: the tree loads lazily, a folder's children are
//! scanned when it is first expanded. This keeps the window instant
//! for large projects (features.md item 5).
//!
//! Hidden entries are shown (the design tree lists `.github` and
//! `.gitignore`) except for `.git` itself. Directory symlinks are
//! listed as files so symlink loops can never recurse.

use std::path::{Path, PathBuf};

use tokio::fs;

/// One visible entry of a directory listing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
	pub path: PathBuf,
	pub name: String,
	pub is_dir: bool,
}

/// Read the children of `dir`, directories first, then alphabetical.
pub async fn scan_dir(dir: &Path) -> std::io::Result<Vec<Entry>> {
	let mut entries = Vec::new();
	let mut reader = fs::read_dir(dir).await?;
	loop {
		let Some(item) = reader.next_entry().await? else {
			break;
		};
		let file_type = item.file_type().await?;
		let name = item.file_name().to_string_lossy().into_owned();
		if name == ".git" {
			continue;
		}
		// A symlink never reports as a dir here: file_type comes from
		// the entry itself, not the target. Symlink loops are safe.
		let is_dir = file_type.is_dir();
		entries.push(Entry {
			path: item.path(),
			name,
			is_dir,
		});
	}
	entries.sort_by(|a, b| {
		// Folders first, then names, case-insensitive.
		b.is_dir
			.cmp(&a.is_dir)
			.then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
	});
	Ok(entries)
}

/// Every file under `dir`, depth-first. `.git` is skipped and
/// directory symlinks are never followed, so loops are safe. The
/// listing feeds the file palette.
pub async fn all_files(dir: &Path) -> std::io::Result<Vec<PathBuf>> {
	let mut files = Vec::new();
	let mut stack = vec![dir.to_path_buf()];
	while let Some(current) = stack.pop() {
		let mut reader = fs::read_dir(&current).await?;
		while let Some(item) = reader.next_entry().await? {
			let name = item.file_name().to_string_lossy().into_owned();
			if name == ".git" {
				continue;
			}
			let file_type = item.file_type().await?;
			let path = item.path();
			if file_type.is_dir() {
				stack.push(path);
			} else {
				files.push(path);
			}
		}
	}
	files.sort();
	Ok(files)
}

#[cfg(test)]
mod tests {
	use super::*;
	use std::fs;

	fn temp_dir(name: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!("rcode-scan-test-{}-{}", std::process::id(), name));
		let _ = fs::remove_dir_all(&dir);
		fs::create_dir_all(&dir).unwrap();
		dir
	}

	fn touch(dir: &Path, relative: &str) {
		let path = dir.join(relative);
		fs::create_dir_all(path.parent().unwrap()).unwrap();
		fs::write(path, b"x").unwrap();
	}

	#[tokio::test(flavor = "current_thread")]
	async fn folders_first_then_files_alphabetically() {
		let dir = temp_dir("order");
		touch(&dir, "zebra.txt");
		touch(&dir, "src/main.rs");
		touch(&dir, "alpha.txt");
		touch(&dir, "docs/notes.md");
		let entries = scan_dir(&dir).await.unwrap();
		let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
		assert_eq!(names, ["docs", "src", "alpha.txt", "zebra.txt"]);
		let _ = fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn hidden_entries_show_but_git_dir_is_skipped() {
		let dir = temp_dir("hidden");
		touch(&dir, ".gitignore");
		touch(&dir, ".github/workflows.yml");
		touch(&dir, ".git/HEAD");
		touch(&dir, "plain.txt");
		let entries = scan_dir(&dir).await.unwrap();
		let names: Vec<&str> = entries.iter().map(|e| e.name.as_str()).collect();
		assert_eq!(names, [".github", ".gitignore", "plain.txt"]);
		let _ = fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn symlink_loops_do_not_recurse() {
		let dir = temp_dir("loop");
		touch(&dir, "real.txt");
		#[cfg(unix)]
		{
			std::os::unix::fs::symlink(dir.join("self"), dir.join("self")).unwrap();
			std::os::unix::fs::symlink(dir.join("a"), dir.join("b")).unwrap();
			std::os::unix::fs::symlink(dir.join("b"), dir.join("a")).unwrap();
		}
		// Must terminate and list the symlinks as non-directories.
		let entries = scan_dir(&dir).await.unwrap();
		for entry in &entries {
			if entry.name == "self" || entry.name == "a" || entry.name == "b" {
				assert!(!entry.is_dir, "{} must not be a directory", entry.name);
			}
		}
		let _ = fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn empty_directory_yields_no_entries() {
		let dir = temp_dir("empty");
		let entries = scan_dir(&dir).await.unwrap();
		assert!(entries.is_empty());
		let _ = fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn missing_directory_is_an_error() {
		let dir = temp_dir("missing");
		let _ = fs::remove_dir_all(&dir);
		assert!(scan_dir(&dir).await.is_err());
	}

	#[cfg(unix)]
	#[tokio::test(flavor = "current_thread")]
	async fn unreadable_directory_is_an_error() {
		let dir = temp_dir("denied");
		touch(&dir, "inside.txt");
		use std::os::unix::fs::PermissionsExt;
		fs::set_permissions(&dir, fs::Permissions::from_mode(0o000)).unwrap();
		let result = scan_dir(&dir).await;
		fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
		assert!(result.is_err());
		let _ = fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn all_files_walks_the_whole_tree() {
		let dir = temp_dir("palette");
		touch(&dir, "top.txt");
		touch(&dir, "src/harbor/editor.rs");
		touch(&dir, "docs/design/mock.svg");
		touch(&dir, ".git/HEAD");
		touch(&dir, ".gitignore");
		let files = all_files(&dir).await.unwrap();
		let names: Vec<String> = files
			.iter()
			.map(|p| p.strip_prefix(&dir).unwrap().display().to_string())
			.collect();
		assert_eq!(names, [".gitignore", "docs/design/mock.svg", "src/harbor/editor.rs", "top.txt"]);
		let _ = fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn all_files_ignores_directory_symlinks() {
		let dir = temp_dir("palette-links");
		touch(&dir, "real.txt");
		#[cfg(unix)]
		{
			std::os::unix::fs::symlink(dir.join("self"), dir.join("self")).unwrap();
		}
		let files = all_files(&dir).await.unwrap();
		// The symlink itself is a file entry, but it is never descended
		// into, so the walk terminates with the real file once.
		let count = files.iter().filter(|p| p.ends_with("real.txt")).count();
		assert_eq!(count, 1);
		assert!(files.len() <= 2);
		let _ = fs::remove_dir_all(&dir);
	}
}
