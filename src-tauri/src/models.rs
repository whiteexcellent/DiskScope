use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ScanMode {
    Quick,
    Full,
}

impl ScanMode {}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RiskLevel {
    Safe,
    Review,
    System,
}

impl RiskLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Safe => "safe",
            Self::Review => "review",
            Self::System => "system",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum HealthLevel {
    Healthy,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DriveStatus {
    pub id: String,
    pub label: String,
    pub mount: String,
    pub used: u64,
    pub total: u64,
    pub primary_hotspot: String,
    pub last_scan: String,
    pub health: HealthLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanTarget {
    pub id: String,
    pub label: String,
    pub path: String,
    pub scope: String,
    pub quick_estimate: String,
    pub deep_estimate: String,
    pub summary: String,
    pub target_files: Option<u64>,
    pub target_folders: Option<u64>,
    pub total_size: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SummaryMetric {
    pub label: String,
    pub value: u64,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileTypeSlice {
    pub label: String,
    pub size: u64,
    pub share: f64,
    pub tone: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HotspotFolder {
    pub id: String,
    pub name: String,
    pub path: String,
    pub size: u64,
    pub share: f64,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderNode {
    pub id: String,
    pub name: String,
    pub path: String,
    pub size: u64,
    pub share: f64,
    pub file_count: u64,
    pub depth: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LargeFileEntry {
    pub id: String,
    pub name: String,
    pub path: String,
    pub size: u64,
    pub category: String,
    pub modified_at: String,
    pub risk_level: RiskLevel,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionEntry {
    pub id: String,
    pub title: String,
    pub description: String,
    pub reason: String,
    pub category: String,
    pub estimated_size: u64,
    pub risk_level: RiskLevel,
    pub action_label: String,
    pub target_path: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub scanned_at: String,
    pub target: String,
    pub total_size: u64,
    pub cleanable_size: u64,
    pub delta_from_previous: i64,
    pub note: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanProgressPayload {
    pub path: String,
    pub scan_mode: ScanMode,
    pub scanned_files: u64,
    pub scanned_folders: u64,
    pub bytes_discovered: u64,
    pub progress: f64,
    pub current_path: String,
    pub inaccessible_count: u64,
    pub elapsed_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub session_id: String,
    pub target: ScanTarget,
    pub started_at: String,
    pub finished_at: String,
    pub duration_ms: u64,
    pub total_size: u64,
    pub total_files: u64,
    pub total_folders: u64,
    pub inaccessible_count: u64,
    pub total_cleanable: u64,
    pub summary_metrics: Vec<SummaryMetric>,
    pub file_type_slices: Vec<FileTypeSlice>,
    pub hotspot_folders: Vec<HotspotFolder>,
    pub folder_nodes: Vec<FolderNode>,
    pub large_files: Vec<LargeFileEntry>,
    pub suggestions: Vec<SuggestionEntry>,
    pub history_entry: HistoryEntry,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BootstrapPayload {
    pub drives: Vec<DriveStatus>,
    pub default_targets: Vec<ScanTarget>,
    pub history: Vec<HistoryEntry>,
    pub last_scan: Option<ScanResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanRequest {
    pub path: String,
    pub scan_mode: ScanMode,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ActionGuardLevel {
    Allowed,
    Warning,
    Blocked,
}

impl ActionGuardLevel {
    pub fn as_str(&self) -> &'static str {
        match self {
            ActionGuardLevel::Allowed => "allowed",
            ActionGuardLevel::Warning => "warning",
            ActionGuardLevel::Blocked => "blocked",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionResult {
    pub success: bool,
    pub action: String,
    pub path: String,
    pub message: String,
    pub guard_level: ActionGuardLevel,
    pub blocked_reason: Option<String>,
    pub space_freed_estimate: Option<u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BatchActionResult {
    pub total_requested: usize,
    pub total_succeeded: usize,
    pub total_failed: usize,
    pub total_blocked: usize,
    pub total_space_freed: u64,
    pub item_results: Vec<ActionResult>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActionLogEntry {
    pub id: String,
    pub action_type: String,
    pub target_path: String,
    pub status: String,
    pub guard_level: ActionGuardLevel,
    pub message: Option<String>,
    pub size_bytes: Option<u64>,
    pub executed_at: String,
}
