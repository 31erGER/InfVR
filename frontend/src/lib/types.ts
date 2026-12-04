// Datentypen der Schnittstelle zum Dienst. Spiegeln die Rust-Typen in deck-core und
// deck-daemon (serde-Form). Noch von Hand gepflegt; DEV-002/AK3 (aus einer Quelle
// erzeugt, Build schlägt bei Abweichung fehl) ist offen.

export type ValueType =
  | { kind: 'bool'; negation: string | null }
  | { kind: 'string' }
  | { kind: 'integer' }
  | { kind: 'float' }
  | { kind: 'enum'; choices: string[] }
  | { kind: 'string_list' }
  | { kind: 'json_object' };

export interface ParamDef {
  name: string;
  aliases: string[];
  value_type: ValueType;
  default: unknown;
  help: string;
  deprecated: boolean;
}

export interface SectionDef {
  key: string;
  repeatable: boolean;
  params: ParamDef[];
}

export type SchemaSource = 'introspection' | 'help_output' | 'help_output_fallback';

export interface ParamSchema {
  sections: SectionDef[];
  source: SchemaSource;
}

export interface GroupedParam {
  key: string;
  section: string;
  name: string;
  priority: number | null;
  basic: boolean;
  is_new: boolean;
}

export interface Group {
  id: string;
  title: string;
  params: GroupedParam[];
}

export interface Grouping {
  groups: Group[];
  warnings: string[];
}

export interface LaunchSettings {
  model_ref?: string | null;
  values: Record<string, unknown>;
  env: Record<string, string>;
  raw_extra: string[];
}

export interface ServerPreset {
  id: string;
  name: string;
  engine_id: string;
  settings: LaunchSettings;
  schema_version_snapshot: string;
  updated_at: string;
}

export interface EngineInstallation {
  id: string;
  name: string;
  kind: string;
  program: string;
  detected_version: string;
  fingerprint: string;
  default_env: Record<string, string>;
  origin: { kind: 'external' } | { kind: 'managed'; dir: string };
}

export type ServerState =
  | { state: 'idle' }
  | { state: 'inspecting' }
  | { state: 'downloading'; pid: number; started_at_ms: number; progress_pct: number | null; current_file: string | null }
  | { state: 'starting'; pid: number; started_at_ms: number; stage: string }
  | { state: 'ready'; pid: number; started_at_ms: number; endpoint_url: string }
  | { state: 'stopping'; pid: number; escalated: boolean }
  | { state: 'crashed'; exit_code: number | null; signal: number | null; last_error: string };

export type SegmentKind = 'env' | 'program' | 'model' | 'flag' | 'value' | 'raw';

export interface Segment {
  kind: SegmentKind;
  text: string;
}

export interface RunInfo {
  label: string;
  command_line: string;
  segments: Segment[];
  endpoint_url: string;
  stop_grace_ms: number;
  config_file: string | null;
  settings: LaunchSettings | null;
  preset_id: string | null;
  session_log: string | null;
}

export interface Snapshot {
  state: ServerState;
  run: RunInfo | null;
  lines: string[];
  partial: string;
  dropped: number;
  ring_capacity: number;
}

export type ServerEvent =
  | { kind: 'state'; state: ServerState }
  | { kind: 'output'; text: string }
  | { kind: 'resync'; snapshot: Snapshot }
  | { kind: 'notice'; message: string };

export interface Deviation {
  path: string;
  kind: { kind: 'removed' } | { kind: 'renamed'; to: string } | { kind: 'invalid_value'; reason: string };
}

export interface PrereqResult {
  id: string;
  title: string;
  status: 'present' | 'missing' | 'outdated' | 'unverifiable';
  found: string | null;
  required: string | null;
  hint: string | null;
}

export interface SchemaResponse {
  schema: ParamSchema;
  from_cache: boolean;
  version: string;
  changes: { old_version: string; new_version: string; diff: { added: string[]; removed: string[]; changed: { path: string }[] } } | null;
  grouping: Grouping;
}

export interface Preview {
  line: string;
  segments: Segment[];
  config_file: string | null;
  endpoint_url: string;
}

export interface AppSettings {
  ring_lines: number;
  session_logs: boolean;
  log_sessions_kept: number;
  stop_grace_ms?: number | null;
}
