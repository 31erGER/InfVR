//! Adressen außerhalb der Oberfläche (DIST-020/AK4): Was die Oberfläche im Browser in einem
//! neuen Tab öffnet, öffnet die Desktop-App im Standardbrowser des Systems. Die Web-Ansicht
//! selbst öffnet keine weiteren Fenster (Tauri 2 ohne Handler für neue Fenster).

/// Größte angenommene Länge einer Adresse.
pub const MAX_LEN: usize = 4096;

/// Prüft eine Adresse vor der Übergabe an den Browser des Systems: nur `http://` und
/// `https://`, mit Rechnername, ohne Leer- und Steuerzeichen. Andere Arten (`file:`,
/// `javascript:`, Programmaufrufe) öffnet die Hülle nicht.
pub fn external_url(url: &str) -> Result<&str, String> {
    if url.len() > MAX_LEN {
        return Err(format!("Adresse länger als {MAX_LEN} Zeichen"));
    }
    if url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("Adresse enthält Leer- oder Steuerzeichen".into());
    }
    let lower = url.to_ascii_lowercase();
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))
        .ok_or_else(|| format!("nur Adressen über HTTP(S): {url}"))?;
    let host = rest.split(['/', '?', '#']).next().unwrap_or_default();
    let host = host.rsplit('@').next().unwrap_or_default();
    if host.is_empty() || host.starts_with(':') {
        return Err(format!("Adresse ohne Rechnername: {url}"));
    }
    Ok(url)
}

/// Programm, das eine Adresse im Standardbrowser öffnet.
#[cfg(target_os = "macos")]
const OPENER: &str = "open";
#[cfg(not(target_os = "macos"))]
const OPENER: &str = "xdg-open";

/// Öffnet eine geprüfte Adresse im Standardbrowser des Systems (Linux: `xdg-open`). Die
/// Adresse geht als eigenes Argument ohne Shell an das Programm.
pub fn open(url: &str) -> Result<(), String> {
    let url = external_url(url)?;
    std::process::Command::new(OPENER)
        .arg(url)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("Browser des Systems nicht startbar: {e}"))
}
