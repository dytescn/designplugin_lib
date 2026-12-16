//! 本地已安装软件 / 库的登记同步。
//!
//! 扫描应用目录下的已安装包清单（相对当前工作目录）：
//! - `./libary/<name>/dytes.json`：`type == "sys"` 的系统库；
//! - `./plugins/<name>/dytes.json`：已安装的插件包（含未登记到 plugins.db 的包）；
//! - `./apps/<name>/dytes.json`：已安装的软件包。
//!
//! 仅补齐 `plugins` 表中不存在的记录（`installed = 1`），已存在的记录只同步
//! `installed` / `install_path` / `version`，不覆盖用户修改过的名称与介绍。

use crate::utils::cjson::flag_value;
use crate::utils::db::{self, quote, PLUGIN_DB};
use crate::utils::error::{AppError, AppResult};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs() as i64)
        .unwrap_or(0)
}

fn platform_code() -> &'static str {
    if cfg!(windows) {
        "win"
    } else if cfg!(target_os = "macos") {
        "mac"
    } else {
        "linux"
    }
}

/// `dytes.json` 缺 uuid 时基于包名生成稳定的 UUID（v4 形态）。
pub(crate) fn stable_uuid(seed: &str) -> String {
    let digest = Sha256::digest(format!("funxdata:local:{seed}").as_bytes());
    let mut bytes = [0u8; 16];
    bytes.copy_from_slice(&digest[..16]);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    )
}

