// Datentypen der Schnittstelle zum Dienst (DEV-002/AK3).
//
// Sie werden aus den Rust-Typen erzeugt (ts-rs) und liegen in ./generated – dort nichts von
// Hand ändern. Neu erzeugt werden sie bei jedem `cargo test`; die Gesamtprüfung
// (`pwsh tools/test-container.ps1`) schlägt fehl, wenn die eingecheckten Dateien veraltet
// sind, und die Typprüfung der Oberfläche, wenn diese nicht mehr dazu passt.

export type { AdapterProfile } from './generated/AdapterProfile';
export type { AppSettings } from './generated/AppSettings';
export type { Deviation } from './generated/Deviation';
export type { EngineInstallation } from './generated/EngineInstallation';
export type { Event as ServerEvent } from './generated/Event';
export type { Group } from './generated/Group';
export type { GroupedParam } from './generated/GroupedParam';
export type { Grouping } from './generated/Grouping';
export type { LaunchSettings } from './generated/LaunchSettings';
export type { ParamDef } from './generated/ParamDef';
export type { ParamSchema } from './generated/ParamSchema';
export type { PrereqResult } from './generated/PrereqResult';
export type { PresetGroup } from './generated/PresetGroup';
export type { PresetList } from './generated/PresetList';
export type { Preview } from './generated/Preview';
export type { RegisterResponse } from './generated/RegisterResponse';
export type { RemoteError } from './generated/RemoteError';
export type { RunInfo } from './generated/RunInfo';
export type { SchemaResponse } from './generated/SchemaResponse';
export type { SchemaSource } from './generated/SchemaSource';
export type { SectionDef } from './generated/SectionDef';
export type { Segment } from './generated/Segment';
export type { SegmentKind } from './generated/SegmentKind';
export type { ServerPreset } from './generated/ServerPreset';
export type { ServerState } from './generated/ServerState';
export type { SettingsResponse } from './generated/SettingsResponse';
export type { Snapshot } from './generated/Snapshot';
export type { StartResponse } from './generated/StartResponse';
export type { ValueType } from './generated/ValueType';
export type { CachedModel } from './generated/CachedModel';
export type { Export } from './generated/Export';
export type { ExportFile } from './generated/ExportFile';
export type { ExportKind } from './generated/ExportKind';
export type { SecretInfo } from './generated/SecretInfo';
export type { SecretList } from './generated/SecretList';
export type { SmokeResult } from './generated/SmokeResult';
export type { VramEstimate } from './generated/VramEstimate';
export type { GpuSample } from './generated/GpuSample';
export type { GpuVendor } from './generated/GpuVendor';
export type { Rating } from './generated/Rating';
export type { Telemetry } from './generated/Telemetry';
export type { VramResponse } from './generated/VramResponse';
export type { WeightsSource } from './generated/WeightsSource';
export type { InstallPlan } from './generated/InstallPlan';
export type { InstallPreview } from './generated/InstallPreview';
export type { JobKind } from './generated/JobKind';
export type { JobState } from './generated/JobState';
export type { JobView } from './generated/JobView';
export type { PlannedStep } from './generated/PlannedStep';
export type { Prerequisite } from './generated/Prerequisite';
export type { Recipe } from './generated/Recipe';
export type { RecipeDoc } from './generated/RecipeDoc';
export type { Step } from './generated/Step';
export type { Variant } from './generated/Variant';
export type { Browse } from './generated/Browse';
export type { BrowseDir } from './generated/BrowseDir';
export type { CatalogEntry } from './generated/CatalogEntry';
export type { CatalogItem } from './generated/CatalogItem';
export type { CatalogList } from './generated/CatalogList';
export type { CatalogProbe } from './generated/CatalogProbe';
export type { CatalogSource } from './generated/CatalogSource';
export type { CatalogSourceView } from './generated/CatalogSourceView';
export type { EngineFit } from './generated/EngineFit';
export type { EntryOrigin } from './generated/EntryOrigin';
export type { EntryState } from './generated/EntryState';
export type { ModelFacts } from './generated/ModelFacts';
export type { ModelLocation } from './generated/ModelLocation';
export type { ReassignCheck } from './generated/ReassignCheck';
export type { RemoveCheck } from './generated/RemoveCheck';
export type { ScanStatus } from './generated/ScanStatus';
export type { SourceKind } from './generated/SourceKind';
