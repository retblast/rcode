use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnippetValue {
    pub key: String,
    pub value: String,
    pub source: PathBuf,
    pub locked: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnippetConflict {
    pub key: String,
    pub first_source: PathBuf,
    pub first_value: String,
    pub second_source: PathBuf,
    pub second_value: String,
}

#[derive(Debug, Clone, Default)]
pub struct SnippetReport {
    pub values: BTreeMap<String, SnippetValue>,
    pub conflicts: Vec<SnippetConflict>,
    pub warnings: Vec<String>,
}

impl SnippetReport {
    pub fn get(&self, key: &str) -> Option<&SnippetValue> {
        self.values.get(key)
    }

    pub fn is_locked(&self, key: &str) -> bool {
        self.values.get(key).is_some_and(|v| v.locked)
    }
}

pub fn default_snippet_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        dirs.push(PathBuf::from(xdg).join("rcode").join("conf.d"));
    } else if let Some(home) = std::env::var_os("HOME") {
        dirs.push(
            PathBuf::from(home)
                .join(".config")
                .join("rcode")
                .join("conf.d"),
        );
    }
    dirs.push(PathBuf::from("/etc/rcode/conf.d"));
    dirs
}

pub fn load_snippets(dirs: &[PathBuf]) -> SnippetReport {
    let mut report = SnippetReport::default();

    for dir in dirs {
        let Ok(entries) = fs::read_dir(dir) else {
            continue;
        };
        let mut files: Vec<PathBuf> = entries
            .filter_map(|entry| entry.ok().map(|e| e.path()))
            .filter(|path| path.is_file() && path.extension().is_some_and(|ext| ext == "conf"))
            .collect();
        files.sort();

        for file in files {
            let Ok(content) = fs::read_to_string(&file) else {
                report
                    .warnings
                    .push(format!("Could not read snippet: {}", file.display()));
                continue;
            };
            let locked = is_read_only(&file);
            apply_snippet_content(&mut report, &file, &content, locked);
        }
    }

    report
}

pub fn apply_snippet_content(
    report: &mut SnippetReport,
    source: &Path,
    content: &str,
    locked: bool,
) {
    for (idx, raw_line) in content.lines().enumerate() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        let Some((raw_key, raw_val)) = line.split_once('=') else {
            report.warnings.push(format!(
                "{}:{}: expected key = value",
                source.display(),
                idx + 1
            ));
            continue;
        };
        let key = raw_key.trim().to_string();
        let value = raw_val.trim().trim_matches('"').to_string();
        if key.is_empty() {
            report
                .warnings
                .push(format!("{}:{}: empty key", source.display(), idx + 1));
            continue;
        }
        if let Some(existing) = report.values.get(&key) {
            if existing.value != value {
                report.conflicts.push(SnippetConflict {
                    key: key.clone(),
                    first_source: existing.source.clone(),
                    first_value: existing.value.clone(),
                    second_source: source.to_path_buf(),
                    second_value: value.clone(),
                });
            }
        }
        let keep_locked = report.values.get(&key).is_some_and(|v| v.locked) || locked;
        report.values.insert(
            key.clone(),
            SnippetValue {
                key,
                value,
                source: source.to_path_buf(),
                locked: keep_locked,
            },
        );
    }
}

fn is_read_only(path: &Path) -> bool {
    if path.starts_with("/nix/store") {
        return true;
    }
    if let Ok(target) = fs::read_link(path) {
        if target.starts_with("/nix/store") {
            return true;
        }
    }
    fs::metadata(path)
        .map(|meta| meta.permissions().readonly())
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_snippets_detects_conflicts_and_locks() {
        let mut report = SnippetReport::default();
        apply_snippet_content(
            &mut report,
            Path::new("01-base.conf"),
            "tab-width = 2\n# comment\ninsert-spaces = true\n",
            true,
        );
        apply_snippet_content(
            &mut report,
            Path::new("02-local.conf"),
            "tab-width = 4\nbad line\n",
            false,
        );

        assert_eq!(report.conflicts.len(), 1);
        assert_eq!(report.conflicts[0].key, "tab-width");
        assert_eq!(report.get("tab-width").map(|v| v.value.as_str()), Some("4"));
        assert!(report.is_locked("tab-width"));
        assert_eq!(report.warnings.len(), 1);
    }
}
