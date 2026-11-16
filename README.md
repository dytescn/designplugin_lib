# plugin_lib

`designplugin_lib` 仓库的产品名是 `plugin_lib`：设计插件的**数据接口库**（Rust `cdylib`）。

- 对 `plugin_ui` 提供插件、技能、提示词、任务流与 FFI 能力的查询、新增、更新、删除接口；
- 提供插件包的安装 / 更新接口，把包内数据写入 SQLite、designdb，并按需同步提示词到 kv；
- 通过 `dlopen` 加载 `./libary/database.dll` 读写 `./database/plugins.db`（不直接链接 SQLite）；
- 技能、提示词、任务流以对象文档存放在 `libdesigndb` 的 `skills` / `prompts` / `taskflow` 集合中；
- 不负责设计软件的发现 / 启动 / 运行状态（由 `designsoft` 独立负责）；
- 不提供向量表与语义检索（归 `chatllm`），只提供能力清单与 `use_ai` 召回标记。

文档以 `docs/` 为准：

- [docs/db.md](docs/db.md)（表结构、字段与默认值）
- [docs/ffi.md](docs/ffi.md)（调用约定、符号清单、请求 / 响应与错误码）
- [docs/plugin-package.md](docs/plugin-package.md)（插件包结构与插入规则）

## 构建

```bash
cargo build --release
cargo test
cargo clippy --all-targets
```

产物：`target/release/plugin_lib.dll`，由 `dytes update` 安装到 `libary/plugin_lib.dll`。

> `designplugin_lib` 本身是 **sys** 包，固定位于 `libary/`；
> 设计插件包由调用方放到 `./plugins/<name>/` 后再调用安装接口，cyctron 优先从该目录加载，
> 不复制到 `./libary/`。

## 初始化

```bash
dytes install sys plugin_lib
# 或直接经 cyctron 执行 setup.json
```

前置：`database` 服务已在 `http://127.0.0.1:44944` 运行。脚本幂等，只初始化 `plugins.db`
（建表 / 建索引）。

- `dytes update` 安装 sys 包后会自动执行 `libary/plugin_lib/setup.json`，并把包内 `dytes.json`
  与 `setup.json` 保存到 `libary/plugin_lib/`；
- 也可手动执行 `dytes install sys plugin_lib`，或直接经 cyctron 执行 `setup.json`。

> `setup.json` 由 dytes 直接经 cyctron 执行，不需要 Deno / Node 运行时；
> 不要改成函数封装、循环或条件判断，否则安装器无法提取请求。

## 调用

```text
POST http://127.0.0.1:44944/plugin_lib
Content-Type: application/libary
FFI-Symbol: get_plugins
Body: {"page":1,"page_size":20}
```

响应统一为 `{ "code": 200, "data": {...}, "msg": "success" }`。

## 接口清单

共 22 个导出符号，调用约定、请求字段与返回结构见 [docs/ffi.md](docs/ffi.md)：

- 插件：`get_plugins`、`post_plugins`、`patch_plugins`、`update_plugins`、`delete_plugins`
- 能力（func）：`get_functions`、`post_function`、`update_function`、`patch_function`、`delete_function`
- 技能：`get_skills`、`get_skill`、`post_skills`、`update_skills`、`patch_skills`、`delete_skills`
- 提示词：`get_prompts`、`update_prompts`
- 任务流：`get_taskflow`、`update_taskflow`
- 安装 / 更新：`install_plugin`、`update_plugin`

数据库初始化由 `setup.json` 完成（建表 / 建索引，幂等），表结构见 [docs/db.md](docs/db.md)。
