use std::fs;
use std::path::Path;

use crate::error::{Error, Result};
use crate::tabs::model::LineEnding;

#[derive(Debug, Clone)]
pub struct LoadedDocument {
    pub content: String,
    pub line_ending: LineEnding,
}

pub fn detect_line_ending(text: &str) -> LineEnding {
    if text.contains("\r\n") {
        LineEnding::Crlf
    } else if text.contains('\r') {
        LineEnding::Cr
    } else {
        LineEnding::Lf
    }
}

pub fn normalize_to_lf(text: &str) -> String {
    text.replace("\r\n", "\n").replace('\r', "\n")
}

pub fn convert_line_ending(lf_text: &str, ending: LineEnding) -> String {
    let normalized = normalize_to_lf(lf_text);
    match ending {
        LineEnding::Lf => normalized,
        LineEnding::Crlf => normalized.replace('\n', "\r\n"),
        LineEnding::Cr => normalized.replace('\n', "\r"),
    }
}

pub fn read_document(path: &Path) -> Result<LoadedDocument> {
    let bytes = fs::read(path)
        .map_err(|source| Error::io("Could not read file", Some(path.into()), source))?;
    let raw = String::from_utf8(bytes).map_err(|_| Error::InvalidUtf8 {
        path: path.to_path_buf(),
    })?;
    let line_ending = detect_line_ending(&raw);
    let content = normalize_to_lf(&raw);
    Ok(LoadedDocument {
        content,
        line_ending,
    })
}

pub fn write_document(path: &Path, lf_content: &str, ending: LineEnding) -> Result<()> {
    let encoded = convert_line_ending(lf_content, ending);
    fs::write(path, encoded.as_bytes())
        .map_err(|source| Error::io("Could not save file", Some(path.into()), source))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_buffer_detect_and_convert_line_endings() {
        assert_eq!(detect_line_ending("a\nb\n"), LineEnding::Lf);
        assert_eq!(detect_line_ending("a\r\nb\r\n"), LineEnding::Crlf);
        assert_eq!(detect_line_ending("a\rb\r"), LineEnding::Cr);

        assert_eq!(normalize_to_lf("a\r\nb\rc\n"), "a\nb\nc\n");
        assert_eq!(convert_line_ending("a\nb", LineEnding::Crlf), "a\r\nb");
        assert_eq!(convert_line_ending("a\nb", LineEnding::Cr), "a\rb");
    }
}
