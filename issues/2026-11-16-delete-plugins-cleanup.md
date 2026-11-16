# [P2] `delete_plugins` 不清理 designdb 提示词、技能与 kv 记录

- 发现日期：2026-11-16
- 代码版本：`plugin_lib` 1.0.21
- 位置：`src/utils/plugin.rs` `delete_plugin`
- 状态：待讨论，未修改代码
- 来源：从已修复的 `2026-11-11-kv-sync` 拆分

## 现象

`delete_plugin` 只删除 `plugins` 行与 `plugin_functions`，不清理：

- designdb `prompts` 中该 `plugin_uuid` 的文档；
- designdb `skills` 中属于该插件的技能；
- designdb `taskflow` 中的该插件元素；
- kv 中 `{plugin_uuid}:prompt:` 前缀的记录。

重新安装时依赖“旧类型为空扫描已知集合”清理 kv，但 designdb 提示词文档与技能仍保留；
新包不再提供 `prompts.json` 时，旧提示词会继续存在。

## 影响

- 删除插件后，提示词仍可能被检索（kv）或读取（designdb）；
- 同名 / 同 ID 重装会复用旧文档；
- “删除”语义与文档描述不一致。

## 建议

- 明确 `delete_plugins` 的清理范围：`plugins`、`plugin_functions`、designdb
  `prompts` / `skills` / `taskflow`、kv 提示词；
- 若需要保留数据用于审计，在文档中写明，并提供显式的“彻底删除”参数；
- kv 记录按 `{plugin_uuid}:prompt:` 前缀清理，复用现有 kv 同步逻辑。

## 待确认

- 删除插件时是否应删除其技能？技能 `_id` 全局唯一，删除后可被其他插件复用；
- 是否需要软删除 / 回收站，而不是立即物理删除。
