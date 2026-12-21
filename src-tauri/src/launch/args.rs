//! Splitting a game's launch-argument string.
//!
//! Whitespace separates arguments, double quotes group them (quotes removed),
//! `\"` inside a quoted run is a literal `"`, and an empty quoted pair `""`
//! yields an empty argument.

/// Splits `s` into arguments for a game's command line.
pub fn split_args(s: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_token = false;
    let mut in_quote = false;
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if in_quote {
            if c == '\\' && chars.peek() == Some(&'"') {
                cur.push('"');
                chars.next();
            } else if c == '"' {
                in_quote = false;
            } else {
                cur.push(c);
            }
        } else if c == '"' {
            in_quote = true;
            in_token = true;
        } else if c.is_whitespace() {
            if in_token {
                out.push(std::mem::take(&mut cur));
                in_token = false;
            }
        } else {
            cur.push(c);
            in_token = true;
        }
    }
    if in_token {
        out.push(cur);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_quoted_arguments_and_preserves_inner_quotes() {
        assert_eq!(
            split_args(r#"-lang "pt-BR" -dx12"#),
            vec!["-lang", "pt-BR", "-dx12"]
        );
        assert_eq!(
            split_args(r#"--title "My \"Game\"" --fullscreen"#),
            vec!["--title", "My \"Game\"", "--fullscreen"]
        );
        assert!(split_args("").is_empty());
        assert!(split_args("   ").is_empty());
        assert_eq!(split_args(r#""" x"#), vec!["", "x"]);
        assert_eq!(split_args("  -a   -b  "), vec!["-a", "-b"]);
    }

    #[test]
    fn keeps_unquoted_backslashes_and_joins_adjacent_quotes() {
        assert_eq!(
            split_args(r#"C:\Games\save -o "" --path "C:\My Games\x""#),
            vec!["C:\\Games\\save", "-o", "", "--path", "C:\\My Games\\x"]
        );
        assert_eq!(split_args(r#"-a="one two""#), vec!["-a=one two"]);
        assert_eq!(split_args(r#""""#), vec![""]);
    }
}
