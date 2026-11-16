# MCP 能力规范（`mcp.json`）

本文汇总 `mcp.json` 的文件位置、是否必需、结构、`tool` 字段、安装映射与校验规则。
核心约束：**每个 `ffi_symbol` 都必须能被调用方精确解析到动态库的真实导出符号**。
适用于所有声明 MCP 能力的插件包；与 [content.md](./content.md) 第 5 节、
[validation.md](./validation.md) 第 7 节保持一致。

## 1. 文件位置

- 包根 `mcp.json` 优先；
- 其次 `mcp/mcp.json`；
- 两个文件同时存在时只读取包根，另一个忽略；
- 文件必须是 UTF-8 JSON，不允许绝对路径或引用包外文件。

## 2. 是否必需

| `plugins_type` | `mcp.json` |
| --- | --- |
| `design_*` | **必须**（发布要求） |
| `chat_think` / `chat_reply` / `chat_plugins` | 可选 |
| `sys_plugins` / `plugins` / `plugins_coreldraw` / 空 / 未知 | 可选 |

- “必须”是**发布要求**；`install_plugin` / `update_plugin` 不会因为缺少 `mcp.json`
  拒绝安装。
- 文件不存在表示“不声明 MCP 能力”，安装时保留该插件原有能力，不按空能力处理。
- `{ "tools": [] }` 表示显式清空；`install` 不清理旧能力，`update_plugin` 在
  `prune = true` 时清理。
- 即使只提供 MCP 能力，包根仍必须存在当前平台的库文件（可为占位文件），否则安装返回
  `500300`。

## 3. 顶层结构

```json
{
  "tools": []
}
```

| 项目 | 要求 | 失败 |
| --- | --- | --- |
| 顶层 | 必须是对象 | `400103` |
| `tools` | 必须是数组 | `400103` |
| `tools: []` | 合法，表示清空 | — |
| 未知字段 | 允许，安装时忽略 | — |

不得用 `{ "tools": null }`、`{ "tools": {} }`、`{}` 表示“清空”。

## 4. `tool` 字段

每个 `tool` 必须是对象，字段要求：

| 字段 | 要求 | 说明 |
| --- | --- | --- |
| `name` | 必须非空 | 工具名；缺省时回退到 `ffi_symbol`；同一包内唯一 |
| `uuid` / `id` | 建议显式提供 | 缺省 `{plugin_uuid}:{name}`；发布后不得变更 |
| `ffi_symbol` | 有实现时必须提供 | 必须是动态库实际导出的完整符号（如 `post_chat`）；调用方按该符号直接 `dlsym`，不得写调用方短名 |
| `title` | 必须非空 | 能力标题；缺省回退到 `name` |
| `description` | 必须非空 | 说明输入、输出与副作用；缺省为空字符串 |
| `inputSchema` | 建议 | 必须是 JSON Schema 对象；缺省 `{"type":"object"}` |
| `outputSchema` | 建议 | 必须是 JSON Schema 对象；缺省 `{"type":"object"}` |
| `inputExample` | 建议 | 必须与 `inputSchema` 一致 |
| `outputExample` | 建议 | 必须与 `outputSchema` 一致 |
| `use_ai` | 建议 | 0/1；缺省继承插件 `dytes.json.use_ai` |

其他约束：

- 一个 tool 只做一件事，不得把多个动作塞进一个工具；
- 有文件、网络、命令执行等副作用时，`description` 必须明确写出；
- schema 必须是对象，不得用数组或字符串代替；
- 示例不得包含真实密钥、真实用户数据或生产环境地址；
- 没有实际实现的能力不得声明 `ffi_symbol`；MCP-only 包可以只提供描述性能力。

### 4.1 回调准确性

`ffi_symbol` 是调用方定位动态库回调的唯一依据，必须能被精确解析。

**解析契约**（调用方按顺序尝试）：

1. 直接按 `ffi_symbol` 执行 `dlsym`；
2. 未命中时兼容旧包：按 `post_{ffi_symbol}` 执行 `dlsym`；
3. 仍未命中时兼容旧数据：回退 `post_chat`。

新包必须让第 1 步命中，不得依赖第 2、3 步。`plugin_functions.ffi_symbol` 与
`mcp.json` 的 `ffi_symbol` 必须完全一致。

**发布前校验**：确认每个 `ffi_symbol` 都在当前平台动态库的导出表中。

Windows：

```powershell
dumpbin /exports .\think_base_call.dll
# 或
llvm-readobj --coff-exports .\think_base_call.dll
```

Linux / macOS：

```bash
nm -D --defined-only libthink_base_call.so
nm -gU libthink_base_call.dylib
```

Python（加载后逐个取符号，跨平台）：

```python
import ctypes

lib = ctypes.CDLL("think_base_call.dll")
for symbol in ["post_chat"]:
    getattr(lib, symbol)  # 不存在时抛 AttributeError
```

**安装后校验**：`get_functions` 返回的每条能力，其 `ffi_symbol` 都必须出现在
导出表中；发布前按 [checklist.md](./checklist.md) 的 MCP 检查项逐条核对。

