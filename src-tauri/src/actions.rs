use std::path::{Path, PathBuf};

use crate::models::{ActionGuardLevel, ActionResult};

const BLOCKED_PATTERNS: &[&str] = &[
    "\\windows\\",
    "\\program files\\",
    "\\program files (x86)\\",
    "\\system32\\",
    "\\syswow64\\",
    "\\winsxs\\",
    "\\$recycle.bin\\",
    "\\recovery\\",
    "\\boot\\",
];

const BLOCKED_EXACT: &[&str] = &[
    "c:\\",
    "c:\\windows",
    "c:\\program files",
    "c:\\program files (x86)",
    "d:\\",
    "e:\\",
];

struct GuardResult {
    level: ActionGuardLevel,
    reason: Option<String>,
}

fn evaluate_guard(path: &str) -> GuardResult {
    let normalised = path.replace('/', "\\").to_lowercase();
    let trimmed = normalised.trim_end_matches('\\');

    if trimmed.len() <= 3 && trimmed.contains(':') {
        return GuardResult {
            level: ActionGuardLevel::Blocked,
            reason: Some("Sürücü kökü silinemez.".into()),
        };
    }

    for exact in BLOCKED_EXACT {
        if trimmed == *exact {
            return GuardResult {
                level: ActionGuardLevel::Blocked,
                reason: Some(format!(
                    "'{path}' sistem korumalı bir konumdur ve silinmemelidir."
                )),
            };
        }
    }

    for pattern in BLOCKED_PATTERNS {
        if normalised.contains(pattern) {
            return GuardResult {
                level: ActionGuardLevel::Blocked,
                reason: Some(format!(
                    "'{path}' bir sistem klasörü içindedir ve güvenlik nedeniyle engellenmiştir."
                )),
            };
        }
    }

    let path_buf = PathBuf::from(path);
    let user_profile = dirs::home_dir().map(|dir| dir.to_string_lossy().replace('/', "\\").to_lowercase());

    if let Some(home) = &user_profile {
        let home_lower = home.to_lowercase();
        if trimmed == home_lower {
            return GuardResult {
                level: ActionGuardLevel::Blocked,
                reason: Some("Kullanıcı ana dizini silinemez.".into()),
            };
        }

        let appdata_local = format!("{}\\appdata\\local", home_lower);
        let appdata_roaming = format!("{}\\appdata\\roaming", home_lower);
        if trimmed == appdata_local || trimmed == appdata_roaming {
            return GuardResult {
                level: ActionGuardLevel::Blocked,
                reason: Some("AppData kök dizini silinemez.".into()),
            };
        }
    }

    if path_buf.is_dir() {
        let dir_name = path_buf
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_lowercase();

        let cautious_dirs = [
            "appdata", "programdata", "drivers", "config",
        ];
        if cautious_dirs.contains(&dir_name.as_str()) {
            return GuardResult {
                level: ActionGuardLevel::Warning,
                reason: Some(format!(
                    "'{dir_name}' hassas bir klasör adıdır. İçeriğini gözden geçirmeniz önerilir."
                )),
            };
        }
    }

    GuardResult {
        level: ActionGuardLevel::Allowed,
        reason: None,
    }
}

fn estimate_size(path: &Path) -> Option<u64> {
    if path.is_file() {
        return path.metadata().ok().map(|m| m.len());
    }

    if path.is_dir() {
        let total: u64 = walkdir::WalkDir::new(path)
            .max_depth(6)
            .follow_links(false)
            .into_iter()
            .filter_map(Result::ok)
            .filter_map(|e| e.metadata().ok())
            .filter(|m| m.is_file())
            .map(|m| m.len())
            .sum();
        return Some(total);
    }

    None
}

