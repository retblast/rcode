//! Git status through the git CLI, behind a small provider trait.
//!
//! The app needs two things from git: the current branch name for the
//! status bar and a change letter per file for the tree badges. Both
//! come from one call:
//!
//! `git status --porcelain=v1 -z --branch --no-optional-locks`
//!
//! `-z` separates records with NUL bytes, which keeps paths with
//! spaces, quotes and non-ASCII bytes intact; the default mode would
//! C-quote them. Rename records are followed by a second NUL record
//! holding the original path, which the parser must consume.
//!
//! Paths arrive relative to the repository root. When the user opened
//! a subdirectory of the repository, they are rebased onto the project
//! directory; files outside the project are dropped.
//!
//! The git binary is a runtime dependency (it ships with the dev
//! shell). When it is missing, or the directory is not inside a
//! repository, the provider returns None; the UI shows no git data.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use tokio::process::Command;

/// The git state of a project directory.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct GitStatus {
	/// The current branch name. None when detached or not a repository.
	pub branch: Option<String>,
	/// One change letter per file, relative to the project directory.
	pub files: HashMap<PathBuf, char>,
}

/// A source of git status.
pub trait GitProvider {
	/// Collect the status of the repository containing `root`.
	/// None when `root` is not inside a git repository.
	fn status(&self, root: &Path) -> impl std::future::Future<Output = Option<GitStatus>> + Send;
}

/// Runs the git CLI.
pub struct CliGit {
	git: String,
}

impl CliGit {
	pub fn new() -> Self {
		Self {
			git: "git".to_string(),
		}
	}

	/// A provider calling a differently named binary. Only used by
	/// tests to cover a missing git executable.
	#[cfg(test)]
	pub fn with_binary(git: &str) -> Self {
		Self {
			git: git.to_string(),
		}
	}
}

impl Default for CliGit {
	fn default() -> Self {
		Self::new()
	}
}

impl GitProvider for CliGit {
	async fn status(&self, root: &Path) -> Option<GitStatus> {
		let toplevel = self.repo_toplevel(root).await?;
		let output = Command::new(&self.git)
			// Global options go before the subcommand.
			.arg("--no-optional-locks")
			.arg("status")
			.args(["--porcelain=v1", "-z", "--branch", "--untracked-files=normal"])
			.current_dir(root)
			.output()
			.await
			.ok()?;
		if !output.status.success() {
			return None;
		}
		parse(&toplevel, root, &output.stdout)
	}
}

impl CliGit {
	async fn repo_toplevel(&self, root: &Path) -> Option<PathBuf> {
		let output = Command::new(&self.git)
			.args(["rev-parse", "--show-toplevel"])
			.current_dir(root)
			.output()
			.await
			.ok()?;
		if !output.status.success() {
			return None;
		}
		let text = String::from_utf8(output.stdout).ok()?;
		Some(PathBuf::from(text.trim_end()))
	}
}

/// Parse the NUL-separated porcelain v1 output with `--branch` headers.
fn parse(toplevel: &Path, root: &Path, bytes: &[u8]) -> Option<GitStatus> {
	let mut status = GitStatus::default();
	let records: Vec<&[u8]> = bytes.split(|&b| b == 0).filter(|r| !r.is_empty()).collect();
	let mut index = 0;
	while index < records.len() {
		let record = records[index];
		index += 1;

		if record.first() == Some(&b'#') {
			let text = std::str::from_utf8(record).ok()?;
			// In -z mode the branch header is the short form: "## main"
			// for a branch, "## HEAD (no branch)" when detached.
			if let Some(name) = text.strip_prefix("## ") {
				status.branch = if name == "HEAD (no branch)" || name.starts_with("(detached") {
					None
				} else {
					Some(name.to_string())
				};
			}
			continue;
		}

		// Status record: X, Y, one space, then the path.
		if record.len() < 4 || record[2] != b' ' {
			continue;
		}
		let x = record[0] as char;
		let y = record[1] as char;
		// Rename and copy records are followed by a second record with
		// the original path; consume it so it is not read as a status.
		if x == 'R' || x == 'C' || y == 'R' || y == 'C' {
			index += 1;
		}
		let path = String::from_utf8_lossy(&record[3..]).into_owned();
		let absolute = toplevel.join(&path);
		// Skip changes outside the opened project directory.
		let Ok(relative) = absolute.strip_prefix(root) else {
			continue;
		};
		let letter = if y != ' ' { y } else { x };
		status.files.insert(relative.to_path_buf(), letter);
	}
	Some(status)
}

