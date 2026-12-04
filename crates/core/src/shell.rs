//! POSIX-Maskierung und -Zerlegung von Befehlszeilen (FLAG-006/AK3, FLAG-010/AK3).
//!
//! Die Zerlegung versteht Leerraum, einfache und doppelte Anführungszeichen, Backslash und
//! Zeilenfortsetzung. Alles, was eine Shell erweitern oder umleiten würde (Variablen,
//! Befehlsersetzung, Operatoren, Platzhalter), wird mit Position abgewiesen statt anders
//! gedeutet als von einer Shell.

/// Zeichen, die ohne Maskierung in einem Wort stehen dürfen.
fn is_safe(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(c, '_' | '@' | '%' | '+' | '=' | ':' | ',' | '.' | '/' | '-')
}

/// Maskiert ein Wort für eine POSIX-Shell.
pub fn quote(word: &str) -> String {
    if !word.is_empty() && word.chars().all(is_safe) {
        return word.to_string();
    }
    let mut out = String::with_capacity(word.len() + 2);
    out.push('\'');
    for c in word.chars() {
        if c == '\'' {
            out.push_str("'\\''");
        } else {
            out.push(c);
        }
    }
    out.push('\'');
    out
}

/// Art eines Zerlegungsfehlers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SplitErrorKind {
    UnclosedSingleQuote,
    UnclosedDoubleQuote,
    TrailingBackslash,
    /// Shell-Syntax, die das Produkt nicht nachbildet (z. B. `$`, `|`, `*`).
    Unsupported(char),
}

/// Fehler mit Position (0-basierter Zeichenindex) in der Zeile.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Spalte {}: {}", .position + 1, describe(.kind))]
pub struct SplitError {
    pub position: usize,
    pub kind: SplitErrorKind,
}

fn describe(kind: &SplitErrorKind) -> String {
    match kind {
        SplitErrorKind::UnclosedSingleQuote => {
            "einfaches Anführungszeichen wird nicht geschlossen".into()
        }
        SplitErrorKind::UnclosedDoubleQuote => {
            "doppeltes Anführungszeichen wird nicht geschlossen".into()
        }
        SplitErrorKind::TrailingBackslash => "Backslash am Zeilenende".into(),
        SplitErrorKind::Unsupported(c) => {
            format!("{c:?} wird nicht unterstützt; Wert in einfache Anführungszeichen setzen")
        }
    }
}

/// Ein Wort der Zeile mit seiner Startposition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub text: String,
    pub position: usize,
}

/// Zerlegt eine Zeile in Wörter.
pub fn split(line: &str) -> Result<Vec<String>, SplitError> {
    Ok(split_tokens(line)?.into_iter().map(|t| t.text).collect())
}

/// Zerlegt eine Zeile in Wörter mit Positionen.
pub fn split_tokens(line: &str) -> Result<Vec<Token>, SplitError> {
    let chars: Vec<char> = line.chars().collect();
    let mut tokens = Vec::new();
    let mut current: Option<Token> = None;
    let mut i = 0;
    let err = |position, kind| SplitError { position, kind };

    while let Some(&c) = chars.get(i) {
        match c {
            ' ' | '\t' | '\n' | '\r' => {
                if let Some(t) = current.take() {
                    tokens.push(t);
                }
                i += 1;
            }
            '\\' => match chars.get(i + 1) {
                Some('\n') => i += 2,
                Some(&next) => {
                    word(&mut current, i).push(next);
                    i += 2;
                }
                None => return Err(err(i, SplitErrorKind::TrailingBackslash)),
            },
            '\'' => {
                let start = i;
                let text = word(&mut current, start);
                i += 1;
                loop {
                    match chars.get(i) {
                        Some('\'') => break,
                        Some(&ch) => text.push(ch),
                        None => return Err(err(start, SplitErrorKind::UnclosedSingleQuote)),
                    }
                    i += 1;
                }
                i += 1;
            }
            '"' => {
                let start = i;
                let text = word(&mut current, start);
                i += 1;
                loop {
                    match chars.get(i) {
                        Some('"') => break,
                        Some('\\') => match chars.get(i + 1) {
                            Some('\n') => i += 1,
                            Some(&next @ ('$' | '`' | '"' | '\\')) => {
                                text.push(next);
                                i += 1;
                            }
                            _ => text.push('\\'),
                        },
                        Some(&ch @ ('$' | '`')) => {
                            return Err(err(i, SplitErrorKind::Unsupported(ch)));
                        }
                        Some(&ch) => text.push(ch),
                        None => return Err(err(start, SplitErrorKind::UnclosedDoubleQuote)),
                    }
                    i += 1;
                }
                i += 1;
            }
            '$' | '`' | '|' | '&' | ';' | '<' | '>' | '(' | ')' | '*' | '?' | '[' => {
                return Err(err(i, SplitErrorKind::Unsupported(c)));
            }
            '#' | '~' if current.is_none() => {
                return Err(err(i, SplitErrorKind::Unsupported(c)));
            }
            _ => {
                word(&mut current, i).push(c);
                i += 1;
            }
        }
    }
    if let Some(t) = current.take() {
        tokens.push(t);
    }
    Ok(tokens)
}

fn word(current: &mut Option<Token>, position: usize) -> &mut String {
    &mut current
        .get_or_insert_with(|| Token {
            text: String::new(),
            position,
        })
        .text
}
