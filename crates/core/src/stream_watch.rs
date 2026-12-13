//! Schleifenwächter für gestreamte Antworten (GW-021, Spec v1.9 §4). Ohne Ein- und Ausgabe:
//! Der Endpunkt reicht jedes Stück unverändert weiter und gibt es zugleich hier hinein. Der
//! Wächter zerlegt die Ereignisse (`data: {…}`) auch über Stückgrenzen hinweg, hält je Antwort
//! und Art die letzten Zeichen und meldet, ob und an welcher Stelle des Stücks der Strom zu
//! beenden ist. Text bleibt nur im Arbeitsspeicher, bis der Wächter fallen gelassen wird
//! (GW-021/AK6, GW-014).

use std::collections::BTreeMap;

use serde_json::Value;

use crate::guardrail::{StreamCounts, StreamGuard};

/// So viele neue Zeichen liegen mindestens zwischen zwei Prüfungen auf Wiederholung.
pub const CHECK_EVERY: usize = 64;

/// Längster Ereignistext, den der Zerleger aufhebt; längere werden übersprungen.
const MAX_EVENT: usize = 4 * 1024 * 1024;

/// Warum der Strom beendet wird.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trigger {
    /// so viele Bytes des zuletzt gegebenen Stücks gehen noch an den Client (bis zum Ende des
    /// auslösenden Ereignisses)
    pub cut: usize,
    pub counts: StreamCounts,
    /// Antwort (`choices[].index`), die ausgelöst hat
    pub index: u64,
    /// Art des Textes: `inhalt` oder `denkanteil`
    pub part: &'static str,
}

/// Wiederholung am Schluss eines Textes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Repetition {
    /// Länge des Abschnitts in Zeichen
    pub unit_len: usize,
    /// Zahl der unmittelbar aufeinanderfolgenden gleichen Abschnitte
    pub repeats: usize,
}

/// Z-Funktion: `z[i]` = Länge des längsten gemeinsamen Anfangs von `s` und `s[i..]`.
fn z_function(s: &[char]) -> Vec<usize> {
    let n = s.len();
    let mut z = vec![0usize; n];
    let (mut l, mut r) = (0usize, 0usize);
    for i in 1..n {
        let mut k = 0;
        if i < r {
            k = (r - i).min(z.get(i - l).copied().unwrap_or(0));
        }
        while i + k < n && s.get(k) == s.get(i + k) {
            k += 1;
        }
        if let Some(slot) = z.get_mut(i) {
            *slot = k;
        }
        if i + k > r {
            l = i;
            r = i + k;
        }
    }
    if let Some(first) = z.first_mut() {
        *first = n;
    }
    z
}

/// Prüft, ob der Schluss von `text` aus mindestens `count` gleichen Abschnitten der Länge
/// 1 ≤ L ≤ `max_len` besteht, die zusammen mindestens `min_span` Zeichen umfassen. Liefert die
/// kürzeste solche Länge.
pub fn repetition_at_end(
    text: &[char],
    count: usize,
    min_span: usize,
    max_len: usize,
) -> Option<Repetition> {
    if count < 2 || text.is_empty() {
        return None;
    }
    let reversed: Vec<char> = text.iter().rev().copied().collect();
    let z = z_function(&reversed);
    let n = reversed.len();
    for len in 1..=max_len.min(n / count) {
        // der Schluss ist periodisch mit Länge `len` über `len + z[len]` Zeichen
        let periodic = len + z.get(len).copied().unwrap_or(0);
        let repeats = periodic / len;
        if repeats >= count && repeats * len >= min_span {
            return Some(Repetition {
                unit_len: len,
                repeats,
            });
        }
    }
    None
}

/// Text einer Art (Inhalt oder Denkanteil) einer Antwort.
#[derive(Debug, Default)]
struct Tail {
    chars: Vec<char>,
    /// alle Zeichen dieser Art seit Beginn
    total: usize,
    /// neue Zeichen seit der letzten Prüfung
    since_check: usize,
}