#[cfg(test)]
mod tests {
	use super::*;

	/// Run git synchronously in a repository. Test helper.
	fn run(dir: &Path, args: &[&str]) {
		let output = std::process::Command::new("git")
			.args(args)
			.current_dir(dir)
			.output()
			.unwrap();
		assert!(
			output.status.success(),
			"git {:?} failed: {}",
			args,
			String::from_utf8_lossy(&output.stderr)
		);
	}

	/// A fresh repository with a deterministic branch name and local
	/// identity, so tests never touch the user's git config.
	fn temp_repo(name: &str) -> PathBuf {
		let dir = std::env::temp_dir().join(format!("rcode-git-test-{}-{}", std::process::id(), name));
		let _ = std::fs::remove_dir_all(&dir);
		std::fs::create_dir_all(&dir).unwrap();
		run(&dir, &["init", "-q", "-b", "main"]);
		run(&dir, &["config", "user.name", "rcode test"]);
		run(&dir, &["config", "user.email", "rcode@example.invalid"]);
		// Hermetic: never depend on the user's global signing setup.
		run(&dir, &["config", "commit.gpgsign", "false"]);
		dir
	}

	fn write(dir: &Path, relative: &str, contents: &str) {
		if let Some(parent) = dir.join(relative).parent() {
			std::fs::create_dir_all(parent).unwrap();
		}
		std::fs::write(dir.join(relative), contents).unwrap();
	}

