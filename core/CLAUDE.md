[根目录](../../CLAUDE.md) > **core**

# core 模块

## 模块职责

`core` 是 lanclipboard 的**核心业务逻辑层**，负责：
- **clipboard**：剪切板的跨平台抽象读写接口
- **sync**：多端同步引擎、冲突检测与解决
- **input-control**：**主从输入控制**（键盘鼠标事件捕获与注入）
- **history**：剪切板历史记录管理、检索、标签
- **prd-tools**：PRD 专用工具（结构化收集、模板、快速插入）

## 入口与启动

### Rust 实现
```
core/
├── Cargo.toml
├── src/
│   ├── main.rs          # 二进制入口（调试用）
│   ├── lib.rs           # 库入口（供其他模块引用）
│   ├── clipboard.rs     # 剪切板管理
│   ├── sync.rs          # 同步引擎
│   ├── input_control.rs # 主从输入控制（**新增**）
│   ├── history.rs       # 历史记录
│   └── prd.rs           # PRD 工具
└── tests/
    └── integration.rs
```

### Go 实现
```
core/
├── go.mod
├── cmd/
│   └── lanclipboard-core/
│       └── main.go      # 核心服务入口
├── internal/
│   ├── clipboard/
│   ├── sync/
│   ├── history/
│   └── prd/
└── tests/
```

## 对外接口

### 剪切板接口（clipboard）
```rust
pub trait ClipboardProvider: Send + Sync {
    fn get_text(&self) -> Result<String, ClipboardError>;
    fn set_text(&self, text: &str) -> Result<(), ClipboardError>;
    fn set_image(&self, image: ImageData) -> Result<(), ClipboardError>;
    fn clear(&self) -> Result<(), ClipboardError>;
}
```

### 同步接口（sync）
```rust
pub struct SyncEngine {
    pub local_id: DeviceId,
    remote_id: DeviceId,
    channel: SyncChannel,
}

impl SyncEngine {
    pub async fn start(&mut self) -> Result<(), SyncError>;
    pub async fn push(&mut self, item: ClipboardItem) -> Result<(), SyncError>;
    pub async fn pull(&mut self) -> Result<Vec<ClipboardItem>, SyncError>;
    pub fn on_conflict(&mut self, strategy: ConflictStrategy);
}
```

### 主从输入控制接口（input_control）
```rust
pub enum Role {
    Master,   // 主设备：捕获键盘���标事件并分发
    Slave,    // 从设备：接收并注入输入事件
    Standalone, // 独立模式：无控制功能
}

pub struct InputController {
    pub role: Role,
    pub master_id: Option<DeviceId>,  // 当前主设备的 ID（如果是从设备）
    pub connected_slaves: Vec<DeviceId>, // 已连接的从设备
}

impl InputController {
    /// 设置本设备角色
    pub fn set_role(&mut self, role: Role) -> Result<(), InputError>;

    /// 开始捕获本地输入（仅 Master 有效）
    pub fn start_capture(&mut self) -> Result<(), InputError>;

    /// 停止捕获
    pub fn stop_capture(&mut self);

    /// 注入输入事件到本地（仅 Slave 有效）
    pub async fn inject_event(&self, event: InputEvent) -> Result<(), InputError>;

    /// 广播输入事件到所有从设备（仅 Master 有效）
    pub async fn broadcast_input(&self, event: InputEvent) -> Result<(), InputError>;

    /// 热键切换角色（Master → Slave 或 Slave → Master）
    pub fn toggle_role(&mut self) -> Result<(), InputError>;
}
```

### InputEvent（输入事件）
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum InputEvent {
    KeyDown { key: KeyCode, modifiers: Modifiers },
    KeyUp { key: KeyCode, modifiers: Modifiers },
    MouseMove { x: i32, y: i32, relative: bool },
    MouseDown { button: MouseButton },
    MouseUp { button: MouseButton },
    MouseWheel { delta: i32 },
    CharacterInput(char),  // 文本输入（用于 IME 等）
}
```

```rust
// 平台无关的键码（底层映射到系统键码）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum KeyCode {
    A, B, C, /* ... 所有字母数字键 */
    Escape, Enter, Space, Tab,
    ArrowUp, ArrowDown, ArrowLeft, ArrowRight,
    Ctrl, Shift, Alt, Meta,  // 修饰键
    F1, F2, /* ... F12 */
    // ... 更多
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,  // Windows key / Command key
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum MouseButton {
    Left, Right, Middle, Backward, Forward,
}
```

### 历史记录接口（history）
```rust
pub struct HistoryManager {
    store: HistoryStore,
    max_items: usize,
}

