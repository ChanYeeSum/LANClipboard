[根目录](../../CLAUDE.md) > **config**

# config 模块

## 模块职责

`config` 负责**配置管理与数据安全**，为整个应用提供统一的配置读写、加密存储、密钥管理等功能。

子功能：
- **settings-manager**：应用配置（快捷键、同步选项、UI 主题）
- **encryption**：端到端加密（E2EE）、密钥交换与存储
- **secure-storage**：安全存储敏感数据（设备密钥、服务端凭证）

配置存储位置：
- Windows：`%APPDATA%/lanclipboard/config.json` 或注册表
- macOS：`~/Library/Application Support/lanclipboard/config.json`
- Linux：`~/.config/lanclipboard/config.json` 或 XDG 规范

## 入口与启动

```
config/
├── Cargo.toml / go.mod
├── src/ 或 internal/config/
│   ├── mod.rs
│   ├── manager.rs       # 配置管理器
│   ├── encryption.rs    # 加密实现
│   ├── keyring.rs       # 与系统密钥库集成（keychain/credential manager）
│   ├── schema.rs        # 配置结构体定义
│   └── migrations/      # 配置格式迁移脚本
├── tests/
└── fixtures/
    └── default_config.json
```

### 初始化流程
```rust
let config_dir = get_config_dir().await?;
let settings = SettingsManager::load_or_create(&config_dir, Default::default()).await?;
if let Some(enc_key) = settings.encryption_key {
    crypto.set_key(enc_key)?;
}
```

## 对外接口

### SettingsManager（配置管理器）
```rust
pub struct SettingsManager {
    config_path: PathBuf,
    data: Settings,
    cipher: Option<AesGcm>,
}

impl SettingsManager {
    pub async fn load_or_create<P: AsRef<Path>>(path: P, defaults: Settings) -> Result<Self, ConfigError>;
    pub async fn save(&self) -> Result<(), ConfigError>;
    pub fn get(&self, key: &str) -> Option<Value>;
    pub fn set(&mut self, key: &str, value: Value) -> Result<(), ConfigError>;
    pub fn history_retention(&self) -> Duration;
    pub fn sync_config(&self) -> &SyncConfig;
    pub fn shortcuts(&self) -> &ShortcutMap;
}
```

