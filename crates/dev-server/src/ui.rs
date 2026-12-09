//! Auslieferung der Oberfläche: eingebaut in das Programm (Server-Modus, DIST-012/AK2)
//! oder aus einem Verzeichnis (Entwicklungsmodus).

use std::path::PathBuf;

use axum::body::Body;
use axum::http::{HeaderValue, StatusCode, Uri, header};
use axum::response::{IntoResponse, Response};

/// Eine Datei der gebauten Oberfläche; `path` ohne führenden Schrägstrich.
#[derive(Debug, Clone, Copy)]
pub struct Asset {
    pub path: &'static str,
    pub bytes: &'static [u8],
}

/// Woher die Oberfläche kommt.
#[derive(Debug, Clone)]
pub enum Ui {
    /// keine Oberfläche, nur die Schnittstelle
    None,
    /// Dateien eines Verzeichnisses (Entwicklungsmodus)
    Dir(PathBuf),
    /// in das Programm eingebaut (Server-Modus)
    Embedded(&'static [Asset]),
}

impl From<Option<PathBuf>> for Ui {
    fn from(dir: Option<PathBuf>) -> Self {
        dir.map_or(Ui::None, Ui::Dir)
    }
}

fn content_type(path: &str) -> &'static str {
    match path.rsplit_once('.').map(|(_, ext)| ext) {
        Some("html") => "text/html; charset=utf-8",
        Some("js" | "mjs") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("json" | "map") => "application/json",
        Some("svg") => "image/svg+xml",
        Some("png") => "image/png",
        Some("ico") => "image/x-icon",
        Some("woff2") => "font/woff2",
        Some("txt") => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Liefert eine eingebaute Datei. Es gibt keinen Griff ins Dateisystem: Was nicht in der
/// Liste steht, existiert nicht.
pub fn embedded(assets: &'static [Asset], uri: &Uri) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let Some(asset) = assets.iter().find(|a| a.path == path) else {
        return StatusCode::NOT_FOUND.into_response();
    };
    // Die Einstiegsseite immer frisch (sie verweist auf die Dateien der aktuellen Version);
    // die übrigen Dateien tragen einen Hash im Namen.
    let cache = if path == "index.html" {
        "no-cache"
    } else {
        "public, max-age=31536000, immutable"
    };
    let mut response = Response::new(Body::from(asset.bytes));
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static(content_type(path)),
    );
    headers.insert(header::CACHE_CONTROL, HeaderValue::from_static(cache));
    response
}

/// Anmeldeseite, wenn ein Zugangsschlüssel verlangt wird (DIST-015/AK2). Sie enthält keine
/// Daten des Dienstes; der Schlüssel wird verdeckt eingegeben (AK4).
pub const LOGIN_PAGE: &str = r#"<!doctype html>
<html lang="de">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>InfVR – Anmeldung</title>
<style>
  body { margin: 0; min-height: 100vh; display: grid; place-items: center; background: #101418;
         color: #E4E8EC; font: 15px/1.5 Inter, system-ui, sans-serif; }
  form { background: #161B21; border: 1px solid #2A323C; border-radius: 8px; padding: 28px;
         width: min(360px, 90vw); display: grid; gap: 12px; }
  h1 { font-size: 20px; margin: 0; }
  p { margin: 0; color: #A3ADB8; }
  input, button { font: inherit; padding: 9px 11px; border-radius: 6px; border: 1px solid #2A323C;
                  background: #101418; color: inherit; }
  button { background: #7CC4F4; color: #101418; border-color: #7CC4F4; cursor: pointer; }
  #fehler { color: #FF8A80; min-height: 1.5em; }
</style>
</head>
<body>
<form id="anmeldung">
  <h1>InfVR</h1>
  <p>Diese Oberfläche ist mit einem Zugangsschlüssel geschützt (INFVR_ZUGANG).</p>
  <label for="schluessel">Zugangsschlüssel</label>
  <input id="schluessel" type="password" autocomplete="current-password" autofocus required>
  <button type="submit">Anmelden</button>
  <p id="fehler" role="alert"></p>
</form>
<script>
  document.getElementById('anmeldung').addEventListener('submit', async (e) => {
    e.preventDefault();
    const antwort = await fetch('/api/anmelden', {
      method: 'POST',
      headers: { 'content-type': 'application/json' },
      body: JSON.stringify({ schluessel: document.getElementById('schluessel').value }),
    });
    if (antwort.ok) location.reload();
    else document.getElementById('fehler').textContent = 'Der Zugangsschlüssel stimmt nicht.';
  });
</script>
</body>
</html>
"#;

/// Seite eines Programms, in das keine Oberfläche eingebaut wurde (Build ohne
/// `frontend/dist`); die Schnittstelle funktioniert trotzdem.
pub const MISSING_PAGE: &str = "<!doctype html><meta charset=\"utf-8\"><title>InfVR</title>\
<p>In dieses Programm ist keine Oberfläche eingebaut. Zuerst die Oberfläche bauen \
(<code>npm run build</code> im Ordner <code>frontend</code>), dann das Programm neu bauen; \
siehe docs/entwicklung.md.</p>";
