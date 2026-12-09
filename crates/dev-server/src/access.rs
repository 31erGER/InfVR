//! Schutz des Server-Modus (DIST-015).
//!
//! Wer die Oberfläche erreicht, kann Programme starten. Deshalb gilt für jede Anfrage,
//! auch für den Kanal der Terminalausgabe:
//!
//! 1. `Host` muss ein erlaubter Name sein (Schutz vor DNS-Rebinding).
//! 2. `Origin`, falls vorhanden, ebenso (Schutz vor Fernsteuerung durch fremde Webseiten).
//! 3. Ist ein Zugangsschlüssel gesetzt, braucht jede Anfrage eine Sitzung oder den
//!    Schlüssel als `Authorization: Bearer …`. Ausgenommen sind nur die Anmeldung und die
//!    Zustandsprüfung des Containers; beide liefern keine Daten.

use std::fmt;
use std::net::SocketAddr;

use axum::http::{HeaderMap, header};

/// Name des Sitzungs-Cookies.
const COOKIE: &str = "infvr_sitzung";

/// Grund einer Abweisung, als Antworttext und für die Fehlerausgabe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rejection {
    Host(String),
    Origin(String),
    CrossSite,
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Rejection::Host(h) => write!(
                f,
                "Anfrage abgewiesen: Host {h:?} gehört nicht zu den erlaubten Namen (--allow-host, INFVR_ERLAUBTE_NAMEN)"
            ),
            Rejection::Origin(o) => write!(
                f,
                "Anfrage abgewiesen: Origin {o:?} gehört nicht zu den erlaubten Namen (--allow-host, INFVR_ERLAUBTE_NAMEN)"
            ),
            Rejection::CrossSite => write!(f, "Anfrage abgewiesen: seitenfremde Anfrage"),
        }
    }
}

/// Regeln für den Zugriff auf den Server-Modus.
pub struct AccessPolicy {
    /// erlaubte Namen in Kleinbuchstaben, mit Port
    allowed: Vec<String>,
    key: Option<String>,
    /// Zufallswert dieser Programmausführung; steht anstelle des Schlüssels im Cookie
    session: String,
}

// Der Schlüssel und die Sitzung erscheinen nie in einer Ausgabe (DIST-015/AK4).
impl fmt::Debug for AccessPolicy {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessPolicy")
            .field("allowed", &self.allowed)
            .field("key", &self.key.as_ref().map(|_| "‹gesetzt›"))
            .finish_non_exhaustive()
    }
}

/// Vergleich ohne vorzeitigen Abbruch, damit die Antwortzeit nichts über den Schlüssel verrät.
fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    let mut diff = a.len() ^ b.len();
    for (i, x) in a.iter().enumerate() {
        diff |= usize::from(x ^ b.get(i).copied().unwrap_or(0));
    }
    diff == 0
}