impl HistoryManager {
    pub fn new(config: HistoryConfig) -> Self;
    pub fn add(&mut self, item: ClipboardItem) -> Result<(), HistoryError>;
    pub fn search(&self, query: &str, tags: &[Tag]) -> Vec<ClipboardItem>;
    pub fn get_by_id(&self, id: ItemId) -> Option<ClipboardItem>;
    pub fn delete(&mut self, id: ItemId) -> Result<(), HistoryError>;
}
```

## 关键依赖与配置

### Rust 依赖（Cargo.toml）
```toml
[dependencies]
tokio = { version = "1.0", features = ["full"] }
thiserror = "1.0"
serde = { version = "1.0", features = ["derive"] }
chrono = "0.4"
uuid = { version = "1.0", features = ["v4"] }
```

### 配置项（配置文件位置：`config/settings.json`）
```json
{
  "history": {
    "maxItems": 1000,
    "enable": true,
    "deduplicate": true
  },
  "sync": {
    "enabled": false,
    "autoPush": true,
    "autoPull": true,
    "conflictStrategy": "merge"
  },
  "role": {
    "mode": "master",          // master | slave | standalone
    "autoDiscover": true,
    "masterDeviceId": null,    // 如果是 slave，指定主设备 ID；null 表示自动选择首个"
    "hotkeyToggle": "Ctrl+Shift+M"  // 热键切换角色
  },
  "prd": {
    "templatesPath": "./templates",
    "defaultTags": ["prd", "draft"]
  }
}
```

## 数据模型

### 角色枚举（Master-Slave）
```rust
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    Master,
    Slave,
    Standalone,
}
```

### ClipboardItem（剪切板项）
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClipboardItem {
    pub id: ItemId,
    pub content_type: ContentType,  // Text | Image | Html
    pub text: Option<String>,
    pub image: Option<ImageData>,
    pub html: Option<String>,
    pub source_app: Option<String>,
    pub timestamp: DateTime<Utc>,
    pub device_id: DeviceId,
    pub tags: Vec<Tag>,
    pub metadata: HashMap<String, String>,
}
```

### DeviceId（设备标识）
```rust
pub type DeviceId = String;  // UUID 格式

// 示例：设备信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: DeviceId,
    pub name: String,
    pub platform: Platform,  // Windows | macOS | Linux | Android
    pub address: SocketAddr, // IP:Port（P2P 用）
    pub capabilities: Capabilities,
    pub last_seen: DateTime<Utc>,
}
```

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Capabilities {
    pub supports_images: bool,
    pub supports_input_injection: bool,  // 是否支持输入注入
    pub max_item_size: usize,
    pub version: String,
}
```

### ConflictStrategy（冲突解决策略）
```rust
pub enum ConflictStrategy {
    LatestWins,     // 最新时间戳覆盖
    Manual,         // 手动解决
    Merge,          // 合并内容（如追加历史）
    DevicePriority(DeviceId), // 指定设备优先级
}
```

### 主从控制相关模型

```rust
/// 设备角色
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    Master,
    Slave,
    Standalone,
}

/// 平台类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Platform {
    Windows,
    macOS,
    Linux,
    Android,
}

/// 输入事件（跨平台统一表示）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum InputEvent {
    KeyDown { key: KeyCode, modifiers: Modifiers },
    KeyUp { key: KeyCode, modifiers: Modifiers },
    MouseMove { x: i32, y: i32, relative: bool },
    MouseDown { button: MouseButton },
    MouseUp { button: MouseButton },
    MouseWheel { delta: i32 },
    CharacterInput(char),
}