pub fn reveal_in_file_manager(target_path: &str) -> ActionResult {
    let path = PathBuf::from(target_path);

    if !path.exists() {
        return ActionResult {
            success: false,
            action: "reveal".into(),
            path: target_path.into(),
            message: format!("Dosya veya klasör bulunamadı: {target_path}"),
            guard_level: ActionGuardLevel::Allowed,
            blocked_reason: None,
            space_freed_estimate: None,
        };
    }

    let target = if path.is_dir() {
        path.clone()
    } else {
        path.parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| path.clone())
    };

    #[cfg(target_os = "windows")]
    {
        use std::process::Command;

        let result = if path.is_file() {
            Command::new("explorer.exe")
                .arg("/select,")
                .arg(&path)
                .spawn()
        } else {
            Command::new("explorer.exe").arg(&target).spawn()
        };

        match result {
            Ok(_) => ActionResult {
                success: true,
                action: "reveal".into(),
                path: target_path.into(),
                message: "Dosya Gezgini'nde gösteriliyor.".into(),
                guard_level: ActionGuardLevel::Allowed,
                blocked_reason: None,
                space_freed_estimate: None,
            },
            Err(error) => ActionResult {
                success: false,
                action: "reveal".into(),
                path: target_path.into(),
                message: format!("Dosya Gezgini açılamadı: {error}"),
                guard_level: ActionGuardLevel::Allowed,
                blocked_reason: None,
                space_freed_estimate: None,
            },
        }
    }

    #[cfg(not(target_os = "windows"))]
    {
        match opener::open(&target) {
            Ok(()) => ActionResult {
                success: true,
                action: "reveal".into(),
                path: target_path.into(),
                message: "Dosya yöneticisinde gösteriliyor.".into(),
                guard_level: ActionGuardLevel::Allowed,
                blocked_reason: None,
                space_freed_estimate: None,
            },
            Err(error) => ActionResult {
                success: false,
                action: "reveal".into(),
                path: target_path.into(),
                message: format!("Dosya yöneticisi açılamadı: {error}"),
                guard_level: ActionGuardLevel::Allowed,
                blocked_reason: None,
                space_freed_estimate: None,
            },
        }
    }
}

pub fn move_to_trash(target_path: &str) -> ActionResult {
    let path = PathBuf::from(target_path);

    if !path.exists() {
        return ActionResult {
            success: false,
            action: "trash".into(),
            path: target_path.into(),
            message: format!("Dosya veya klasör bulunamadı: {target_path}"),
            guard_level: ActionGuardLevel::Allowed,
            blocked_reason: None,
            space_freed_estimate: None,
        };
    }

    let guard = evaluate_guard(target_path);
    match guard.level {
        ActionGuardLevel::Blocked => {
            return ActionResult {
                success: false,
                action: "trash".into(),
                path: target_path.into(),
                message: guard
                    .reason
                    .clone()
                    .unwrap_or_else(|| "Bu yol sistem tarafından korunmaktadır.".into()),
                guard_level: ActionGuardLevel::Blocked,
                blocked_reason: guard.reason,
                space_freed_estimate: None,
            };
        }
        ActionGuardLevel::Warning => {
            // Warning still allows the action but frontend will show a stronger confirmation
        }
        ActionGuardLevel::Allowed => {}
    }

    let size_estimate = estimate_size(&path);

    match trash::delete(&path) {
        Ok(()) => ActionResult {
            success: true,
            action: "trash".into(),
            path: target_path.into(),
            message: "Geri dönüşüm kutusuna taşındı.".into(),
            guard_level: guard.level,
            blocked_reason: None,
            space_freed_estimate: size_estimate,
        },
        Err(error) => {
            let message = format!("{error}");
            let user_message = if message.contains("denied") || message.contains("permission") {
                format!("Yetersiz izin: '{target_path}' geri dönüşüm kutusuna taşınamadı.")
            } else {
                format!("Geri dönüşüm kutusuna taşıma başarısız: {error}")
            };

            ActionResult {
                success: false,
                action: "trash".into(),
                path: target_path.into(),
                message: user_message,
                guard_level: guard.level,
                blocked_reason: guard.reason,
                space_freed_estimate: None,
            }
        }
    }
}

pub fn check_guard(target_path: &str) -> ActionResult {
    let path = PathBuf::from(target_path);
    let exists = path.exists();
    let guard = evaluate_guard(target_path);
    let size_estimate = if exists { estimate_size(&path) } else { None };

    ActionResult {
        success: exists,
        action: "guard".into(),
        path: target_path.into(),
        message: match guard.level {
            ActionGuardLevel::Allowed => {
                if exists {
                    "Bu öğe güvenle geri dönüşüm kutusuna taşınabilir.".into()
                } else {
                    format!("Dosya veya klasör bulunamadı: {target_path}")
                }
            }
            ActionGuardLevel::Warning => guard
                .reason
                .clone()
                .unwrap_or_else(|| "Bu öğe için dikkatli olunması önerilir.".into()),
            ActionGuardLevel::Blocked => guard
                .reason
                .clone()
                .unwrap_or_else(|| "Bu yol sistem tarafından korunmaktadır.".into()),
        },
        guard_level: guard.level,
        blocked_reason: guard.reason,
        space_freed_estimate: size_estimate,
    }
}
