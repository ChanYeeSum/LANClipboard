[根目录](../../CLAUDE.md) > [core](../) > **platforms**

# platforms 模块

## 模块职责

`platforms` 提供**操作系统级别的剪切板适配与输入注入**，封装各平台的本地 API，为 `core/clipboard` 和 `core/input_control` 提供统一的接口实现。这是 lanclipboard 实现"跨平台"和"主从控制"的关键模块。

支持的平台：
- **Windows**：Win32 API (`user32.dll`) - `OpenClipboard`/`GetClipboardData`/`SetClipboardData` + `SendInput`（输入注入）
- **macOS**：AppKit Pasteboard - `NSPasteboard` 类 + `CGEvent`（输入注入）
- **Linux**：X11（Xlib/XCB）或 Wayland（wl-clipboard protocol）+ `XTestFakeInput`/`uinput`（输入注入）
- **Android**：通过 JNI 桥接在 `mobile/` 单独实现（需 Root 或 ADB）

## 入口与启动

### Rust + Tauri 方案
```
platforms/
├── Cargo.toml
├── src/
│   ├── lib.rs
│   ├── windows.rs
│   ├── macos.rs
│   ├── linux.rs
│   └── mod.rs      # Feature flag 选择平台实现
└── tests/
    └── platform_test.rs
```

### Go 方案
```
platforms/
├── go.mod
├── windows/
│   ├── clipboard_win.go   // #cgo LDFLAGS: -luser32
│   └── clipboard_win_test.go
├── macos/
│   ├── clipboard_darwin.go  // 使用 CGO 调用 AppKit
│   └── clipboard_darwin_test.go
├── linux/
│   ├── clipboard_x11.go
│   ├── clipboard_wayland.go
│   └── clipboard_linux_test.go
└── clipboard.go  // 接口定义 + 条件编译选择
```

## 对外接口

各平台实现统一接口 `ClipboardProvider`（在 `core/clipboard` 中定义）。

示例（Rust trait）：
```rust
// 在 core/clipboard.rs 中定义
pub trait ClipboardProvider: Send + Sync {
    fn get_text(&self) -> Result<String, ClipboardError>;
    fn set_text(&self, text: &str) -> Result<(), ClipboardError>;
    fn get_image(&self) -> Result<Option<ImageData>, ClipboardError>;
    fn set_image(&self, image: &ImageData) -> Result<(), ClipboardError>;
    fn has_text(&self) -> Result<bool, ClipboardError>;
    fn has_image(&self) -> Result<bool, ClipboardError>;
    fn clear(&self) -> Result<(), ClipboardError>;
    fn supported_formats(&self) -> Result<Vec<ClipboardFormat>, ClipboardError>;
}
```

`platforms` 模块提供该接口的**平台特定实现**。

## 平台实现细节

### Windows（Win32 API）
- **剪切板 API**：
  - `OpenClipboard(hwnd)` - 打开剪切板
  - `CloseClipboard()` - 关闭
  - `GetClipboardData(CF_TEXT/CF_UNICODETEXT/CF_BITMAP)` - 读取
  - `SetClipboardData(CF_UNICODETEXT, hMem)` - 写入
  - `EmptyClipboard()` - 清空
- **输入注入 API**：
  - `SendInput(cInputs, pInputs, cbSize)` - 注入键盘鼠标事件
  - `INPUT` 结构体：`INPUT_KEYBOARD`、`INPUT_MOUSE`
  - 虚拟键码：`VK_A` ~ `VK_Z`、`VK_LBUTTON`、`VK_RBUTTON` 等
- **注意事项**：
  - 需要 `user32.dll`，通常已链接
  - 某些应用（如游戏、 elevated 权限应用）会忽略注入事件
  - 可能触发反作弊/安全软件警告

### macOS（NSPasteboard + CGEvent）
- **剪切板**（Objective-C / Swift 桥接）：
  ```objc
  NSPasteboard *pb = [NSPasteboard generalPasteboard];
  NSString *text = [pb stringForType:NSPasteboardTypeString];
  [pb clearContents];
  [pb setString:text forType:NSPasteboardTypeString];
  ```
- **输入注入**（Core Graphics）：
  ```objc
  // 键盘事件
  CGEventRef key_down = CGEventCreateKeyboardEvent(NULL, (CGKeyCode)kVK_ANSI_A, true);
  CGEventPost(kCGHIDEventTap, key_down);
  CFRelease(key_down);

  // 鼠标移动
  CGEventRef mouse_move = CGEventCreateMouseEvent(
      NULL, kCGEventMouseMoved, CGPointMake(x, y), kCGMouseButtonLeft
  );
  CGEventPost(kCGHIDEventTap, mouse_move);
  ```
