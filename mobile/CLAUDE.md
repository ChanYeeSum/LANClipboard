[根目录](../../CLAUDE.md) > **mobile**

# mobile 模块

## 模块职责

`mobile` 负责 lanclipboard 的 **Android 移动端实现**，通过 Rust JNI 与 Java/Kotlin 混合编程，复用核心业务逻辑，实现移动端剪切板同步与（受限的）主从控制功能。

功能细分：
- **android**：Android 应用工程（Kotlin/Java UI + 生命周期管理）
- **jni-bridge**：Rust 与 Android 之间的 JNI 桥接层（薄封装）
- **clipboard-android**：Android 剪切板 API 适配（ClipboardManager）
- **service**：Android Foreground Service（保持网络连接与后台同步）
- **ui**：移动端界面（设备列表、设置、历史记录）

**主从架构说明（Android 限制）**：
- Android 可作为 **Slave（从设备）** 接收主设备的输入事件（需要 Root 或 ADB）
- Android 作为 **Master** 时，只能控制其他设备，但无法向自己注入输入（系统限制）
- 无 Root/ADB 时，仅支持剪切板同步，KVM 功能不可用

## 入口与启动

### 项目结构（Android + Rust）

```
mobile/
├── build.rs                    # Rust build script (Android NDK 配置)
├── Cargo.toml                  # Rust library (jni-bridge)
├── src/
│   ├── lib.rs                 # JNI 导出入口
│   ├── jni_bridge.rs          # JNI 函数声明与转换
│   └── android_platform.rs    # Android 平台扩展（推送通知等）
├── app/                       # Android 应用（Kotlin/Java）
│   ├── build.gradle.kts
│   └── src/main/
│       ├── java/com/lanclipboard/
│       │   ├── MainActivity.kt
│       │   ├── ClipboardService.kt  # Foreground Service
│       │   ├── LanClipboardApplication.kt
│       │   └── ui/
│       │       ├── MainFragment.kt
│       │       ├── DeviceListFragment.kt
│       │       └── SettingsFragment.kt
│       ├── res/                        # Android 资源
│       └── AndroidManifest.xml
├── gradle/
└── settings.gradle.kts
```

### 启动流程

1. **Android 应用启动**：`MainActivity.onCreate()` → 初始化 Rust 库
2. **加载 Rust 库**：`System.loadLibrary("lanclipboard_jni")`
3. **Foreground Service**：启动 `ClipboardService` 保持长连接
4. **设备发现**：启动 mDNS 发现，监听 `_lanclipboard._tcp` 服务
5. **连接对端**：用户选择设备后建立 P2P TCP 连接
6. **剪切板监听**：注册 `ClipboardManager.OnPrimaryClipChangedListener`

### Rust 初始化（JNI）

```rust
// src/lib.rs
#[no_mangle]
pub extern "C" fn JNI_OnLoad(vm: JavaVM, _: *mut std::ffi::c_void) -> jint {
    // 初始化 Rust 全局运行时（tokio）
    runtime::init();
    // 返回 JVM 版本
    jni::JNI_VERSION_1_6
}

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_LanClipboardApplication_initRust(
    env: JNIEnv,
    _: JClass,
    app_context: jobject,
) {
    // 传递 Android Context 到 Rust
    let ctx = AndroidContext::new(env, app_context);
    shared::global_context::set_android_context(ctx);
}
```

## 对外接口

### Kotlin/Java API（app 层调用）

```kotlin
class LanClipboardSDK(private val context: Context) {
    // 初始化
    external fun initRust(context: Context)

    // 角色控制
    external fun setRole(mode: String): Result<Unit>  // "master" | "slave" | "standalone"
    external fun getRole(): String
    external fun toggleRole(): Result<Unit>

    // 开始/停止同步
    external fun startSync(): Result<Unit>
    external fun stopSync(): Result<Unit>

    // 获取本设备信息
    external fun getLocalDeviceId(): String

    // 发现设备
    external fun startDiscovery(): Result<List<PeerInfo>>
    external fun stopDiscovery()

    // 连接设备
    external fun connectTo(deviceId: String): Result<Unit>
    external fun disconnectFrom(deviceId: String)

    // 剪切板操作
    external fun setText(text: String): Result<Unit>
    external fun getText(): Result<String>

    // 输入注入（仅 Master 有效，且需要 Root/ADB）
    external fun injectInputEvent(event: InputEvent): Result<Unit>

    // 事件监听（Callback）
    external fun setEventListener(listener: EventListener): Result<Unit>
}

interface EventListener {
    fun onRoleChanged(newRole: String)
    fun onPeerConnected(device: PeerInfo)
    fun onPeerDisconnected(deviceId: String)
    fun onClipboardReceived(text: String, from: String)
    fun onInputEventReceived(event: InputEvent, from: String)  // Slave 收到输入事件
    fun onError(error: String)
}
```

