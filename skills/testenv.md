# plugin_lib 测试规范

本项目有两条测试线：

- **Deno + FFI 集成测试**：加载 `.dytes/libary/` 下的真实动态库，验证落库与 IPC 行为；
- **Rust 单元测试**：不需要动态库，直接 `cargo test`，当前以内联 `#[cfg(test)] mod tests`
  的形式放在 `src/**` 中。

## 1. 测试环境目录：`./.dytes`

`.dytes/` 是本地测试环境，已被 `.gitignore` 忽略，不提交到仓库。

```text
.dytes/
├── database/        # SQLite：plugins.db、kv*.db
├── designdb/        # 对象集：skills、prompts、taskflow
├── models/          # 模型：qwen3-embed/qwen3-embedding-0.6.gguf
└── libary/          # 测试用动态库
    ├── plugin_lib.dll      # 本项目构建产物
    ├── database.dll        # 依赖：database
    ├── kv_lib.dll          # 依赖：kv_lib
    └── libdesigndb.dll     # 依赖：designdb
```

- 测试产生的数据库与对象集数据都落在 `.dytes/` 下，不要写到仓库其他目录。
- 模型统一放在 `.dytes/models/qwen3-embed/qwen3-embedding-0.6.gguf`。首次准备可用
  `dytes install model qwen3-embed`，或从已有 dytes 测试环境复制（同一磁盘可用硬链接）。
  `kv_lib` 默认按相对当前 cwd 的 `./models/qwen3-embed/...` 加载；需要换位置时设置
  `KV_EMBED_MODEL`。
- `plugin_lib` 按相对路径 `./libary/*` 加载依赖库，路径相对**当前工作目录**；
  因此所有 FFI 测试都必须在 `.dytes` 目录下执行（见第 3 节）。
- 每次构建后把产物覆盖到 `.dytes/libary/`，确保测试加载的是最新代码。
- 依赖库文件名以 dytes 实际安装到 `libary/` 的名称为准；Windows 为 `.dll`，
  Linux / macOS 为 `.so` / `.dylib`。

## 2. 构建与放置库文件

```bash
cargo build --release
```

| 平台 | 构建产物 | 放置位置 |
| --- | --- | --- |
| Windows | `target/release/plugin_lib.dll` | `.dytes/libary/plugin_lib.dll` |
| Linux | `target/release/libplugin_lib.so` | `.dytes/libary/libplugin_lib.so` |
| macOS | `target/release/libplugin_lib.dylib` | `.dytes/libary/libplugin_lib.dylib` |

依赖库（`database`、`kv_lib`、`libdesigndb`）同样放在 `.dytes/libary/`，缺库会导致
`500201`。`dytes.json` 中的依赖版本为 `database 1.0.6`、`designdb 1.0.4`、
`kv_lib 0.1.5`，升级依赖后重新同步到 `.dytes/libary/`。`kv_lib` 0.1.5 使用
`kv_collection` / `kv_record` / `kv_embed` / `kv_search` 符号。

首次运行前，`database/plugins.db` 必须已按 `setup.json` 建表 / 建索引，否则读写返回
`500201`（`no such table`）。

## 3. Deno FFI 集成测试

集成测试在 `ts/` 下：

| 文件 | 用途 |
| --- | --- |
| `ts/ffi.ts` | FFI 封装：`Deno.dlopen`、调用与解包、skills / prompts / taskflow 读写 |
| `ts/skills.ts`、`ts/prompts.ts`、`ts/taskflow.ts` | 可直接运行的脚本 |
| `ts/skills_test.ts`、`ts/prompts_test.ts`、`ts/taskflow_test.ts` | `Deno.test` 集成测试 |
| `datasets/*.json` | 测试数据（已被 `.gitignore` 忽略） |

### FFI 调用约定

- 导出签名统一为 `(json_in: *const c_char, json_out: *mut c_char) -> c_int`。
- `json_in` 为 NUL 结尾的 UTF-8 JSON；`json_out` 由调用方分配，`ts/ffi.ts` 使用
  **65,536 字节（64 KiB）**。库间调用（`database` / `kv_lib` / `designdb`）的缓冲区
  另见 [ffi-buffer.md](./ffi-buffer.md)，不要混用。
- 返回值：`0` 已写入响应；`-1` 输出指针为空；`-2` 响应达到 64 KiB 未写入。
- 响应外壳为 `{ "code": 200, "data": {...}, "msg": "success" }`；`code` 非 200 时
  `ts/ffi.ts` 的 `unwrap()` 会抛错。
- `Deno.dlopen` 只暴露登记过的符号。`ts/ffi.ts` 当前登记了 10 个：
  `get_skills`、`get_skill`、`post_skills`、`update_skills`、`patch_skills`、
  `delete_skills`、`get_prompts`、`update_prompts`、`get_taskflow`、`update_taskflow`。
  测试插件 / 能力接口时，先在 `ts/ffi.ts` 的 `Deno.dlopen` 中补上对应符号。

### 运行

```bash
# cwd 必须是 .dytes：plugin_lib 从这里加载 ./libary/* 和 ./database
cd .dytes
deno test --allow-ffi --allow-read --allow-write ../ts/
```

只跑单个文件：

```bash
cd .dytes
deno test --allow-ffi --allow-read --allow-write ../ts/skills_test.ts
```

- `--allow-ffi`：加载动态库；`--allow-read`：读取 `datasets/`；`--allow-write`：
  测试会清理数据库 / 对象集数据。
- 测试文件通过 `new URL("../datasets/*.json", import.meta.url)` 定位数据，与 cwd 无关；
  库路径同样由 `import.meta.url` 解析，但库内部依赖仍受 cwd 影响。
- 测试会真实写入 `.dytes/database/plugins.db` 与 `.dytes/designdb/`，每个测试文件自行
  清理；不要指向生产数据库。

### 调用示例

```ts
import { getSkills } from "./ffi.ts";

const result = getSkills({ plugin_uuid: "demo-plugin", page_size: 20 });
if (!Array.isArray(result.list)) throw new Error("list 不是数组");
```

## 4. Rust 单元测试

不加载动态库的纯逻辑测试用 `cargo test`：

```bash
cargo test
cargo test --test <name>   # tests/ 下的集成测试，当前目录为空
```

- 当前测试以内联模块分布在 `src/utils/`：`cjson.rs`、`db.rs`、`package.rs`、
  `plugin.rs`、`prompts.rs`，覆盖参数校验、JSON 展开、技能字段与包处理等纯逻辑。
- 新增纯逻辑测试时，跟随被测模块放在同文件的 `#[cfg(test)] mod tests` 中。
- `tests/` 保留给需要独立 crate 视角的跨模块测试；当前没有文件。
- 不会加载 `database` / `designdb` / `kv_lib`，因此测试环境不需要 `.dytes/`。

## 5. 常见问题

| 现象 | 排查 |
| --- | --- |
| `500201` / `no such table` | cwd 不是 `.dytes`、依赖库缺失，或 `plugins.db` 未执行 `setup.json` |
| `ret=-2` | 单次响应达到 64 KiB；减小 `page_size` 或缩小查询范围 |
| 测试间数据互相影响 | 每个测试文件开始 / 结束清理；或重建 `.dytes/` 下的数据库与对象集 |
| 测试读到旧代码 | `cargo build --release` 后未覆盖 `.dytes/libary/plugin_lib.*` |

## 相关文档

- [FFI 接口规范](../docs/ffi.md)：符号清单、请求字段与错误码
- [数据库表结构](../docs/db.md)：测试断言可对照的字段与默认值
- [库间缓冲区约定](./ffi-buffer.md)
