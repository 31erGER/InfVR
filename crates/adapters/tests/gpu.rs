//! GPU-Telemetrie aus sysfs und nvidia-smi (RES-003) und Eingaben der VRAM-Schätzung aus
//! den vLLM-Flags und dem Modellordner (RES-004).
#![cfg(target_os = "linux")]
// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use infvr_adapters::engines::by_kind;
use infvr_adapters::models::{checkpoint_bytes, model_dir, read_model_config};
use infvr_adapters::telemetry::{SimulatedSource, SystemSource, TelemetrySource};
use infvr_core::schema::{ParamSchema, SchemaSource};
use infvr_core::settings::{LaunchSettings, ParamPath};
use infvr_core::telemetry::GpuVendor;
use infvr_core::vram::MaxModelLen;
use serde_json::json;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("infvr-gpu-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

/// Nachgebildeter sysfs-Baum: eine AMD-GPU (card1), eine Intel-GPU (card0), ein Anschluss.
fn fake_drm(root: &Path) {
    write(&root.join("card0/device/vendor"), "0x8086\n");
    let dev = root.join("card1/device");
    write(&dev.join("vendor"), "0x1002\n");
    write(&dev.join("device"), "0x7551\n");
    write(&dev.join("mem_info_vram_used"), "2147483648\n");
    write(&dev.join("mem_info_vram_total"), "34359738368\n");
    write(&dev.join("gpu_busy_percent"), "12\n");
    let hw = dev.join("hwmon/hwmon3");
    write(&hw.join("temp1_input"), "45000\n");
    write(&hw.join("temp1_label"), "edge\n");
    write(&hw.join("temp2_input"), "52000\n");
    write(&hw.join("temp2_label"), "junction\n");
    write(&hw.join("power1_average"), "33000000\n");
    std::fs::create_dir_all(root.join("card1-DP-1")).unwrap();
}

/// RES-003/AK1, AK4: AMD-Werte aus sysfs, nur durch Lesen von Dateien – ohne
/// Administratorrechte (der Test läuft als gewöhnlicher Benutzer); andere Hersteller und
/// Anschlüsse werden übergangen.
#[test]
fn res_003_ak1_ak4_amd_aus_sysfs() {
    let root = temp("drm");
    fake_drm(&root);
    let source = SystemSource {
        drm_root: root.clone(),
        nvidia_smi: None,
    };
    let (gpus, _) = source.sample();
    assert_eq!(gpus.len(), 1, "{gpus:?}");
    let g = &gpus[0];
    assert_eq!(g.vendor, GpuVendor::Amd);
    assert_eq!(g.index, 1);
    assert_eq!(g.name, "AMD GPU 0x7551");
    assert_eq!(g.vram_used_bytes, Some(2 << 30));
    assert_eq!(g.vram_total_bytes, Some(32 << 30));
    assert_eq!(g.utilization_pct, Some(12.0));
    assert_eq!(g.temperature_c, Some(52.0));
    assert_eq!(g.power_w, Some(33.0));
    // Mit Produktnamen wird dieser angezeigt; fehlende Dateien sind „nicht verfügbar“.
    write(
        &root.join("card1/device/product_name"),
        "AMD Radeon AI PRO R9700\n",
    );
    std::fs::remove_file(root.join("card1/device/hwmon/hwmon3/power1_average")).unwrap();
    let (gpus, _) = source.sample();
    assert_eq!(gpus[0].name, "AMD Radeon AI PRO R9700");
    assert_eq!(gpus[0].power_w, None);
    let _ = std::fs::remove_dir_all(&root);
}

/// RES-003/AK2: NVIDIA über nvidia-smi; fehlt das Programm oder scheitert es, gibt es einen
/// Hinweis statt eines Fehlers.
#[test]
fn res_003_ak2_nvidia_ueber_nvidia_smi() {
    let dir = temp("nvsmi");
    let fake = dir.join("nvidia-smi");
    write(
        &fake,
        "#!/bin/sh\necho \"$@\" > \"$(dirname \"$0\")/args\"\necho '0, NVIDIA RTX A6000, 1200, 49140, 3, 38, 24.5'\n",
    );
    std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
    let source = SystemSource {
        drm_root: dir.join("kein-drm"),
        nvidia_smi: Some(fake),
    };
    let (gpus, notes) = source.sample();
    assert_eq!(gpus.len(), 1, "{notes:?}");
    assert_eq!(gpus[0].vendor, GpuVendor::Nvidia);
    assert_eq!(gpus[0].vram_total_bytes, Some(49140 << 20));
    let args = std::fs::read_to_string(dir.join("args")).unwrap();
    assert!(args.contains("--format=csv,noheader,nounits"), "{args}");

    let broken = SystemSource {
        drm_root: dir.join("kein-drm"),
        nvidia_smi: Some(dir.join("gibt-es-nicht")),
    };
    let (gpus, notes) = broken.sample();
    assert!(gpus.is_empty());
    assert!(notes.iter().any(|n| n.contains("nvidia-smi")), "{notes:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

/// RES-003/AK6: simulierte Quelle ohne GPU mit plausiblen, wechselnden Werten.
#[test]
fn res_003_ak6_simulierte_quelle() {
    let s = SimulatedSource::default();
    let (a, _) = s.sample();
    let (b, _) = s.sample();
    assert_eq!(a.len(), 1);
    assert_eq!(a[0].vendor, GpuVendor::Simulated);
    assert!(a[0].vram_total_bytes.unwrap() > a[0].vram_used_bytes.unwrap());
    assert_ne!(
        a[0].utilization_pct, b[0].utilization_pct,
        "Werte ändern sich"
    );
}

fn vllm_schema() -> ParamSchema {
    ParamSchema::from_json(
        include_str!("fixtures/vllm-0.34.0-schema.json"),
        SchemaSource::Introspection,
    )
    .unwrap()
}

/// RES-004/AK2: Die vLLM-Flags bestimmen die Eingaben; ungesetzte Flags nehmen den
/// Standard laut Schema.
#[test]
fn res_004_ak2_eingaben_aus_vllm_flags() {
    let vllm = by_kind("vllm").unwrap();
    let schema = vllm_schema();
    let mut s = LaunchSettings::default();
    let defaults = vllm.vram_inputs(&schema, &s).unwrap();
    assert_eq!(defaults.max_model_len, None);
    assert_eq!(defaults.dtype, "auto");
    assert_eq!(defaults.kv_cache_dtype, "auto");
    assert_eq!(defaults.tensor_parallel_size, 1);
    // vLLM 0.34.0: ohne Angabe 1.0 mit dem „extensible KV cache“ (Standard)
    assert_eq!(defaults.gpu_memory_utilization, 1.0);

    s.set(ParamPath::top("--max-model-len"), json!("32k"));
    s.set(ParamPath::top("--dtype"), json!("float16"));
    s.set(ParamPath::top("--kv-cache-dtype"), json!("fp8"));
    s.set(ParamPath::top("--gpu-memory-utilization"), json!(0.8));
    s.set(ParamPath::top("--tensor-parallel-size"), json!(2));
    s.set(ParamPath::top("--quantization"), json!("fp8"));
    s.set(ParamPath::top("--enforce-eager"), json!(true));
    let i = vllm.vram_inputs(&schema, &s).unwrap();
    assert_eq!(i.max_model_len, Some(MaxModelLen::Tokens(32_000)));
    assert_eq!(i.dtype, "float16");
    assert_eq!(i.kv_cache_dtype, "fp8");
    assert_eq!(i.gpu_memory_utilization, 0.8);
    assert_eq!(i.tensor_parallel_size, 2);
    assert_eq!(i.quantization.as_deref(), Some("fp8"));
    assert!(i.enforce_eager);

    let mut off = LaunchSettings::default();
    off.set(ParamPath::top("--enable-extensible-kv-cache"), json!(false));
    assert_eq!(
        vllm.vram_inputs(&schema, &off)
            .unwrap()
            .gpu_memory_utilization,
        0.92
    );
}

/// RES-004/AK5: Fehlen die benötigten Flags im Schema, ist keine Schätzung möglich; Engines
/// ohne Berechnung melden das ebenso.
#[test]
fn res_004_ak5_flags_fehlen() {
    let vllm = by_kind("vllm").unwrap();
    let mut schema = vllm_schema();
    for section in &mut schema.sections {
        section.params.retain(|p| p.name != "--kv-cache-dtype");
    }
    let err = vllm
        .vram_inputs(&schema, &LaunchSettings::default())
        .unwrap_err();
    assert!(err.contains("--kv-cache-dtype"), "{err}");
    let mock = by_kind("mock").unwrap();
    assert!(
        mock.vram_inputs(&schema, &LaunchSettings::default())
            .is_err()
    );
}

/// RES-004: Modellordner aus lokalem Pfad oder Hugging-Face-Cache; Größe der Gewichte aus
/// dem Index oder den Dateien.
#[test]
fn res_004_modellordner_und_gewichte() {
    let hub = temp("hub");
    let snap = hub.join("models--org--modell/snapshots/abc123");
    write(&hub.join("models--org--modell/refs/main"), "abc123");
    write(&snap.join("config.json"), r#"{"num_hidden_layers": 2}"#);
    write(
        &snap.join("model-00001-of-00002.safetensors"),
        &"x".repeat(300),
    );
    write(
        &snap.join("model-00002-of-00002.safetensors"),
        &"x".repeat(200),
    );

    let dir = model_dir("org/modell", Some(&hub)).unwrap();
    assert_eq!(dir, snap);
    assert_eq!(read_model_config(&dir).unwrap()["num_hidden_layers"], 2);
    assert_eq!(checkpoint_bytes(&dir), Some(500), "Summe der Dateien");
    write(
        &snap.join("model.safetensors.index.json"),
        r#"{"metadata": {"total_size": 480}}"#,
    );
    assert_eq!(checkpoint_bytes(&dir), Some(480), "Index hat Vorrang");

    // lokaler Ordner; ohne Gewichte keine Größe
    let local = temp("local");
    write(&local.join("config.json"), "{}");
    assert_eq!(model_dir(local.to_str().unwrap(), None).unwrap(), local);
    assert_eq!(checkpoint_bytes(&local), None);
    assert!(model_dir("org/fehlt", Some(&hub)).is_none());
    let _ = std::fs::remove_dir_all(&hub);
    let _ = std::fs::remove_dir_all(&local);
}
