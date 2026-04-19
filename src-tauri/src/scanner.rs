use std::{
    cell::Cell,
    collections::{HashMap, HashSet},
    path::{Path, PathBuf},
    time::{Instant, SystemTime},
};

use chrono::{DateTime, Duration, Utc};
use sysinfo::Disks;
use tauri::{AppHandle, Emitter};
use uuid::Uuid;
use walkdir::WalkDir;

use crate::models::{
    DriveStatus, FileTypeSlice, FolderNode, HealthLevel, HistoryEntry, HotspotFolder,
    LargeFileEntry, RiskLevel, ScanMode, ScanProgressPayload, ScanRequest, ScanResult, ScanTarget,
    SuggestionEntry, SummaryMetric,
};

const LARGE_FILE_FLOOR: u64 = 50 * 1024 * 1024;
const MAX_FULL_SCAN_DEPTH: usize = 64;
#[cfg(target_os = "windows")]
const MAX_WINDOWS_SCAN_PATH_CHARS: usize = 240;

#[derive(Debug, Clone, Default)]
struct FolderAggregate {
    size: u64,
    file_count: u64,
    folder_count: u64,
    depth: usize,
}

#[derive(Debug, Clone)]
struct CategoryAggregate {
    size: u64,
    file_count: u64,
}

#[derive(Debug, Clone)]
struct ScannedFile {
    name: String,
    path: String,
    extension: String,
    size: u64,
    category: String,
    modified_at: DateTime<Utc>,
    risk_level: RiskLevel,
}

pub fn collect_drive_statuses() -> Vec<DriveStatus> {
    let disks = Disks::new_with_refreshed_list();
    let mut drives = Vec::new();

    for disk in disks.list() {
        let total = disk.total_space();
        let available = disk.available_space();
        let used = total.saturating_sub(available);
        let usage = if total == 0 {
            0.0
        } else {
            used as f64 / total as f64
        };

        let mount = normalize_path(disk.mount_point());
        let label = if mount.len() <= 3 && mount.contains(':') {
            format!(
                "{} sürücüsü",
                mount.trim_end_matches('\\').trim_end_matches(':')
            )
        } else {
            disk.name().to_string_lossy().to_string()
        };

        drives.push(DriveStatus {
            id: mount.to_lowercase().replace('\\', "-"),
            label,
            mount: mount.clone(),
            used,
            total,
            primary_hotspot: "Henüz taranmadı".into(),
            last_scan: "Henüz taranmadı".into(),
            health: if usage >= 0.9 {
                HealthLevel::Critical
            } else if usage >= 0.8 {
                HealthLevel::Warning
            } else {
                HealthLevel::Healthy
            },
        });
    }

    drives.sort_by(|left, right| right.used.cmp(&left.used));
    drives
}

pub fn build_default_targets(drives: &[DriveStatus], history: &[HistoryEntry]) -> Vec<ScanTarget> {
    let mut seen = HashSet::new();
    let mut targets = Vec::new();
    let mut latest_by_path: HashMap<&str, &HistoryEntry> = HashMap::new();

    for entry in history {
        latest_by_path.entry(entry.target.as_str()).or_insert(entry);
    }

    for drive in drives {
        push_target(
      &mut targets,
      &mut seen,
      ScanTarget {
        id: format!("drive-{}", drive.mount.replace(':', "").replace('\\', "")),
        label: drive.label.clone(),
        path: drive.mount.clone(),
        scope: "Sürücü".into(),
        quick_estimate: estimate_quick_time(drive.used),
        deep_estimate: estimate_deep_time(drive.used),
        summary: "Sürücü kökü taraması; kullanıcı klasörleri, kurulum dosyaları ve temp alanlarını öne çıkarır."
          .into(),
        target_files: None,
        target_folders: None,
        total_size: Some(drive.used),
      },
    );
    }

    let candidate_dirs = [
        dirs::download_dir(),
        dirs::video_dir(),
        dirs::desktop_dir(),
        dirs::document_dir(),
        dirs::data_local_dir().map(|dir| dir.join("Temp")),
    ];

    for candidate in candidate_dirs.into_iter().flatten() {
        let path = normalize_path(&candidate);
        let scope = if is_drive_root(&path) {
            "Sürücü"
        } else {
            "Klasör"
        };
        let label = candidate
            .file_name()
            .and_then(|segment| segment.to_str())
            .map(str::to_string)
            .unwrap_or_else(|| path.clone());
        let latest = latest_by_path.get(path.as_str());

        push_target(
            &mut targets,
            &mut seen,
            ScanTarget {
                id: stable_path_id("target", &path),
                label,
                path,
                scope: scope.into(),
                quick_estimate: estimate_quick_time(latest.map_or(0, |entry| entry.total_size)),
                deep_estimate: estimate_deep_time(latest.map_or(0, |entry| entry.total_size)),
                summary: "Native folder picker ile genişletilebilen varsayılan kullanıcı hedefi."
                    .into(),
                target_files: None,
                target_folders: None,
                total_size: latest.map(|entry| entry.total_size),
            },
        );
    }

    targets
}

