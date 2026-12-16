//! 本地已安装软件 / 库的登记同步接口。

use crate::utils::cjson::with_input;
use crate::utils::sync;
use serde_json::Value;
use std::ffi::{c_char, c_int};

/// 扫描 `./libary/<name>/dytes.json`（type=sys）、`./plugins/<name>/dytes.json`
/// 与 `./apps/<name>/dytes.json`，把本地已安装但未登记的包写入 `plugins` 表。
///
/// input: `{}`
/// output: `{added, updated, skipped, items: [{uuid, name, status, plugins_type?}]}`
#[unsafe(no_mangle)]
pub extern "C" fn sync_installed_plugins(json_in: *const c_char, json_out: *mut c_char) -> c_int {
    with_input::<Value, _>(json_in, json_out, |_| sync::sync_installed())
}
