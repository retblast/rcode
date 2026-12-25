use std::fs;
use std::path::{Path, PathBuf};

const MAX_ENTRIES: usize = 2_000;
const SKIP_DIRS: &[&str] = &[".git", "target", "node_modules", ".direnv", "result"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TreeEntry {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
}

pub fn scan_directory(root: &Path) -> Vec<TreeEntry> {
    let mut out = Vec::new();
    scan_recursive(root, 0, &mut out);
    out
}

pub fn collect_files(root: &Path) -> Vec<PathBuf> {
    scan_directory(root)
        .into_iter()
        .filter(|entry| !entry.is_dir)
        .map(|entry| entry.path)
        .collect()
}

fn scan_recursive(dir: &Path, depth: usize, out: &mut Vec<TreeEntry>) {
    if out.len() >= MAX_ENTRIES || depth > 8 {
        return;
    }
    let Ok(read_dir) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<(bool, String, PathBuf)> = read_dir
        .filter_map(|item| item.ok())
        .filter_map(|item| {
            let path = item.path();
            let name = item.file_name().to_str()?.to_string();
            let is_dir = item.file_type().ok()?.is_dir();
            if is_dir && SKIP_DIRS.contains(&name.as_str()) {
                return None;
            }
            Some((is_dir, name, path))
        })
        .collect();

    entries.sort_by(|a, b| match (a.0, b.0) {
        (true, false) => std::cmp::Ordering::Less,
        (false, true) => std::cmp::Ordering::Greater,
        _ => a.1.to_lowercase().cmp(&b.1.to_lowercase()),
    });

    for (is_dir, name, path) in entries {
        if out.len() >= MAX_ENTRIES {
            return;
        }
        out.push(TreeEntry {
            path: path.clone(),
            name,
            depth,
            is_dir,
        });
        if is_dir {
            scan_recursive(&path, depth + 1, out);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{Error, Result};

    #[test]
    fn test_tree_scan_sorts_dirs_first_and_skips_target() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("rcode-tree-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("src")).map_err(|e| Error::io("mkdir", None, e))?;
        fs::create_dir_all(dir.join("target")).map_err(|e| Error::io("mkdir", None, e))?;
        fs::write(dir.join("README.md"), "hi").map_err(|e| Error::io("write", None, e))?;
        fs::write(dir.join("src/main.rs"), "fn main() {}")
            .map_err(|e| Error::io("write", None, e))?;

        let entries = scan_directory(&dir);
        assert_eq!(entries[0].name, "src");
        assert!(entries[0].is_dir);
        assert_eq!(entries[1].name, "main.rs");
        assert_eq!(entries[1].depth, 1);
        assert_eq!(entries[2].name, "README.md");
        assert!(!entries.iter().any(|e| e.name == "target"));

        let _ = fs::remove_dir_all(&dir);
        Ok(())
    }
}