impl Tail {
    fn push(&mut self, text: &str, keep: usize) {
        let before = self.chars.len();
        self.chars.extend(text.chars());
        let added = self.chars.len() - before;
        self.total += added;
        self.since_check += added;
        if self.chars.len() > keep {
            let drop = self.chars.len() - keep;
            self.chars.drain(..drop);
        }
    }
}

#[derive(Debug, Default)]
struct Answer {
    content: Tail,
    reasoning: Tail,
    finished: bool,
}

/// Wächter einer gestreamten Antwort.
#[derive(Debug)]
pub struct StreamWatch {
    guard: StreamGuard,
    /// Bytes des laufenden, noch nicht abgeschlossenen Ereignisses
    pending: Vec<u8>,
    /// das laufende Ereignis ist zu lang und wird bis zu seinem Ende übersprungen
    skipping: bool,
    answers: BTreeMap<u64, Answer>,
    /// Angaben des letzten lesbaren Ereignisses für den Abschluss
    id: Option<Value>,
    object: Option<Value>,
    model: Option<Value>,
    created: Option<Value>,
    /// Form der Antworten: `delta` (Chat) oder `text` (Vervollständigung)
    chat: bool,
    fired: bool,
}

/// Ende eines Ereignisses im Puffer: Position nach der Leerzeile.
fn event_end(b: &[u8]) -> Option<usize> {
    let mut i = 0;
    while i + 1 < b.len() {
        match (b.get(i), b.get(i + 1)) {
            (Some(b'\n'), Some(b'\n')) => return Some(i + 2),
            (Some(b'\n'), Some(b'\r')) if b.get(i + 2) == Some(&b'\n') => return Some(i + 3),
            _ => {}
        }
        i += 1;
    }
    None
}

/// Daten eines Ereignisses: die Zeilen `data:` zusammengefügt.
fn event_data(event: &[u8]) -> Option<String> {
    let text = std::str::from_utf8(event).ok()?;
    let mut data: Vec<&str> = Vec::new();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("data:") {
            data.push(rest.strip_prefix(' ').unwrap_or(rest));
        }
    }
    if data.is_empty() {
        None
    } else {
        Some(data.join("\n"))
    }
}

impl StreamWatch {
    pub fn new(guard: StreamGuard) -> Self {
        StreamWatch {
            guard,
            pending: Vec::new(),
            skipping: false,
            answers: BTreeMap::new(),
            id: None,
            object: None,
            model: None,
            created: None,
            chat: true,
            fired: false,
        }
    }

    pub fn guard(&self) -> &StreamGuard {
        &self.guard
    }

    fn keep(&self) -> usize {
        self.guard
            .repeat_count
            .saturating_mul(self.guard.repeat_max_len)
    }

    /// Nimmt das nächste Stück des Stroms; `Some`, wenn der Strom nach `cut` Bytes dieses
    /// Stücks zu beenden ist. Nach dem Auslösen bleibt der Wächter stumm.
    pub fn feed(&mut self, chunk: &[u8]) -> Option<Trigger> {
        if self.fired {
            return None;
        }
        // Ein Ereignisende kann über die Grenze zum vorigen Stück reichen
        let mut scan = self.pending.len().saturating_sub(2);
        self.pending.extend_from_slice(chunk);
        while let Some(rel) = event_end(self.pending.get(scan..).unwrap_or_default()) {
            let event: Vec<u8> = self.pending.drain(..scan + rel).collect();
            scan = 0;
            if std::mem::take(&mut self.skipping) {
                continue;
            }
            if let Some(mut trigger) = self.event(&event) {
                // der Rest des Puffers stammt ganz aus diesem Stück
                trigger.cut = chunk.len() - self.pending.len();
                self.pending.clear();
                self.fired = true;
                return Some(trigger);
            }
        }
        if self.pending.len() > MAX_EVENT {
            self.skipping = true;
            let keep = self.pending.len() - 2;
            self.pending.drain(..keep);
        }
        None
    }

