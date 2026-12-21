//! Mitgelieferte Datendateien: Empfehlungsliste (DL-001) und Preset-Vorlagen (CMD-009).
//! Eigene Fassungen im Datenverzeichnis gehen vor; diese bleiben wiederherstellbar.

/// Mitgelieferte Empfehlungsliste (Spec v1.10 §7)
pub const RECOMMENDATIONS: &str = include_str!("../assets/empfehlungen.toml");

/// Mitgelieferte Vorlagen: Dateiname und Inhalt (Spec v1.10 §6)
pub const TEMPLATES: &[(&str, &str)] = &[
    (
        "radiance-qwen4-iq4r.toml",
        include_str!("../assets/vorlagen/radiance-qwen4-iq4r.toml"),
    ),
    (
        "radiance-qwen38-iq5r.toml",
        include_str!("../assets/vorlagen/radiance-qwen38-iq5r.toml"),
    ),
    (
        "radiance-muse-glimmer-15-iq4r.toml",
        include_str!("../assets/vorlagen/radiance-muse-glimmer-15-iq4r.toml"),
    ),
    (
        "radiance-muse-glimmer-15-u5.toml",
        include_str!("../assets/vorlagen/radiance-muse-glimmer-15-u5.toml"),
    ),
    (
        "radiance-qwen4-iq4r-l.toml",
        include_str!("../assets/vorlagen/radiance-qwen4-iq4r-l.toml"),
    ),
    (
        "radiance-qwen4-iq5r-s.toml",
        include_str!("../assets/vorlagen/radiance-qwen4-iq5r-s.toml"),
    ),
    (
        "paiton-qwen4-4bit.toml",
        include_str!("../assets/vorlagen/paiton-qwen4-4bit.toml"),
    ),
    (
        "paiton-qwen4-3bit.toml",
        include_str!("../assets/vorlagen/paiton-qwen4-3bit.toml"),
    ),
    (
        "llamacpp-gguf.toml",
        include_str!("../assets/vorlagen/llamacpp-gguf.toml"),
    ),
    (
        "radiance-vorgaben.toml",
        include_str!("../assets/vorlagen/radiance-vorgaben.toml"),
    ),
    (
        "vllm-vorgaben.toml",
        include_str!("../assets/vorlagen/vllm-vorgaben.toml"),
    ),
];
