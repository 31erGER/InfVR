//! Export eines Presets als eigenständig lauffähige Artefakte (CMD-006) und als
//! Konfigurationsdatei der Engine (CMD-007).
//!
//! Eingabe ist der Startplan mit Platzhaltern statt geheimer Werte. Geheime Werte werden
//! nie exportiert (CMD-006/AK3): Das Skript verlangt sie als Umgebungsvariablen, der
//! systemd-Dienst liest sie aus einer Umgebungsdatei, die der Benutzer füllt.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::engine::LaunchPlan;
use crate::schema::{ParamSchema, ValueType};
use crate::secrets::secret_ref;
use crate::settings::LaunchSettings;
use crate::shell;

#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExportFile {
    pub name: String,
    pub content: String,
    pub executable: bool,
}

#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Export {
    pub files: Vec<ExportFile>,
    /// Hinweise für den Benutzer, z. B. welche geheimen Werte er setzen muss
    pub notes: Vec<String>,
}

#[derive(ts_rs::TS)]
#[ts(export)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExportKind {
    ShellScript,
    SystemdUnit,
    EngineConfig,
}

const OPEN: &str = "‹geheim:";
const CLOSE: char = '›';

/// Dateiname aus dem Namen des Presets.
pub fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars().flat_map(char::to_lowercase) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    let trimmed = out.trim_end_matches('-').to_string();
    if trimmed.is_empty() {
        "preset".into()
    } else {
        trimmed
    }
}

/// Text zerlegt in Klartext und Platzhalter-Namen.
enum Piece<'a> {
    Text(&'a str),
    Secret(&'a str),
}

fn pieces(text: &str) -> Vec<Piece<'_>> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find(OPEN) {
        let after = rest.get(start + OPEN.len()..).unwrap_or_default();
        let Some(end) = after.find(CLOSE) else { break };
        out.push(Piece::Text(rest.get(..start).unwrap_or_default()));
        out.push(Piece::Secret(after.get(..end).unwrap_or_default()));
        rest = after.get(end + CLOSE.len_utf8()..).unwrap_or_default();
    }
    out.push(Piece::Text(rest));
    out
}

fn has_secret(text: &str) -> bool {
    pieces(text).iter().any(|p| matches!(p, Piece::Secret(_)))
}

/// Umgebungsvariable, aus der ein geheimer Wert im Export stammt.
struct SecretVars {
    by_name: BTreeMap<String, String>,
}

impl SecretVars {
    fn new(plan: &LaunchPlan) -> SecretVars {
        let mut by_name = BTreeMap::new();
        // Variablen, deren ganzer Wert geheim ist, behalten ihren Namen.
        for (var, value) in &plan.command.env {
            if let [Piece::Text(""), Piece::Secret(name), Piece::Text("")] =
                pieces(value).as_slice()
            {
                by_name.insert((*name).to_string(), var.clone());
            }
        }
        let mut texts: Vec<&str> = plan.command.args.iter().map(String::as_str).collect();
        texts.extend(plan.command.env.values().map(String::as_str));
        texts.extend(plan.config_file.as_deref());
        for text in texts {
            for piece in pieces(text) {
                if let Piece::Secret(name) = piece {
                    by_name.entry(name.to_string()).or_insert_with(|| {
                        let upper: String = name
                            .chars()
                            .map(|c| {
                                if c.is_ascii_alphanumeric() {
                                    c.to_ascii_uppercase()
                                } else {
                                    '_'
                                }
                            })
                            .collect();
                        format!("VLLM_DECK_{upper}")
                    });
                }
            }
        }
        SecretVars { by_name }
    }

    fn var(&self, name: &str) -> &str {
        self.by_name
            .get(name)
            .map_or("VLLM_DECK_SECRET", String::as_str)
    }

    fn note(&self) -> Option<String> {
        if self.by_name.is_empty() {
            return None;
        }
        let list: Vec<String> = self
            .by_name
            .iter()
            .map(|(name, var)| format!("{var} (geheimer Wert „{name}“)"))
            .collect();
        Some(format!(
            "Geheime Werte sind nicht enthalten; vor dem Start setzen: {}",
            list.join(", ")
        ))
    }
}

/// Wort in doppelten Anführungszeichen, Platzhalter als `${VAR}` (POSIX-Shell).
fn sh_word(text: &str, vars: &SecretVars) -> String {
    if !has_secret(text) {
        return shell::quote(text);
    }
    let mut out = String::from("\"");
    for piece in pieces(text) {
        match piece {
            Piece::Text(t) => {
                for c in t.chars() {
                    if matches!(c, '\\' | '"' | '$' | '`') {
                        out.push('\\');
                    }
                    out.push(c);
                }
            }
            Piece::Secret(name) => out.push_str(&format!("${{{}}}", vars.var(name))),
        }
    }
    out.push('"');
    out
}

