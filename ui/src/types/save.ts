export type ProfileId = "ascension_sandbox" | "generic";

export interface DiscoveredSave {
  path: string;
  file_name: string;
  game_name: string;
  profile: ProfileId;
  slot_label: string;
  character: string | null;
  realm: string | null;
  world_name: string | null;
  year: number | null;
  saved_at: string | null;
  size_bytes: number;
}

export interface SaveMetadata {
  path: string;
  file_name: string;
  format: string;
  format_label: string;
  technical_format: string;
  profile: ProfileId;
  profile_label: string;
  size_bytes: number;
  blake3: string;
  read_only_reason: string | null;
  game_running: boolean;
  running_process_name: string | null;
  top_level_keys: string[];
}

export interface RealmInfo {
  id: string;
  label: string;
  stages: number;
  stage_base_qi: number;
}

export interface AscensionCatalogs {
  elements: string[];
  realms: RealmInfo[];
  traits: string[];
  daos: string[];
  professions: string[];
  difficulties: string[];
  fates: string[];
  physiques: string[];
}

export interface AttributesView {
  strength: number;
  agility: number;
  constitution: number;
  spirit: number;
  comprehension: number;
  luck: number;
  charm: number;
}

export interface CultivationView {
  realm: string;
  stage: number;
  qi: number;
  foundation: number;
  immortal_qi: number;
}

export interface RootAffinityView {
  element: string;
  purity: number;
}

export interface DaoEntryView {
  name: string;
  level: number;
}

export interface ProfessionEntryView {
  name: string;
  level: number;
  union_tier: number;
}

export interface InventoryItemView {
  index: number;
  id: string;
  name: string;
  kind: string;
  grade: number;
  quality: number;
  count: number;
  element: string | null;
}

export interface AscensionView {
  world_name: string;
  version: number;
  version_supported: boolean;
  qi_era: string;
  year: number;
  player_id: string;
  player_pointer: string;
  display_name: string;
  species: string | null;
  difficulty: string;
  alive: boolean;
  physique_id: string;
  fate: string;
  attributes: AttributesView;
  cultivation: CultivationView;
  spirit_stones: number;
  dao_heart: number;
  karma: number;
  fame: number;
  infamy: number;
  bloodline_purity: number;
  bonus_lifespan: number;
  traits: string[];
  root_affinities: RootAffinityView[];
  daos: DaoEntryView[];
  professions: ProfessionEntryView[];
  inventory: InventoryItemView[];
  catalogs: AscensionCatalogs;
}

export interface TreeNodeSummary {
  key: string;
  label: string;
  pointer: string;
  value_kind: string;
  preview: string;
  raw_value: string | null;
  is_large_int: boolean;
  child_count: number | null;
  editable: boolean;
}

export interface SearchHit {
  pointer: string;
  key: string;
  label: string;
  value_kind: string;
  preview: string;
  raw_value: string | null;
  is_large_int: boolean;
}

export interface CompareChange {
  pointer: string;
  kind: string;
  before: string | null;
  after: string | null;
  is_large_int: boolean;
}

export interface BackupEntry {
  id: string;
  created_at: string;
  original_path: string;
  backup_path: string;
  blake3: string;
  size_bytes: number;
  summary: string;
  note: string | null;
}

export interface PatchOp {
  op: "set" | "remove";
  pointer: string;
  value?: unknown;
  label?: string;
}

export interface DiffEntry {
  pointer: string;
  label: string;
  before_display: string;
  after_display: string;
  is_large_int: boolean;
  warning: string | null;
}

export interface PatchPreview {
  preview_id: string;
  file_blake3: string;
  game_running: boolean;
  running_process_name: string | null;
  read_only_reason: string | null;
  diffs: DiffEntry[];
  plain_summary: string;
}

export interface SmartField {
  pointer: string;
  label: string;
  context: string | null;
  category: string;
  value_kind: string;
  raw_value: string;
  is_large_int: boolean;
  editable: boolean;
}

export interface SmartSummary {
  inferred_title: string;
  highlights: SmartField[];
  categories: string[];
  group_count: number;
  field_count: number;
}

export interface OpenSaveResponse {
  metadata: SaveMetadata;
  ascension: AscensionView | null;
  smart: SmartSummary | null;
  root_children: TreeNodeSummary[];
  backups: BackupEntry[];
  open_ms: number;
}

export interface CommitResponse {
  commit: {
    backup: BackupEntry;
    diffs: DiffEntry[];
    plain_summary: string;
    new_blake3: string;
    new_size_bytes: number;
    surgical_byte_exact: boolean;
  };
  refreshed: OpenSaveResponse;
}

export interface AgentConnectionInfo {
  cli_command: string;
  cli_path: string;
  mcp_json: string;
  sample_cli: string;
}

export interface McpHealthStatus {
  ok: boolean;
  binary_path: string;
  tool_count: number;
  tools: string[];
  error: string | null;
}

export interface ImportedRecipe {
  name: string;
  game: string;
  description: string;
  ops: PatchOp[];
}

export interface DynamicProfileFieldInput {
  pointer: string;
  label: string;
  category: string;
  description?: string | null;
}

export interface DynamicProfileInput {
  id: string;
  name: string;
  process_names: string[];
  detect_pointers: string[];
  title_pointer?: string | null;
  fields: DynamicProfileFieldInput[];
}

export interface SaveProfileResponse {
  saved_path: string;
  refreshed: OpenSaveResponse | null;
}

export interface EditorConnectEntry {
  client: string;
  config_path: string;
  status: string;
  dry_run: boolean;
}

export interface DeleteSaveResponse {
  backup_id: string;
  deleted_path: string;
  saves: DiscoveredSave[];
}

export interface DuplicateSaveResponse {
  new_path: string;
  saves: DiscoveredSave[];
}
