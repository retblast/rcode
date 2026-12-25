use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitSnapshot {
    pub branch: Option<String>,
    pub statuses: HashMap<PathBuf, String>,
}

pub fn query_git(root: &Path) -> GitSnapshot {
    let branch = Command::new("git")
        .args(["rev-parse", "--abbrev-ref", "HEAD"])
        .current_dir(root)
        .output()
        .ok()
        .filter(|out| out.status.success())
        .and_then(|out| {
            let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
            if text.is_empty() {
                None
            } else {
                Some(text)
            }
        });

    if branch.is_none() {
        return GitSnapshot::default();
    }

    let mut statuses = HashMap::new();
    if let Ok(out) = Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(root)
        .output()
    {
        if out.status.success() {
            let text = String::from_utf8_lossy(&out.stdout);
            for line in text.lines() {
                if line.len() < 4 {
                    continue;
                }
                let code = line[..2].trim();
                let rel = line[3..].trim();
                if rel.is_empty() || code.is_empty() {
                    continue;
                }
                let display = if code == "??" { "U" } else { code };
                let target = rel.split(" -> ").last().unwrap_or(rel);
                statuses.insert(root.join(target), display.chars().take(1).collect());
            }
        }
    }

    GitSnapshot { branch, statuses }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{Error, Result};

    #[test]
    fn test_git_query_returns_empty_for_non_repo_dir() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("rcode-nogit-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| Error::io("mkdir", None, e))?;

        let snap = query_git(&dir);
        assert!(snap.branch.is_none());
        assert!(snap.statuses.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
