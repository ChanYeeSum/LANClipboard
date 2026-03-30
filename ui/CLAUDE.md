[根目录](../../CLAUDE.md) > **ui**

# ui 模块

## 模块职责

`ui` 是 lanclipboard 的**用户界面层**，负责与用户交互的各个视觉组件，提供直观的操作入口。

子模块：
- **tray**：系统托盘图标、右键菜单、通知气泡
- **popup**：剪切板历史弹窗（快速检索与点击粘贴）
- **settings**：全局设置面板（账户、同步、快捷键、主题）

技术选型：
- **Rust 生态**：Tauri（后端 Rust + 前端 Web 技术）
- **Node.js 生态**：Electron（JS/TS 全栈）
- 本模块按所选框架实现前端代码

## 入口与启动

### Tauri 结构
```
ui/
├── src-tauri/
│   ├── Cargo.toml
│   ├── src/
│   │   ├── main.rs         # Tauri 应用入口
│   │   ├── cmd/            # 暴露给前端的命令
│   │   └── tray.rs         # 托盘逻辑
│   └── icons/              # 各平台图标资源
├── src/                    # React/Vue/Svelte 前端
│   ├── App.tsx
│   ├── components/
│   │   ├── TrayIcon.tsx   # 实际上 Tauri 原生托盘
│   │   ├── HistoryPopup.tsx
│   │   ├── SettingsPanel.tsx
│   │   └── ShortcutsHelp.tsx
│   ├── pages/
│   │   └── SettingsPage.tsx
│   └── styles/
└── package.json
```

### Electron 结构
```
ui/
├── package.json
├── electron.js             # Electron 主进程入口
├── src/
│   ├── main/
│   │   └── index.js        # 主进程逻辑（托盘、快捷键）
│   └── renderer/
│       ├── App.tsx
│       ├── components/
│       │   ├── HistoryPopup.tsx
│       │   └── SettingsWindow.tsx
│       └── index.html
└── build/                  # 构建配置
```

## 对外接口

### Tauri 命令（暴露给前端）

在 `src-tauri/src/cmd/` 定义：

```rust
#[tauri::command]
async fn get_history(
    state: State<Arc<HistoryManager>>,
    limit: Option<usize>,
) -> Result<Vec<ClipboardItem>, Error> {
    let items = state.search("", &[]);
    Ok(if let Some(limit) = limit {
        items.into_iter().take(limit).collect()
    } else {
        items
    })
}

#[tauri::command]
async fn set_shortcut(
    state: State<Arc<SettingsManager>>,
    action: String,
    shortcut: Shortcut,
) -> Result<(), Error> {
    state.set_shortcut(action, shortcut).await?;
    Ok(())
}

#[tauri::command]
fn show_popup() -> Result<(), Error> {
    // 通过事件触发前端显示弹窗
    let window = tauri::Window::current();
    window.emit("show-popup", ())?;
    Ok(())
}
```

### Electron IPC 通信

```javascript
// main/index.js
ipcMain.handle('get-history', async (event, limit) => {
  return await core.getHistory(limit);
});

ipcMain.on('set-shortcut', (event, { action, shortcut }) => {
  settings.setShortcut(action, shortcut);
});
```

## 界面设计

### 1. 系统托盘（Tray）
- **图标**：根据平台显示不同尺寸与风格（Win/macOS/Linux）
- **左键点击**：显示主弹窗（历史记录）
- **右键菜单**：
  - 同步状态（显示已连接设备数）
  - 暂停/恢复同步
  - 打开设置
  - 关于
  - 退出

### 2. 历史记录弹窗（Popup）
- **尺寸**：可配置（建议 600x400px）
- **布局**：
  - 顶部：搜索框 + 清空按钮
  - 左侧：标签过滤栏
  - 右侧主列表：卡片式展示 preview + 时间 + 标签
- **交互**：
  - `Enter` 或 双击：粘贴到当前活动窗口
  - `Ctrl+Enter`：复制到剪切板但不触发粘贴
  - 右键菜单：复制、删除、添加标签、固定在顶部
- **快捷键**：
  - `Ctrl+Shift+V`：打开弹窗（可配置）
  - `Esc`：关闭
  - `↑/↓`：上下选择
  - `Ctrl+P`：切换固定标签

### 3. 设置面板（Settings）
- **标签页**：
  1. 通用：开机自启、语言、主题（亮/暗/跟随系统）
  2. 同步：设备列表、连接状态、端到端加密密钥
  3. 快捷键：各操作快捷键绑定（可视化录制）
  4. 隐私：自动清理（X天前的）、排除应用白名单