/// 平台无关的键码
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum KeyCode {
    // 字母数字
    A, B, C, D, E, F, G, H, I, J, K, L, M, N, O, P, Q, R, S, T, U, V, W, X, Y, Z,
    D0, D1, D2, D3, D4, D5, D6, D7, D8, D9,
    // 功能键
    Escape, Enter, Space, Tab, Backspace, Delete,
    ArrowUp, ArrowDown, ArrowLeft, ArrowRight,
    // 修饰键
    Control, Shift, Alt, Meta,  // Meta = Win/Command
    // 其他
    F1, F2, F3, F4, F5, F6, F7, F8, F9, F10, F11, F12,
    CapsLock, NumLock, ScrollLock,
    Home, End, PageUp, PageDown,
    Insert,
    // ... 可扩展
}

/// 修饰键状态
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Modifiers {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
    pub meta: bool,
}

/// 鼠标按钮
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Backward,  // 鼠标前进键
    Forward,   // 鼠标后退键
}
```

## 测试与质量

### 测试目录结构
```
core/
├── tests/
│   ├── unit/
│   │   ├── clipboard_test.rs
│   │   ├── history_test.rs
│   │   ├── input_control_test.rs    # 主从控制单元测试
│   │   └── prd_test.rs
│   ├── integration/
│   │   ├── sync_flow_test.rs
│   │   ├── conflict_resolution_test.rs
│   │   └── master_slave_e2e_test.rs # 主从端到端测试
│   └── fixtures/
│       └── sample_items.json
├── benches/
│   └── clipboard_bench.rs
└── fuzz/
    └── fuzz_targets/
```

### 测试重点
- **clipboard**：模拟平台剪贴板 API，测试读写异常处理
- **history**：容量限制、去重、检索准确性
- **sync**：双端连接、断线重连、消息顺序、冲突场景
- **input_control**：主从角色切换、输入事件捕获与注入、热键响应
- **prd-tools**：模板解析、标签管理、批量操作

### 使用的测试工具
- `cargo test` / `go test`
- `insta`（快照测试，用于序列化结构）
- `mockall` / `testify`（Mock 对象）
- `tokio-test`（异步测试）

## 常见问题 (FAQ)

**Q: 如何支持二进制数据（图片、文件）？**
A: ClipboardItem 已包含 `image` 字段，未来可扩展 `files: Vec<PathBuf>`。需注意内存限制与序列化安全。

**Q: 历史记录去重逻辑？**
A: 如果配置 `deduplicate: true`，对相同文本内容（hash 比较）且在时间窗口（如 5 分钟）内仅保留第一条。

**Q: 冲突解决策略如何持久化？**
A: 用户配置存储于 `config/settings.json`，每次同步前读取。未来可支持 UI 动态调整。

**Q: 性能优化点？**
A:
- 使用内存缓存 + 持久化存储（SQLite）
- 异步批量操作
- 增量同步（只传输变更项）

## 相关文件清单

| 路径 | 用途 |
|------|------|
| `src/lib.rs` | 模块主入口，导出所有公共 API |
| `src/clipboard/mod.rs` | 平台抽象与实现 |
| `src/sync/mod.rs` | 同步引擎核心 |
| `src/history/mod.rs` | 历史存储与检索 |
| `src/prd/mod.rs` | PRD 增强工具 |
| `tests/unit/*` | 单元测试 |
| `tests/integration/*` | 集成测试 |
| ` benches/*` | 性能基准测试 |
| `fuzz/fuzz_targets/*` | 模糊测试 |

## 变更记录 (Changelog)

### 2026-03-29 - 初始模块文档
- 定义模块职责与接口
- 添加数据模型说明
- 制定测试策略

### 2026-03-29 - 主从架构支持
- 新增 `input_control` 子模块：`Role`、`InputController`、`InputEvent`
- 数据模型增加 `Role`、`Platform`、`KeyCode`、`MouseButton`、`Modifiers`
- 配置新增 `role.{mode, autoDiscover, masterDeviceId, hotkeyToggle}`
- `network` 协议增加 `SetMaster`、`InputEvent`、`InputAck` 消息类型
- 平台适配层（`platforms`）增加 `InputInjector` trait 实现
- Android 移动端支持（Root/ADB 限制）

---

*本文档由 Claude Code 生成，遵循"根级简明 + 模块级详尽"策略*
