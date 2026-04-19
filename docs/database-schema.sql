CREATE TABLE IF NOT EXISTS scan_sessions (
  id TEXT PRIMARY KEY,
  target_path TEXT NOT NULL,
  scan_mode TEXT NOT NULL CHECK (scan_mode IN ('quick', 'full')),
  started_at TEXT NOT NULL,
  finished_at TEXT,
  status TEXT NOT NULL CHECK (status IN ('running', 'completed', 'failed', 'cancelled')),
  total_size_bytes INTEGER NOT NULL DEFAULT 0,
  total_files INTEGER NOT NULL DEFAULT 0,
  total_folders INTEGER NOT NULL DEFAULT 0,
  inaccessible_count INTEGER NOT NULL DEFAULT 0,
  estimated_cleanable_bytes INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS folder_entries (
  id TEXT PRIMARY KEY,
  scan_session_id TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
  parent_path TEXT,
  path TEXT NOT NULL,
  name TEXT NOT NULL,
  depth INTEGER NOT NULL,
  size_bytes INTEGER NOT NULL DEFAULT 0,
  file_count INTEGER NOT NULL DEFAULT 0,
  folder_count INTEGER NOT NULL DEFAULT 0,
  share REAL NOT NULL DEFAULT 0
);

CREATE INDEX IF NOT EXISTS idx_folder_entries_session_path
  ON folder_entries (scan_session_id, path);

CREATE TABLE IF NOT EXISTS file_entries (
  id TEXT PRIMARY KEY,
  scan_session_id TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
  path TEXT NOT NULL,
  name TEXT NOT NULL,
  extension TEXT,
  category TEXT NOT NULL,
  size_bytes INTEGER NOT NULL,
  modified_at TEXT,
  last_opened_at TEXT,
  risk_level TEXT NOT NULL CHECK (risk_level IN ('safe', 'review', 'system'))
);

CREATE INDEX IF NOT EXISTS idx_file_entries_session_size
  ON file_entries (scan_session_id, size_bytes DESC);

CREATE TABLE IF NOT EXISTS suggestion_entries (
  id TEXT PRIMARY KEY,
  scan_session_id TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
  title TEXT NOT NULL,
  description TEXT NOT NULL,
  reason TEXT NOT NULL,
  category TEXT NOT NULL,
  target_path TEXT,
  estimated_size_bytes INTEGER NOT NULL DEFAULT 0,
  risk_level TEXT NOT NULL CHECK (risk_level IN ('safe', 'review', 'system')),
  action_label TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS category_totals (
  id TEXT PRIMARY KEY,
  scan_session_id TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
  category TEXT NOT NULL,
  size_bytes INTEGER NOT NULL DEFAULT 0,
  file_count INTEGER NOT NULL DEFAULT 0,
  UNIQUE (scan_session_id, category)
);

CREATE TABLE IF NOT EXISTS scan_comparisons (
  id TEXT PRIMARY KEY,
  current_scan_id TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
  previous_scan_id TEXT NOT NULL REFERENCES scan_sessions(id) ON DELETE CASCADE,
  target_path TEXT NOT NULL,
  size_delta_bytes INTEGER NOT NULL DEFAULT 0,
  cleanable_delta_bytes INTEGER NOT NULL DEFAULT 0,
  file_delta INTEGER NOT NULL DEFAULT 0
);

CREATE TABLE IF NOT EXISTS app_metadata (
  key TEXT PRIMARY KEY,
  value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS action_logs (
  id TEXT PRIMARY KEY,
  action_type TEXT NOT NULL CHECK (action_type IN ('reveal', 'trash', 'delete', 'check_guard')),
  target_path TEXT NOT NULL,
  status TEXT NOT NULL CHECK (status IN ('success', 'error', 'blocked')),
  guard_level TEXT NOT NULL CHECK (guard_level IN ('allowed', 'warning', 'blocked')),
  message TEXT,
  size_bytes INTEGER,
  executed_at TEXT NOT NULL
);