### JNI 桥接层（Rust）

```rust
// src/jni_bridge.rs
pub struct JniEnv<'a> {
    env: &'a JNIEnv<'a>,
}

impl JniEnv<'_> {
    // Java 字符串 -> Rust String
    fn java_string_to_rust(&self, s: JString) -> Result<String, JniError> { ... }

    // Rust String -> Java 字符串
    fn rust_string_to_java(&self, s: &str) -> Result<JString, JniError> { ... }

    // 转换 PeerInfo 到 Java 对象
    fn peer_info_to_java(&self, info: &PeerInfo) -> Result<JObject, JniError> { ... }
}

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_startSync(
    env: JNIEnv,
    _: JClass,
    sdk_ptr: jlong,
) -> jboolean {
    // 调用 Rust core::sync::SyncEngine::start()
}

#[no_mangle]
pub extern "C" fn Java_com_lanclipboard_sdk_LanClipboardSDK_setText(
    env: JNIEnv,
    _: JClass,
    sdk_ptr: jlong,
    j_text: JString,
) -> jboolean {
    // 设置剪切板
}
```

## 关键依赖与配置

### Rust 依赖（Cargo.toml - mobile 子模块）

```toml
[lib]
name = "lanclipboard_jni"
crate-type = ["cdylib"]  # JNI 需要 cdylib

[dependencies]
jni = "0.21"              # JNI bindings
tokio = { version = "1.0", features = ["rt-multi-thread", "sync", "time"] }
shared = { path = "../../shared" }  # 共享类型
core = { path = "../../core" }
network = { path = "../../network" }
platforms = { path = "../platforms" }  # 复用 platforms 中的 Android 实现（需启用 android feature）
thiserror = "1.0"
log = "0.4"
android_logger = "0.13"   # Android 日志
```

### Android 依赖（app/build.gradle.kts）

```kotlin
android {
    compileSdk = 35
    defaultConfig {
        applicationId = "com.lanclipboard"
        minSdk = 24  // Android 7.0+
        targetSdk = 35
        ndk {
            abiFilters += listOf("armeabi-v7a", "arm64-v8a", "x86", "x86_64")
        }
    }
    externalNativeBuild {
        cmake {
            path = file("../../src/android/CMakeLists.txt")
            version = "3.22.1"
        }
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.13.0")
    implementation("androidx.appcompat:appcompat:1.7.0")
    implementation("com.google.android.material:material:1.12.0")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.0")
}
```

### NDK 配置（android/build.gradle.kts 或 CMakeLists.txt）

```cmake
cmake_minimum_required(VERSION 3.22.1)
project("lanclipboard_jni")

set(CMAKE_CXX_STANDARD 17)

# 查找预构建的 Rust 库
find_library(LOG log)

add_library(lanclipboard_jni SHARED IMPORTED)
set_target_properties(lanclipboard_jni PROPERTIES
    IMPORTED_LOCATION ${CMAKE_SOURCE_DIR}/../../../target/${ANDROID_ABI}/liblanclipboard_jni.so
)

target_link_libraries(lanclipboard_jni ${LOG})
```

## 数据模型

### Android 侧模型（Kotlin）

```kotlin
data class PeerInfo(
    val id: String,           // UUID
    val name: String,         // 设备别名
    val platform: String,     // "android" | "windows" | "macos" | "linux"
    val address: String,      // IP:Port
    val lastSeen: Long,       // epoch millis
    val capabilities: Capabilities
)

data class Capabilities(
    val supportsImages: Boolean,
    val maxItemSize: Int,
    val version: String
)
```