pub fn pick_directory() -> Option<String> {
    rfd::FileDialog::new()
        .pick_folder()
        .map(|path| normalize_path(&path))
}

pub fn run_scan(app: &AppHandle, request: &ScanRequest) -> Result<ScanResult, String> {
    let requested_path = PathBuf::from(&request.path);
    if !requested_path.exists() {
        return Err("Seçilen tarama hedefi mevcut değil.".into());
    }

    let root = requested_path
        .canonicalize()
        .unwrap_or_else(|_| requested_path.clone());
    let root_path = normalize_path(&root);
    validate_scan_root(&root, &root_path)?;
    let started = Utc::now();
    let started_instant = Instant::now();

    let mut folder_stats: HashMap<String, FolderAggregate> = HashMap::new();
    folder_stats.insert(
        root_path.clone(),
        FolderAggregate {
            depth: 0,
            ..FolderAggregate::default()
        },
    );

    let mut category_totals: HashMap<String, CategoryAggregate> = HashMap::new();
    let mut scanned_files = Vec::new();
    let mut total_size = 0_u64;
    let mut total_files = 0_u64;
    let mut total_folders = 1_u64;
    let mut inaccessible_count = 0_u64;
    let max_depth = match request.scan_mode {
        ScanMode::Quick => 5,
        ScanMode::Full => MAX_FULL_SCAN_DEPTH,
    };
    let skipped_by_runtime_limits = Cell::new(0_u64);
    let walker = WalkDir::new(&root)
        .follow_links(false)
        .max_depth(max_depth)
        .into_iter()
        .filter_entry(|entry| {
            let allowed = path_within_runtime_limits(entry.path());
            if !allowed {
                skipped_by_runtime_limits.set(skipped_by_runtime_limits.get() + 1);
            }
            allowed
        });

    for (index, entry) in walker.enumerate() {
        match entry {
            Ok(entry) => {
                let path = entry.path();
                if path == root {
                    continue;
                }

                if entry.file_type().is_symlink() {
                    continue;
                }

                let metadata = match entry.metadata() {
                    Ok(metadata) => metadata,
                    Err(_) => {
                        inaccessible_count += 1;
                        continue;
                    }
                };

                if metadata.is_dir() {
                    total_folders += 1;
                    let path_string = normalize_path(path);
                    let depth = relative_depth(&root, path);
                    folder_stats
                        .entry(path_string.clone())
                        .or_insert(FolderAggregate {
                            depth,
                            ..FolderAggregate::default()
                        });

                    for ancestor in ancestor_paths(path, &root).into_iter().skip(1) {
                        let key = normalize_path(&ancestor);
                        let depth = relative_depth(&root, &ancestor);
                        folder_stats
                            .entry(key)
                            .and_modify(|aggregate| aggregate.folder_count += 1)
                            .or_insert(FolderAggregate {
                                folder_count: 1,
                                depth,
                                ..FolderAggregate::default()
                            });
                    }

                    continue;
                }

                if !metadata.is_file() {
                    continue;
                }

                total_files += 1;
                total_size += metadata.len();

                let modified_at = metadata
                    .modified()
                    .ok()
                    .map(DateTime::<Utc>::from)
                    .unwrap_or(started);
                let category = categorize(path);
                let risk_level = risk_for_file(path, &category);
                let file = ScannedFile {
                    name: path
                        .file_name()
                        .and_then(|segment| segment.to_str())
                        .map(str::to_string)
                        .unwrap_or_else(|| path.to_string_lossy().to_string()),
                    path: normalize_path(path),
                    extension: path
                        .extension()
                        .and_then(|segment| segment.to_str())
                        .map(|segment| segment.to_lowercase())
                        .unwrap_or_default(),
                    size: metadata.len(),
                    category: category.clone(),
                    modified_at,
                    risk_level,
                };

                if file.size >= LARGE_FILE_FLOOR {
                    scanned_files.push(file.clone());
                }

                category_totals
                    .entry(category.clone())
                    .and_modify(|aggregate| {
                        aggregate.size += file.size;
                        aggregate.file_count += 1;
                    })
                    .or_insert(CategoryAggregate {
                        size: file.size,
                        file_count: 1,
                    });

                for ancestor in ancestor_paths(path, &root) {
                    let key = normalize_path(&ancestor);
                    let depth = relative_depth(&root, &ancestor);
                    folder_stats
                        .entry(key)
                        .and_modify(|aggregate| {
                            aggregate.size += file.size;
                            aggregate.file_count += 1;
                        })
                        .or_insert(FolderAggregate {
                            size: file.size,
                            file_count: 1,
                            depth,
                            ..FolderAggregate::default()
                        });
                }

                if index % 250 == 0 {
                    emit_progress(
                        app,
                        &root_path,
                        request.scan_mode.clone(),
                        total_files,
                        total_folders,
                        total_size,
                        progress_estimate(total_files, &request.scan_mode),
                        file.path.clone(),
                        inaccessible_count,
                        started_instant.elapsed().as_millis() as u64,
                    )?;
                }
            }
            Err(_) => inaccessible_count += 1,
        }
    }

    inaccessible_count += skipped_by_runtime_limits.get();

    scanned_files.sort_by(|left, right| right.size.cmp(&left.size));
    scanned_files.truncate(120);

    let file_type_slices = build_file_type_slices(&category_totals, total_size);
    let folder_nodes = build_folder_nodes(&folder_stats, total_size);
    let hotspot_folders = build_hotspots(&folder_stats, total_size, &root_path);
    let suggestions = build_suggestions(&root, &scanned_files, &folder_stats);
    let total_cleanable = suggestions.iter().map(|entry| entry.estimated_size).sum();
    let finished = Utc::now();
    let history_entry = HistoryEntry {
        id: Uuid::new_v4().to_string(),
        scanned_at: finished.to_rfc3339(),
        target: root_path.clone(),
        total_size,
        cleanable_size: total_cleanable,
        delta_from_previous: 0,
        note: suggestions
            .first()
            .map(|entry| entry.title.clone())
            .unwrap_or_else(|| "Tarama tamamlandı.".into()),
    };

    let result = ScanResult {
        session_id: Uuid::new_v4().to_string(),
        target: build_target_from_scan(&root_path, total_size, total_files, total_folders),
        started_at: started.to_rfc3339(),
        finished_at: finished.to_rfc3339(),
        duration_ms: started_instant.elapsed().as_millis() as u64,
        total_size,
        total_files,
        total_folders,
        inaccessible_count,
        total_cleanable,
        summary_metrics: vec![
            SummaryMetric {
                label: "Taranan boyut".into(),
                value: total_size,
                note: format!(
                    "İlk anlamlı sonuç {} sn içinde geldi",
                    started_instant.elapsed().as_secs().max(1)
                ),
            },
            SummaryMetric {
                label: "Toplam dosya".into(),
                value: total_files,
                note: format!("{inaccessible_count} erişilemeyen klasör atlandı"),
            },
            SummaryMetric {
                label: "Tahmini boşaltılabilir alan".into(),
                value: total_cleanable,
                note: "Öneri kartları üzerinden doğrulanabilir".into(),
            },
        ],
        file_type_slices,
        hotspot_folders,
        folder_nodes,
        large_files: scanned_files
            .into_iter()
            .map(|file| LargeFileEntry {
                id: Uuid::new_v4().to_string(),
                name: file.name,
                path: file.path,
                size: file.size,
                category: file.category,
                modified_at: file.modified_at.to_rfc3339(),
                risk_level: file.risk_level,
            })
            .collect(),
        suggestions,
        history_entry,
    };

    emit_progress(
        app,
        &root_path,
        request.scan_mode.clone(),
        total_files,
        total_folders,
        total_size,
        1.0,
        root_path.clone(),
        inaccessible_count,
        result.duration_ms,
    )?;

    Ok(result)
}