/// Inhalt für ein ungequotetes Here-Document, Platzhalter als `${VAR}`.
fn heredoc_body(text: &str, vars: &SecretVars) -> String {
    let mut out = String::new();
    for piece in pieces(text) {
        match piece {
            Piece::Text(t) => {
                for c in t.chars() {
                    if matches!(c, '\\' | '$' | '`') {
                        out.push('\\');
                    }
                    out.push(c);
                }
            }
            Piece::Secret(name) => out.push_str(&format!("${{{}}}", vars.var(name))),
        }
    }
    out
}

/// Ausführbares Shell-Skript (CMD-006/AK1).
pub fn export_shell(name: &str, plan: &LaunchPlan, config_path: &str) -> Export {
    let base = slug(name);
    let vars = SecretVars::new(plan);
    let mut s = String::from("#!/bin/sh\n");
    s.push_str(&format!(
        "# vllm-deck: Preset „{name}“ – startet die Engine ohne vllm-deck.\n"
    ));
    if let Some(note) = vars.note() {
        s.push_str(&format!("# {note}\n"));
    }
    s.push_str("set -eu\n");
    for (secret, var) in &vars.by_name {
        s.push_str(&format!(
            ": \"${{{var}:?geheimer Wert {secret} fehlt – vor dem Start setzen}}\"\n"
        ));
    }
    if let Some(content) = &plan.config_file {
        s.push_str(&format!("CONFIG=\"$(dirname \"$0\")/{base}.yaml\"\n"));
        s.push_str("cat > \"$CONFIG\" <<VLLM_DECK_CONFIG\n");
        s.push_str(&heredoc_body(content, &vars));
        if !content.ends_with('\n') {
            s.push('\n');
        }
        s.push_str("VLLM_DECK_CONFIG\n");
    }
    for (var, value) in &plan.command.env {
        if vars.by_name.values().any(|v| v == var) {
            continue;
        }
        s.push_str(&format!("export {var}={}\n", sh_word(value, &vars)));
    }
    let mut words = vec![shell::quote(&plan.command.program)];
    for arg in &plan.command.args {
        if plan.config_file.is_some() && arg == config_path {
            words.push("\"$CONFIG\"".into());
        } else {
            words.push(sh_word(arg, &vars));
        }
    }
    s.push_str(&format!("exec {}\n", words.join(" ")));
    Export {
        files: vec![ExportFile {
            name: format!("{base}.sh"),
            content: s,
            executable: true,
        }],
        notes: vars.note().into_iter().collect(),
    }
}

/// Wort für systemd: immer in Anführungszeichen; `%` und `$` verdoppelt, Platzhalter als
/// `${VAR}` aus der Umgebungsdatei.
fn sd_word(text: &str, vars: &SecretVars, expand: bool) -> String {
    let mut out = String::from("\"");
    for piece in pieces(text) {
        match piece {
            Piece::Text(t) => {
                for c in t.chars() {
                    match c {
                        '\\' | '"' => {
                            out.push('\\');
                            out.push(c);
                        }
                        '%' => out.push_str("%%"),
                        '$' if expand => out.push_str("$$"),
                        other => out.push(other),
                    }
                }
            }
            Piece::Secret(name) => out.push_str(&format!("${{{}}}", vars.var(name))),
        }
    }
    out.push('"');
    out
}

