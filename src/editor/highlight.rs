use std::path::Path;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    Plain,
    Keyword,
    StringLit,
    Comment,
    TypeName,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Span {
    pub kind: TokenKind,
    pub text: String,
}

const KEYWORDS: &[&str] = &[
    "fn", "let", "mut", "pub", "use", "mod", "struct", "enum", "impl", "match", "if", "else",
    "for", "in", "while", "loop", "return", "true", "false", "const", "static", "where", "type",
    "trait", "async", "await", "def", "class", "from", "import", "try", "except", "pass", "None",
    "as", "is", "not", "and", "or", "with", "function", "export", "var", "self", "Self", "super",
    "crate", "ref",
];

pub fn language_name(path: Option<&Path>) -> &'static str {
    let Some(ext) = path.and_then(Path::extension).and_then(|s| s.to_str()) else {
        return "Plain Text";
    };
    match ext.to_ascii_lowercase().as_str() {
        "rs" => "Rust",
        "py" => "Python",
        "js" | "mjs" => "JavaScript",
        "ts" | "tsx" => "TypeScript",
        "nix" => "Nix",
        "toml" => "TOML",
        "json" => "JSON",
        "md" => "Markdown",
        "sh" | "bash" => "Shell",
        "css" => "CSS",
        "html" => "HTML",
        "xml" => "XML",
        "svg" => "SVG",
        _ => "Plain Text",
    }
}

pub fn tokenize_line(line: &str) -> Vec<Span> {
    let mut spans = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;

    while i < bytes.len() {
        // Line comments (# or //)
        if bytes[i] == b'#' || (bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/') {
            spans.push(Span {
                kind: TokenKind::Comment,
                text: line[i..].to_string(),
            });
            break;
        }
        // Quoted strings
        if bytes[i] == b'"' || bytes[i] == b'\'' {
            let quote = bytes[i];
            let start = i;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' && i + 1 < bytes.len() {
                    i += 2;
                    continue;
                }
                if bytes[i] == quote {
                    i += 1;
                    break;
                }
                i += 1;
            }
            spans.push(Span {
                kind: TokenKind::StringLit,
                text: line[start..i].to_string(),
            });
            continue;
        }
        // Identifiers / keywords / type names
        if is_ident_start(bytes[i]) {
            let start = i;
            i += 1;
            while i < bytes.len() && is_ident_continue(bytes[i]) {
                i += 1;
            }
            let word = &line[start..i];
            let kind = if KEYWORDS.contains(&word) {
                TokenKind::Keyword
            } else if word.bytes().next().is_some_and(|b| b.is_ascii_uppercase()) {
                TokenKind::TypeName
            } else {
                TokenKind::Plain
            };
            spans.push(Span {
                kind,
                text: word.to_string(),
            });
            continue;
        }
        // Plain run
        let start = i;
        let ch = line[i..].chars().next().unwrap_or(' ');
        i += ch.len_utf8();
        while i < bytes.len()
            && bytes[i] != b'#'
            && bytes[i] != b'"'
            && bytes[i] != b'\''
            && !is_ident_start(bytes[i])
            && !(bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/')
        {
            let next_ch = line[i..].chars().next().unwrap_or(' ');
            i += next_ch.len_utf8();
        }
        spans.push(Span {
            kind: TokenKind::Plain,
            text: line[start..i].to_string(),
        });
    }

    if spans.is_empty() {
        spans.push(Span {
            kind: TokenKind::Plain,
            text: " ".to_string(),
        });
    }
    spans
}

fn is_ident_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

fn is_ident_continue(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_highlight_tokenizes_rust_line() {
        let spans = tokenize_line("pub fn open(name: String) // comment");
        assert_eq!(spans[0].kind, TokenKind::Keyword);
        assert_eq!(spans[0].text, "pub");
        assert!(
            spans
                .iter()
                .any(|s| s.kind == TokenKind::TypeName && s.text == "String")
        );
        assert!(spans.iter().any(|s| s.kind == TokenKind::Comment));
    }
}
