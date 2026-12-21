//! Minimal Valve KeyValues (VDF/ACF) text parser.
//!
//! Supports quoted strings with `\"` and `\\` escapes, bare tokens, `{`/`}`
//! blocks, `//` line comments, and lowercases all keys.

use anyhow::{bail, Result};

#[derive(Clone, Debug, PartialEq)]
pub enum Vdf {
    Str(String),
    Obj(Vec<(String, Vdf)>),
}

#[derive(Debug, PartialEq)]
enum Tok {
    Str(String),
    Open,
    Close,
}

impl Vdf {
    pub fn parse(input: &str) -> Result<Vdf> {
        let tokens = tokenize(input)?;
        let mut pos = 0usize;
        let obj = parse_object(&tokens, &mut pos, true)?;
        if pos < tokens.len() {
            bail!("unexpected trailing token in VDF");
        }
        Ok(obj)
    }

    pub fn get(&self, key: &str) -> Option<&Vdf> {
        match self {
            Vdf::Obj(entries) => entries
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(key))
                .map(|(_, v)| v),
            Vdf::Str(_) => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Vdf::Str(s) => Some(s),
            Vdf::Obj(_) => None,
        }
    }
}

fn tokenize(input: &str) -> Result<Vec<Tok>> {
    let chars: Vec<char> = input.chars().collect();
    let n = chars.len();
    let mut i = 0usize;
    let mut out = Vec::new();
    while i < n {
        let c = chars[i];
        if c.is_whitespace() {
            i += 1;
            continue;
        }
        if c == '/' && i + 1 < n && chars[i + 1] == '/' {
            while i < n && chars[i] != '\n' {
                i += 1;
            }
            continue;
        }
        if c == '{' {
            out.push(Tok::Open);
            i += 1;
            continue;
        }
        if c == '}' {
            out.push(Tok::Close);
            i += 1;
            continue;
        }
        if c == '"' {
            i += 1;
            let mut s = String::new();
            let mut closed = false;
            while i < n {
                let ch = chars[i];
                if ch == '\\' && i + 1 < n {
                    let next = chars[i + 1];
                    match next {
                        '"' => s.push('"'),
                        '\\' => s.push('\\'),
                        other => {
                            s.push('\\');
                            s.push(other);
                        }
                    }
                    i += 2;
                    continue;
                }
                if ch == '"' {
                    closed = true;
                    i += 1;
                    break;
                }
                s.push(ch);
                i += 1;
            }
            if !closed {
                bail!("unterminated quoted string in VDF");
            }
            out.push(Tok::Str(s));
            continue;
        }
        // Bare token: runs until whitespace, quote, brace, or a // comment.
        let start = i;
        while i < n {
            let ch = chars[i];
            if ch.is_whitespace() || ch == '{' || ch == '}' || ch == '"' {
                break;
            }
            if ch == '/' && i + 1 < n && chars[i + 1] == '/' {
                break;
            }
            i += 1;
        }
        if i == start {
            bail!("unexpected character '{}' in VDF", chars[i]);
        }
        out.push(Tok::Str(chars[start..i].iter().collect()));
    }
    Ok(out)
}

fn parse_object(tokens: &[Tok], pos: &mut usize, root: bool) -> Result<Vdf> {
    let mut entries: Vec<(String, Vdf)> = Vec::new();
    loop {
        match tokens.get(*pos) {
            None => {
                if root {
                    return Ok(Vdf::Obj(entries));
                }
                bail!("unexpected end of input inside VDF block");
            }
            Some(Tok::Close) => {
                if root {
                    bail!("unexpected '}}' at top level");
                }
                *pos += 1;
                return Ok(Vdf::Obj(entries));
            }
            Some(Tok::Open) => bail!("unexpected '{{' where a key was expected"),
            Some(Tok::Str(key)) => {
                let key = key.to_ascii_lowercase();
                *pos += 1;
                match tokens.get(*pos) {
                    Some(Tok::Str(val)) => {
                        entries.push((key, Vdf::Str(val.clone())));
                        *pos += 1;
                    }
                    Some(Tok::Open) => {
                        *pos += 1;
                        let child = parse_object(tokens, pos, false)?;
                        entries.push((key, child));
                    }
                    _ => bail!("missing value for key '{key}'"),
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_library_folders_with_escaped_windows_paths() {
        let text = r#"
"libraryfolders"
{
    "0"
    {
        "path"        "C:\\Program Files (x86)\\Steam"
        "label"       ""
        "apps"
        {
            "228980"  "123"
        }
    }
    "1"
    {
        "path"        "D:\\SteamLibrary"
        "apps"
        {
            "570"  "123"
        }
    }
}
"#;
        let vdf = Vdf::parse(text).unwrap();
        let folders = vdf.get("libraryfolders").expect("root key");
        let first = folders.get("0").expect("entry 0");
        assert_eq!(first.get("path").and_then(|v| v.as_str()), Some(r"C:\Program Files (x86)\Steam"));
        assert_eq!(first.get("apps").and_then(|a| a.get("228980")).and_then(|v| v.as_str()), Some("123"));
        assert!(first.get("PATH").is_some(), "lookup is case-insensitive");
        assert!(vdf.get("missing").is_none());
        assert!(Vdf::parse("\"unterminated").is_err());
        assert!(Vdf::parse("\"a\" { \"b\" }").is_err());
    }

    #[test]
    fn parses_bare_tokens_and_comments() {
        let text = r#"
// a comment line
#not a comment marker we support
root
{
    // indented comment
    BareKey   barevalue
    quoted   "has \"quote\" and \\ backslash"
    num      "42" // trailing comment
    nested { inner "x" }
}
"#;
        let vdf = Vdf::parse(text).unwrap();
        let root = vdf.get("root").expect("root");
        assert_eq!(root.get("barekey").and_then(|v| v.as_str()), Some("barevalue"));
        assert_eq!(root.get("quoted").and_then(|v| v.as_str()), Some("has \"quote\" and \\ backslash"));
        assert_eq!(root.get("num").and_then(|v| v.as_str()), Some("42"));
        assert_eq!(root.get("nested").and_then(|n| n.get("inner")).and_then(|v| v.as_str()), Some("x"));
    }
}
