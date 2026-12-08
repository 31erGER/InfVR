//! Zustandsmodell des Servers (PROC-003, PROC-001/AK3, PROC-005/AK3).

// RES-005/AK3 gilt nur für Produktionspfade; Tests dürfen abbrechen.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use infvr_core::state::{EventKind, ServerEvent, ServerState, StateKind};

fn sample_states() -> Vec<ServerState> {
    vec![
        ServerState::Idle,
        ServerState::Inspecting,
        ServerState::Downloading {
            pid: 42,
            started_at_ms: 1_000,
            progress_pct: Some(12.5),
            current_file: Some("model-00001.safetensors".into()),
        },
        ServerState::Starting {
            pid: 42,
            started_at_ms: 1_000,
            stage: "Gewichte laden".into(),
        },
        ServerState::Ready {
            pid: 42,
            started_at_ms: 1_000,
            endpoint_url: "http://127.0.0.1:8000".into(),
        },
        ServerState::Stopping {
            pid: 42,
            escalated: false,
        },
        ServerState::Crashed {
            exit_code: Some(1),
            signal: None,
            last_error: "RuntimeError: kaputt".into(),
        },
    ]
}

fn sample_events() -> Vec<ServerEvent> {
    vec![
        ServerEvent::StartRequested,
        ServerEvent::InspectionFailed {
            reason: "Port belegt".into(),
        },
        ServerEvent::Spawned {
            pid: 42,
            now_ms: 1_000,
        },
        ServerEvent::SpawnFailed {
            error: "No such file or directory (os error 2)".into(),
        },
        ServerEvent::StageChanged {
            stage: "CUDA-Graphen".into(),
        },
        ServerEvent::DownloadProgress {
            progress_pct: Some(50.0),
            current_file: None,
        },
        ServerEvent::HealthOk {
            endpoint_url: "http://127.0.0.1:8000".into(),
        },
        ServerEvent::StopRequested,
        ServerEvent::StopEscalated,
        ServerEvent::ProcessExited {
            exit_code: Some(1),
            signal: None,
            last_error: "Traceback".into(),
        },
        ServerEvent::Acknowledged,
    ]
}

/// Erlaubte Übergänge: (Zustand, Ereignis) -> Folgezustand. Alles andere wird abgewiesen.
fn allowed(state: StateKind, event: EventKind) -> Option<StateKind> {
    use EventKind as E;
    use StateKind as S;
    match (state, event) {
        (S::Idle, E::StartRequested) => Some(S::Inspecting),
        (S::Crashed, E::StartRequested) => Some(S::Inspecting),
        (S::Crashed, E::Acknowledged) => Some(S::Idle),

        (S::Inspecting, E::InspectionFailed) => Some(S::Idle),
        (S::Inspecting, E::Spawned) => Some(S::Starting),
        (S::Inspecting, E::SpawnFailed) => Some(S::Crashed),
        (S::Inspecting, E::StopRequested) => Some(S::Idle),

        (S::Starting | S::Downloading, E::StageChanged) => Some(S::Starting),
        (S::Starting | S::Downloading, E::DownloadProgress) => Some(S::Downloading),
        (S::Starting | S::Downloading, E::HealthOk) => Some(S::Ready),
        (S::Starting | S::Downloading | S::Ready, E::StopRequested) => Some(S::Stopping),
        (S::Starting | S::Downloading | S::Ready, E::ProcessExited) => Some(S::Crashed),

        (S::Stopping, E::StopEscalated) => Some(S::Stopping),
        (S::Stopping, E::ProcessExited) => Some(S::Idle),
        _ => None,
    }
}

/// PROC-003/AK4: vollständige Matrix aller Kombinationen aus Zustand und Ereignis.
/// PROC-003/AK3: Nicht erlaubte Übergänge werden abgewiesen und ändern den Zustand nicht.
#[test]
fn proc_003_ak3_ak4_vollstaendige_matrix() {
    let states = sample_states();
    let events = sample_events();
    assert_eq!(
        states.len(),
        StateKind::ALL.len(),
        "jeder Zustand ist vertreten"
    );
    assert_eq!(
        events.len(),
        EventKind::ALL.len(),
        "jedes Ereignis ist vertreten"
    );

    let mut checked = 0;
    for state in &states {
        for event in &events {
            let before = state.clone();
            let result = state.apply(event);
            assert_eq!(state, &before, "apply verändert den Ausgangszustand nie");
            match allowed(state.kind(), event.kind()) {
                Some(expected) => {
                    let next = result.unwrap_or_else(|e| {
                        panic!(
                            "{:?} + {:?} sollte erlaubt sein: {e}",
                            state.kind(),
                            event.kind()
                        )
                    });
                    assert_eq!(
                        next.kind(),
                        expected,
                        "{:?} + {:?}",
                        state.kind(),
                        event.kind()
                    );
                }
                None => {
                    let err = result.expect_err("Übergang muss abgewiesen werden");
                    assert_eq!(err.state, state.kind());
                    assert_eq!(err.event, event.kind());
                }
            }
            checked += 1;
        }
    }
    assert_eq!(checked, StateKind::ALL.len() * EventKind::ALL.len());
}