### Rust 侧模型（与 shared 模块复用）

```rust
// shared/src/types.rs 已定义，JNI 层负责转换
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: DeviceId,
    pub name: String,
    pub platform: Platform,
    pub address: SocketAddr,
    pub capabilities: Capabilities,
    pub last_seen: DateTime<Utc>,
}
```

## Android 特殊考虑

### 后台服务与省电策略

Android 需使用 **Foreground Service** 保持网络长连接：

```kotlin
class ClipboardService : Service() {
    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val notification = createNotification()
        startForeground(NOTIFICATION_ID, notification)
        sdk.startSync()
        return START_STICKY
    }
}
```

**AndroidManifest.xml** 权限与组件：

```xml
<uses-permission android:name="android.permission.INTERNET" />
<uses-permission android:name="android.permission.ACCESS_NETWORK_STATE" />
<uses-permission android:name="android.permission.FOREGROUND_SERVICE" />
<uses-permission android:name="android.permission.POST_NOTIFICATIONS" /> <!-- API 33+ -->

<application>
    <service
        android:name=".ClipboardService"
        android:foregroundServiceType="connectedDevice"
        android:exported="false" />
</application>
```

### 剪切板监听

Android 剪切板变更监听需在主线程注册：

```kotlin
val clipboard = getSystemService(CLIPBOARD_SERVICE) as ClipboardManager
val listener = ClipboardManager.OnPrimaryClipChangedListener {
    val clip = clipboard.primaryClip
    if (clip != null && clip.itemCount > 0) {
        val text = clip.getItemAt(0).coerceToText(context).toString()
        sdk.setText(text)  // 触发同步
    }
}
clipboard.addPrimaryClipChangedListener(listener)
```

### 网络权限与 Wi-Fi 锁定

- 需 `ACCESS_WIFI_STATE` 和 `CHANGE_WIFI_MULTICAST_STATE` 以支持 mDNS
- 使用 `WifiManager.MulticastLock` 确保 mDNS 包可达
- 处理 Wi-Fi 休眠：`WifiManager.WifiLock`（可选）

### 输入注入（Android - 受限）

Android 系统默认**禁止**应用向其他应用注入输入事件（安全机制）。若需 KVM 功能，必须满足以下之一：

**方案 1：Root 权限（推荐）**
- 使用 `uinput` 内核模块：`/dev/input/uinput` 或 `/dev/input/event*`
- Rust 实现：调用 `libc::open()` + `ioctl` 写入 `input_event` 结构体
- 需申请 `android.permission.INJECT_EVENTS`（系统签名应用才可获授）

**方案 2：ADB 调试模式**
- 通过 `adb shell input text "hello"` 或 `adb shell input keyevent KEYCODE_A`
- Rust 端使用 `std::process::Command` 调用 `adb`（需用户提前开启 USB 调试）
- **缺点**：延迟高（~100ms）、依赖 USB/网络 ADB 连接

**方案 3：无障碍服务（AccessibilityService）**
- 可模拟点击、滑动，但**不能注入键盘事件**
- 敏感操作需用户手动开启服务并授权
- 部分应用仍会拦截

**推荐做法**：
- 无 Root/ADB 时，UI 中隐藏"主设备"选项或禁用 KVM 功能
- 仅当检测到 Root（`which su`）或 ADB 连接（`adb devices`）时才启用 `injectInputEvent()`
- 清晰提示用户权限要求与风险

## 测试与质量

### 单元测试（Rust JNI 层）

在 `mobile/tests/` 使用 `cargo test` 测试：
- JNI 字符串转换边界条件
- Android Context 包装器
- 异常捕获与转换

```rust
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_java_string_roundtrip() {
        let rust_str = "Hello Android";
        let java_str = rust_string_to_java(rust_str);
        let back = java_string_to_rust(java_str).unwrap();
        assert_eq!(rust_str, back);
    }
}
```

### Android  instrumentation 测试

在 `app/src/androidTest/java/` 使用 Espresso：