- **注意事项**：
  - macOS 10.14+ 需要"辅助功能"权限（Accessibility）
  - 需在 `Info.plist` 声明 `NSAppleEventsUsageDescription`
  - 使用 Tauri 需配置 `tauri.conf.json` 的 `allowlist` 和 `security`
  - CGEventPost 注入的事件可能被部分应用忽略

### Linux（X11 + Wayland）

#### 剪切板（X11）
- 使用 Xlib 或 XCB：
  ```c
  XOpenDisplay(NULL);
  XGetWindowProperty(display, XA_PRIMARY, ...); // 读取 PRIMARY
  XSetSelectionOwner(display, window, XA_PRIMARY, CurrentTime); // 监听
  ```
- 注意：X11 有 PRIMARY（鼠标选中）和 CLIPBOARD（Ctrl+C）两个缓冲区

#### 剪切板（Wayland）
- 使用 `wl-clipboard` protocol 的客户端库（如 `wl-clipboard-rs`）
- 通过 `zwlr_data_control_manager_v1` 接口读写
- 注意：需要运行 `wayland` 会话，否则 fallback 到 X11 兼容层（XWayland）

#### 输入注入（X11 - 仅 XTest 扩展）
```c
// 键盘事件
XTestFakeKeyEvent(display, keycode, true, CurrentTime);   // 按下
XTestFakeKeyEvent(display, keycode, false, CurrentTime); // 抬起
XFlush(display);

// 鼠标移动
XTestFakeMotionEvent(display, -1, x, y, CurrentTime);
XFlush(display);
```
- 需要 XTest 扩展（大多数发行版默认启用）
- 需有 X server 访问权限（同用户会话）

#### 输入注入（Wayland - 限制）
- Wayland 安全性设计**禁止**应用直接注入输入到其他应用
- 仅可通过 `input-method` 协议发送文本（非通用键鼠事件）
- **结论**：Wayland 下主从 KVM 功能不可用，需降级到文本剪切板同步

### 多平台实现选择

**Rust 中通过 feature flag 编译**：
```rust
#[cfg(target_os = "windows")]
mod platform_impl {
    pub use windows::WindowsClipboard as ClipboardProvider;
}

#[cfg(target_os = "macos")]
mod platform_impl {
    pub use macos::MacOSClipboard as ClipboardProvider;
}

#[cfg(all(unix, not(target_os = "macos")))]
mod platform_impl {
    pub use linux::LinuxClipboard as ClipboardProvider;
}

// 导出为统一类型
pub type PlatformClipboard = platform_impl::ClipboardProvider;
```

**Go 中使用 build tags**：
```go
// +build windows

package platforms

import "syscall"
// Windows 实现
```

```go
// +build darwin

package platforms

import "C"
// macOS 实现
```

## 关键依赖与配置

### Rust（Cargo.toml）
```toml
[dependencies]
thiserror = "1.0"
winapi = { version = "0.3", features = ["winuser"], optional = true }  # Windows
objc = { version = "0.2", optional = true }                         # macOS
cocoa = { version = "0.4", optional = true }                       # macOS
wayland-client = { version = "0.31", optional = true }             # Linux Wayland
x11 = { version = "2.0", optional = true }                         # Linux X11

[features]
default = []
windows = ["winapi"]
macos = ["objc", "cocoa"]
linux = ["wayland-client", "x11"]
```

### Go（go.mod）
```
// 无第三方依赖，全部标准库 + CGO
```

### 平台检测
- **编译时**：通过 `#[cfg]` 或 `// +build` 选择实现
- **运行时**：`std::env::consts::OS` (Rust) 或 `runtime.GOOS` (Go)

## 测试与质量

### 单元测试（模拟平台 API）
- **Windows**：Mock `user32.dll` 函数（使用 `winapi` 的模拟桩）
- **macOS**：使用 Objective-C 运行时模拟 `NSPasteboard`
- **Linux**：启动 Xvfb（虚拟 X server）进行集成测试

### 集成测试（真实平台）
- 在虚拟机或 CI 的不同操作系统上运行
- 测试读写各种格式（纯文本、富文本、图片）
- 测试异常场景：剪切板被其他应用占用、权限拒绝

### 性能测试
- 读写吞吐量（大文本 > 1MB）
- 监听延迟（从剪切板更新到通知）
- 内存泄漏（长时间运行）