/// 32 zufällige Bytes als Hex; Quelle ist der Zufallsgenerator des Betriebssystems.
fn random_token() -> String {
    use std::hash::{BuildHasher, Hasher};
    use std::io::Read;
    let mut bytes = [0u8; 32];
    let from_os = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .is_ok();
    if !from_os {
        // Ersatz ohne Zufallsgerät: die vom System zufällig gewählten Schlüssel der Hashtabellen.
        for chunk in bytes.chunks_mut(8) {
            let mut hasher = std::collections::hash_map::RandomState::new().build_hasher();
            hasher.write_u32(std::process::id());
            for (b, v) in chunk.iter_mut().zip(hasher.finish().to_le_bytes()) {
                *b = v;
            }
        }
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

impl AccessPolicy {
    /// Vorgabe der erlaubten Namen: `127.0.0.1`, `localhost` und `[::1]` mit dem eigenen
    /// Port; `extra` nennt weitere (`name:port`). Ein leerer Schlüssel gilt als nicht gesetzt.
    pub fn new(port: u16, extra: &[String], key: Option<String>) -> AccessPolicy {
        let mut allowed = vec![
            format!("127.0.0.1:{port}"),
            format!("localhost:{port}"),
            format!("[::1]:{port}"),
        ];
        for name in extra {
            let name = name.trim().to_ascii_lowercase();
            if !name.is_empty() && !allowed.contains(&name) {
                allowed.push(name);
            }
        }
        AccessPolicy {
            allowed,
            key: key.filter(|k| !k.is_empty()),
            session: random_token(),
        }
    }

    pub fn requires_key(&self) -> bool {
        self.key.is_some()
    }

    /// Beschreibung für die Startmeldung; ohne Schlüssel (DIST-015/AK4).
    pub fn describe(&self) -> String {
        format!(
            "erlaubte Namen: {}; Zugangsschlüssel: {}",
            self.allowed.join(", "),
            if self.requires_key() {
                "gesetzt"
            } else {
                "nicht gesetzt"
            }
        )
    }

    fn name_allowed(&self, name: &str) -> bool {
        let name = name.to_ascii_lowercase();
        self.allowed.contains(&name)
    }

    /// Prüft `Host`, `Origin` und – an der Schnittstelle – die Kennzeichnung seitenfremder
    /// Anfragen durch den Browser (DIST-015/AK1).
    pub fn check_origin(&self, headers: &HeaderMap, api: bool) -> Result<(), Rejection> {
        let host = headers
            .get(header::HOST)
            .and_then(|h| h.to_str().ok())
            .unwrap_or("");
        if !self.name_allowed(host) {
            return Err(Rejection::Host(host.to_string()));
        }
        if let Some(origin) = headers.get(header::ORIGIN) {
            let origin = origin.to_str().unwrap_or("");
            let name = origin
                .strip_prefix("http://")
                .or_else(|| origin.strip_prefix("https://"))
                .unwrap_or("");
            if name.is_empty() || !self.name_allowed(name) {
                return Err(Rejection::Origin(origin.to_string()));
            }
        }
        let cross_site = headers
            .get("sec-fetch-site")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v.eq_ignore_ascii_case("cross-site"));
        if api && cross_site {
            return Err(Rejection::CrossSite);
        }
        Ok(())
    }

    /// Trägt die Anfrage eine gültige Sitzung oder den Schlüssel (DIST-015/AK2)?
    pub fn authenticated(&self, headers: &HeaderMap) -> bool {
        let Some(key) = &self.key else { return true };
        let bearer = headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.strip_prefix("Bearer "));
        if bearer.is_some_and(|b| same(b, key)) {
            return true;
        }
        headers
            .get_all(header::COOKIE)
            .iter()
            .filter_map(|v| v.to_str().ok())
            .flat_map(|v| v.split(';'))
            .filter_map(|pair| pair.trim().split_once('='))
            .any(|(name, value)| name == COOKIE && same(value, &self.session))
    }

    /// Anmeldung mit dem Schlüssel; liefert das Cookie der Sitzung. Es enthält einen
    /// Zufallswert, nicht den Schlüssel, und ist für Skripte der Seite nicht lesbar.
    pub fn login(&self, key: &str) -> Option<String> {
        let expected = self.key.as_ref()?;
        same(key, expected).then(|| {
            format!(
                "{COOKIE}={}; HttpOnly; SameSite=Strict; Path=/",
                self.session
            )
        })
    }
}

/// Warnung beim Start, wenn das Programm über den eigenen Rechner hinaus erreichbar sein
/// kann und kein Zugangsschlüssel gesetzt ist (DIST-015/AK3). `published_at` ist die
/// Mitteilung des Containers (`INFVR_VEROEFFENTLICHT_AN`): die Adresse des Rechners, an die
/// die Compose-Datei den Port veröffentlicht.
pub fn bind_warning(
    listen: SocketAddr,
    has_key: bool,
    published_at: Option<&str>,
) -> Option<String> {
    if has_key || listen.ip().is_loopback() {
        return None;
    }
    let published_locally = published_at
        .and_then(|a| a.trim().parse::<std::net::IpAddr>().ok())
        .is_some_and(|ip| ip.is_loopback());
    if published_locally {
        return None;
    }
    Some(format!(
        "WARNUNG: InfVR lauscht an {listen} und ist damit über diesen Rechner hinaus erreichbar, \
         aber es ist kein Zugangsschlüssel gesetzt. Wer die Oberfläche erreicht, kann Programme \
         starten. INFVR_ZUGANG setzen oder nur an 127.0.0.1 binden bzw. veröffentlichen."
    ))
}