### Settings（配置结构体）
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Settings {
    pub version: u32,               // 配置版本，用于迁移
    pub general: GeneralConfig,
    pub sync: SyncConfig,
    pub ui: UiConfig,
    pub security: SecurityConfig,
    pub shortcuts: ShortcutMap,
    pub devices: Vec<DeviceInfo>,
    pub encryption_key: Option<EncryptedKey>, // 加密后的主密钥
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    pub language: String,
    pub theme: Theme,
    pub start_with_os: bool,
    pub minimize_to_tray: bool,
    pub check_updates: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncConfig {
    pub enabled: bool,
    pub auto_sync: bool,
    pub relay_url: Option<String>,
    pub p2p_enabled: bool,
    pub encryption_enabled: bool,
    pub conflict_strategy: ConflictStrategy,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SecurityConfig {
    pub master_password_hint: Option<String>,
    pub auto_lock_after: Option<Duration>,
    pub wipe_after_failed_attempts: u32,
}
```

### Encryption（加密工具）
```rust
pub struct Crypto {
    master_key: [u8; 32],  // AES-256
}

impl Crypto {
    pub fn new_with_password(password: &str, salt: &[u8]) -> Result<Self, CryptoError>;
    pub fn encrypt(&self, plaintext: &[u8]) -> Result<Vec<u8>, CryptoError>;
    pub fn decrypt(&self, ciphertext: &[u8]) -> Result<Vec<u8>, CryptoError>;
    pub fn derive_key_from_password(password: &str, salt: &[u8]) -> Result<[u8; 32], CryptoError>;
}
```

## 关键依赖与配置

### Rust（Cargo.toml）
```toml
[dependencies]
serde = { version = "1.0", features = ["derive"] }
serde_json = "1.0"
directories = "5.0"           # 跨平台配置目录
thiserror = "1.0"
aes-gcm = "0.10"              # AES-256-GCM 加密
argon2 = "0.5"                # 密码哈希
base64 = "0.21"
keyring = "2.0"               # 系统密钥库（可选）

[target.'cfg(target_os = "windows")'.dependencies]
winapi = "0.3"                # Windows Credential Manager

[target.'cfg(target_os = "macos")'.dependencies]
security-framework = "3.0"    # macOS Keychain
```

### Go（go.mod）
```
module github.com/yourusername/lanclipboard/config

go 1.21

require (
    github.com/spf13/viper v1.14.0  # 配置管理
    golang.org/x/crypto v0.12.0    # 加密
    github.com/mitchellh/mapstructure v1.5.0
)
```

### 配置迁移策略
当配置结构变更时，使用 `version` 字段进行迁移：

```rust
impl SettingsManager {
    async fn migrate(&mut self, from_version: u32, to_version: u32) -> Result<(), ConfigError> {
        match (from_version, to_version) {
            (0, 1) => self.migrate_0_to_1().await?,
            (1, 2) => self.migrate_1_to_2().await?,
            _ => return Err(ConfigError::UnsupportedMigration),
        }
        self.data.version = to_version;
        Ok(())
    }
}
```

## 数据模型

### EncryptedKey（加密密钥包装）
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EncryptedKey {
    pub algorithm: String,       // "aes-256-gcm"
    pub ciphertext: String,      // Base64 编码的密文
    pub salt: String,            // Base64 编码的盐
    pub iterations: u32,         // KDF 迭代次数（如 PBKDF2/Argon2）
    pub nonce: String,           // GCM nonce
}
```

### Shortcut（快捷键）
```rust
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Shortcut {
    pub modifiers: Modifiers,  // Ctrl/Shift/Alt/Cmd
    pub key: Key,             // A-Z, F1-F12, etc.
}

#[derive(DashMap)]  // 或 HashMap
pub type ShortcutMap = HashMap<Action, Shortcut>;

#[derive(Debug, Clone, Hash, PartialEq, Eq)]
pub enum Action {
    ShowPopup,
    SyncNow,
    ClearHistory,
    LockApp,
    OpenSettings,
}
```

## 测试与质量

### 单元测试
- **配置读写**：测试 `SettingsManager::load` 与 `save` 的原子性
- **加密解密**：测试各种输入（空串、大文本、二进制）的正确性
- **配置迁移**：测试旧版本配置迁移到新版本
- **配置验证**：无效值（负数、超长文本）的拒绝

### 集成测试
- 启动应用，修改设置，重启后确认持久化
- 加密配置文件，确认无密钥无法读取
- 密钥轮换：更改主密码后，旧数据仍可解密

### 安全测试
- 密码强度检查（长度、复杂度）
- 内存安全：使用 `zeroize` 清除内存中的敏感数据
- 权限检查：配置文件系统权限（600 或仅当前用户）

## 常见问题 (FAQ)

**Q: 如何存储主密钥（E2EE 用）？**
A:
1. 用户密码派生（Argon2id）→ 内存中持有，应用生命周期有效
2. 系统密钥库（Windows Credential Manager / macOS Keychain）存储密钥，无需记忆密码
3. 组合方案：密钥存系统密钥库，密码保护密钥的备份导出

**Q: 配置迁移时如何保证不丢失用户设置？**
A: 逐版本迁移，每次只处理相邻版本差。保留旧版本备份（时间戳后缀）并提示。

**Q: 如何支持多配置档案（多用户）？**
A: 当前仅单配置单设备。扩展时可添加 `profile_id` 字段，切换配置目录路径。

**Q: 如何防止配置文件被篡改？**
A: 对配置文件签名（HMAC-SHA256 使用主密钥）。加载时验证签名，失败则回滚到备份。

## 相关文件清单

| 路径 | 用途 |
|------|------|
| `src/schema.rs` | 所有配置结构体定义 |
| `src/manager.rs` | SettingsManager 实现 |
| `src/encryption.rs` | 加密解密、KDF |
| `src/keyring.rs` | 系统密钥库集成 |
| `src/migrations/` | 配置迁移脚本 |
| `tests/config_test.rs` | 配置读写、迁移测试 |
| `tests/security_test.rs` | 加密、密钥管理测试 |
| `fixtures/default_config.json` | 默认配置模板 |

## 变更记录 (Changelog)

### 2026-03-29 - 初始模块文档
- 定义配置管理职责
- 提供 Settings 结构体大纲
- 说明加密方案（AES-256-GCM + Argon2）
- 系统密钥库集成思路

---

*本文档由 Claude Code 生成，遵循"根级简明 + 模块级详尽"策略*
