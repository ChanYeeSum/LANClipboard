# lanclipboard 项目文档

## 项目愿景

lanclipboard 是一个**多端跨平台的剪切板同步软件**，旨在通过快捷键实现鼠标键盘共享，为用户提供无缝的跨设备剪切板体验，特别优化用于编写 PRD（产品需求文档）时的内容收集与整理。

核心目标：
- 跨平台支持：Windows、macOS、Linux
- 实时同步：多设备间剪切板内容即时同步
- 快捷键驱动：快速访问、历史记录、智能粘贴
- PRD 友好：结构化收集、标签管理、快速检索

## 架构总览

采用 **分层模块化架构**，核心逻辑与平台适配分离：

```
┌─────────────────────────────────────────────────────┐
│                    用户界面层                         │
│  系统托盘 | 快捷键监听 | 弹窗菜单 | 设置面板           │
├─────────────────────────────────────────────────────┤
│                    业务逻辑层                         │
│  剪切板管理 | 同步引擎 | 输入控制 | 历史记录 | 标签系统 │
├─────────────────────────────────────────────────────┤
│                    数据层                            │
│  本地存储 | P2P协议 | 加密传输 | 冲突解决             │
├─────────────────────────────────────────────────────┤
│                    平台适配层                         │
│  Windows API | macOS Pasteboard | Linux X11/Wayland │
│  Android JNI + Input Injection (Root/ADB)           │
│  Windows/macOS 输入注入（SendInput/ Quartz/CGEvent）│
└─────────────────────────────────────────────────────┘
```

**核心特性 - 一主多从（Master-Slave/KVM）**：
- **主设备（Master）**：拥有键盘鼠标的物理控制权
- **从设备（Slaves）**：接收主设备的输入事件，可查看剪切板同步
- **角色切换**：任一设备可临时接管为主（热键切换）
- **局域网发现**：自动检测在线设备，支持手动选择主从关系

技术选型：
- **语言**：Rust（性能、跨平台、内存安全）
- **桌面 UI**：Tauri（Rust + Web 技术栈）
- **移动端**：Android 原生 + Rust JNI（共享核心逻辑）
- **通信**：纯局域网 P2P（TCP + mDNS/Bonjour 设备发现）
- **存储**：SQLite（本地持久化）
- **发现协议**：mDNS/zeroconf（同一局域网内设备自动发现）
- **输入注入**：桌面端使用系统原生 API，Android 需 Root 或 ADB 权限

## 模块结构图

```mermaid
graph TD
    A["lanclipboard (根)"] --> B["core"];
    B --> B1["clipboard"];
    B --> B2["sync"];
    B --> B3["input-control"];  <!-- 新增：主从输入控制 -->
    B --> B4["history"];
    B --> B5["prd-tools"];

    A --> C["platforms"];
    C --> C1["windows"];
    C --> C2["macos"];
    C --> C3["linux"];

    A --> D["network"];
    D --> D1["protocol"];
    D --> D2["p2p"];
    D --> D3["discovery"];

    A --> E["ui"];
    E --> E1["tray"];
    E --> E2["popup"];
    E --> E3["settings"];

    A --> F["config"];
    F --> F1["settings-manager"];
    F --> F2["encryption"];

    A --> G["shared"];
    G --> G1["types"];
    G --> G2["utils"];
    G --> G3["constants"];

    A --> H["mobile"];
    H --> H1["android"];
    H --> H2["jni-bridge"];

    click B "./core/CLAUDE.md" "查看 core 模块文档"
    click C "./platforms/CLAUDE.md" "查看 platforms 模块文档"
    click D "./network/CLAUDE.md" "查看 network 模块文档"
    click E "./ui/CLAUDE.md" "查看 ui 模块文档"
    click F "./config/CLAUDE.md" "查看 config 模块文档"
    click G "./shared/CLAUDE.md" "查看 shared 模块文档"
    click H "./mobile/CLAUDE.md" "查看 mobile 模块文档"
```

## 模块索引

| 模块 | 路径 | 语言 | 职责 | 入口 | 测试 |
|------|------|------|------|------|------|
| **core** | `core/` | Rust | 剪切板管理、同步引擎、**主从控制**、历史记录、PRD工具 | `lib.rs` | `tests/` |
| **platforms** | `platforms/` | Rust | 桌面端剪切板 API + **输入注入**（Windows/macOS/Linux） | `mod.rs` | 各平台测试 |
| **network** | `network/` | Rust | P2P 同步协议、局域网设备发现、**控制消息转发** | `protocol.rs` | 协议测试 |
| **ui** | `ui/` | Tauri/React | 系统托盘、弹窗、设置界面 | `src/main.tsx` | Jest/Testing Library |
| **config** | `config/` | Rust | 配置管理、加密、数据安全 | `settings.rs` | 配置测试 |
| **shared** | `shared/` | Rust | 公共类型、工具函数、常量 | `mod.rs` | 工具测试 |
| **mobile** | `mobile/` | Rust + Android (Java/Kotlin) | Android 端剪切板同步 + **输入注入（需 Root/ADB）** | `app/src/main/` | Android 测试框架 |