fn manifest_text(manifest: &Value, key: &str) -> Option<String> {
    manifest
        .get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

fn manifest_list(manifest: &Value, key: &str) -> Vec<String> {
    manifest
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

fn plugins_type_for(root: &str, manifest: &Value) -> String {
    if let Some(value) = manifest_text(manifest, "plugins_type") {
        return value;
    }
    let pkg_type = manifest_text(manifest, "type").unwrap_or_default();
    match pkg_type.as_str() {
        "sys" => "sys".to_string(),
        "design_soft" => "design_soft".to_string(),
        "design_plugins" | "plugins" | "plugin" => "design_plugins".to_string(),
        _ => match root {
            "libary" => "sys".to_string(),
            "apps" => "design_soft".to_string(),
            _ => "design_plugins".to_string(),
        },
    }
}

fn read_manifest(dir: &Path) -> Option<Value> {
    let text = fs::read_to_string(dir.join("dytes.json")).ok()?;
    let value: Value = serde_json::from_str(&text).ok()?;
    value.is_object().then_some(value)
}

struct SyncItem {
    root: String,
    dir: PathBuf,
}

fn collect_items(cwd: &Path) -> Vec<SyncItem> {
    let mut items = Vec::new();
    for root in ["libary", "plugins", "apps"] {
        let base = cwd.join(root);
        let Ok(entries) = fs::read_dir(&base) else {
            continue;
        };
        let mut dirs: Vec<PathBuf> = entries
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.is_dir())
            .collect();
        dirs.sort();
        for dir in dirs {
            let Some(manifest) = read_manifest(&dir) else {
                continue;
            };
            if root == "libary" && manifest_text(&manifest, "type").as_deref() != Some("sys") {
                continue;
            }
            if manifest_text(&manifest, "name").is_none() {
                continue;
            }
            items.push(SyncItem {
                root: root.to_string(),
                dir,
            });
        }
    }
    items
}

fn find_existing(uuid: &str, name: &str) -> AppResult<Option<Value>> {
    Ok(db::query(
        PLUGIN_DB,
        &format!(
            "SELECT uuid, name, plugins_type, version, install_path, installed \
             FROM plugins WHERE deleted_at IS NULL \
             AND (uuid = {} OR name = {}) LIMIT 1",
            quote(uuid),
            quote(name)
        ),
    )?
    .into_iter()
    .next())
}

pub fn sync_installed() -> AppResult<Value> {
    let cwd = std::env::current_dir().map_err(|error| AppError::file(format!("读取当前目录失败: {error}")))?;
    let items = collect_items(&cwd);
    let mut added = 0usize;
    let mut updated = 0usize;
    let skipped = 0usize;
    let mut records = Vec::new();
    let timestamp = now();

    for item in items {
        let Some(manifest) = read_manifest(&item.dir) else {
            continue;
        };
        let Some(name) = manifest_text(&manifest, "name") else {
            continue;
        };
        let seed = format!("{}/{}", item.root, name);
        let uuid = manifest_text(&manifest, "uuid").unwrap_or_else(|| stable_uuid(&seed));
        let version = manifest_text(&manifest, "version").unwrap_or_default();
        let description = manifest.get("description").and_then(Value::as_str).unwrap_or("");
        let plugins_type = plugins_type_for(&item.root, &manifest);
        let target = manifest_text(&manifest, "target").unwrap_or_else(|| {
            manifest_list(&manifest, "targets")
                .into_iter()
                .next()
                .unwrap_or_else(|| "common".to_string())
        });
        let use_ai = flag_value(manifest.get("use_ai")).unwrap_or(0);
        let install_path = item.dir.to_string_lossy().to_string();

        if let Some(existing) = find_existing(&uuid, &name)? {
            let existing_uuid = existing
                .get("uuid")
                .and_then(Value::as_str)
                .unwrap_or(&uuid)
                .to_string();
            let current_type = existing
                .get("plugins_type")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let mut sets = vec![
                "installed = 1".to_string(),
                format!("install_path = {}", quote(&install_path)),
                format!("updated_at = {timestamp}"),
            ];
            if !version.is_empty() {
                sets.push(format!("version = {}", quote(&version)));
            }
            if current_type.trim().is_empty() {
                sets.push(format!("plugins_type = {}", quote(&plugins_type)));
            }
            db::update(
                PLUGIN_DB,
                &format!(
                    "UPDATE plugins SET {} WHERE uuid = {}",
                    sets.join(", "),
                    quote(&existing_uuid)
                ),
            )?;
            updated += 1;
            records.push(json!({
                "uuid": existing_uuid,
                "name": existing.get("name").and_then(Value::as_str).unwrap_or(&name),
                "status": "updated",
            }));
            continue;
        }

        db::execute(
            PLUGIN_DB,
            &format!(
                "INSERT INTO plugins \
                 (uuid, plugins_type, version, name, \"desc\", target, platform, install_path, \
                  installed, enabled, mask, use_ai, status, created_at, updated_at) \
                 VALUES ({}, {}, {}, {}, {}, {}, {}, {}, 1, 1, 0, {use_ai}, 'draft', \
                         {timestamp}, {timestamp})",
                quote(&uuid),
                quote(&plugins_type),
                quote(&version),
                quote(&name),
                quote(description),
                quote(&target),
                quote(platform_code()),
                quote(&install_path),
            ),
        )?;
        added += 1;
        records.push(json!({
            "uuid": uuid,
            "name": name,
            "plugins_type": plugins_type,
            "status": "added",
        }));
    }

    Ok(json!({
        "added": added,
        "updated": updated,
        "skipped": skipped,
        "items": records,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_uuid_is_deterministic_and_uuid_shaped() {
        let first = stable_uuid("libary/designsoft");
        let second = stable_uuid("libary/designsoft");
        assert_eq!(first, second);
        assert_ne!(first, stable_uuid("plugins/designsoft_lib"));
        let parts: Vec<&str> = first.split('-').collect();
        assert_eq!(parts.iter().map(|p| p.len()).collect::<Vec<_>>(), vec![8, 4, 4, 4, 12]);
        assert!(parts[2].starts_with('4'));
    }

    #[test]
    fn plugins_type_maps_manifest_and_root() {
        assert_eq!(plugins_type_for("libary", &json!({"type": "sys"})), "sys");
        assert_eq!(
            plugins_type_for("plugins", &json!({"type": "design_plugins"})),
            "design_plugins"
        );
        assert_eq!(
            plugins_type_for("apps", &json!({"type": "design_soft"})),
            "design_soft"
        );
        assert_eq!(
            plugins_type_for("plugins", &json!({"plugins_type": "chat_plugins"})),
            "chat_plugins"
        );
    }
}
