# 数据库表结构

本文是 `plugin_lib` 落库结构的字段级参考：说明每张表 / 每个对象集有哪些字段、
主键与默认值是什么。字段定义以 [`skills/db.md`](../skills/db.md) 为准，表结构以
`setup.json` 为准；本文与该文件冲突时，按 `skills/db.md` 修正本节。

**适用范围**

- 需要确认字段名、类型、默认值或主键时查本文。
- FFI 方法、请求 / 响应字段与错误码统一见 [ffi.md](./ffi.md)，本文不重复接口清单。
- 写入顺序、幂等、`prune` 清理与 kv 同步等行为规则见 [data-model.md](./data-model.md)，本文不重复。
- 本文不展开插件包目录与发布要求，见 [plugin-package.md](./plugin-package.md) 与
  [plugin-spec/](./plugin-spec/README.md)。

## 1. 存储划分

| 对象 | 存储 | 表 / 集合 | 主键 | 文档粒度 |
| --- | --- | --- | --- | --- |
| 插件 | SQLite `plugins.db` | 表 `plugins` | `uuid` | 每个插件一行 |
| 能力（func） | SQLite `plugins.db` | 表 `plugin_functions` | `uuid` | 每个能力一行 |
| 技能 | designdb | `path = skills`、`collection = skills` | `_id` | 每个技能一条 |
| 提示词 | designdb | `path = prompts`、`collection = prompts` | `_id` = `plugin_uuid` | 每个插件一条 |
| 任务流 | designdb | `path = taskflow`、`collection = taskflow` | `_id` = `taskflow` | 整个集合一条 |

> SQLite 表由 `setup.json` 创建；`skills`、`prompts`、`taskflow` 存于 designdb 对象集，
> 不建 SQLite 表。FFI 中的 **func** 对应 SQLite 表 `plugin_functions`，由扫描器写入，
> 接口负责查询与增删改。

## 2. `plugins` — 插件主表

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `uuid` | TEXT PRIMARY KEY NOT NULL | 插件 UUID |
| `ouid` | TEXT | 外部 / 组织 UUID |
| `plugins_type` | TEXT | 类型 UUID |
| `version` | TEXT | 插件版本，对应 `dytes.json.version` |
| `name` | TEXT | 插件名 |
| `desc` | TEXT | 描述；SQL 中字段名需写成 `"desc"` |
| `create_by` | TEXT | 创建者 |
| `cover` | TEXT | 封面路径 / URL |
| `status` | TEXT DEFAULT 'draft' | 发布状态 |
| `public` | INTEGER DEFAULT 0 | 是否公开（0/1） |
| `updated_by` | TEXT | 更新者 |
| `created_at` | INTEGER | 创建时间（Unix 秒） |
| `updated_at` | INTEGER | 更新时间（Unix 秒） |
| `deleted_at` | INTEGER | 软删除时间（Unix 秒）；非空即视为已删除 |
| `installed` | INTEGER DEFAULT 0 | 是否已安装（0/1） |
| `install_path` | TEXT | 安装目录 |
| `enabled` | INTEGER DEFAULT 1 | 是否启用（0/1） |
| `target` | TEXT DEFAULT 'common' | 目标软件 |
| `platform` | TEXT NOT NULL DEFAULT 'win' | 支持的系统：`mac` / `win` / `linux` |
| `use_ai` | INTEGER NOT NULL DEFAULT 0 | 是否参与 AI 召回（0/1） |
| `mask` | INTEGER NOT NULL DEFAULT 0 | 权限编码（Linux 权限位，如 `0755`） |