/// systemd-Benutzerdienst (CMD-006/AK2) mit Beispiel der Umgebungsdatei für geheime Werte.
pub fn export_systemd(name: &str, plan: &LaunchPlan, config_path: &str) -> Export {
    let base = slug(name);
    let vars = SecretVars::new(plan);
    let dir = "%h/.config/vllm-deck/export";
    let mut u = String::new();
    u.push_str(&format!(
        "# vllm-deck: Preset „{name}“ als Benutzerdienst.\n# Installieren: nach ~/.config/systemd/user/ kopieren, dann\n#   systemctl --user daemon-reload && systemctl --user start vllm-deck-{base}\n"
    ));
    if let Some(note) = vars.note() {
        u.push_str(&format!("# {note} – in {dir}/{base}.env\n"));
    }
    u.push_str(&format!(
        "\n[Unit]\nDescription=vllm-deck: {}\nAfter=network-online.target\n\n[Service]\nType=exec\nWorkingDirectory=%h\n",
        name.replace('%', "%%")
    ));
    for (var, value) in &plan.command.env {
        if vars.by_name.values().any(|v| v == var) {
            continue;
        }
        u.push_str(&format!(
            "Environment={}\n",
            sd_word(&format!("{var}={value}"), &vars, false)
        ));
    }
    if !vars.by_name.is_empty() {
        u.push_str(&format!("EnvironmentFile={dir}/{base}.env\n"));
    }
    let mut words = vec![sd_word(&plan.command.program, &vars, true)];
    for arg in &plan.command.args {
        if plan.config_file.is_some() && arg == config_path {
            words.push(sd_word(&format!("{dir}/{base}.yaml"), &vars, true).replace("%%h", "%h"));
        } else {
            words.push(sd_word(arg, &vars, true));
        }
    }
    u.push_str(&format!("ExecStart={}\n", words.join(" ")));
    u.push_str(&format!(
        "KillMode=control-group\nTimeoutStopSec={}\n\n[Install]\nWantedBy=default.target\n",
        plan.stop_grace_ms.div_ceil(1_000)
    ));

    let mut files = vec![ExportFile {
        name: format!("vllm-deck-{base}.service"),
        content: u,
        executable: false,
    }];
    if !vars.by_name.is_empty() {
        let mut example = format!(
            "# Geheime Werte für vllm-deck-{base}.service; als {base}.env ablegen (nur für den Benutzer lesbar).\n"
        );
        let mut names: Vec<&String> = vars.by_name.values().collect();
        names.sort();
        for var in names {
            example.push_str(&format!("{var}=\n"));
        }
        files.push(ExportFile {
            name: format!("{base}.env.example"),
            content: example,
            executable: false,
        });
    }
    let mut notes: Vec<String> = vars.note().into_iter().collect();
    if let Some(content) = &plan.config_file {
        files.push(ExportFile {
            name: format!("{base}.yaml"),
            content: content.clone(),
            executable: false,
        });
        notes.push(format!(
            "Die Konfigurationsdatei gehört nach {dir}/{base}.yaml."
        ));
        if has_secret(content) {
            notes.push("Die Konfigurationsdatei enthält Platzhalter für geheime Werte; diese von Hand ersetzen.".into());
        }
    }
    Export { files, notes }
}

/// Konfigurationsdatei im Format `<engine> serve --config <datei>` mit den Flag-Namen ohne
/// `--` als Schlüsseln (CMD-007; Format geprüft an vLLM 0.34.0). Geheime Werte fehlen.
pub fn export_engine_config(
    name: &str,
    settings: &LaunchSettings,
    schema: &ParamSchema,
    model_key: Option<&str>,
) -> Result<Export, String> {
    let mut out = String::new();
    let mut omitted = Vec::new();
    if let (Some(key), Some(model)) = (model_key, &settings.model_ref) {
        out.push_str(&format!(
            "{key}: {}\n",
            crate::config_file::yaml_flow(&serde_json::Value::String(model.clone()))
        ));
    }
    for (path, value) in &settings.values {
        if !path.section.is_empty() {
            return Err(format!(
                "{path}: nur Kommandozeilen-Parameter lassen sich so exportieren"
            ));
        }
        if secret_ref(value).is_some() {
            omitted.push(path.name.clone());
            continue;
        }
        let key = path.name.trim_start_matches('-');
        // JSON-Werte als JSON-Text: vLLM reicht Listen sonst als Einzelwerte weiter, und
        // json.loads scheitert daran (geprüft an vLLM 0.34.0).
        let json_typed = schema
            .find("", &path.name)
            .is_some_and(|d| d.value_type == ValueType::JsonObject);
        let rendered = if json_typed {
            crate::config_file::yaml_flow(&serde_json::Value::String(value.to_string()))
        } else {
            crate::config_file::yaml_flow(value)
        };
        out.push_str(&format!("{key}: {rendered}\n"));
    }
    let mut notes = Vec::new();
    if !omitted.is_empty() {
        notes.push(format!(
            "Geheime Werte sind nicht enthalten ({}); beim Start zusätzlich angeben.",
            omitted.join(", ")
        ));
    }
    if !settings.raw_extra.is_empty() {
        notes.push(format!(
            "Freitext-Argumente sind nicht enthalten: {}",
            settings.raw_extra.join(" ")
        ));
    }
    Ok(Export {
        files: vec![ExportFile {
            name: format!("{}.yaml", slug(name)),
            content: out,
            executable: false,
        }],
        notes,
    })
}