	fn commit_all(dir: &Path) {
		run(dir, &["add", "-A"]);
		run(dir, &["commit", "-q", "-m", "checkpoint"]);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn not_a_repository_is_none() {
		let dir = temp_repo("none");
		std::fs::remove_dir_all(dir.join(".git")).unwrap();
		assert_eq!(CliGit::new().status(&dir).await, None);
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn clean_repository_reports_branch_only() {
		let dir = temp_repo("clean");
		write(&dir, "a.txt", "one\n");
		commit_all(&dir);
		let status = CliGit::new().status(&dir).await.expect("status");
		assert_eq!(status.branch.as_deref(), Some("main"));
		assert!(status.files.is_empty());
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn modified_file_reports_m() {
		let dir = temp_repo("modified");
		write(&dir, "a.txt", "one\n");
		commit_all(&dir);
		write(&dir, "a.txt", "changed\n");
		let status = CliGit::new().status(&dir).await.expect("status");
		assert_eq!(status.files.get(Path::new("a.txt")), Some(&'M'));
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn staged_addition_reports_a() {
		let dir = temp_repo("staged-add");
		write(&dir, "a.txt", "one\n");
		commit_all(&dir);
		write(&dir, "new.txt", "fresh\n");
		run(&dir, &["add", "new.txt"]);
		let status = CliGit::new().status(&dir).await.expect("status");
		assert_eq!(status.files.get(Path::new("new.txt")), Some(&'A'));
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn untracked_file_reports_question_mark() {
		let dir = temp_repo("untracked");
		write(&dir, "a.txt", "one\n");
		commit_all(&dir);
		write(&dir, "loose.txt", "not added\n");
		let status = CliGit::new().status(&dir).await.expect("status");
		assert_eq!(status.files.get(Path::new("loose.txt")), Some(&'?'));
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn deletion_reports_d() {
		let dir = temp_repo("deleted");
		write(&dir, "a.txt", "one\n");
		commit_all(&dir);
		std::fs::remove_file(dir.join("a.txt")).unwrap();
		let status = CliGit::new().status(&dir).await.expect("status");
		assert_eq!(status.files.get(Path::new("a.txt")), Some(&'D'));
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn rename_maps_new_path_and_drops_original() {
		let dir = temp_repo("renamed");
		write(&dir, "old.txt", "content\n");
		commit_all(&dir);
		run(&dir, &["mv", "old.txt", "new.txt"]);
		let status = CliGit::new().status(&dir).await.expect("status");
		assert_eq!(status.files.get(Path::new("new.txt")), Some(&'R'));
		// The original-path record must be consumed, not parsed as data.
		assert!(!status.files.contains_key(Path::new("old.txt")));
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn paths_with_spaces_and_unicode_survive() {
		let dir = temp_repo("weird-names");
		write(&dir, "rép ort é.txt", "content\n");
		commit_all(&dir);
		write(&dir, "rép ort é.txt", "changed\n");
		let status = CliGit::new().status(&dir).await.expect("status");
		assert_eq!(status.files.get(Path::new("rép ort é.txt")), Some(&'M'));
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn subdirectory_project_rebases_paths() {
		let dir = temp_repo("subdir");
		write(&dir, "inside.txt", "one\n");
		write(&dir, "outside.txt", "one\n");
		std::fs::create_dir_all(dir.join("project")).unwrap();
		write(&dir, "project/file.txt", "one\n");
		commit_all(&dir);
		// Change one file inside the project, one outside it.
		write(&dir, "project/file.txt", "changed\n");
		write(&dir, "outside.txt", "changed\n");
		let project = dir.join("project");
		let status = CliGit::new().status(&project).await.expect("status");
		// Rebased: relative to the project directory.
		assert_eq!(status.files.get(Path::new("file.txt")), Some(&'M'));
		// Outside the opened project: dropped.
		assert!(!status.files.contains_key(Path::new("../outside.txt")));
		assert_eq!(status.files.len(), 1);
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn detached_head_reports_no_branch() {
		let dir = temp_repo("detached");
		write(&dir, "a.txt", "one\n");
		commit_all(&dir);
		run(&dir, &["checkout", "-q", "--detach", "HEAD"]);
		let status = CliGit::new().status(&dir).await.expect("status");
		assert_eq!(status.branch, None);
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn merge_conflict_reports_u() {
		let dir = temp_repo("conflict");
		write(&dir, "shared.txt", "base\n");
		commit_all(&dir);
		run(&dir, &["checkout", "-q", "-b", "feature"]);
		write(&dir, "shared.txt", "feature line\n");
		commit_all(&dir);
		run(&dir, &["checkout", "-q", "main"]);
		write(&dir, "shared.txt", "main line\n");
		commit_all(&dir);
		let merge = std::process::Command::new("git")
			.args(["merge", "-q", "feature"])
			.current_dir(&dir)
			.output()
			.unwrap();
		assert!(!merge.status.success(), "expected the merge to conflict");
		let status = CliGit::new().status(&dir).await.expect("status");
		assert_eq!(status.files.get(Path::new("shared.txt")), Some(&'U'));
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[tokio::test(flavor = "current_thread")]
	async fn missing_git_binary_is_none_not_a_panic() {
		let dir = temp_repo("missing-binary");
		assert_eq!(CliGit::with_binary("rcode-nonexistent-git-binary").status(&dir).await, None);
		let _ = std::fs::remove_dir_all(&dir);
	}

	#[test]
	fn parser_ignores_optional_header_lines() {
		// -z output: the short branch header, one ordinary record, one
		// rename pair.
		let toplevel = Path::new("/repo");
		let root = Path::new("/repo");
		let mut bytes = Vec::new();
		bytes.extend_from_slice(b"## main");
		bytes.push(0);
		bytes.extend_from_slice(b" M src/a.txt");
		bytes.push(0);
		bytes.extend_from_slice(b"R  src/b.txt");
		bytes.push(0);
		bytes.extend_from_slice(b"src/old-b.txt");
		bytes.push(0);

		let status = parse(toplevel, root, &bytes).expect("parse");
		assert_eq!(status.branch.as_deref(), Some("main"));
		assert_eq!(status.files.get(Path::new("src/a.txt")), Some(&'M'));
		assert_eq!(status.files.get(Path::new("src/b.txt")), Some(&'R'));
		assert!(!status.files.contains_key(Path::new("src/old-b.txt")));
		assert_eq!(status.files.len(), 2);
	}

	#[test]
	fn parser_treats_detached_headers_as_no_branch() {
		let toplevel = Path::new("/repo");
		let root = Path::new("/repo");
		for header in ["## HEAD (no branch)", "## (detached at 3677b0e)"] {
			let mut bytes = Vec::new();
			bytes.extend_from_slice(header.as_bytes());
			bytes.push(0);
			let status = parse(toplevel, root, &bytes).expect("parse");
			assert_eq!(status.branch, None, "header: {header}");
		}
	}

	#[test]
	fn parser_skips_changes_outside_the_project_directory() {
		let toplevel = Path::new("/repo");
		let root = Path::new("/repo/project");
		let mut bytes = Vec::new();
		bytes.extend_from_slice(b"# branch.head main");
		bytes.push(0);
		bytes.extend_from_slice(b" M project/inside.txt");
		bytes.push(0);
		bytes.extend_from_slice(b" M elsewhere.txt");
		bytes.push(0);
		let status = parse(toplevel, root, &bytes).expect("parse");
		assert_eq!(status.files.get(Path::new("inside.txt")), Some(&'M'));
		assert_eq!(status.files.len(), 1);
	}
}