fn emit_progress(
    app: &AppHandle,
    path: &str,
    scan_mode: ScanMode,
    scanned_files: u64,
    scanned_folders: u64,
    bytes_discovered: u64,
    progress: f64,
    current_path: String,
    inaccessible_count: u64,
    elapsed_ms: u64,
) -> Result<(), String> {
    app.emit(
        "scan-progress",
        ScanProgressPayload {
            path: path.into(),
            scan_mode,
            scanned_files,
            scanned_folders,
            bytes_discovered,
            progress,
            current_path,
            inaccessible_count,
            elapsed_ms,
        },
    )
    .map_err(|error| error.to_string())
}

fn progress_estimate(processed_files: u64, scan_mode: &ScanMode) -> f64 {
    let ceiling = match scan_mode {
        ScanMode::Quick => 25_000_f64,
        ScanMode::Full => 140_000_f64,
    };

    ((processed_files as f64 / ceiling).clamp(0.02, 0.92) * 100.0).round() / 100.0
}

fn build_target_from_scan(
    path: &str,
    total_size: u64,
    total_files: u64,
    total_folders: u64,
) -> ScanTarget {
    let target_path = PathBuf::from(path);
    let label = target_path
        .file_name()
        .and_then(|segment| segment.to_str())
        .map(str::to_string)
        .unwrap_or_else(|| {
            if is_drive_root(path) {
                format!("{} sürücüsü", path.trim_matches('\\').trim_matches(':'))
            } else {
                path.into()
            }
        });

    ScanTarget {
        id: stable_path_id("target", path),
        label,
        path: path.into(),
        scope: if is_drive_root(path) {
            "Sürücü".into()
        } else {
            "Klasör".into()
        },
        quick_estimate: estimate_quick_time(total_size),
        deep_estimate: estimate_deep_time(total_size),
        summary: "Gerçek tarama sonucu; sonuç ekranı bu snapshot üzerinden besleniyor.".into(),
        target_files: Some(total_files),
        target_folders: Some(total_folders),
        total_size: Some(total_size),
    }
}

