//! Ausgabe der Engine: begrenzter Zeilenpuffer und Auswertung (RES-001/AK1, PROC-005/AK1).
//!
//! Der Puffer speichert die Rohbytes des Pseudo-Terminals zeilenweise, einschließlich
//! Farbcodes und Wagenrückläufen; die terminaltreue Darstellung ist Sache der Oberfläche.

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

/// Eine vollständige Zeile mit fortlaufender Nummer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Line {
    pub seq: u64,
    pub bytes: Vec<u8>,
}

/// Stand des Puffers für einen sich (wieder) verbindenden Client (PROC-011/AK3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Snapshot {
    pub lines: Vec<Line>,
    /// angefangene, noch nicht abgeschlossene letzte Zeile
    pub partial: Vec<u8>,
    /// Zahl der seit Beginn verworfenen Zeilen
    pub dropped: u64,
}

/// Ringspeicher mit fester Höchstzahl an Zeilen und Höchstlänge je Zeile.
#[derive(Debug, Clone)]
pub struct LineRing {
    capacity: usize,
    max_line_bytes: usize,
    lines: VecDeque<Line>,
    partial: Vec<u8>,
    next_seq: u64,
    dropped: u64,
}

impl LineRing {
    pub fn new(capacity: usize, max_line_bytes: usize) -> Self {
        LineRing {
            capacity: capacity.max(1),
            max_line_bytes: max_line_bytes.max(1),
            lines: VecDeque::new(),
            partial: Vec::new(),
            next_seq: 1,
            dropped: 0,
        }
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    /// Ändert die Höchstzahl; eine kleinere Zahl verwirft die ältesten Zeilen (RES-006/AK3).
    pub fn set_capacity(&mut self, capacity: usize) {
        self.capacity = capacity.max(1);
        self.evict();
    }

    pub fn push(&mut self, mut chunk: &[u8]) {
        while !chunk.is_empty() {
            let room = self.max_line_bytes.saturating_sub(self.partial.len());
            let newline = chunk.iter().position(|&b| b == b'\n');
            match newline {
                Some(pos) if pos <= room => {
                    let (head, rest) = chunk.split_at(pos);
                    self.partial.extend_from_slice(head);
                    self.finish_line();
                    chunk = rest.get(1..).unwrap_or_default();
                }
                _ => {
                    let take = room.min(chunk.len());
                    let (head, rest) = chunk.split_at(take);
                    self.partial.extend_from_slice(head);
                    if self.partial.len() >= self.max_line_bytes {
                        self.finish_line();
                    }
                    chunk = rest;
                }
            }
        }
    }

    fn finish_line(&mut self) {
        let bytes = std::mem::take(&mut self.partial);
        self.lines.push_back(Line {
            seq: self.next_seq,
            bytes,
        });
        self.next_seq += 1;
        self.evict();
    }

    fn evict(&mut self) {
        while self.lines.len() > self.capacity {
            self.lines.pop_front();
            self.dropped += 1;
        }
    }

    pub fn snapshot(&self) -> Snapshot {
        Snapshot {
            lines: self.lines.iter().cloned().collect(),
            partial: self.partial.clone(),
            dropped: self.dropped,
        }
    }

    pub fn lines(&self) -> impl Iterator<Item = &[u8]> {
        self.lines.iter().map(|l| l.bytes.as_slice())
    }

    /// Zeilen einschließlich der angefangenen letzten Zeile.
    pub fn lines_with_partial(&self) -> impl Iterator<Item = &[u8]> {
        self.lines()
            .chain(std::iter::once(self.partial.as_slice()).filter(|p| !p.is_empty()))
    }
}

/// Entfernt Farb- und Steuersequenzen und wendet Wagenrückläufe an (sichtbarer Endstand).
pub fn strip_ansi(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c != '\u{1b}' {
            out.push(c);
            continue;
        }
        match chars.next() {
            // CSI: ESC [ Parameter … Endbyte 0x40–0x7E
            Some('[') => {
                for c in chars.by_ref() {
                    if ('\u{40}'..='\u{7e}').contains(&c) {
                        break;
                    }
                }
            }
            // OSC: ESC ] … BEL oder ESC \
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\u{7}' {
                        break;
                    }
                    if c == '\u{1b}' && chars.peek() == Some(&'\\') {
                        chars.next();
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    match out.rsplit('\r').find(|s| !s.is_empty()) {
        Some(last) => last.to_string(),
        None => String::new(),
    }
}

fn is_error_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    if lower.starts_with("traceback") {
        return false;
    }
    line.starts_with("E ")
        || line.starts_with("F ")
        || ["error", "exception", "fatal", "killed", "panic"]
            .iter()
            .any(|k| lower.contains(k))
}

/// Allgemeine Schlusszeilen, die nur auf eine frühere Ursache verweisen (PROC-005/AK1).
fn is_generic_summary(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    lower.contains("see the log")
        || lower.contains("above the startup report")
        || lower == "e no model started"
        || lower.starts_with("e startup stopped:")
}

/// Letzte aussagekräftige Fehlermeldung der Ausgabe; ohne erkennbare Fehlermeldung die
/// letzte nicht leere Zeile (PROC-005/AK1).
pub fn last_error_line<'a>(lines: impl Iterator<Item = &'a [u8]>) -> Option<String> {
    let mut specific_error = None;
    let mut fallback_error = None;
    let mut last_text = None;
    for raw in lines {
        let text = strip_ansi(&String::from_utf8_lossy(raw)).trim().to_string();
        if text.is_empty() {
            continue;
        }
        if is_error_line(&text) {
            if is_generic_summary(&text) {
                fallback_error = Some(text.clone());
            } else {
                specific_error = Some(text.clone());
            }
        }
        last_text = Some(text);
    }
    specific_error.or(fallback_error).or(last_text)
}

/// Erkannter Download-Fortschritt (PROC-010/AK1).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DownloadProgress {
    pub progress_pct: Option<f32>,
    pub current_file: Option<String>,
}

/// Erkennt Download-Fortschritt im tqdm-Format, z. B.
/// `Downloading model-00001.safetensors:  45%|####  | 2.2G/4.9G`. Maßgeblich ist der
/// sichtbare Endstand der Zeile; ohne „download" und Prozentangabe gibt es nichts
/// (PROC-010/AK2). Das Format ist dem von Hugging Face nachgebildet und an einem echten
/// Download der Engine noch nicht geprüft.
pub fn parse_download_progress(line: &str) -> Option<DownloadProgress> {
    let visible = strip_ansi(line);
    let lower = visible.to_ascii_lowercase();
    let start = lower.find("download")?;
    let bar = visible.find("%|")?;
    let digits: String = visible
        .get(..bar)?
        .chars()
        .rev()
        .take_while(|c| c.is_ascii_digit() || *c == '.')
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    let pct = digits.parse::<f32>().ok()?;
    let head = visible.get(start..bar).unwrap_or_default();
    let file = head
        .split_once(':')
        .map(|(before, _)| before)
        .and_then(|b| b.split_whitespace().nth(1))
        .map(str::to_string);
    Some(DownloadProgress {
        progress_pct: Some(pct),
        current_file: file,
    })
}
