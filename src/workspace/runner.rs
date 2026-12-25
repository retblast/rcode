use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunSpec {
    pub label: &'static str,
    pub command: &'static str,
}

pub fn detect_runner(root: &Path) -> Option<RunSpec> {
    if root.join("Cargo.toml").is_file() {
        return Some(RunSpec {
            label: "Run",
            command: "cargo run",
        });
    }
    if root.join("pyproject.toml").is_file() || root.join("pytest.ini").is_file() {
        return Some(RunSpec {
            label: "Run",
            command: "python3 -m pytest -q",
        });
    }
    if root.join("package.json").is_file() {
        return Some(RunSpec {
            label: "Run",
            command: "npm start",
        });
    }
    if root.join("Makefile").is_file() {
        return Some(RunSpec {
            label: "Run",
            command: "make",
        });
    }
    if root.join("flake.nix").is_file() {
        return Some(RunSpec {
            label: "Run",
            command: "nix run",
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::{Error, Result};

    #[test]
    fn test_runner_detects_cargo_and_returns_none_when_empty() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("rcode-runner-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| Error::io("mkdir", None, e))?;
        assert_eq!(detect_runner(&dir), None);

        std::fs::write(dir.join("Cargo.toml"), "[package]\nname = \"demo\"\n")
            .map_err(|e| Error::io("write", None, e))?;
        assert_eq!(
            detect_runner(&dir),
            Some(RunSpec {
                label: "Run",
                command: "cargo run"
            })
        );

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