fn build_file_type_slices(
    category_totals: &HashMap<String, CategoryAggregate>,
    total_size: u64,
) -> Vec<FileTypeSlice> {
    let mut slices: Vec<FileTypeSlice> = category_totals
        .iter()
        .map(|(category, aggregate)| FileTypeSlice {
            label: category.clone(),
            size: aggregate.size,
            share: if total_size == 0 {
                0.0
            } else {
                aggregate.size as f64 / total_size as f64
            },
            tone: tone_for_category(category).into(),
        })
        .collect();

    slices.sort_by(|left, right| right.size.cmp(&left.size));
    slices
}

fn build_folder_nodes(
    folder_stats: &HashMap<String, FolderAggregate>,
    total_size: u64,
) -> Vec<FolderNode> {
    let mut nodes: Vec<FolderNode> = folder_stats
        .iter()
        .filter_map(|(path, aggregate)| {
            if aggregate.depth > 4 && aggregate.size < total_size / 100 {
                return None;
            }

            let path_buf = PathBuf::from(path);
            let name = path_buf
                .file_name()
                .and_then(|segment| segment.to_str())
                .map(str::to_string)
                .unwrap_or_else(|| path.clone());

            Some(FolderNode {
                id: stable_path_id("folder", path),
                name,
                path: path.clone(),
                size: aggregate.size,
                share: if total_size == 0 {
                    0.0
                } else {
                    aggregate.size as f64 / total_size as f64
                },
                file_count: aggregate.file_count,
                depth: aggregate.depth,
            })
        })
        .collect();

    nodes.sort_by(|left, right| {
        left.depth
            .cmp(&right.depth)
            .then_with(|| left.path.cmp(&right.path))
    });
    nodes
}