## 常见问题 (FAQ)

**Q: 如何同时支持 X11 和 Wayland？**
A: 在 Linux 上运行时检测 `WAYLAND_DISPLAY` 环境变量：
- 若存在 `WAYLAND_DISPLAY`，使用 Wayland 实现
- 否则尝试 X11（或提示用户安装 XWayland）

**Q: 如何在不支持的操作系统上优雅降级？**
A: 在 `core/clipboard` 中提供 `NoOpClipboard` 实现，返回 `Unsupported` 错误，上层决定是否禁用功能。

**Q: 如何处理大文件（图片、富文本）？**
A: 各平台 API 通常支持 `CF_DIB`（Windows）、`NSPasteboardTypeTIFF`（macOS）、`image/png`（Linux）。需注意内存拷贝成本。

**Q: 如何监听系统剪切板变化？**
A:
- Windows：`SetClipboardViewer` 或 `AddClipboardFormatListener`
- macOS：`NSPasteboardChangedCount` 轮询 或 `NSPasteboard` notifications
- Linux：选择所有权（X11 `SetSelectionOwner` + `SelectionRequest` 事件，Wayland `wl_data_device`）

## 相关文件清单

| 路径 | 用途 |
|------|------|
| `src/windows.rs` | Windows 剪切板 + `SendInput` 注入 |
| `src/macos.rs` | macOS Pasteboard + `CGEvent` 注入 |
| `src/linux.rs` | Linux X11/Wayland 剪切板 + XTest 注入 |
| `src/input.rs`  | `InputInjector` trait 定义与平台实现 |
| `src/mod.rs` | 条件编译选择具体实现 |
| `tests/platform_test.rs` | 各平台读写测试 |
| `tests/input_injection_test.rs` | 输入注入测试（需真人验证）|

## 常见问题 (FAQ)

**Q: 输入注入会触发反作弊/安全软件吗？**
A:
- **Windows**：部分反作弊软件（如 Easy Anti-Cheat、BattlEye）会检测 `SendInput` 并封禁。建议仅用于开发工具/PRD 场景，避免游戏。
- **macOS**：辅助功能权限是必须的；Gatekeeper 可能警告。需引导用户信任。
- **Linux**：X11 下安全；Wayland 下不可用，用户体验降级。

**Q: 如何同时支持 X11 和 Wayland？**
A: 在 Linux 上运行时检测 `WAYLAND_DISPLAY` 环境变量：
- 若存在 `WAYLAND_DISPLAY`，使用 Wayland 实现（仅剪切板，无输入注入）
- 否则尝试 X11（或提示用户安装 XWayland）

**Q: 如何在不支持的操作系统上优雅降级？**
A: 在 `core/clipboard` 和 `core/input_control` 中提供 `NoOp` 实现，返回 `Unsupported` 错误，上层决定是否禁用功能。

**Q: 如何处理大文件（图片、富文本）？**
A: 各平台 API 通常支持 `CF_DIB`（Windows）、`NSPasteboardTypeTIFF`（macOS）、`image/png`（Linux）。需注意内存拷贝成本。

**Q: 如何监听系统剪切板变化？**
A:
- Windows：`SetClipboardViewer` 或 `AddClipboardFormatListener`
- macOS：`NSPasteboardChangedCount` 轮询 或 `NSPasteboard` notifications
- Linux：选择所有权（X11 `SetSelectionOwner` + `SelectionRequest` 事件，Wayland `wl_data_device`）

**Q: Android 端如何实现输入注入？**
A: 需 Root 权限或 ADB 调试模式：
- **Root**：直接写入 `/dev/input/event*`（使用 `uinput`）
- **ADB**：通过 `adb shell input text/keyevent` 命令（延迟高）
- 无 Root/ADB 时仅支持剪切板同步（KVM 功能不可用）

## 变更记录 (Changelog)

### 2026-03-29 - 初始模块文档
- 定义平台适配接口与实现策略
- 说明 Windows/macOS/Linux 的 API 选型
- 提供 feature flag 与 build tag 配置示例

### 2026-03-29 - 主从输入注入支持
- 增加 `InputInjector` trait 定义
- 实现 Windows `SendInput`、macOS `CGEvent`、Linux `XTestFake*`
- 限制：Wayland 不支持注入、Android 需 Root/ADB（在 `mobile/` 实现）
- 更新 FAQ 与常见平台限制

---

*本文档由 Claude Code 生成，遵循"根级简明 + 模块级详尽"策略*
