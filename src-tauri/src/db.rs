use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    time::Duration,
};

use rusqlite::{params, Connection, OptionalExtension};

use crate::models::{
    ActionLogEntry, FileTypeSlice, FolderNode, HistoryEntry, HotspotFolder, LargeFileEntry,
    RiskLevel, ScanResult, ScanTarget, SuggestionEntry, SummaryMetric,
};

#[derive(Clone)]
pub struct Database {
    path: PathBuf,
}

const CURRENT_SCHEMA_VERSION: i32 = 3;

impl Database {
    pub fn new(path: PathBuf) -> Result<Self, String> {
        let database = Self { path };
        database.init()?;
        Ok(database)
    }

    pub fn init(&self) -> Result<(), String> {
        let connection = self.connect()?;
        connection
            .pragma_update(None, "journal_mode", "WAL")
            .map_err(|error| error.to_string())?;
        connection
            .pragma_update(None, "synchronous", "NORMAL")
            .map_err(|error| error.to_string())?;

        let schema_version: i32 = connection
            .pragma_query_value(None, "user_version", |row| row.get(0))
            .map_err(|error| error.to_string())?;

        if schema_version < CURRENT_SCHEMA_VERSION {
            connection
                .execute_batch(include_str!("../../docs/database-schema.sql"))
                .map_err(|error| error.to_string())?;

            if !column_exists(&connection, "action_logs", "size_bytes")? {
                connection
                    .execute("ALTER TABLE action_logs ADD COLUMN size_bytes INTEGER", [])
                    .map_err(|error| error.to_string())?;
            }

            connection
                .pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION)
                .map_err(|error| error.to_string())?;
        }
        Ok(())
    }

    pub fn save_scan(&self, result: &ScanResult) -> Result<(), String> {
        let mut connection = self.connect()?;
        let transaction = connection
            .transaction()
            .map_err(|error| error.to_string())?;

        transaction
      .execute(
        "INSERT INTO scan_sessions (
          id, target_path, scan_mode, started_at, finished_at, status,
          total_size_bytes, total_files, total_folders, inaccessible_count, estimated_cleanable_bytes
        ) VALUES (?1, ?2, ?3, ?4, ?5, 'completed', ?6, ?7, ?8, ?9, ?10)",
        params![
          result.session_id,
          result.target.path,
          "full",
          result.started_at,
          result.finished_at,
          result.total_size,
          result.total_files,
          result.total_folders,
          result.inaccessible_count,
          result.total_cleanable,
        ],
      )
      .map_err(|error| error.to_string())?;

        for node in &result.folder_nodes {
            let parent_path = PathBuf::from(&node.path).parent().map(normalize_path);
            let folder_entry_id =
                format!("folder-{}-{}", result.session_id, node.path.to_lowercase());
            transaction
                .execute(
                    "INSERT INTO folder_entries (
            id, scan_session_id, parent_path, path, name, depth,
            size_bytes, file_count, folder_count, share
          ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        folder_entry_id,
                        result.session_id,
                        parent_path,
                        node.path,
                        node.name,
                        node.depth as u64,
                        node.size,
                        node.file_count,
                        0_u64,
                        node.share,
                    ],
                )
                .map_err(|error| error.to_string())?;
        }

        for file in &result.large_files {
            transaction
                .execute(
                    "INSERT INTO file_entries (
            id, scan_session_id, path, name, extension, category,
            size_bytes, modified_at, last_opened_at, risk_level
          ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, NULL, ?9)",
                    params![
                        file.id,
                        result.session_id,
                        file.path,
                        file.name,
                        Path::new(&file.path)
                            .extension()
                            .and_then(|segment| segment.to_str())
                            .unwrap_or_default(),
                        file.category,
                        file.size,
                        file.modified_at,
                        file.risk_level.as_str(),
                    ],
                )
                .map_err(|error| error.to_string())?;
        }

        for suggestion in &result.suggestions {
            transaction
                .execute(
                    "INSERT INTO suggestion_entries (
            id, scan_session_id, title, description, reason, category,
            target_path, estimated_size_bytes, risk_level, action_label
          ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                    params![
                        suggestion.id,
                        result.session_id,
                        suggestion.title,
                        suggestion.description,
                        suggestion.reason,
                        suggestion.category,
                        suggestion.target_path,
                        suggestion.estimated_size,
                        suggestion.risk_level.as_str(),
                        suggestion.action_label,
                    ],
                )
                .map_err(|error| error.to_string())?;
        }

        for slice in &result.file_type_slices {
            transaction
                .execute(
                    "INSERT INTO category_totals (
            id, scan_session_id, category, size_bytes, file_count
          ) VALUES (?1, ?2, ?3, ?4, ?5)",
                    params![
                        format!("{}-{}", result.session_id, slice.label),
                        result.session_id,
                        slice.label,
                        slice.size,
                        0_u64,
                    ],
                )
                .map_err(|error| error.to_string())?;
        }

        transaction.commit().map_err(|error| error.to_string())
    }

    pub fn load_history(&self, limit: usize) -> Result<Vec<HistoryEntry>, String> {
        let connection = self.connect()?;
        let mut statement = connection
            .prepare(
                "SELECT id, target_path, COALESCE(finished_at, started_at) AS scanned_at,
                total_size_bytes, estimated_cleanable_bytes
         FROM scan_sessions
         WHERE status = 'completed'
         ORDER BY scanned_at ASC",
            )
            .map_err(|error| error.to_string())?;

        let rows = statement
            .query_map([], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, String>(2)?,
                    row.get::<_, u64>(3)?,
                    row.get::<_, u64>(4)?,
                ))
            })
            .map_err(|error| error.to_string())?;

        let mut previous_totals: HashMap<String, u64> = HashMap::new();
        let mut entries = Vec::new();

        for row in rows {
            let (id, target_path, scanned_at, total_size, cleanable_size) =
                row.map_err(|error| error.to_string())?;
            let previous = previous_totals
                .get(&target_path)
                .copied()
                .unwrap_or(total_size);
            previous_totals.insert(target_path.clone(), total_size);

            entries.push(HistoryEntry {
                id: id.clone(),
                scanned_at,
                target: target_path,
                total_size,
                cleanable_size,
                delta_from_previous: total_size as i64 - previous as i64,
                note: primary_note(&connection, &id)
                    .unwrap_or_else(|| "Kayıtlı tarama sonucu".into()),
            });
        }

        entries.reverse();
        if entries.len() > limit {
            entries.truncate(limit);
        }
        Ok(entries)
    }

    pub fn load_latest_scan(&self) -> Result<Option<ScanResult>, String> {
        let connection = self.connect()?;
        let session_id: Option<String> = connection
            .query_row(
                "SELECT id FROM scan_sessions
         WHERE status = 'completed'
         ORDER BY COALESCE(finished_at, started_at) DESC
         LIMIT 1",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(|error| error.to_string())?;

        session_id.map(|id| self.load_scan_by_id(&id)).transpose()
    }

    fn load_scan_by_id(&self, session_id: &str) -> Result<ScanResult, String> {
        let connection = self.connect()?;
        let session = connection
            .query_row(
                "SELECT target_path, started_at, finished_at, total_size_bytes,
                total_files, total_folders, inaccessible_count, estimated_cleanable_bytes
         FROM scan_sessions
         WHERE id = ?1",
                [session_id],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, u64>(3)?,
                        row.get::<_, u64>(4)?,
                        row.get::<_, u64>(5)?,
                        row.get::<_, u64>(6)?,
                        row.get::<_, u64>(7)?,
                    ))
                },
            )
            .map_err(|error| error.to_string())?;

        let history = self.load_history(100)?;
        let history_entry = history
            .into_iter()
            .find(|entry| entry.id == session_id)
            .unwrap_or(HistoryEntry {
                id: session_id.into(),
                scanned_at: session.2.clone(),
                target: session.0.clone(),
                total_size: session.3,
                cleanable_size: session.7,
                delta_from_previous: 0,
                note: "Kayıtlı tarama sonucu".into(),
            });

        let file_type_slices = self.load_category_totals(&connection, session_id)?;
        let folder_nodes = self.load_folder_nodes(&connection, session_id)?;
        let hotspot_folders = self.load_hotspots(&folder_nodes);
        let large_files = self.load_large_files(&connection, session_id)?;
        let suggestions = self.load_suggestions(&connection, session_id)?;

        Ok(ScanResult {
            session_id: session_id.into(),
            target: ScanTarget {
                id: stable_path_id("target", &session.0),
                label: label_from_path(&session.0),
                path: session.0.clone(),
                scope: if is_drive_root(&session.0) {
                    "Sürücü".into()
                } else {
                    "Klasör".into()
                },
                quick_estimate: estimate_quick_time(session.3),
                deep_estimate: estimate_deep_time(session.3),
                summary: "SQLite’dan geri yüklenen kayıtlı tarama.".into(),
                target_files: Some(session.4),
                target_folders: Some(session.5),
                total_size: Some(session.3),
            },
            started_at: session.1.clone(),
            finished_at: session.2.clone(),
            duration_ms: 0,
            total_size: session.3,
            total_files: session.4,
            total_folders: session.5,
            inaccessible_count: session.6,
            total_cleanable: session.7,
            summary_metrics: vec![
                SummaryMetric {
                    label: "Taranan boyut".into(),
                    value: session.3,
                    note: "Kayıtlı sonuç yeniden yüklendi".into(),
                },
                SummaryMetric {
                    label: "Toplam dosya".into(),
                    value: session.4,
                    note: format!("{} erişilemeyen klasör atlandı", session.6),
                },
                SummaryMetric {
                    label: "Tahmini boşaltılabilir alan".into(),
                    value: session.7,
                    note: "Öneri kartları üzerinden doğrulanabilir".into(),
                },
            ],
            file_type_slices,
            hotspot_folders,
            folder_nodes,
            large_files,
            suggestions,
            history_entry,
        })
    }

    fn load_category_totals(
        &self,
        connection: &Connection,
        session_id: &str,
    ) -> Result<Vec<FileTypeSlice>, String> {
        let mut statement = connection
            .prepare(
                "SELECT category, size_bytes
         FROM category_totals
         WHERE scan_session_id = ?1
         ORDER BY size_bytes DESC",
            )
            .map_err(|error| error.to_string())?;

        let total_size: u64 = connection
            .query_row(
                "SELECT total_size_bytes FROM scan_sessions WHERE id = ?1",
                [session_id],
                |row| row.get(0),
            )
            .map_err(|error| error.to_string())?;

        let rows = statement
            .query_map([session_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, u64>(1)?))
            })
            .map_err(|error| error.to_string())?;

        let mut slices = Vec::new();
        for row in rows {
            let (label, size) = row.map_err(|error| error.to_string())?;
            slices.push(FileTypeSlice {
                label: label.clone(),
                size,
                share: if total_size == 0 {
                    0.0
                } else {
                    size as f64 / total_size as f64
                },
                tone: tone_for_category(&label).into(),
            });
        }
        Ok(slices)
    }

    fn load_folder_nodes(
        &self,
        connection: &Connection,
        session_id: &str,
    ) -> Result<Vec<FolderNode>, String> {
        let mut statement = connection
            .prepare(
                "SELECT id, name, path, size_bytes, share, file_count, depth
         FROM folder_entries
         WHERE scan_session_id = ?1
         ORDER BY depth ASC, path ASC",
            )
            .map_err(|error| error.to_string())?;

        let rows = statement
            .query_map([session_id], |row| {
                Ok(FolderNode {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    path: row.get(2)?,
                    size: row.get(3)?,
                    share: row.get(4)?,
                    file_count: row.get(5)?,
                    depth: row.get::<_, u64>(6)? as usize,
                })
            })
            .map_err(|error| error.to_string())?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    fn load_hotspots(&self, folder_nodes: &[FolderNode]) -> Vec<HotspotFolder> {
        let mut hotspots: Vec<HotspotFolder> = folder_nodes
            .iter()
            .filter(|node| node.depth > 0)
            .map(|node| HotspotFolder {
                id: node.id.clone(),
                name: node.name.clone(),
                path: node.path.clone(),
                size: node.size,
                share: node.share,
                note: format!("{} dosya barındırıyor", node.file_count),
            })
            .collect();

        hotspots.sort_by(|left, right| right.size.cmp(&left.size));
        hotspots.truncate(6);
        hotspots
    }

    fn load_large_files(
        &self,
        connection: &Connection,
        session_id: &str,
    ) -> Result<Vec<LargeFileEntry>, String> {
        let mut statement = connection
            .prepare(
                "SELECT id, name, path, size_bytes, category, modified_at, risk_level
         FROM file_entries
         WHERE scan_session_id = ?1
         ORDER BY size_bytes DESC",
            )
            .map_err(|error| error.to_string())?;

        let rows = statement
            .query_map([session_id], |row| {
                Ok(LargeFileEntry {
                    id: row.get(0)?,
                    name: row.get(1)?,
                    path: row.get(2)?,
                    size: row.get(3)?,
                    category: row.get(4)?,
                    modified_at: row.get(5)?,
                    risk_level: parse_risk(row.get::<_, String>(6)?.as_str()),
                })
            })
            .map_err(|error| error.to_string())?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    fn load_suggestions(
        &self,
        connection: &Connection,
        session_id: &str,
    ) -> Result<Vec<SuggestionEntry>, String> {
        let mut statement = connection
            .prepare(
                "SELECT id, title, description, reason, category,
                estimated_size_bytes, risk_level, action_label, target_path
         FROM suggestion_entries
         WHERE scan_session_id = ?1
         ORDER BY estimated_size_bytes DESC",
            )
            .map_err(|error| error.to_string())?;

        let rows = statement
            .query_map([session_id], |row| {
                Ok(SuggestionEntry {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    description: row.get(2)?,
                    reason: row.get(3)?,
                    category: row.get(4)?,
                    estimated_size: row.get(5)?,
                    risk_level: parse_risk(row.get::<_, String>(6)?.as_str()),
                    action_label: row.get(7)?,
                    target_path: row.get(8)?,
                })
            })
            .map_err(|error| error.to_string())?;

        rows.collect::<Result<Vec<_>, _>>()
            .map_err(|error| error.to_string())
    }

    fn connect(&self) -> Result<Connection, String> {
        let connection = Connection::open(&self.path).map_err(|error| error.to_string())?;
        connection
            .busy_timeout(Duration::from_secs(5))
            .map_err(|error| error.to_string())?;
        connection
            .pragma_update(None, "foreign_keys", "ON")
            .map_err(|error| error.to_string())?;
        Ok(connection)
    }

    pub fn save_action_log(
        &self,
        action_type: &str,
        path: &str,
        status: &str,
        guard_level: &str,
        message: Option<&str>,
        size_bytes: Option<u64>,
    ) -> Result<(), String> {
        let connection = self.connect()?;
        let executed_at = chrono::Utc::now().to_rfc3339();
        let id = uuid::Uuid::new_v4().to_string();

        connection
            .execute(
                "INSERT INTO action_logs (
                    id, action_type, target_path, status, guard_level, message, size_bytes, executed_at
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                 params![id, action_type, path, status, guard_level, message, size_bytes, executed_at]
            )
            .map_err(|e| e.to_string())?;

        Ok(())
    }

    pub fn load_action_logs(&self, limit: usize) -> Result<Vec<ActionLogEntry>, String> {
        let connection = self.connect()?;
        let mut statement = connection.prepare(
            "SELECT id, action_type, target_path, status, guard_level, message, size_bytes, executed_at 
             FROM action_logs 
             ORDER BY executed_at DESC 
             LIMIT ?1"
        ).map_err(|e| e.to_string())?;

        let rows = statement.query_map([limit], |row| {
            Ok(ActionLogEntry {
                id: row.get(0)?,
                action_type: row.get(1)?,
                target_path: row.get(2)?,
                status: row.get(3)?,
                guard_level: parse_guard_level(row.get::<_, String>(4)?.as_str()),
                message: row.get(5)?,
                size_bytes: row.get(6)?,
                executed_at: row.get(7)?,
            })
        }).map_err(|e| e.to_string())?;

        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
    }
}

fn column_exists(connection: &Connection, table: &str, column: &str) -> Result<bool, String> {
    let pragma = format!("PRAGMA table_info({table})");
    let mut statement = connection
        .prepare(&pragma)
        .map_err(|error| error.to_string())?;
    let rows = statement
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(|error| error.to_string())?;

    for entry in rows {
        if entry.map_err(|error| error.to_string())? == column {
            return Ok(true);
        }
    }

    Ok(false)
}

fn primary_note(connection: &Connection, session_id: &str) -> Option<String> {
    connection
        .query_row(
            "SELECT title
       FROM suggestion_entries
       WHERE scan_session_id = ?1
       ORDER BY estimated_size_bytes DESC
       LIMIT 1",
            [session_id],
            |row| row.get(0),
        )
        .optional()
        .ok()
        .flatten()
}

fn parse_risk(value: &str) -> RiskLevel {
    match value {
        "safe" => RiskLevel::Safe,
        "system" => RiskLevel::System,
        _ => RiskLevel::Review,
    }
}

fn parse_guard_level(value: &str) -> crate::models::ActionGuardLevel {
    match value {
        "allowed" => crate::models::ActionGuardLevel::Allowed,
        "blocked" => crate::models::ActionGuardLevel::Blocked,
        _ => crate::models::ActionGuardLevel::Warning,
    }
}

fn tone_for_category(category: &str) -> &'static str {
    match category {
        "Video" => "cyan",
        "Arşiv" | "Kurulum" => "amber",
        "Kod / Proje" => "violet",
        "Temp / Cache" => "rose",
        _ => "green",
    }
}