fn build_hotspots(
    folder_stats: &HashMap<String, FolderAggregate>,
    total_size: u64,
    root_path: &str,
) -> Vec<HotspotFolder> {
    let mut folders: Vec<HotspotFolder> = folder_stats
        .iter()
        .filter(|(path, _)| path.as_str() != root_path)
        .map(|(path, aggregate)| HotspotFolder {
            id: stable_path_id("hotspot", path),
            name: PathBuf::from(path)
                .file_name()
                .and_then(|segment| segment.to_str())
                .map(str::to_string)
                .unwrap_or_else(|| path.clone()),
            path: path.clone(),
            size: aggregate.size,
            share: if total_size == 0 {
                0.0
            } else {
                aggregate.size as f64 / total_size as f64
            },
            note: format!("{} dosya barındırıyor", aggregate.file_count),
        })
        .collect();

    folders.sort_by(|left, right| right.size.cmp(&left.size));
    folders.truncate(6);
    folders
}

fn build_suggestions(
    root: &Path,
    scanned_files: &[ScannedFile],
    folder_stats: &HashMap<String, FolderAggregate>,
) -> Vec<SuggestionEntry> {
    let mut suggestions = Vec::new();
    let now = Utc::now();
    let downloads_path = dirs::download_dir().map(|path| normalize_path(&path));
    let temp_path = dirs::data_local_dir().map(|path| normalize_path(&path.join("Temp")));
    let videos_path = dirs::video_dir().map(|path| normalize_path(&path));

    if let Some(downloads) = downloads_path.clone() {
        let installer_size: u64 = scanned_files
            .iter()
            .filter(|file| {
                file.path.starts_with(&downloads)
                    && matches!(
                        file.extension.as_str(),
                        "exe" | "msi" | "zip" | "rar" | "7z" | "iso"
                    )
                    && now.signed_duration_since(file.modified_at) > Duration::days(30)
            })
            .map(|file| file.size)
            .sum();

        if installer_size > 0 {
            suggestions.push(SuggestionEntry {
                id: Uuid::new_v4().to_string(),
                title: "Downloads içinde eski kurulum dosyaları var".into(),
                description:
                    "30 günden eski installer ve arşiv dosyaları tek noktada birikmiş durumda."
                        .into(),
                reason: format!(
                    "Bu klasörde tekrar indirilebilen kurulum dosyaları {} tutuyor.",
                    human_size(installer_size)
                ),
                category: "Downloads".into(),
                estimated_size: installer_size,
                risk_level: RiskLevel::Safe,
                action_label: "Klasörü aç".into(),
                target_path: downloads,
            });
        }
    }

    if let Some(temp) = temp_path.clone() {
        let temp_size = folder_stats
            .get(&temp)
            .map(|aggregate| aggregate.size)
            .unwrap_or_else(|| directory_size(Path::new(&temp), Some(4)));

        if temp_size > 256 * 1024 * 1024 {
            suggestions.push(SuggestionEntry {
        id: Uuid::new_v4().to_string(),
        title: "Temp klasörü şişmiş durumda".into(),
        description: "Geçici dosya ve yarım kalmış kurulum artıkları düşük riskli alan adayı oluşturuyor."
          .into(),
        reason: format!(
          "Temp alanında gözden geçirilebilecek yaklaşık {} içerik var.",
          human_size(temp_size)
        ),
        category: "Temp / Cache".into(),
        estimated_size: temp_size,
        risk_level: RiskLevel::Safe,
        action_label: "İncele".into(),
        target_path: temp,
      });
        }
    }

    if let Some(videos) = videos_path.clone() {
        let stale_video_size: u64 = scanned_files
            .iter()
            .filter(|file| {
                file.path.starts_with(&videos)
                    && file.category == "Video"
                    && file.size >= 1024 * 1024 * 1024
                    && now.signed_duration_since(file.modified_at) > Duration::days(120)
            })
            .map(|file| file.size)
            .sum();

        if stale_video_size > 0 {
            suggestions.push(SuggestionEntry {
        id: Uuid::new_v4().to_string(),
        title: "Eski ama büyük videolar inceleme bekliyor".into(),
        description: "Uzun süredir değişmeyen büyük medya dosyaları arşiv alanını dolduruyor."
          .into(),
        reason: format!(
          "Toplam {} alan kaplayan yaşlı video dosyaları bulundu.",
          human_size(stale_video_size)
        ),
        category: "Video".into(),
        estimated_size: stale_video_size,
        risk_level: RiskLevel::Review,
        action_label: "Büyük videoları listele".into(),
        target_path: videos,
      });
        }
    }

    if let Some(recycle_root) = root.ancestors().last() {
        let recycle_path = recycle_root.join("$Recycle.Bin");
        let recycle_size = directory_size(&recycle_path, Some(4));

        if recycle_size > 0 {
            suggestions.push(SuggestionEntry {
                id: Uuid::new_v4().to_string(),
                title: "Geri dönüşüm kutusunda kullanılabilir alan var".into(),
                description: "Silinmiş ama henüz boşaltılmamış içerikler tutuluyor.".into(),
                reason: format!(
                    "Geri dönüşüm kutusunda yaklaşık {} veri var.",
                    human_size(recycle_size)
                ),
                category: "Recycle Bin".into(),
                estimated_size: recycle_size,
                risk_level: RiskLevel::Safe,
                action_label: "Kutuyu aç".into(),
                target_path: "shell:RecycleBinFolder".into(),
            });
        }
    }

    let windows_path = root.ancestors().last().map(|drive| drive.join("Windows"));
    if let Some(windows_path) = windows_path {
        let windows_key = normalize_path(&windows_path);
        if let Some(windows) = folder_stats.get(&windows_key) {
            suggestions.push(SuggestionEntry {
                id: Uuid::new_v4().to_string(),
                title: "Windows klasörü büyük ama otomatik aksiyon önermiyoruz".into(),
                description:
                    "Sistem klasörleri görünür tutuluyor ancak müdahale kullanıcıya bırakılıyor."
                        .into(),
                reason: format!(
                    "Windows altında {} kullanım var; doğrudan silme önerisi oluşturulmadı.",
                    human_size(windows.size)
                ),
                category: "Sistem".into(),
                estimated_size: 0,
                risk_level: RiskLevel::System,
                action_label: "Ayrıntıları gör".into(),
                target_path: windows_key,
            });
        }
    }

    suggestions.sort_by(|left, right| right.estimated_size.cmp(&left.estimated_size));
    suggestions
}