/// PROC-003/AK1: Zustände tragen ihre Angaben (Fortschritt, Stufe, PID, Adresse, Startzeit,
/// Eskalation, Exit-Code, Signal, letzte Fehlermeldung).
#[test]
fn proc_003_ak1_zustaende_tragen_ihre_angaben() {
    let starting = ServerState::Inspecting
        .apply(&ServerEvent::Spawned {
            pid: 7,
            now_ms: 5_000,
        })
        .unwrap();
    assert!(matches!(
        &starting,
        ServerState::Starting {
            pid: 7,
            started_at_ms: 5_000,
            ..
        }
    ));

    let downloading = starting
        .apply(&ServerEvent::DownloadProgress {
            progress_pct: Some(33.0),
            current_file: Some("a.safetensors".into()),
        })
        .unwrap();
    assert_eq!(
        downloading,
        ServerState::Downloading {
            pid: 7,
            started_at_ms: 5_000,
            progress_pct: Some(33.0),
            current_file: Some("a.safetensors".into())
        }
    );

    let ready = downloading
        .apply(&ServerEvent::HealthOk {
            endpoint_url: "http://127.0.0.1:9000".into(),
        })
        .unwrap();
    assert_eq!(
        ready,
        ServerState::Ready {
            pid: 7,
            started_at_ms: 5_000,
            endpoint_url: "http://127.0.0.1:9000".into()
        }
    );

    let stopping = ready.apply(&ServerEvent::StopRequested).unwrap();
    assert_eq!(
        stopping,
        ServerState::Stopping {
            pid: 7,
            escalated: false
        }
    );
    let escalated = stopping.apply(&ServerEvent::StopEscalated).unwrap();
    assert_eq!(
        escalated,
        ServerState::Stopping {
            pid: 7,
            escalated: true
        }
    );

    let crashed = ServerState::Ready {
        pid: 7,
        started_at_ms: 5_000,
        endpoint_url: "x".into(),
    }
    .apply(&ServerEvent::ProcessExited {
        exit_code: None,
        signal: Some(9),
        last_error: "Killed".into(),
    })
    .unwrap();
    assert_eq!(
        crashed,
        ServerState::Crashed {
            exit_code: None,
            signal: Some(9),
            last_error: "Killed".into()
        }
    );
}

/// PROC-003/AK2: „bereit" wird nur über die erfolgreiche Bereitschaftsprüfung erreicht.
#[test]
fn proc_003_ak2_bereit_nur_ueber_bereitschaftspruefung() {
    for state in sample_states() {
        for event in sample_events() {
            if let Ok(next) = state.apply(&event) {
                if next.kind() == StateKind::Ready && state.kind() != StateKind::Ready {
                    assert_eq!(event.kind(), EventKind::HealthOk);
                }
            }
        }
    }
}

/// PROC-003/AK5 und PROC-001/AK3: höchstens ein Server; ein Start wird nur aus
/// „untätig" oder „abgestürzt" angenommen.
#[test]
fn proc_003_ak5_hoechstens_ein_server() {
    for state in sample_states() {
        let accepted = state.apply(&ServerEvent::StartRequested).is_ok();
        let expected = matches!(state.kind(), StateKind::Idle | StateKind::Crashed);
        assert_eq!(accepted, expected, "{:?}", state.kind());
        assert_eq!(state.can_start(), expected);
    }
}

/// PROC-001/AK3: Im Zustand „startet" erzeugt ein erneuter Start keinen zweiten Prozess –
/// das Ereignis wird abgewiesen.
#[test]
fn proc_001_ak3_kein_zweiter_start_waehrend_startet() {
    let starting = ServerState::Starting {
        pid: 1,
        started_at_ms: 0,
        stage: String::new(),
    };
    assert!(starting.apply(&ServerEvent::StartRequested).is_err());
    assert!(!starting.can_start());
}

/// PROC-005/AK3: Endet die Engine während „startet", wird nicht weiter auf Bereitschaft
/// gewartet: Der Zustand ist „abgestürzt" und nimmt keine Bereitschaftsmeldung mehr an.
#[test]
fn proc_005_ak3_absturz_waehrend_start_beendet_warten() {
    let starting = ServerState::Starting {
        pid: 1,
        started_at_ms: 0,
        stage: String::new(),
    };
    let crashed = starting
        .apply(&ServerEvent::ProcessExited {
            exit_code: Some(3),
            signal: None,
            last_error: "OOM".into(),
        })
        .unwrap();
    assert_eq!(crashed.kind(), StateKind::Crashed);
    assert!(
        crashed
            .apply(&ServerEvent::HealthOk {
                endpoint_url: "x".into()
            })
            .is_err()
    );
    assert!(crashed.is_terminal_for_readiness());
}
