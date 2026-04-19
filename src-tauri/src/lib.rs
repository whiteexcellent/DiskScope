mod actions;
mod db;
mod models;
mod scanner;

use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
    sync::atomic::{AtomicBool, Ordering},
};

use chrono::Local;
use db::Database;
use models::{
    ActionLogEntry, ActionResult, BatchActionResult, BootstrapPayload, HistoryEntry,
    ScanRequest, ScanResult,
};
use tauri::{Manager, State};

#[derive(Default)]
struct ScanCoordinator {
    is_running: AtomicBool,
}

impl ScanCoordinator {
    fn try_acquire(&self) -> Result<ActiveScanGuard<'_>, String> {
        self.is_running
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| "Zaten devam eden bir tarama var. Lütfen mevcut taramanın bitmesini bekleyin.".to_string())?;

        Ok(ActiveScanGuard { coordinator: self })
    }
}

struct ActiveScanGuard<'a> {
    coordinator: &'a ScanCoordinator,
}

impl Drop for ActiveScanGuard<'_> {
    fn drop(&mut self) {
        self.coordinator.is_running.store(false, Ordering::Release);
    }
}

#[tauri::command]
fn bootstrap(db: State<'_, Database>) -> Result<BootstrapPayload, String> {
    let history = db.load_history(20)?;
    let drives = scanner::collect_drive_statuses();
    let mut default_targets = scanner::build_default_targets(&drives, &history);
    let last_scan = db.load_latest_scan()?;

    if let Some(scan) = &last_scan {
        if !default_targets
            .iter()
            .any(|target| target.path == scan.target.path)
        {
            default_targets.insert(0, scan.target.clone());
        }
    }

    Ok(BootstrapPayload {
        drives,
        default_targets,
        history,
        last_scan,
    })
}

#[tauri::command]
fn get_history(db: State<'_, Database>) -> Result<Vec<HistoryEntry>, String> {
    db.load_history(20)
}

#[tauri::command]
fn pick_scan_directory() -> Result<Option<String>, String> {
    Ok(scanner::pick_directory())
}

