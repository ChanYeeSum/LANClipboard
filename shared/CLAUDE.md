[根目录](../../CLAUDE.md) > **shared**

# shared 模块

## 模块职责

`shared` 存放**跨模块公共定义与工具**，避免代码重复，确保类型一致性与工具函数复用。

内容分类：
- **types**：公共数据结构（DeviceId、ClipboardItem 等）
- **utils**：通用工具函数（日志、错误处理、序列化）
- **constants**：常量（协议版本、消息魔数、默认配置）
- **errors**：统一错误类型定义

## 入口与启动

```
shared/
├── Cargo.toml / go.mod
├── src/ 或 internal/shared/
│   ├── lib.rs / mod.rs
│   ├── types.rs
│   ├── utils.rs
│   ├── constants.rs
│   └── errors.rs
└── tests/
```

### 使用方式（Rust）
```rust
// 在其他模块的 Cargo.toml
[dependencies]
lanclipboard-shared = { path = "../shared" }

// 代码中
use lanclipboard_shared::{DeviceId, Result, format_error};
```

### 使用方式（Go）
```go
// go.mod
require github.com/yourusername/lanclipboard/shared v0.1.0

// import
import "github.com/yourusername/lanclipboard/shared/types"
```

## 对外接口

### types（公共类型）

```rust
// src/types.rs
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

pub type DeviceId = String;  // UUID 格式：550e8400-e29b-41d4-a716-446655440000

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum Platform {
    Windows,
    Macos,
    Linux,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ContentType {
    Text,
    Image,
    Html,
    Unknown,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardItem {
    pub id: uuid::Uuid,
    pub content_type: ContentType,
    pub text: Option<String>,
    pub image: Option<ImageData>,
    pub html: Option<String>,
    pub source_app: Option<String>,
    pub timestamp: SystemTime,
    pub device_id: DeviceId,
    pub tags: Vec<String>,
    pub metadata: std::collections::HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImageData {
    pub format: ImageFormat,           // Png/Jpg/Gif/Bmp
    pub width: u32,
    pub height: u32,
    pub data: Vec<u8>,                 // 压缩后的字节数据
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum ImageFormat {
    Png,
    Jpg,
    Gif,
    Bmp,
}

// Go 中的对应类型类似，使用 struct 和 string/enum 映射
```

### utils（工具函数）

```rust
// src/utils.rs
use std::time::{SystemTime, UNIX_EPOCH};

pub fn unix_timestamp() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

pub fn format_duration(d: Duration) -> String {
    if d.as_secs() < 60 {
        format!("{}秒", d.as_secs())
    } else if d.as_secs() < 3600 {
        format!("{}分钟", d.as_secs() / 60)
    } else {
        format!("{}小时", d.as_secs() / 3600)
    }
}

pub fn truncate_string(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        format!("{}...", &s[..max_len])
    }
}

// Go 版本：相同函数签名，用 Go 语法实现
```

### constants（常量）

```rust
// src/constants.rs
pub const PROTOCOL_VERSION: u8 = 0x01;
pub const MAGIC_BYTES: [u8; 2] = [0xCA, 0xFE];
pub const DEFAULT_PORT: u16 = 8765;
pub const MAX_ITEM_SIZE: usize = 10 * 1024 * 1024; // 10MB
pub const DEFAULT_HISTORY_RETENTION_DAYS: u64 = 30;
pub const HEARTBEAT_INTERVAL: Duration = Duration::from_secs(30);

pub const PLATFORM_WINDOWS: &str = "windows";
pub const PLATFORM_MACOS: &str = "macos";
pub const PLATFORM_LINUX: &str = "linux";
```

### errors（错误类型）

```rust
// src/errors.rs
use thiserror::Error;

#[derive(Error, Debug)]
pub enum LanclipboardError {
    #[error("剪切板操作失败: {0}")]
    ClipboardError(String),

    #[error("网络错误: {0}")]
    NetworkError(String),

    #[error("同步冲突: {0}")]
    ConflictError(String),

    #[error("配置错误: {0}")]
    ConfigError(String),

    #[error("加密失败: {0}")]
    CryptoError(String),

    #[error("IO 错误: {0}")]
    IoError(#[from] std::io::Error),

    #[error("序列化错误: {0}")]
    SerializeError(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, LanclipboardError>;
```

## 关键依赖与配置