- 主键：`uuid`。
- 索引：`idx_plugins_target(target)`、`idx_plugins_status(status)`、`idx_plugins_name(name)`。
- 旧库迁移补列：`installed`、`install_path`、`enabled`、`target`、`use_ai`。
- `status` 取值：`draft`、`review`、`published`、`offline`、`deprecated`。
- `post_plugins` / `patch_plugins` / `update_plugins` / `delete_plugins` 等接口见
  [ffi.md 第 5.1 节](./ffi.md#51-插件plugins-表)。

## 3. func — 方法回调表（`plugin_functions`）

代码与 FFI 中简称 **func**，实际表名是 `plugin_functions`，通过 `plugin_uuid` 归属插件。

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `uuid` | TEXT PRIMARY KEY NOT NULL | 方法编号 |
| `plugin_uuid` | TEXT NOT NULL | 所属插件 UUID |
| `ffi_symbol` | TEXT NOT NULL | 实际导出的 FFI 符号 |
| `title` | TEXT NOT NULL | 能力标题 |
| `description` | TEXT NOT NULL | 能力说明 |
| `params_schema` | TEXT NOT NULL | 入参 JSON Schema |
| `params_example` | TEXT | 入参示例（JSON） |
| `return_schema` | TEXT NOT NULL | 返回 JSON Schema |
| `return_example` | TEXT | 返回示例（JSON） |
| `use_ai` | INTEGER NOT NULL DEFAULT 0 | 是否参与 AI 召回（0/1） |
| `created_at` | INTEGER | 创建时间（Unix 秒） |
| `updated_at` | INTEGER | 更新时间（Unix 秒） |

- 主键：`uuid`。
- 索引：`idx_plugin_functions_lookup(ffi_symbol)`。
- 读取时 `params_schema`、`params_example`、`return_schema`、`return_example` 会展开为 JSON；
  数据库内保存的是序列化后的 JSON 字符串。
- `get_functions` / `post_function` / `update_function` / `patch_function` / `delete_function`
  见 [ffi.md 第 5.2 节](./ffi.md#52-能力plugin_functions-表)。

## 4. skills — designdb 对象集

技能不使用 SQLite 表，统一存放在 designdb 的 `skills` 对象集（`path = skills`、
`collection = skills`）。每条文档一个技能，通过 `plugin_uuid` 关联所属插件；整个项目只使用
这一个对象集。

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `_id` / `id` | TEXT | 技能 ID，全局唯一 |
| `plugin_uuid` | TEXT | 所属插件 UUID |
| `name` | TEXT | 技能名 |
| `description` | TEXT | 描述 |
| `category` | TEXT | 分类 code |
| `content` | TEXT | 技能正文 |
| `trigger` | TEXT | 触发条件 |
| `params_schema` | OBJECT | 入参 JSON Schema |
| `is_system` | INTEGER | 是否内置（0/1） |
| `is_enabled` | INTEGER | 是否启用（0/1） |
| `sort` | INTEGER | 升序排序 |
| `version` | INTEGER | 版本号 |
| `created_at` | INTEGER | 创建时间（Unix 秒） |
| `updated_at` | INTEGER | 更新时间（Unix 秒） |

- `_id` 全局唯一，不同插件不能复用同一技能 ID。
- 安装流程写入时 `category = "plugin"`、`sort = 文件序号 × 10`、`version = 1`；其余缺省值
  由 `post_skills` 决定，见 [ffi.md 第 5.3 节](./ffi.md#53-技能designdb-skills-集合)。
- 技能查询、增删改接口见 [ffi.md 第 5.3 节](./ffi.md#53-技能designdb-skills-集合)。

> `setup.json` 不创建 `skills` / `plugin_skills` 表；增删改由 FFI 直接写入 designdb。

## 5. prompts — designdb 对象集

提示词不使用 SQLite 表，按 `plugin_uuid` 存放在 designdb 的 `prompts` 对象集
（`path = prompts`、`collection = prompts`）。每个插件一条文档，`prompts` 字段直接是数组，
不提供单条操作。

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `_id` / `plugin_uuid` | TEXT | 所属插件 UUID（文档主键） |
| `prompts` | ARRAY | 该插件的提示词数组，元素结构由调用方定义 |
| `created_at` | INTEGER | 创建时间（Unix 秒） |
| `updated_at` | INTEGER | 更新时间（Unix 秒） |

- 文档不存在时读取返回空数组。
- `get_prompts` / `update_prompts` 见 [ffi.md 第 5.4 节](./ffi.md#54-提示词designdb-prompts-集合)。

## 6. taskflow — designdb 对象集

任务流不使用 SQLite 表，存放在 designdb 的 `taskflow` 对象集（`path = taskflow`、
`collection = taskflow`）。整个集合只有一条文档，`taskflows` 字段直接是数组，不提供单条操作。

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `_id` | TEXT | 固定为 `taskflow` |
| `taskflows` | ARRAY | 任务流数组，元素结构由调用方定义 |
| `created_at` | INTEGER | 创建时间（Unix 秒） |
| `updated_at` | INTEGER | 更新时间（Unix 秒） |

- 集合中只有一条文档；整体覆盖会替换所有插件的元素。
- `get_taskflow` / `update_taskflow` 见 [ffi.md 第 5.5 节](./ffi.md#55-任务流designdb-taskflow-集合)。

## 7. `plugin_versions` — 版本记录

由安装 / 更新流程写入，没有单独对外的 FFI 接口。

| 字段 | 类型 | 说明 |
| --- | --- | --- |
| `id` | INTEGER PRIMARY KEY AUTOINCREMENT | 自增主键 |
| `plugin_uuid` | TEXT | 所属插件 |
| `version` | TEXT | 版本号 |
| `changelog` / `file_path` / `file_size` / `file_hash` / `file_type` / `min_engine_ver` / `max_engine_ver` | — | 当前安装流程不写 |
| `status` | TEXT DEFAULT 'active' | 安装流程写 `active` |
| `is_latest` | INTEGER DEFAULT 0 | 安装 / 更新时先全部置 `0`，再为本次版本置 `1` |
| `created_by` | TEXT | 当前流程不写 |
| `created_at` / `updated_at` | INTEGER | Unix 秒 |
| `deleted_at` | INTEGER | 当前流程不写 |

- 约束：`UNIQUE(plugin_uuid, version)`；索引 `idx_plugin_versions_latest(plugin_uuid, is_latest)`。

## 相关文档

- [数据模型与存储规范](./data-model.md)：写入顺序、幂等、`prune`、kv 同步与一致性检查
- [FFI 接口规范](./ffi.md)：调用约定、符号清单、请求 / 响应与错误码
- [插件包结构与插入规范](./plugin-package.md)：`dytes.json` 与包内文件的落库映射
- `skills/db.md`：字段定义的标准来源

## 维护信息

- 字段与接口字段名：以 `skills/db.md` 为准，本文由其整理而来；修改时同步两处。
- 表结构：以 `setup.json` 为准。
- 对应代码版本：`plugin_lib` 1.1.0（`Cargo.toml` / `dytes.json`）
- 最后核对日期：2026-11-16
