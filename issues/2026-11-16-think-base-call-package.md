# [P1] `think_base_call` 包清单与动态库符号不一致（已修复符号与 taskflow）

- 发现日期：2026-11-16
- 更新日期：2026-11-16
- 包：`design_plugins/chat_plugins/think_base_call`
- 状态：`ffi_symbol` 已在 0.1.3 统一为 `post_chat`；`taskflow.json` 已改为规范四字段；
  `dytes check` 源码已修复待发布；技能落库仍待处理
- 跟踪：https://github.com/dytescn/chat_plugins/issues/7
- 来源：从已修复的 `2026-11-16-kv-abi-and-think-base-call-install` 拆分

## 现象

1. 0.1.0 / 0.1.1 的 `mcp.json` 与 `taskflow.json` 使用 `ffi_symbol = chat`，
   动态库实际只导出 `post_chat`：

   ```text
   chat        -> MISSING
   post_chat   -> {"code":0,"data":{"outputs":["测试你好"],"prompts":["问候"]},"msg":"success"}
   ```

2. `taskflow.json` 在 0.1.0 仍使用旧字段 `uid` / `name` / `callback`。
3. 安装后 `skills/think_base_call.md` 落在包根，`plugin_lib` 未登记技能。
4. `dytes check .` 在 dytes 0.2.3 下仍报 `mcp 工具文件名合法` 失败。

## 结论与处理

### 1. `ffi_symbol` 统一为 `post_chat`（0.1.3 已修复）

`chatllm` 的调用逻辑是 `post_<ffi_symbol>`，并对非默认符号回退到 `post_chat`，
因此 `chat` 与 `post_chat` 都能被当前调用方解析。为避免依赖回退分支、并让
`plugin_functions.ffi_symbol` 与动态库完全一致，`think_base_call` 0.1.3 起
`mcp.json` 与 `taskflow.json` 都使用 **`post_chat`**。

相关规范已同步：`docs/plugin-spec/content.md`、`mcp-json.md`、`manifest.md`、
`checklist.md` 统一描述为“与实际导出符号一致（本项目为 `post_chat`）”，并注明
调用方兼容历史逻辑名 `chat`。

### 2. `taskflow.json` 已修复（0.1.1 起）

0.1.0 的元素只有 `uid` / `name` / `desc` / `callback`。0.1.1 起改为规范字段，
0.1.3 起 `ffi_symbol` 为 `post_chat`：

```json
{
  "plugin_uuid": "c3b8f1d4-6e2a-4f7b-8d91-5a0c7e3b2f46",
  "plugin_name": "think_base_call",
  "desc": "接收单个字符串输入，返回关键字与内容",
  "ffi_symbol": "post_chat"
}
```

### 3. 技能未登记（待处理）

`dytes publish` 的导出目标只能是文件名，`./skills/think_base_call.md` 会被拍平为
包根 `think_base_call.md`；`plugin_lib` 的 `read_skill_files` 只扫描
`<包根>/skills/*.md`，因此安装后该技能不会写入 designdb `skills`。

- 影响：`chat_think` 的技能正文读不到；`prompts.json`、`mcp.json`、`taskflow.json`
  与动态库不受影响；
- 待确认：由 dytes 发布时保留 `skills/` 目录，或 `plugin_lib` 增加包根 `<name>.md`
  兜底扫描；确定前发布包仍会通过 `--skip-check`。

### 4. `dytes check` 对象数组校验（源码已修复，待发布）

dytes 0.2.3 仍把 `mcp.tools` 当文件名数组校验，与当前对象数组规范不一致。
已在 dytes `src/utils/plugin_manifest.rs::check_mcp` 增加对象分支（校验 `name`、
`ffi_symbol`、`inputSchema` / `outputSchema`）并补充测试；发布新 dytes 版本后
即可移除 workflow 的 `--skip-check`。

## 复现

```bash
cd chat_plugins/think_base_call
dytes check .
```

```bash
cd chat_plugins/ts
deno task ffi --lib ../think_base_call/target/release/think_base_call.dll \
  --input '{"input":"你好"}'
```

```python
import ctypes, json
lib = ctypes.CDLL("think_base_call.dll")
for sym in ["chat", "post_chat"]:
    try:
        fn = getattr(lib, sym)
        out = ctypes.create_string_buffer(65536)
        ret = fn(json.dumps({"input": "你好"}).encode(), out)
        print(sym, ret, out.value.decode())
    except AttributeError:
        print(sym, "MISSING")
```

## 影响

- 0.1.0 的 taskflow 元素缺少规范字段，消费方无法正确解析；
- 0.1.0 / 0.1.1 的 `ffi_symbol = chat` 依赖调用方回退逻辑；
- 技能未落库，think 阶段读不到技能正文；
- `dytes check` / 发布流程被旧校验规则阻塞（已用 `--skip-check` 绕过）。

## 建议

1. 已发布 0.1.3：`mcp.json` / `taskflow.json` 均为 `ffi_symbol = post_chat`；
2. 决定技能目录保留方案，并同步 dytes / plugin_lib 任一侧；
3. 升级 dytes 校验规则后，移除发布 workflow 的 `--skip-check`。
