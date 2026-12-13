//! Stillstandswächter (GW-022, Spec v1.9 §5) und Neustart im Vermittler (AK4).

#![allow(clippy::unwrap_used, clippy::panic)]

use infvr_core::app_settings::AppSettings;
use infvr_core::gateway::{Action, Observed, SchedConfig, Scheduler, StopReason};
use infvr_core::guardrail::StallOverride;
use infvr_core::stall::{Need, StallConfig, StallReport, StallWatch, UNAVAILABLE, busiest};
use uuid::Uuid;

const S: u64 = 1_000;

fn cfg(after_s: u64, restart: bool) -> StallConfig {
    StallConfig {
        after_ms: after_s * S,
        idle_percent: 5.0,
        restart,
        window_ms: 600 * S,
    }
}

/// Läuft Sekunde für Sekunde von `from` bis `to`; `last` liefert die Zeitpunkte der letzten
/// Bytes, `busy` den Messwert. Gibt die Meldungen mit Zeitpunkt (in s) und die Zahl der
/// Messungen zurück.
fn run(
    watch: &mut StallWatch,
    cfg: &StallConfig,
    from: u64,
    to: u64,
    last: impl Fn(u64) -> Vec<u64>,
    busy: impl Fn(u64) -> Result<f32, String>,
) -> (Vec<(u64, StallReport)>, usize) {
    let mut reports = Vec::new();
    let mut samples = 0;
    for t in from..=to {
        let now = t * S;
        let open = last(now);
        if watch.observe(now, &open, cfg) == Need::Sample {
            samples += 1;
            if let Some(r) = watch.sample(now, &open, busy(t), cfg) {
                reports.push((t, r));
            }
        }
    }
    (reports, samples)
}

/// GW-022/AK1, AK7: Schweigen bei unbeschäftigter GPU meldet einmal, nach der Frist; gefragt
/// wird erst ab der halben Frist.
#[test]
fn gw_022_ak1_ak7_stillstand() {
    let c = cfg(60, false);
    let mut w = StallWatch::new();
    let (reports, samples) = run(&mut w, &c, 1, 120, |_| vec![0], |_| Ok(1.0));
    assert_eq!(reports.len(), 1, "{reports:?}");
    let (t, r) = &reports[0];
    assert_eq!(*t, 60);
    assert_eq!(r.open, 1);
    assert_eq!(r.silent_ms, 60 * S);
    assert_eq!(r.busy_pct, Some(1.0));
    assert!(!r.restart && r.note.is_none());
    // AK7: Messungen erst ab Sekunde 31
    assert_eq!(samples, 120 - 30);
    // ein Byte beendet den Stillstand; ein neuer wird wieder gemeldet
    let (reports, _) = run(&mut w, &c, 121, 300, |_| vec![130 * S], |_| Ok(0.0));
    assert_eq!(reports.iter().map(|(t, _)| *t).collect::<Vec<_>>(), [190]);
}

/// GW-022/AK7: Ohne offene oder lange schweigende Anfrage wird nichts abgefragt.
#[test]
fn gw_022_ak7_keine_abfrage() {
    let c = cfg(60, false);
    let mut w = StallWatch::new();
    let (_, samples) = run(&mut w, &c, 1, 300, |_| vec![], |_| panic!("abgefragt"));
    assert_eq!(samples, 0);
    // Anfragen, die regelmäßig Daten erhalten
    let (_, samples) = run(
        &mut w,
        &c,
        1,
        300,
        |now| vec![now.saturating_sub(29 * S), now],
        |_| panic!("abgefragt"),
    );
    assert_eq!(samples, 0);
}

/// GW-022/AK2: Solange die GPU arbeitet, keine Meldung; frühere Arbeit verjährt nach der Frist.
#[test]
fn gw_022_ak2_gpu_arbeitet() {
    let c = cfg(60, true);
    let mut w = StallWatch::new();
    let (reports, _) = run(&mut w, &c, 1, 900, |_| vec![0], |_| Ok(40.0));
    assert!(reports.is_empty());
    // lange Eingabe: erst arbeitet die GPU, dann steht sie
    let mut w = StallWatch::new();
    let (reports, _) = run(
        &mut w,
        &c,
        1,
        400,
        |_| vec![0],
        |t| Ok(if t < 100 { 80.0 } else { 2.0 }),
    );
    assert_eq!(reports.iter().map(|(t, _)| *t).collect::<Vec<_>>(), [160]);
    // genau auf der Schwelle gilt als unbeschäftigt
    let mut w = StallWatch::new();
    let (reports, _) = run(&mut w, &c, 1, 100, |_| vec![0], |_| Ok(5.0));
    assert_eq!(reports.len(), 1);
}

/// GW-022/AK3: Eine Anfrage wartet, eine andere erhält Daten: kein Stillstand.
#[test]
fn gw_022_ak3_eine_von_zweien() {
    let c = cfg(60, true);
    let mut w = StallWatch::new();
    let (reports, samples) = run(&mut w, &c, 1, 600, |now| vec![0, now], |_| Ok(0.0));
    assert!(reports.is_empty());
    assert!(samples > 0);
    // zwei schweigende: Stillstand mit beiden
    let mut w = StallWatch::new();
    let (reports, _) = run(&mut w, &c, 1, 100, |_| vec![0, 10 * S], |_| Ok(0.0));
    assert_eq!(reports[0].0, 70);
    assert_eq!(reports[0].1.open, 2);
    assert_eq!(reports[0].1.silent_ms, 60 * S);
}