fn is_drive_root(path: &str) -> bool {
    let trimmed = path.trim_end_matches('\\');
    trimmed.len() == 2 && trimmed.ends_with(':')
}

fn label_from_path(path: &str) -> String {
    let path_buf = PathBuf::from(path);
    path_buf
        .file_name()
        .and_then(|segment| segment.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| {
            if is_drive_root(path) {
                format!(
                    "{} sürücüsü",
                    path.trim_end_matches('\\').trim_end_matches(':')
                )
            } else {
                path.into()
            }
        })
}

fn normalize_path(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\")
}

fn stable_path_id(prefix: &str, value: &str) -> String {
    format!("{prefix}-{}", value.to_lowercase())
}

fn estimate_quick_time(total_size: u64) -> String {
    match total_size {
        0 => "10-20 sn".into(),
        value if value < 25 * 1024 * 1024 * 1024 => "8-20 sn".into(),
        value if value < 120 * 1024 * 1024 * 1024 => "20-45 sn".into(),
        _ => "40-90 sn".into(),
    }
}

fn estimate_deep_time(total_size: u64) -> String {
    match total_size {
        0 => "30-60 sn".into(),
        value if value < 25 * 1024 * 1024 * 1024 => "30-70 sn".into(),
        value if value < 120 * 1024 * 1024 * 1024 => "1-2 dk".into(),
        _ => "3-6 dk".into(),
    }
}
