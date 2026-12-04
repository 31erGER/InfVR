//! Zustandsmodell des Servers (PROC-003).
//!
//! Die Übergangsfunktion ist rein: Sie verändert den Ausgangszustand nie und liefert entweder
//! den Folgezustand oder einen Fehler, der den abgewiesenen Übergang benennt.

use serde::{Deserialize, Serialize};

/// Zustand des (höchstens einen) Servers.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
#[derive(ts_rs::TS)]
#[ts(export)]
pub enum ServerState {
    /// untätig
    Idle,
    /// prüft (vor dem Start, PROC-007)
    Inspecting,
    /// lädt herunter – die Engine lädt ein Modell (PROC-010)
    Downloading {
        pid: u32,
        started_at_ms: u64,
        progress_pct: Option<f32>,
        current_file: Option<String>,
    },
    /// startet
    Starting {
        pid: u32,
        started_at_ms: u64,
        stage: String,
    },
    /// bereit
    Ready {
        pid: u32,
        started_at_ms: u64,
        endpoint_url: String,
    },
    /// wird beendet
    Stopping { pid: u32, escalated: bool },
    /// abgestürzt
    Crashed {
        exit_code: Option<i32>,
        signal: Option<i32>,
        last_error: String,
    },
}

/// Art eines Zustands ohne Nutzdaten.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StateKind {
    Idle,
    Inspecting,
    Downloading,
    Starting,
    Ready,
    Stopping,
    Crashed,
}

impl StateKind {
    pub const ALL: [StateKind; 7] = [
        StateKind::Idle,
        StateKind::Inspecting,
        StateKind::Downloading,
        StateKind::Starting,
        StateKind::Ready,
        StateKind::Stopping,
        StateKind::Crashed,
    ];
}

/// Ereignisse, die den Zustand weiterschalten.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum ServerEvent {
    StartRequested,
    InspectionFailed {
        reason: String,
    },
    Spawned {
        pid: u32,
        now_ms: u64,
    },
    SpawnFailed {
        error: String,
    },
    StageChanged {
        stage: String,
    },
    DownloadProgress {
        progress_pct: Option<f32>,
        current_file: Option<String>,
    },
    /// Der Bereitschafts-Endpunkt hat mit HTTP 200 geantwortet (PROC-003/AK2).
    HealthOk {
        endpoint_url: String,
    },
    StopRequested,
    StopEscalated,
    ProcessExited {
        exit_code: Option<i32>,
        signal: Option<i32>,
        last_error: String,
    },
    /// Der Benutzer hat den Absturz zur Kenntnis genommen.
    Acknowledged,
}

/// Art eines Ereignisses ohne Nutzdaten.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    StartRequested,
    InspectionFailed,
    Spawned,
    SpawnFailed,
    StageChanged,
    DownloadProgress,
    HealthOk,
    StopRequested,
    StopEscalated,
    ProcessExited,
    Acknowledged,
}

impl EventKind {
    pub const ALL: [EventKind; 11] = [
        EventKind::StartRequested,
        EventKind::InspectionFailed,
        EventKind::Spawned,
        EventKind::SpawnFailed,
        EventKind::StageChanged,
        EventKind::DownloadProgress,
        EventKind::HealthOk,
        EventKind::StopRequested,
        EventKind::StopEscalated,
        EventKind::ProcessExited,
        EventKind::Acknowledged,
    ];
}

/// Ein nicht erlaubter Übergang (PROC-003/AK3).
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("Übergang nicht erlaubt: Ereignis {event:?} im Zustand {state:?}")]
pub struct TransitionError {
    pub state: StateKind,
    pub event: EventKind,
}

impl ServerEvent {
    pub fn kind(&self) -> EventKind {
        match self {
            ServerEvent::StartRequested => EventKind::StartRequested,
            ServerEvent::InspectionFailed { .. } => EventKind::InspectionFailed,
            ServerEvent::Spawned { .. } => EventKind::Spawned,
            ServerEvent::SpawnFailed { .. } => EventKind::SpawnFailed,
            ServerEvent::StageChanged { .. } => EventKind::StageChanged,
            ServerEvent::DownloadProgress { .. } => EventKind::DownloadProgress,
            ServerEvent::HealthOk { .. } => EventKind::HealthOk,
            ServerEvent::StopRequested => EventKind::StopRequested,
            ServerEvent::StopEscalated => EventKind::StopEscalated,
            ServerEvent::ProcessExited { .. } => EventKind::ProcessExited,
            ServerEvent::Acknowledged => EventKind::Acknowledged,
        }
    }
}