fn ancestor_paths(path: &Path, root: &Path) -> Vec<PathBuf> {
    let mut ancestors = Vec::new();
    let mut current = Some(path.to_path_buf());

    while let Some(candidate) = current {
        if !candidate.starts_with(root) {
            break;
        }

        ancestors.push(candidate.clone());

        if candidate == root {
            break;
        }

        current = candidate.parent().map(Path::to_path_buf);
    }

    ancestors
}

fn relative_depth(root: &Path, path: &Path) -> usize {
    path.strip_prefix(root)
        .ok()
        .map(|relative| relative.components().count())
        .unwrap_or(0)
}

fn categorize(path: &Path) -> String {
    let extension = path
        .extension()
        .and_then(|segment| segment.to_str())
        .map(|segment| segment.to_lowercase())
        .unwrap_or_default();

    match extension.as_str() {
        "mp4" | "mov" | "mkv" | "avi" | "wmv" | "webm" | "m4v" => "Video".into(),
        "png" | "jpg" | "jpeg" | "gif" | "webp" | "bmp" | "svg" | "heic" => "Görsel".into(),
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" => "Arşiv".into(),
        "exe" | "msi" | "iso" | "dmg" => "Kurulum".into(),
        "mp3" | "wav" | "ogg" | "flac" | "m4a" => "Audio".into(),
        "pdf" | "doc" | "docx" | "txt" | "md" | "xls" | "xlsx" | "ppt" | "pptx" => "Belge".into(),
        "js" | "ts" | "tsx" | "jsx" | "rs" | "py" | "go" | "java" | "kt" | "css" | "scss"
        | "html" | "json" | "toml" | "lock" => "Kod / Proje".into(),
        "tmp" | "temp" | "cache" | "log" => "Temp / Cache".into(),
        "pak" | "ucas" | "utoc" | "unitypackage" => "Oyun Varlığı".into(),
        _ => "Diğer".into(),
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

fn risk_for_file(path: &Path, category: &str) -> RiskLevel {
    let path_string = normalize_path(path).to_lowercase();

    if path_string.contains("\\windows\\")
        || path_string.contains("\\program files\\")
        || path_string.contains("\\program files (x86)\\")
    {
        return RiskLevel::System;
    }

    match category {
        "Kurulum" | "Arşiv" | "Temp / Cache" => RiskLevel::Safe,
        "Video" | "Oyun Varlığı" => RiskLevel::Review,
        _ => RiskLevel::Review,
    }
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

fn push_target(targets: &mut Vec<ScanTarget>, seen: &mut HashSet<String>, target: ScanTarget) {
    if seen.insert(target.path.to_lowercase()) {
        targets.push(target);
    }
}

fn human_size(bytes: u64) -> String {
    const UNITS: [&str; 5] = ["B", "KB", "MB", "GB", "TB"];
    if bytes == 0 {
        return "0 B".into();
    }

    let exponent = ((bytes as f64).log(1024.0).floor() as usize).min(UNITS.len() - 1);
    let value = bytes as f64 / 1024_f64.powi(exponent as i32);
    if exponent == 0 {
        format!("{} {}", value.round() as u64, UNITS[exponent])
    } else {
        format!("{value:.1} {}", UNITS[exponent])
    }
}

fn normalize_path(path: &Path) -> String {
    path.to_string_lossy().replace('/', "\\")
}

fn stable_path_id(prefix: &str, value: &str) -> String {
    format!("{prefix}-{}", value.to_lowercase())
}

fn validate_scan_root(root: &Path, display_path: &str) -> Result<(), String> {
    if !path_within_runtime_limits(root) {
        return Err(format!(
            "Seçilen tarama yolu desteklenen güvenli sınırı aşıyor: {display_path}. Daha sığ bir klasör seçip tekrar deneyin."
        ));
    }

    Ok(())
}

fn path_within_runtime_limits(path: &Path) -> bool {
    #[cfg(target_os = "windows")]
    {
        let normalized = normalize_path(path);
        if normalized.len() >= MAX_WINDOWS_SCAN_PATH_CHARS {
            return false;
        }
    }

    true
}

fn is_drive_root(path: &str) -> bool {
    let trimmed = path.trim_end_matches('\\');
    trimmed.len() == 2 && trimmed.ends_with(':')
}

fn directory_size(path: &Path, max_depth: Option<usize>) -> u64 {
    if !path.exists() {
        return 0;
    }

    let walker = max_depth
        .map(|depth| WalkDir::new(path).max_depth(depth).follow_links(false))
        .unwrap_or_else(|| WalkDir::new(path).follow_links(false));

    walker
        .into_iter()
        .filter_map(Result::ok)
        .filter_map(|entry| entry.metadata().ok())
        .filter(|metadata| metadata.is_file())
        .map(|metadata| metadata.len())
        .sum()
}

#[allow(dead_code)]
fn modified_or_now(system_time: Option<SystemTime>) -> DateTime<Utc> {
    system_time
        .map(DateTime::<Utc>::from)
        .unwrap_or_else(Utc::now)
}