- **表单**：实时保存，防丢失提示

### 4. PRD 辅助面板（可选）
- 快速模板插入（需求模板、用户故事）
- 批量标记、导出为 Markdown

## 关键依赖与配置

### Tauri（package.json）
```json
{
  "name": "lanclipboard-ui",
  "version": "0.1.0",
  "scripts": {
    "dev": "vite",
    "build": "vite build",
    "tauri": "tauri"
  },
  "dependencies": {
    "react": "^18.2.0",
    "react-dom": "^18.2.0",
    "@tauri-apps/api": "^1.0"
  },
  "devDependencies": {
    "@tauri-apps/cli": "^1.0",
    "vite": "^4.0",
    "typescript": "^5.0"
  }
}
```

```toml
# src-tauri/Cargo.toml
[package]
name = "lanclipboard-ui"
version = "0.1.0"

[dependencies]
tauri = { version = "1.0", features = ["system-tray"] }
serde = "1.0"
tokio = "1.0"
lanclipboard-core = { path = "../../core" }  # 本地路径依赖

[features]
default = ["system-tray"]
```

### Electron（package.json）
```json
{
  "name": "lanclipboard-ui",
  "version": "0.1.0",
  "main": "electron.js",
  "scripts": {
    "start": "react-scripts start",
    "build": "react-scripts build",
    "electron": "electron .",
    "electron-dev": "concurrently \"npm start\" \"wait-on http://localhost:3000 && electron .\""
  },
  "dependencies": {
    "react": "^18.2.0",
    "react-dom": "^18.2.0"
  },
  "devDependencies": {
    "electron": "^25.0",
    "concurrently": "^8.0",
    "wait-on": "^7.0"
  }
}
```

## 测试与质量

### 单元测试
- **组件测试**：使用 Testing Library 测试渲染与交互
- **状态管理**：测试 Redux/Zustand store 的 action
- **快捷键**：模拟键盘事件触发命令

### E2E 测试（推荐 Playwright）
```typescript
test('打开设置面板并修改主题', async ({ page }) => {
  await page.click('[aria-label="Open Settings"]');
  await page.selectOption('select#theme', 'dark');
  await page.click('button#save');
  expect(await page.evaluate(() => localStorage.getItem('theme'))).toBe('dark');
});
```

### 可访问性
- 键盘导航支持（Tab/Enter/Esc）
- ARIA 标签与角色
- 高对比度主题

## 常见问题 (FAQ)

**Q: 托盘图标在不同平台尺寸？**
A:
- Windows：16x16 和 32x32 .ico 文件（多尺寸打包）
- macOS：16x16 到 1024x1024 .icns（系统自动缩放）
- Linux：24x24 或 32x32 .png（根据桌面环境）

**Q: 如何实现全局快捷键？**
A:
- **Tauri**：`tauri::GlobalShortcutManager` 注册系统热键
- **Electron**：`globalShortcut.register('CommandOrControl+Shift+V', callback)`
注意：Linux 下部分桌面可能不支持，需降级提示。

**Q: 弹窗如何置于顶层并获取焦点？**
A:
- Tauri：`window.setAlwaysOnTop(true)` + `window.requestFocus()`
- Electron：`mainWindow.setAlwaysOnTop(true)` + `mainWindow.focus()`

**Q: 如何避免权限问题（辅助功能/无障碍）？**
A:
- macOS 需引导用户开启"辅助功能"权限（用于全局快捷键与模拟粘贴）
- Windows 需 UIAccess 权限或以管理员运行（高权限捕获输入）
- 首次启动检测权限，提供引导链接

## 相关文件清单

| 路径 | 用途 |
|------|------|
| `src-tauri/src/main.rs` | Tauri 主入口 |
| `src-tauri/src/tray.rs` | 托盘管理 |
| `src-tauri/src/cmd/` | 暴露给前端的命令 |
| `src/components/TrayIcon.tsx` | （电子）托盘界面替代 |
| `src/components/HistoryPopup.tsx` | 历史弹窗组件 |
| `src/components/SettingsPanel.tsx` | 设置面板 |
| `electron.js` | Electron 主进程 |
| `src/main/index.js` | Electron 主进程逻辑 |

## 变更记录 (Changelog)

### 2026-03-29 - 初始模块文档
- 定义 UI 层三个子模块职责
- 提供 Tauri/Electron 结构示例
- 详细说明界面设计与交互逻辑

---

*本文档由 Claude Code 生成，遵循"根级简明 + 模块级详尽"策略*
