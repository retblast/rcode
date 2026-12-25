#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OutlineSymbol {
    pub name: String,
    pub kind: &'static str,
    pub line: u32,
}

pub fn extract_symbols(text: &str) -> Vec<OutlineSymbol> {
    let mut symbols = Vec::new();
    for (idx, raw) in text.lines().enumerate() {
        let line_no = idx as u32 + 1;
        let trimmed = raw.trim_start();
        if let Some(name) = parse_after_keyword(trimmed, "class ") {
            symbols.push(OutlineSymbol {
                name,
                kind: "class",
                line: line_no,
            });
        } else if let Some(name) = parse_after_keyword(trimmed, "def ") {
            symbols.push(OutlineSymbol {
                name,
                kind: "fn",
                line: line_no,
            });
        } else if let Some(name) = parse_after_keyword(trimmed, "fn ")
            .or_else(|| parse_after_keyword(trimmed, "pub fn "))
            .or_else(|| parse_after_keyword(trimmed, "pub(crate) fn "))
        {
            symbols.push(OutlineSymbol {
                name,
                kind: "fn",
                line: line_no,
            });
        } else if let Some(name) = parse_after_keyword(trimmed, "struct ")
            .or_else(|| parse_after_keyword(trimmed, "pub struct "))
        {
            symbols.push(OutlineSymbol {
                name,
                kind: "struct",
                line: line_no,
            });
        } else if let Some(name) = parse_after_keyword(trimmed, "enum ")
            .or_else(|| parse_after_keyword(trimmed, "pub enum "))
        {
            symbols.push(OutlineSymbol {
                name,
                kind: "enum",
                line: line_no,
            });
        } else if let Some(name) = parse_after_keyword(trimmed, "impl ") {
            symbols.push(OutlineSymbol {
                name,
                kind: "impl",
                line: line_no,
            });
        }
    }
    symbols
}

pub fn active_symbol_for_line(symbols: &[OutlineSymbol], line: u32) -> Option<&OutlineSymbol> {
    symbols.iter().rev().find(|sym| sym.line <= line)
}

fn parse_after_keyword(trimmed: &str, keyword: &str) -> Option<String> {
    let rest = trimmed.strip_prefix(keyword)?;
    let name: String = rest
        .chars()
        .take_while(|ch| ch.is_alphanumeric() || *ch == '_' || *ch == '<' || *ch == '>')
        .collect();
    if name.is_empty() {
        None
    } else {
        Some(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_outline_extracts_rust_and_python_symbols() {
        let src = "pub struct Editor {}\nimpl Editor {\n    pub fn open() {}\n}\nclass Helper:\n    def run(self):\n        pass\n";
        let syms = extract_symbols(src);
        let names: Vec<&str> = syms.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["Editor", "Editor", "open", "Helper", "run"]);
        assert_eq!(
            active_symbol_for_line(&syms, 3).map(|s| s.name.as_str()),
            Some("open")
        );
    }
}