### Rust（Cargo.toml）
```toml
[package]
name = "lanclipboard-shared"
version = "0.1.0"

[dependencies]
thiserror = "1.0"
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
uuid = { version = "1.0", features = ["v4", "serde"] }
chrono = { version = "0.4", features = ["serde"] }

[dev-dependencies]
rand = "0.8"
```

### Go（go.mod）
```
module github.com/yourusername/lanclipboard/shared

go 1.21

require (
    github.com/google/uuid v1.3.0
    github.com/samber/lo v1.38.0  // 工具函数
)
```

## 数据模型（核心类型）

### ClipboardItem（剪切板项 - 完整版）

已在 `types` 节中定义。需注意：
- `id`：UUID v4，全局唯一
- `timestamp`：UTC 时间，ISO 8601 格式存储
- `device_id`：标识来源设备
- `tags`：用户自定义标签，用于 PRD 分类
- `metadata`：扩展字段，如 `source_url`、`prd_section`

### DeviceInfo（设备信息 - 完整版）

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: DeviceId,
    pub name: String,           // 用户定义的设备名称
    pub platform: Platform,
    pub version: String,        // 应用版本 semver
    pub address: Option<String>,// 当前可达的 IP:Port
    pub capabilities: Capabilities,
    pub last_seen: SystemTime,
    pub user: Option<String>,   // 操作系统用户名
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Capabilities {
    pub max_item_size: usize,
    pub supports_images: bool,
    pub supports_html: bool,
    pub max_history_items: usize,
    pub protocols: Vec<String>,
}
```

## 测试与质量

### 单元测试
```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_unix_timestamp() {
        let ts = unix_timestamp();
        assert!(ts > 1_600_000_000); // 2020-09-13 之后
    }

    #[test]
    fn test_truncate_string() {
        assert_eq!(truncate_string("hello world", 5), "hello...");
        assert_eq!(truncate_string("hi", 10), "hi");
    }

    #[test]
    fn test_serialize_clipboard_item() {
        let item = ClipboardItem {
            id: uuid::Uuid::new_v4(),
            content_type: ContentType::Text,
            text: Some("test".to_string()),
            image: None,
            html: None,
            source_app: Some("test".to_string()),
            timestamp: SystemTime::now(),
            device_id: "device-1".to_string(),
            tags: vec!["test".to_string()],
            metadata: HashMap::new(),
        };
        let json = serde_json::to_string(&item).unwrap();
        assert!(json.contains("\"content_type\":\"Text\""));
    }
}
```

## 常见问题 (FAQ)

**Q: 为什么不把类型定���放在 core 模块？**
A:
- `shared` 被多个核心模块依赖（core、network、config 等）
- 如果类型放在 core，会导致循环依赖（如 network 需要 `ClipboardItem`，但 core 依赖 network 的同步类型）
- 独立 `shared` 打破依赖环

**Q: 工具函数如何组织？**
A:
- 小函数（10 行以内）直接放在 `utils.rs`
- 复杂逻辑按功能拆分子模块（如 `utils/time.rs`、`utils/validation.rs`）
- 避免过度抽象，保持直白

**Q: 如果 shared 本身也需要依赖其他模块？**
A: 应避免。`shared` 应该是**叶模块**，只依赖 std 和第三方通用库（如 `serde`）。不应引用 `core`、`network` 等高层模块。

**Q: 常量是否适合都放在 shared？**
A:
- 跨模块通用常量（协议版本、魔数、默认值）放 `shared/constants`
- 模块专属常量应留在各自模块内（如 `core::DEFAULT_HISTORY_SIZE`）

## 相关文件清单

| 路径 | 用途 |
|------|------|
| `src/types.rs` | 所有公共数据结构（ClipboardItem、DeviceInfo 等） |
| `src/utils.rs` | 通用工具函数（时间、字符串、错误格式化） |
| `src/constants.rs` | 魔法常量、默认值 |
| `src/errors.rs` | 统一错误类型 `LanclipboardError` |
| `tests/types_test.rs` | 类型序列化/反序列化测试 |
| `tests/utils_test.rs` | 工具函数测试 |

## 变更记录 (Changelog)

### 2026-03-29 - 初始模块文档
- 定义 shared 模块职责（类型、工具、常量、错误）
- 提供 `ClipboardItem`、`DeviceInfo` 等核心类型
- 统一错误类型 `LanclipboardError`
- 工具函数示例

---

*本文档由 Claude Code 生成，遵循"根级简明 + 模块级详尽"策略*