/// Bedingung 3: Die Messwerte müssen mindestens 15 s abdecken, auch bei kurzer Frist.
#[test]
fn gw_022_ak1_mindestens_15_s() {
    let c = cfg(2, false);
    let mut w = StallWatch::new();
    let (reports, _) = run(&mut w, &c, 1, 40, |_| vec![0], |_| Ok(0.0));
    // Abfrage ab Sekunde 2 (mehr als die halbe Frist), Meldung 15 s später
    assert_eq!(reports.iter().map(|(t, _)| *t).collect::<Vec<_>>(), [17]);
}

/// GW-022/AK4, AK5: Neustart nur, wenn eingeschaltet, und höchstens einer je Zeitraum.
#[test]
fn gw_022_ak4_ak5_neustart_begrenzt() {
    let c = cfg(60, true);
    let mut w = StallWatch::new();
    let mut restarts = Vec::new();
    // jeder Stillstand endet nach dem Melden mit einem neuen Byte
    let mut last = 0;
    for t in 1..=1_400u64 {
        let now = t * S;
        let open = [last];
        if w.observe(now, &open, &c) == Need::Sample
            && let Some(r) = w.sample(now, &open, Ok(0.0), &c)
        {
            restarts.push((t, r.restart, r.note.is_some()));
            last = now;
        }
    }
    assert_eq!(
        restarts,
        [
            (60, true, false),
            (120, false, true),
            (180, false, true),
            (240, false, true),
            (300, false, true),
            (360, false, true),
            (420, false, true),
            (480, false, true),
            (540, false, true),
            (600, false, true),
            (660, true, false),
            (720, false, true),
            (780, false, true),
            (840, false, true),
            (900, false, true),
            (960, false, true),
            (1020, false, true),
            (1080, false, true),
            (1140, false, true),
            (1200, false, true),
            (1260, true, false),
            (1320, false, true),
            (1380, false, true),
        ]
    );
}

/// GW-022/AK6: Ohne Messwert entsteht die Meldung nach Bedingung 1 und 2 mit Vermerk und nie
/// mit Neustart.
#[test]
fn gw_022_ak6_nicht_verfuegbar() {
    let c = cfg(60, true);
    let mut w = StallWatch::new();
    let (reports, _) = run(
        &mut w,
        &c,
        1,
        200,
        |_| vec![0],
        |_| Err("keine GPU gefunden".into()),
    );
    assert_eq!(reports.len(), 1);
    let (t, r) = &reports[0];
    assert_eq!(*t, 60);
    assert_eq!(r.busy_pct, None);
    assert!(!r.restart);
    let note = r.note.clone().unwrap();
    assert!(
        note.starts_with(UNAVAILABLE) && note.contains("keine GPU"),
        "{note}"
    );
    // höchste Auslastung über alle GPUs
    assert_eq!(busiest(&[Some(2.0), None, Some(7.5)], &[]), Ok(7.5));
    assert_eq!(
        busiest(&[None], &["Quelle fehlt".into()]),
        Err("Quelle fehlt".into())
    );
}

/// Einstellungen und Abschnitt `[stall]` eines Regelsatzes.
#[test]
fn gw_022_einstellungen_und_regelsatz() {
    let s = AppSettings::default();
    let c = StallConfig::new(&s, None);
    assert_eq!(c, cfg(60, false));
    let over = StallOverride {
        after_s: Some(20),
        gpu_idle_percent: Some(10),
        restart: Some(true),
    };
    let c = StallConfig::new(&s, Some(&over));
    assert_eq!(c.after_ms, 20 * S);
    assert_eq!(c.idle_percent, 10.0);
    assert!(c.restart);
    assert_eq!(c.window_ms, 600 * S);
}

fn sched(idle_ms: Option<u64>) -> Scheduler {
    Scheduler::new(SchedConfig {
        drain_ms: 1_000,
        load_ms: 60_000,
        min_hold_ms: 0,
        idle_ms,
        retry_after: false,
    })
}

/// GW-022/AK4: Neustart im Vermittler: offene Anfragen enden, der Server endet, dasselbe Preset
/// startet, neue Anfragen warten wie bei einem Wechsel; die Herkunft des Servers bleibt.
#[test]
fn gw_022_ak4_neustart_im_vermittler() {
    let p = Uuid::from_u128(7);
    let mut s = sched(Some(5_000));
    // von Hand gestartet
    s.observe(
        Observed::Up {
            preset: Some(p),
            ready: true,
        },
        None,
        0,
    );
    assert_eq!(s.request(1, Some(p), 10), [Action::Forward(1)]);
    assert_eq!(s.request(2, None, 10), [Action::Forward(2)]);
    let acts = s.restart(100);
    assert_eq!(
        acts,
        [
            Action::Stalled(1),
            Action::Stalled(2),
            Action::Stop(StopReason::Stall)
        ]
    );
    assert!(s.finished(1, 110).is_empty());
    // neue Anfrage wartet
    assert!(s.request(3, Some(p), 120).is_empty());
    assert_eq!(s.view().waiting, 1);
    assert!(
        s.restart(130).is_empty(),
        "kein zweiter Neustart während des ersten"
    );
    s.observe(Observed::Stopping, None, 140);
    assert_eq!(s.observe(Observed::Down, None, 150), [Action::Start(p)]);
    s.observe(
        Observed::Up {
            preset: Some(p),
            ready: false,
        },
        None,
        200,
    );
    let acts = s.observe(
        Observed::Up {
            preset: Some(p),
            ready: true,
        },
        None,
        300,
    );
    assert_eq!(
        acts,
        [
            Action::Forward(3),
            Action::SwitchEnded { to: p, error: None }
        ]
    );
    s.finished(3, 400);
    // von Hand gestartet bleibt von Hand gestartet: keine Leerlaufabschaltung
    assert!(s.tick(60_000).is_empty());
    // ohne bereiten Server nichts
    let mut s = sched(None);
    assert!(s.restart(0).is_empty());
}