#[tauri::command]
async fn run_scan(
    app: tauri::AppHandle,
    db: State<'_, Database>,
    coordinator: State<'_, ScanCoordinator>,
    request: ScanRequest,
) -> Result<ScanResult, String> {
    let _scan_guard = coordinator.try_acquire()?;
    let app_handle = app.clone();
    let database = db.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = scanner::run_scan(&app_handle, &request)?;
        database.save_scan(&result)?;
        Ok(result)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
fn reveal_path(path: String, db: State<'_, Database>) -> ActionResult {
    let result = actions::reveal_in_file_manager(&path);
    let status = action_status(&result);
    let _ = db.save_action_log(
        "reveal",
        &path,
        status,
        result.guard_level.as_str(),
        Some(&result.message),
        None,
    );
    result
}

#[tauri::command]
fn trash_path(path: String, db: State<'_, Database>) -> ActionResult {
    let result = actions::move_to_trash(&path);
    let status = action_status(&result);
    let _ = db.save_action_log(
        "trash",
        &path,
        status,
        result.guard_level.as_str(),
        Some(&result.message),
        result.space_freed_estimate,
    );
    result
}

#[tauri::command]
fn check_path_guard(path: String, db: State<'_, Database>) -> ActionResult {
    let result = actions::check_guard(&path);
    let status = action_status(&result);
    let _ = db.save_action_log(
        "check_guard",
        &path,
        status,
        result.guard_level.as_str(),
        Some(&result.message),
        result.space_freed_estimate,
    );
    result
}

#[tauri::command]
fn trash_paths(paths: Vec<String>, db: State<'_, Database>) -> BatchActionResult {
    let mut total_succeeded = 0;
    let mut total_failed = 0;
    let mut total_blocked = 0;
    let mut total_space_freed = 0;
    let mut item_results = Vec::new();

    for path in &paths {
        let res = actions::move_to_trash(path);
        let status = action_status(&res);
        let _ = db.save_action_log(
            "trash",
            path,
            status,
            res.guard_level.as_str(),
            Some(&res.message),
            res.space_freed_estimate,
        );
        
        if res.success {
            total_succeeded += 1;
            total_space_freed += res.space_freed_estimate.unwrap_or(0);
        } else if res.guard_level.as_str() == "blocked" {
            total_blocked += 1;
        } else {
            total_failed += 1;
        }
        item_results.push(res);
    }

    BatchActionResult {
        total_requested: paths.len(),
        total_succeeded,
        total_failed,
        total_blocked,
        total_space_freed,
        item_results,
    }
}

#[tauri::command]
fn reveal_paths(paths: Vec<String>, db: State<'_, Database>) -> BatchActionResult {
    let mut total_succeeded = 0;
    let mut total_failed = 0;
    let total_blocked = 0;
    let total_space_freed = 0;
    let mut item_results = Vec::new();

    // Cap at 5 globally here to prevent user from sending arbitrary max payload directly
    let safe_paths = if paths.len() > 5 { &paths[0..5] } else { &paths[..] };

    for path in safe_paths {
        let res = actions::reveal_in_file_manager(path);
        let status = action_status(&res);
        let _ = db.save_action_log(
            "reveal",
            path,
            status,
            res.guard_level.as_str(),
            Some(&res.message),
            None,
        );
        
        if res.success { total_succeeded += 1; } else { total_failed += 1; }
        item_results.push(res);
    }

    BatchActionResult {
        total_requested: paths.len(),
        total_succeeded,
        total_failed,
        total_blocked,
        total_space_freed,
        item_results,
    }
}

#[tauri::command]
fn check_paths_guard(paths: Vec<String>, db: State<'_, Database>) -> BatchActionResult {
    let mut total_succeeded = 0;
    let mut total_failed = 0;
    let mut total_blocked = 0;
    let mut total_space_freed = 0;
    let mut item_results = Vec::new();

    for path in &paths {
        let res = actions::check_guard(path);
        let status = action_status(&res);
        let _ = db.save_action_log(
            "check_guard",
            path,
            status,
            res.guard_level.as_str(),
            Some(&res.message),
            res.space_freed_estimate,
        );
        
        if res.success {
            total_succeeded += 1;
        } else if res.guard_level.as_str() == "blocked" {
            total_blocked += 1;
        } else {
            total_failed += 1;
        }
        total_space_freed += res.space_freed_estimate.unwrap_or(0);
        item_results.push(res);
    }

    BatchActionResult {
        total_requested: paths.len(),
        total_succeeded,
        total_failed,
        total_blocked,
        total_space_freed,
        item_results,
    }
}

#[tauri::command]
fn get_action_logs(limit: usize, db: State<'_, Database>) -> Result<Vec<ActionLogEntry>, String> {
    db.load_action_logs(limit)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            let app_dir = app
                .path()
                .app_local_data_dir()
                .map_err(|error| error.to_string())?;
            fs::create_dir_all(&app_dir).map_err(|error| error.to_string())?;
            let startup_log_path = app_dir.join("startup-error.log");
            let _ = fs::remove_file(&startup_log_path);
            let database = Database::new(app_dir.join("diskscope.db")).map_err(|error| {
                write_startup_error(&startup_log_path, &error);
                format!(
                    "{error}. Ayrintilar icin {} dosyasini kontrol et.",
                    startup_log_path.display()
                )
            })?;
            app.manage(database);
            app.manage(ScanCoordinator::default());

            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            get_history,
            pick_scan_directory,
            run_scan,
            reveal_path,
            trash_path,
            check_path_guard,
            trash_paths,
            reveal_paths,
            check_paths_guard,
            get_action_logs
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

fn write_startup_error(path: &Path, error: &str) {
    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(path) {
        let timestamp = Local::now().format("%Y-%m-%d %H:%M:%S");
        let _ = writeln!(file, "[{timestamp}] startup error: {error}");
    }
}

fn action_status(result: &ActionResult) -> &'static str {
    if result.success {
        "success"
    } else if matches!(&result.guard_level, crate::models::ActionGuardLevel::Blocked) {
        "blocked"
    } else {
        "error"
    }
}