> 当前调用方（chatllm）先尝试 `post_{ffi_symbol}`，再回退 `post_chat`。因此
> 旧包写 `ffi_symbol = chat` 也能工作；新包应按本规范写实际导出符号
> （如 `post_chat`），并推动调用方直接按 `ffi_symbol` 解析。

## 5. 安装映射

安装 / 更新时每个 tool 写入 `plugin_functions`：

| `mcp.json` | `plugin_functions` |
| --- | --- |
| `uuid` / `id` | `uuid`（缺省 `{plugin_uuid}:{name}`） |
| 插件 UUID | `plugin_uuid` |
| `ffi_symbol` | `ffi_symbol`（缺省 `name`） |
| `title` | `title`（缺省 `name`） |
| `description` | `description`（缺省 `""`） |
| `inputSchema` | `params_schema`（缺省 `{"type":"object"}`） |
| `inputExample` | `params_example` |
| `outputSchema` | `return_schema`（缺省 `{"type":"object"}`） |
| `outputExample` | `return_example` |
| `use_ai` | `use_ai`（缺省继承插件值） |

- 落库结果可通过 `get_functions` 查询，字段见 [db.md](../db.md) 第 3 节。
- `plugin_functions.ffi_symbol` 必须与 `mcp.json` 完全一致，便于调用方直接解析。
- 安装**不校验** `ffi_symbol` 是否真实存在于动态库；发布前必须按 §4.1 校验导出表。
- 兼容：旧包写调用方短名 `chat` 时，调用方会按 `post_chat` 解析；新包必须写实际导出符号。
- 同一 `uuid` 已存在时按能力 upsert；`update_plugin` 的 `prune = true` 会删除本包
  `tools` 中已不存在的能力。

## 6. 校验规则

| 项目 | 规则 | 错误码 |
| --- | --- | --- |
| 文件解析 | JSON 解析失败 | `400103` |
| 顶层 | 必须是对象 | `400103` |
| `tools` | 必须是数组 | `400103` |
| `tool` | 每个元素必须是对象 | `400103` |
| `name` | 非空；建议 `[a-z0-9_-]+`、≤ 128 字符 | `400103` / `400409` |
| `uuid` / `id` | 格式合法且全局唯一 | `400409` |
| `ffi_symbol` | 有实现时必须非空，且能在导出表中找到 | `400103` / 发布检查 |
| `title` / `description` | 非空；建议 ≤ 500 字符 | `400103` |
| schema | 提供时必须是 JSON 对象 | `400103` |
| `use_ai` | 归一化为 `0/1` | — |

> 当前实现中，`tools` 缺失或不是数组时会退化为空数组，而不是返回 `400103`；
> 此处按规范目标记录，代码待同步。发布检查与 `dytes check` 应以本表为准。

## 7. 示例

```json
{
  "tools": [
    {
      "name": "demo_design_tokens",
      "uuid": "11111111-2222-4333-8444-555555555555",
      "ffi_symbol": "demo_design_tokens",
      "title": "读取设计令牌",
      "description": "返回当前文档的颜色、字体与间距令牌，不修改文档。",
      "inputSchema": {
        "type": "object",
        "properties": { "scope": { "type": "string" } }
      },
      "inputExample": { "scope": "document" },
      "outputSchema": {
        "type": "object",
        "properties": { "tokens": { "type": "object" } }
      },
      "outputExample": { "tokens": { "spacing": [4, 8, 16, 24, 32] } },
      "use_ai": 1
    }
  ]
}
```

## 8. 常见错误

| 现象 | 原因 | 处理 |
| --- | --- | --- |
| 安装成功但调用失败 | `ffi_symbol` 与实际导出不一致（如声明 `chat`，实际导出 `post_chat`） | 改为实际符号 `post_chat`，并用 §4.1 的导出表校验 |
| `ffi_symbol` 写成短名 `chat` | 调用方需要按 `post_chat` 兼容解析，依赖回退 | 新包改为实际导出符号 `post_chat` |
| `dytes check` 报“工具文件名合法”失败 | 旧版 dytes 把 `tools` 当文件名数组校验 | 使用与规范匹配的 dytes 版本，或发布时显式跳过该检查 |
| 能力未写入 | `name` / `ffi_symbol` 都为空 | 补齐 `name` |
| schema 校验失败 | `inputSchema` / `outputSchema` 用了数组或字符串 | 改为 JSON 对象 |
| 能力 UUID 冲突 | 与其他插件或包内其他 tool 重复 | 使用 `{plugin_uuid}:{name}` 或独立 UUID |
| 更新后旧能力仍在 | `install` 不清理；`update` 需要 `prune = true` | 使用 `update_plugin` 并确认 `prune` |

## 相关文档

- [内容规范：MCP 能力](./content.md#5-mcp-能力mcpjson)
- [字段与安装校验规范：mcp.json](./validation.md#7-mcpjson)
- [清单规范：plugins_type 与内容要求](./dytes-json.md)
- [包类型内容规范](./package-types.md)
- [数据库表结构：plugin_functions](../db.md)
- [FFI 接口：get_functions / post_function](../ffi.md)
- [发布检查清单](./checklist.md)
