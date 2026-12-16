//! 对外 FFI 接口：只放参数解析、调用与响应，业务逻辑在 `utils`。
pub mod types;
pub mod plugins;
pub mod skills;
pub mod prompts;
pub mod func;
pub mod taskflow;
pub mod package;
pub mod sync;


