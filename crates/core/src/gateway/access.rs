//! Schutz des Modell-Endpunkts (GW-015), ohne E/A.
//!
//! Der Endpunkt startet und beendet Server. Damit keine fremde Webseite im Browser des
//! Benutzers das auslösen oder über DNS-Rebinding Antworten lesen kann, gilt vor allem
//! anderen, noch bevor der Körper gelesen wird:
//!
//! 1. `Host` nennt einen Loopback-Namen oder einen im Server-Modus erlaubten Namen; der
//!    Port zählt nicht, weil der Container den Endpunkt an einem anderen Port veröffentlichen
//!    kann.
//! 2. `Origin`, falls vorhanden, steht in der Liste erlaubter Herkünfte; ohne `Origin` darf
//!    der Browser die Anfrage nicht als seitenfremd kennzeichnen.
//! 3. Mit Zugangsschlüssel braucht jede Anfrage über einen anderen als einen Loopback-Namen
//!    den Schlüssel als `Authorization: Bearer …`.

use std::fmt;

/// Namen, die ohne weitere Erlaubnis gelten (GW-015/AK1).
const LOOPBACK: [&str; 3] = ["127.0.0.1", "localhost", "[::1]"];

/// Regeln für den Zugriff.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct AccessRules {
    /// im Server-Modus erlaubte Namen (`--allow-host`, `INFVR_ERLAUBTE_NAMEN`), mit oder
    /// ohne Port
    pub extra_hosts: Vec<String>,
    /// erlaubte Herkünfte (Einstellung `gateway_allowed_origins`)
    pub origins: Vec<String>,
    /// Zugangsschlüssel des Server-Modus (`INFVR_ZUGANG`)
    pub key: Option<String>,
}

// Der Schlüssel erscheint nie in einer Ausgabe (GW-015/AK5).
impl fmt::Debug for AccessRules {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AccessRules")
            .field("extra_hosts", &self.extra_hosts)
            .field("origins", &self.origins)
            .field("key", &self.key.as_ref().map(|_| "‹gesetzt›"))
            .finish()
    }
}

/// Die für die Prüfung nötigen Kopfzeilen einer Anfrage.
#[derive(Debug, Clone, Copy, Default)]
pub struct RequestMeta<'a> {
    pub host: Option<&'a str>,
    pub origin: Option<&'a str>,
    pub sec_fetch_site: Option<&'a str>,
    pub authorization: Option<&'a str>,
}

/// Grund einer Abweisung (GW-015/AK5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Denied {
    Host(String),
    Origin(String),
    CrossSite,
    Key,
}

impl Denied {
    /// HTTP-Status der Abweisung.
    pub fn status(&self) -> u16 {
        match self {
            Denied::Key => 401,
            Denied::Host(_) | Denied::Origin(_) | Denied::CrossSite => 403,
        }
    }

    /// Kennung für das Feld `code` des Fehlers (GW-008/AK5).
    pub fn code(&self) -> &'static str {
        match self {
            Denied::Host(_) => "host_not_allowed",
            Denied::Origin(_) => "origin_not_allowed",
            Denied::CrossSite => "cross_site_request",
            Denied::Key => "access_key_required",
        }
    }
}

impl fmt::Display for Denied {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Denied::Host(h) => write!(
                f,
                "Anfrage abgewiesen: Host {h:?} gehört nicht zu den erlaubten Namen des \
                 Modell-Endpunkts (127.0.0.1, localhost, [::1]; weitere im Server-Modus über \
                 --allow-host bzw. INFVR_ERLAUBTE_NAMEN)."
            ),
            Denied::Origin(o) => write!(
                f,
                "Anfrage abgewiesen: Die Herkunft {o:?} darf den Modell-Endpunkt nicht nutzen. \
                 Seiten im Browser lassen sich unter Modell-Endpunkt › Erlaubte Herkünfte \
                 freigeben."
            ),
            Denied::CrossSite => write!(
                f,
                "Anfrage abgewiesen: Der Browser kennzeichnet sie als seitenfremd und sie nennt \
                 keine erlaubte Herkunft."
            ),
            Denied::Key => write!(
                f,
                "Anfrage abgewiesen: Über diesen Namen braucht der Modell-Endpunkt den \
                 Zugangsschlüssel des Server-Modus (INFVR_ZUGANG) als Authorization: Bearer …"
            ),
        }
    }
}

/// Name aus `Host` oder einem erlaubten Namen, ohne Port, in Kleinbuchstaben.
pub fn host_name(host: &str) -> String {
    let host = host.trim().to_ascii_lowercase();
    if host.starts_with('[') {
        return match host.find(']') {
            Some(end) => host.get(..=end).unwrap_or(&host).to_string(),
            None => host,
        };
    }
    match host.rsplit_once(':') {
        Some((name, port)) if port.chars().all(|c| c.is_ascii_digit()) => name.to_string(),
        _ => host,
    }
}

/// Herkunft in der Form, in der sie verglichen wird.
fn origin_form(origin: &str) -> String {
    origin.trim().trim_end_matches('/').to_ascii_lowercase()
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

/// Prüft eine Anfrage (GW-015/AK1, AK2, AK4). Liefert bei einer erlaubten Herkunft deren
/// Wert, damit der Endpunkt CORS beantworten kann (AK3).
pub fn check(rules: &AccessRules, req: &RequestMeta<'_>) -> Result<Option<String>, Denied> {
    let host = req.host.unwrap_or("");
    let name = host_name(host);
    let loopback = LOOPBACK.contains(&name.as_str());
    let extra = !name.is_empty() && rules.extra_hosts.iter().any(|h| host_name(h) == name);
    if !loopback && !extra {
        return Err(Denied::Host(host.to_string()));
    }
    let cors = match req.origin {
        Some(origin) => {
            let form = origin_form(origin);
            if !rules.origins.iter().any(|o| origin_form(o) == form) {
                return Err(Denied::Origin(origin.to_string()));
            }
            Some(origin.to_string())
        }
        None => {
            let cross = req
                .sec_fetch_site
                .is_some_and(|v| v.trim().eq_ignore_ascii_case("cross-site"));
            if cross {
                return Err(Denied::CrossSite);
            }
            None
        }
    };
    if let Some(key) = &rules.key
        && !loopback
    {
        let given = req
            .authorization
            .and_then(|v| v.trim().strip_prefix("Bearer "))
            .map(str::trim);
        if !given.is_some_and(|g| same(g, key)) {
            return Err(Denied::Key);
        }
    }
    Ok(cors)
}