impl ServerState {
    pub fn kind(&self) -> StateKind {
        match self {
            ServerState::Idle => StateKind::Idle,
            ServerState::Inspecting => StateKind::Inspecting,
            ServerState::Downloading { .. } => StateKind::Downloading,
            ServerState::Starting { .. } => StateKind::Starting,
            ServerState::Ready { .. } => StateKind::Ready,
            ServerState::Stopping { .. } => StateKind::Stopping,
            ServerState::Crashed { .. } => StateKind::Crashed,
        }
    }

    /// Ein Start wird nur angenommen, wenn kein Server existiert (PROC-003/AK5).
    pub fn can_start(&self) -> bool {
        matches!(self, ServerState::Idle | ServerState::Crashed { .. })
    }

    /// Prozess-ID des laufenden Engine-Prozesses, falls einer existiert.
    pub fn pid(&self) -> Option<u32> {
        match self {
            ServerState::Downloading { pid, .. }
            | ServerState::Starting { pid, .. }
            | ServerState::Ready { pid, .. }
            | ServerState::Stopping { pid, .. } => Some(*pid),
            _ => None,
        }
    }

    /// Wahr, wenn ein Engine-Prozess existiert, der bewacht werden muss.
    pub fn has_process(&self) -> bool {
        self.pid().is_some()
    }

    /// Wahr, wenn auf Bereitschaft nicht (mehr) gewartet werden muss (PROC-005/AK3).
    pub fn is_terminal_for_readiness(&self) -> bool {
        !matches!(
            self,
            ServerState::Inspecting
                | ServerState::Starting { .. }
                | ServerState::Downloading { .. }
        )
    }

    /// Reine Übergangsfunktion.
    pub fn apply(&self, event: &ServerEvent) -> Result<ServerState, TransitionError> {
        use ServerEvent as E;
        use ServerState as S;
        let next = match (self, event) {
            (S::Idle | S::Crashed { .. }, E::StartRequested) => S::Inspecting,
            (S::Crashed { .. }, E::Acknowledged) => S::Idle,

            (S::Inspecting, E::InspectionFailed { .. }) => S::Idle,
            (S::Inspecting, E::Spawned { pid, now_ms }) => S::Starting {
                pid: *pid,
                started_at_ms: *now_ms,
                stage: "Prozess gestartet".into(),
            },
            (S::Inspecting, E::SpawnFailed { error }) => S::Crashed {
                exit_code: None,
                signal: None,
                last_error: error.clone(),
            },
            (S::Inspecting, E::StopRequested) => S::Idle,

            (
                S::Starting {
                    pid, started_at_ms, ..
                }
                | S::Downloading {
                    pid, started_at_ms, ..
                },
                event,
            ) => match event {
                E::StageChanged { stage } => S::Starting {
                    pid: *pid,
                    started_at_ms: *started_at_ms,
                    stage: stage.clone(),
                },
                E::DownloadProgress {
                    progress_pct,
                    current_file,
                } => S::Downloading {
                    pid: *pid,
                    started_at_ms: *started_at_ms,
                    progress_pct: *progress_pct,
                    current_file: current_file.clone(),
                },
                E::HealthOk { endpoint_url } => S::Ready {
                    pid: *pid,
                    started_at_ms: *started_at_ms,
                    endpoint_url: endpoint_url.clone(),
                },
                E::StopRequested => S::Stopping {
                    pid: *pid,
                    escalated: false,
                },
                E::ProcessExited {
                    exit_code,
                    signal,
                    last_error,
                } => S::Crashed {
                    exit_code: *exit_code,
                    signal: *signal,
                    last_error: last_error.clone(),
                },
                _ => return Err(self.reject(event)),
            },

            (S::Ready { pid, .. }, E::StopRequested) => S::Stopping {
                pid: *pid,
                escalated: false,
            },
            (
                S::Ready { .. },
                E::ProcessExited {
                    exit_code,
                    signal,
                    last_error,
                },
            ) => S::Crashed {
                exit_code: *exit_code,
                signal: *signal,
                last_error: last_error.clone(),
            },

            (S::Stopping { pid, .. }, E::StopEscalated) => S::Stopping {
                pid: *pid,
                escalated: true,
            },
            (S::Stopping { .. }, E::ProcessExited { .. }) => S::Idle,

            _ => return Err(self.reject(event)),
        };
        Ok(next)
    }

    fn reject(&self, event: &ServerEvent) -> TransitionError {
        TransitionError {
            state: self.kind(),
            event: event.kind(),
        }
    }
}
