use std::path::{Path, PathBuf};

use crate::accent::palette::{Rgb, DEFAULT_ACCENT};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AccentSource {
    Wallpaper,
    ShellAppearance,
    ThemeTokens,
    Default,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedAccent {
    pub color: Rgb,
    pub source: AccentSource,
}

pub fn rshell_config_dir() -> Option<PathBuf> {
    if let Some(xdg) = std::env::var_os("XDG_CONFIG_HOME") {
        let path = PathBuf::from(xdg).join("rshell");
        if path.is_dir() {
            return Some(path);
        }
    }
    std::env::var_os("HOME").map(|home| PathBuf::from(home).join(".config").join("rshell"))
}

pub fn read_rshell_accent(config_dir: &Path) -> ResolvedAccent {
    let shell_json = config_dir.join("shell.json");
    if let Ok(content) = std::fs::read_to_string(&shell_json) {
        if let Some(color) = extract_json_hex(&content, "wallpaper_accent") {
            return ResolvedAccent {
                color,
                source: AccentSource::Wallpaper,
            };
        }
        if let Some(color) = extract_json_hex(&content, "accent") {
            return ResolvedAccent {
                color,
                source: AccentSource::ShellAppearance,
            };
        }
    }

    let tokens_toml = config_dir.join("tokens.toml");
    if let Ok(content) = std::fs::read_to_string(&tokens_toml) {
        if let Some(color) = extract_toml_hex(&content, "accent") {
            return ResolvedAccent {
                color,
                source: AccentSource::ThemeTokens,
            };
        }
    }

    ResolvedAccent {
        color: DEFAULT_ACCENT,
        source: AccentSource::Default,
    }
}

pub fn extract_json_hex(content: &str, key: &str) -> Option<Rgb> {
    let needle = format!("\"{key}\"");
    let mut search_from = 0;
    while let Some(pos) = content[search_from..].find(&needle) {
        let abs = search_from + pos + needle.len();
        let rest = content[abs..].trim_start();
        if let Some(after_colon) = rest.strip_prefix(':') {
            let value_part = after_colon.trim_start();
            if let Some(quoted) = value_part.strip_prefix('"') {
                if let Some(end) = quoted.find('"') {
                    let candidate = &quoted[..end];
                    if let Ok(rgb) = Rgb::from_hex(candidate) {
                        return Some(rgb);
                    }
                }
            }
        }
        search_from = abs;
    }
    None
}

pub fn extract_toml_hex(content: &str, key: &str) -> Option<Rgb> {
    for raw_line in content.lines() {
        let line = strip_toml_comment(raw_line).trim();
        let Some((lhs, rhs)) = line.split_once('=') else {
            continue;
        };
        if lhs.trim() != key {
            continue;
        }
        let val = rhs.trim().trim_matches('"').trim_matches('\'');
        if let Ok(rgb) = Rgb::from_hex(val) {
            return Some(rgb);
        }
    }
    None
}

fn strip_toml_comment(line: &str) -> &str {
    let mut quote: Option<char> = None;
    for (idx, ch) in line.char_indices() {
        match quote {
            Some(q) if ch == q => quote = None,
            None if ch == '"' || ch == '\'' => quote = Some(ch),
            None if ch == '#' => return &line[..idx],
            _ => {}
        }
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Result;

    #[test]
    fn test_watcher_extract_json_and_toml_hex() -> Result<()> {
        let json = r##"{ "appearance": { "accent": "#855cd6" } }"##;
        assert_eq!(
            extract_json_hex(json, "accent"),
            Some(Rgb::from_hex("#855cd6")?)
        );

        let toml = "[colors]\naccent = \"#329652\"\n";
        assert_eq!(
            extract_toml_hex(toml, "accent"),
            Some(Rgb::from_hex("#329652")?)
        );

        assert_eq!(extract_json_hex(r#"{ "accent": "bad" }"#, "accent"), None);
        Ok(())
    }

    #[test]
    fn test_watcher_read_rshell_accent_precedence() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("rcode-accent-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).map_err(|e| crate::error::Error::io("mkdir", None, e))?;

        std::fs::write(dir.join("tokens.toml"), "[colors]\naccent = \"#009192\"\n")
            .map_err(|e| crate::error::Error::io("write", None, e))?;
        let r1 = read_rshell_accent(&dir);
        assert_eq!(r1.source, AccentSource::ThemeTokens);
        assert_eq!(r1.color, Rgb::from_hex("#009192")?);

        std::fs::write(
            dir.join("shell.json"),
            r##"{ "appearance": { "accent": "#ce4774" } }"##,
        )
        .map_err(|e| crate::error::Error::io("write", None, e))?;
        let r2 = read_rshell_accent(&dir);
        assert_eq!(r2.source, AccentSource::ShellAppearance);
        assert_eq!(r2.color, Rgb::from_hex("#ce4774")?);

        let _ = std::fs::remove_dir_all(&dir);
        Ok(())
    }
}
