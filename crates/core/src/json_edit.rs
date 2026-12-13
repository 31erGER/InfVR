//! Bytegenaue Änderungen an JSON-Körpern (GW-007/AK1, GW-018/AK3, Spec v1.9 §3.3).
//!
//! Der Körper wird nie neu geschrieben: Ein Wert wird an seiner Stelle ersetzt, ein neues
//! Feld als letztes Mitglied vor der schließenden Klammer seines Objekts eingefügt, ein
//! gestrichenes Feld samt Komma entfernt. Kommt ein Schlüssel im selben Objekt mehrfach vor,
//! gilt wie bei üblichen JSON-Lesern der letzte.

use serde_json::Value;

pub(crate) fn skip_ws(b: &[u8], mut i: usize) -> usize {
    while matches!(b.get(i), Some(b' ' | b'\t' | b'\n' | b'\r')) {
        i += 1;
    }
    i
}

/// Ende einer Zeichenkette, die bei `i` mit `"` beginnt (Index nach dem schließenden `"`).
fn string_end(b: &[u8], i: usize) -> Option<usize> {
    let mut j = i + 1;
    loop {
        match b.get(j)? {
            b'\\' => j += 2,
            b'"' => return Some(j + 1),
            _ => j += 1,
        }
    }
}

/// Ende eines JSON-Werts, der bei `i` beginnt.
fn value_end(b: &[u8], i: usize) -> Option<usize> {
    match b.get(i)? {
        b'"' => string_end(b, i),
        b'{' | b'[' => {
            let mut depth = 0usize;
            let mut j = i;
            loop {
                match b.get(j)? {
                    b'"' => {
                        j = string_end(b, j)?;
                        continue;
                    }
                    b'{' | b'[' => depth += 1,
                    b'}' | b']' => {
                        depth = depth.checked_sub(1)?;
                        if depth == 0 {
                            return Some(j + 1);
                        }
                    }
                    _ => {}
                }
                j += 1;
            }
        }
        _ => {
            let mut j = i;
            while let Some(c) = b.get(j) {
                if matches!(c, b',' | b'}' | b']' | b' ' | b'\t' | b'\n' | b'\r') {
                    break;
                }
                j += 1;
            }
            (j > i).then_some(j)
        }
    }
}

/// Ein Mitglied eines Objekts mit seiner Lage im Körper.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    pub key: String,
    /// Index des öffnenden `"` des Schlüssels
    pub key_start: usize,
    pub value_start: usize,
    pub value_end: usize,
}

/// Mitglieder des Objekts, dessen `{` bei `open` steht, und der Index seiner `}`.
pub fn members(b: &[u8], open: usize) -> Option<(Vec<Member>, usize)> {
    if b.get(open) != Some(&b'{') {
        return None;
    }
    let mut out = Vec::new();
    let mut i = open + 1;
    loop {
        i = skip_ws(b, i);
        match b.get(i)? {
            b'}' => return Some((out, i)),
            b',' => {
                i += 1;
                continue;
            }
            b'"' => {}
            _ => return None,
        }
        let key_end = string_end(b, i)?;
        let key: String = serde_json::from_slice(b.get(i..key_end)?).ok()?;
        let colon = skip_ws(b, key_end);
        if b.get(colon) != Some(&b':') {
            return None;
        }
        let value_start = skip_ws(b, colon + 1);
        let value_end = value_end(b, value_start)?;
        out.push(Member {
            key,
            key_start: i,
            value_start,
            value_end,
        });
        i = value_end;
    }
}

/// Index der `{` des obersten Objekts; `None`, wenn der Körper nicht damit beginnt.
pub fn root_object(b: &[u8]) -> Option<usize> {
    let i = skip_ws(b, 0);
    (b.get(i) == Some(&b'{')).then_some(i)
}

/// Lage eines Felds nach seinem Pfad.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Located {
    /// Wert gefunden (letztes Vorkommen)
    Found { start: usize, end: usize },
    /// Das Objekt bei `open` hat den Schlüssel `rest[0]` nicht; `rest` sind die fehlenden
    /// Schlüssel ab dort.
    Missing { open: usize, rest: Vec<String> },
    /// Auf dem Weg steht kein Objekt; `at` ist der Pfad bis dorthin.
    NotObject { at: String },
}

/// Findet ein Feld nach seinem Pfad aus Schlüsseln; `None` ohne lesbares oberstes Objekt.
pub fn locate(b: &[u8], path: &[String]) -> Option<Located> {
    let mut open = root_object(b)?;
    for (depth, key) in path.iter().enumerate() {
        let (list, _) = members(b, open)?;
        let Some(m) = list.iter().rev().find(|m| m.key == *key) else {
            return Some(Located::Missing {
                open,
                rest: path.get(depth..)?.to_vec(),
            });
        };
        if depth + 1 == path.len() {
            return Some(Located::Found {
                start: m.value_start,
                end: m.value_end,
            });
        }
        if b.get(m.value_start) != Some(&b'{') {
            return Some(Located::NotObject {
                at: path.get(..=depth)?.join("."),
            });
        }
        open = m.value_start;
    }
    None
}

/// Liest den Wert an einer Stelle.
pub fn value_at(b: &[u8], start: usize, end: usize) -> Option<Value> {
    serde_json::from_slice(b.get(start..end)?).ok()
}

/// Ersetzt die Bytes `start..end` durch `with`.
pub fn splice(b: &[u8], start: usize, end: usize, with: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(b.len() + with.len());
    out.extend_from_slice(b.get(..start)?);
    out.extend_from_slice(with);
    out.extend_from_slice(b.get(end..)?);
    Some(out)
}

/// Fügt `rest[0]` als letztes Mitglied in das Objekt bei `open` ein; fehlen mehrere
/// Schlüssel, entstehen die Objekte dazwischen.
pub fn insert(b: &[u8], open: usize, rest: &[String], value: &Value) -> Option<Vec<u8>> {
    let (first, deeper) = rest.split_first()?;
    let mut nested = value.clone();
    for key in deeper.iter().rev() {
        let mut map = serde_json::Map::new();
        map.insert(key.clone(), nested);
        nested = Value::Object(map);
    }
    let member = format!(
        "{}:{}",
        serde_json::to_string(first).ok()?,
        serde_json::to_string(&nested).ok()?
    );
    let (list, _) = members(b, open)?;
    match list.last() {
        Some(last) => splice(
            b,
            last.value_end,
            last.value_end,
            format!(",{member}").as_bytes(),
        ),
        None => splice(b, open + 1, open + 1, member.as_bytes()),
    }
}

/// Entfernt jedes Vorkommen von `key` im Objekt bei `open` samt Komma.
pub fn remove_all(b: &[u8], open: usize, key: &str) -> Option<Vec<u8>> {
    let mut out = b.to_vec();
    loop {
        let (list, _) = members(&out, open)?;
        let Some(idx) = list.iter().rposition(|m| m.key == key) else {
            return Some(out);
        };
        let m = list.get(idx)?;
        let (start, end) = if idx > 0 {
            (list.get(idx - 1)?.value_end, m.value_end)
        } else if let Some(next) = list.get(1) {
            (m.key_start, next.key_start)
        } else {
            (m.key_start, m.value_end)
        };
        out = splice(&out, start, end, b"")?;
    }
}