    fn event(&mut self, event: &[u8]) -> Option<Trigger> {
        let data = event_data(event)?;
        if data.trim() == "[DONE]" {
            return None;
        }
        let Ok(Value::Object(obj)) = serde_json::from_str::<Value>(&data) else {
            return None;
        };
        for (key, slot) in [
            ("id", &mut self.id),
            ("object", &mut self.object),
            ("model", &mut self.model),
            ("created", &mut self.created),
        ] {
            if let Some(v) = obj.get(key) {
                *slot = Some(v.clone());
            }
        }
        let choices = obj.get("choices").and_then(Value::as_array)?;
        let keep = self.keep();
        let mut trigger = None;
        for choice in choices {
            let index = choice.get("index").and_then(Value::as_u64).unwrap_or(0);
            let delta = choice.get("delta");
            if delta.is_some() {
                self.chat = true;
            } else if choice.get("text").is_some() {
                self.chat = false;
            }
            let answer = self.answers.entry(index).or_default();
            let text_of = |fields: &[String]| -> String {
                let mut out = String::new();
                for f in fields {
                    for source in [delta, Some(choice)].into_iter().flatten() {
                        if let Some(s) = source.get(f).and_then(Value::as_str) {
                            out.push_str(s);
                            break;
                        }
                    }
                }
                out
            };
            let content = text_of(&self.guard.content_fields);
            let reasoning = text_of(&self.guard.reasoning_fields);
            answer.content.push(&content, keep);
            answer.reasoning.push(&reasoning, keep);
            if choice.get("finish_reason").is_some_and(|f| !f.is_null()) {
                answer.finished = true;
            }
            if trigger.is_none() {
                trigger = check(&self.guard, index, answer);
            }
        }
        trigger
    }

    /// Abschließendes Ereignis in der Form der bisherigen, danach `[DONE]` (GW-021/AK1).
    pub fn finish_events(&self) -> Vec<u8> {
        let mut open: Vec<u64> = self
            .answers
            .iter()
            .filter(|(_, a)| !a.finished)
            .map(|(i, _)| *i)
            .collect();
        if open.is_empty() {
            open.push(0);
        }
        let choices: Vec<Value> = open
            .iter()
            .map(|i| {
                if self.chat {
                    serde_json::json!({"index": i, "delta": {}, "finish_reason": "length"})
                } else {
                    serde_json::json!({"index": i, "text": "", "finish_reason": "length"})
                }
            })
            .collect();
        let mut event = serde_json::Map::new();
        for (key, v) in [
            ("id", &self.id),
            ("object", &self.object),
            ("created", &self.created),
            ("model", &self.model),
        ] {
            if let Some(v) = v {
                event.insert(key.to_string(), v.clone());
            }
        }
        event.insert("choices".into(), Value::Array(choices));
        format!("data: {}\n\ndata: [DONE]\n\n", Value::Object(event)).into_bytes()
    }
}

fn check(guard: &StreamGuard, index: u64, answer: &mut Answer) -> Option<Trigger> {
    let limit = guard.reasoning_max_chars;
    if limit > 0 && answer.reasoning.total > limit {
        return Some(Trigger {
            cut: 0,
            index,
            part: "denkanteil",
            counts: StreamCounts {
                reason: "denkanteil".into(),
                unit_len: 0,
                repeats: 0,
                chars: answer.reasoning.total as u64,
            },
        });
    }
    for (part, tail) in [
        ("inhalt", &mut answer.content),
        ("denkanteil", &mut answer.reasoning),
    ] {
        if tail.since_check < CHECK_EVERY {
            continue;
        }
        tail.since_check = 0;
        if let Some(r) = repetition_at_end(
            &tail.chars,
            guard.repeat_count,
            guard.repeat_min_span,
            guard.repeat_max_len,
        ) {
            return Some(Trigger {
                cut: 0,
                index,
                part,
                counts: StreamCounts {
                    reason: "wiederholung".into(),
                    unit_len: r.unit_len as u64,
                    repeats: r.repeats as u64,
                    chars: tail.total as u64,
                },
            });
        }
    }
    None
}