```kotlin
@RunWith(AndroidJUnit4::class)
class ClipboardSyncTest {
    @Test
    fun testSyncPairDevices() {
        // 1. 启动桌面端模拟器（或真机）
        // 2. 启动 Android 应用
        // 3. 点击连接已发现的设备
        // 4. 在桌面端复制文本，验证 Android 收到
    }
}
```

### 兼容性测试

- **API Level 24–35**：测试不同 Android 版本
- **ABI**：armeabi-v7a、arm64-v8a、x86、x86_64
- **厂商 ROM**：测试小米/华为等省电策略（可能需要用户手动允许后台运行）

## 常见问题 (FAQ)

**Q: Android 端能否作为 Master（主设备）控制桌面端？**
A: 技术上可以，但受限于 Android 输入注入能力：
- 仅 Root 或 ADB 可注入输入，且 Root 需实现 `uinput`，ADB 延迟高
- 建议 Android 主要作为 Slave，Master 角色由桌面端担任

**Q: 为什么需要 Root/ADB 才能在主从模式下控制 Android？**
A: Android 安全模型禁止应用向其他应用注入输入。无 Root 时无法写入 `/dev/input/event*`，无障碍服务仅支持点击/滑动（模拟用户手势），不能注入键盘事件。

**Q: 多设备如何选择 Master？**
A: 支持两种模式：
1. **自动**：第一个启动的设备自动成为 Master
2. **手动**：用户在 UI 中指定 Master（热键切换：Ctrl+Shift+M）

**Q: 如果从设备断网，Master 的输入操作会怎样？**
A: `network` 层会检测连接断开，`InputController` 自动从在线设备列表移除该从设备；输入事件仅广播到在线设备。

**Q: 是否支持多 Master 同时控制同一组从设备？**
A: 不支持。Master 角色互斥，系统设计为一主多从（一对一或多对一主从关系），防止输入冲突。

**Q: 主从切换时，已连接的从设备如何处理？**
A:
- Master → Slave：主动释放所有从设备连接，变为监听模式
- Slave → Master：自动重新连接之前的主设备（如果在线）或等待用户选择

**Q: 从设备收到输入事件，但本地有用户操作会怎样？**
A: 从设备处于"只读"模式：当收到 Master 输入事件时，会暂时阻塞本地输入（可选），或混合两者（可能导致混乱）。建议从设备在连接 Master 时自动锁定本地输入（通过勾选"允许远程控制"选项）。

**Q: 移动端网速慢，输入事件会不会卡顿？**
A: 输入事件实时性要求高，`network` 层使用低延迟 TCP 传输，优先级高于剪切板同步。若网络拥塞，输入事件可丢弃最近 N 个重复事件以保持流畅。

## 相关文件清单

| 路径 | 用途 |
|------|------|
| `src/lib.rs` | JNI 库主入口，导出所有 `Java_*` 函数 |
| `src/jni_bridge.rs` | JNI 类型转换与错误映射 |
| `src/android_platform.rs` | Android 平台特定功能（通知、服务） |
| `app/src/main/java/com/lanclipboard/MainActivity.kt` | 主 Activity（UI 入口） |
| `app/src/main/java/com/lanclipboard/ClipboardService.kt` | 前台服务（网络长连接） |
| `app/src/main/java/com/lanclipboard/sdk/LanClipboardSDK.kt` | Kotlin SDK 封装 |
| `app/src/main/res/layout/activity_main.xml` | 主界面布局 |
| `app/src/main/AndroidManifest.xml` | 权限声明、Service 注册 |
| `gradle.properties` | NDK、CMake 路径配置 |

## 变更记录 (Changelog)

### 2026-03-29 - 初始模块文档
- 定义 Android 端架构：Kotlin + Rust JNI
- 明确 JNI 桥接层职责
- 说明 Foreground Service 与 mDNS 配置
- 提供常见问题与厂商 ROM 兼容性建议

### 2026-03-29 - 主从架构支持
- 新增 `Role`（角色）与 `injectInputEvent()` API
- 说明 Android 输入注入限制（需 Root/ADB）
- 增加主从切换事件回调 (`onRoleChanged`)
- 配置新增 `role` 相关选项（由 `core/config` 管理）

---

*本文档由 Claude Code 生成，遵循"根级简明 + 模块级详尽"策略*