## 运行与开发

### 开发环境要求

- **Rust 工具链**：`rustup`、`cargo`（建议 nightly 以支持 android）
- **Node.js**：>= 18.x（Tauri UI 依赖）
- **桌面平台 SDK**：Windows SDK / Xcode Command Line Tools / GTK
- **Android 开发环境**（移动端）：
  - Android SDK（API level 24+）
  - Android NDK（用于 Rust JNI 编译）
  - JDK 17+
  - Android Studio（推荐）

### 构建命令

```bash
# 核心库（供各平台引用）
cargo build --lib

# 桌面端开发构建
cargo build --debug  # 仅核心
# 或
npm run tauri dev    # 完整桌面应用

# Android 构建（在 mobile 目录）
cd mobile
cargo ndk -t armeabi-v7a -t arm64-v8a -t x86 -t x86_64 build --release
# 或通过 Android Studio 构建

# 发布构建
cargo build --release
```

### 运行应用

```bash
# 桌面端（Tauri）
npm run tauri dev

# Android 应用
cd mobile
cargo install android-gen
android-gen run  # 构建并安装到设备/模拟器
```

## 测试策略

- **单元测试**：核心业务逻辑、工具函数
- **集成测试**：剪切板读写、同步流程、配置加载
- **平台测试**：各操作系统实际环境验证
- **端到端测试**：模拟多端同步场景
- **性能测试**：大量历史记录下的响应时间

推荐测试框架：
- Rust: `cargo test` + `insta` (快照) + `mockall`
- JavaScript/React: `jest` + `@testing-library`
- Android: `JUnit4/5` + `Espresso` + `Mockito`
- 端到端: `playwright`（桌面端）+ `Appium`（移动端）

## 编码规范

### Rust
- 遵循 `rustfmt` 格式化
- `clippy` 所有警告
- 文档注释 `///` 用于公共 API
- 错误处理使用 `thiserror` 或 `anyhow`
- unsafe 代码必须附带详细注释说明理由
- 跨平台抽象使用 trait 而非条件编译（cfg）

### JavaScript/TypeScript (Tauri UI)
- `eslint` + `prettier`
- TypeScript 严格模式
- React 组件使用函数式 + Hooks
- 状态管理：Zustand 或 Redux Toolkit

### Android (Java/Kotlin + JNI)
- Kotlin 优先（Java 也可），遵循 Google Kotlin Style Guide
- JNI 层保持薄封装：业务逻辑在 Rust，Android 仅处理 UI 和生命周期
- 异常处理：JNI 调用必须捕获并转换为 Rust Result
- ProGuard/R8 规则保留 JNI 符号

### 通用
- Git 提交：Conventional Commits (`feat:`, `fix:`, `docs:`)
- PRD 文档：使用 `.spec-workflow` 模板
- 分支策略：`main` + `feat/*` 分支
- API 设计：遵循语义化版本（SemVer）

## AI 使用指引

- **架构设计**：在 `docs/architecture/` 记录决策原因与替代方案
- **PRD 编写**：使用 `product-template.md` 规范需求文档
- **代码生成**：优先基于 `CLAUDE.md` 中的接口定义生成实现
- **测试辅助**：利用 `tests/` 目录结构生成测试骨架

## 变更记录 (Changelog)

### 2026-03-29 - 初始架构规划
- 创建项目根级 CLAUDE.md
- 定义 7 个核心模块及其职责（含新增 `mobile` 和 `input-control`）
- 添加 Mermaid 架构图（可点击导航）
- 技术选型：Rust + Tauri + 纯局域网 P2P + Android 移动端

### 2026-03-29 - 一主多从架构设计
- 架构转向 Master-Slave（KVM）模式，主设备键盘鼠标可控制所有从设备
- 新增 `core/input_control` 模块：角色管理、输入事件捕获与分发
- `network` 协议新增 `SetMaster`、`InputEvent`、`InputAck` 消息
- `platforms` 增加 `InputInjector` trait，各桌面平台实现输入注入
- `mobile` 支持 Android Slave 模式（Root/ADB 限制）
- 配置新增 `role` 选项（`master`/`slave`/`standalone`、热键切换）

---

*本文档由 Claude Code 生成，遵循"根级简明 + 模块级详尽"策略*
