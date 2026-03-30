[根目录](../../CLAUDE.md) > **network**

# network 模块

## 模块职责

`network` 负责 **多端间的剪切板内容同步**，提供可靠、低延迟的数据传输。它是 lanclipboard 实现"跨设备共享"的核心网络层。

功能细分：
- **protocol**：定义同步协议（消息格式、序列化、握手）
- **p2p**：局域网 P2P 直连（TCP + heartbeat）
- **discovery**：设备发现（mDNS/zeroconf）

## 入口与启动

```
network/
├── Cargo.toml / go.mod
├── src/ 或 internal/network/
│   ├── mod.rs
│   ├── protocol.rs      # 协议定义与编解码
│   ├── client.rs        # 客户端连接管理
│   ├── server.rs        # 中继服务器端（可选独立项目）
│   ├── p2p.rs           # P2P 直连逻辑
│   ├── discovery.rs     # 设备发现
│   └── connection.rs    # 连接池/状态机
├── examples/
│   └── echo_server.rs   # 测试用回显服务器
└── tests/
```

### 启动流程（core 调用）
```rust
// 伪代码
let network = Network::new(
    local_device_id,
    config.enable_p2p,    // 是否启用 P2P
    config.discovery_enabled,  // 是否启用 mDNS 发现
);
network.start().await?;  // 启动监听 + 发现
network.connect_to_peer(remote_device_id).await?;  // 建立连接
```

## 对外接口

### Network（网络管理器）
```rust
pub struct Network {
    local_id: DeviceId,
    config: NetworkConfig,
    peers: Arc<Mutex<HashMap<DeviceId, PeerConnection>>>,
    event_tx: mpsc::Sender<NetworkEvent>,
    discovery_handle: Option<JoinHandle<()>>,  // mDNS 发现任务
}

impl Network {
    pub async fn new(
        config: NetworkConfig,
        event_tx: mpsc::Sender<NetworkEvent>,
    ) -> Result<Self, NetworkError>;
    pub async fn start(&mut self) -> Result<(), NetworkError>;
    pub async fn broadcast(&self, item: ClipboardItem) -> Result<(), NetworkError>;
    pub async fn send_to(&self, peer_id: &DeviceId, item: ClipboardItem) -> Result<(), NetworkError>;
    pub async fn disconnect(&mut self, peer_id: &DeviceId);
    pub fn events(&self) -> stream::Receiver<NetworkEvent>;
}
```

### NetworkEvent（网络事件）
```rust
pub enum NetworkEvent {
    PeerConnected(DeviceId, PeerInfo),
    PeerDisconnected(DeviceId),
    MessageReceived(DeviceId, SyncMessage),
    ConnectionError(DeviceId, NetworkError),
    DiscoveryTick(Vec<PeerInfo>),  // mDNS 发现的设备列表
    DeviceOnline(PeerInfo),        // 新设备上线
    DeviceOffline(DeviceId),       // 设备下线
}
```

### SyncMessage（同步消息）
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum SyncMessage {
    // 握手
    Hello { device: DeviceInfo, capabilities: Capabilities },
    Welcome { device: DeviceInfo },
    SetMaster { master_id: DeviceId },  // *** 主从控制：指定主设备 ***

    // 数据同步
    PushItem { item: ClipboardItem },
    PullRequest { last_sync: DateTime<Utc> },
    PullResponse { items: Vec<ClipboardItem> },

    // 输入控制（主从模式）
    InputEvent { event: InputEvent, source: DeviceId },  // Master 广播输入事件
    InputAck { event_id: u64 },                         // Slave 确认已处理

    // 控制
    Ping,
    Pong,
    Error { code: i32, message: String },

    // 加密协商（可选）
    KeyExchange { key: Vec<u8> },
}
```

### PeerConnection（对等连接）
```rust
pub struct PeerConnection {
    pub id: DeviceId,
    pub info: PeerInfo,
    pub transport: Transport,  // TcpStream / WebSocket / Quic
    pub latency: Duration,
    pub last_active: DateTime<Utc>,
}
```

## 关键依赖与配置

### Rust 依赖（Cargo.toml）
```toml
[dependencies]
tokio = { version = "1.0", features = ["net", "time", "sync", "rt-multi-thread"] }
serde = { version = "1.0", features = ["derive"] }
bincode = "2.0"              # 二进制序列化（紧凑高效）
hostname = "0.4"             # 获取本地主机名
mdns = "0.2"                 # mDNS 发现（Bonjour/zeroconf）
thiserror = "1.0"            # 错误处理
tracing = "0.1"              # 日志

[dev-dependencies]
tempfile = "3.0"
tokio-test = "0.4"
```

### Go 依赖（go.mod）
```
module github.com/yourusername/lanclipboard/network

go 1.21

require (
    github.com/gorilla/websocket v1.5.0
    github.com/libp2p/go-libp2p v0.22.0  # P2P 可选
    google.golang.org/protobuf v1.30.0
)
```

### 配置项（config 模块管理）
```json
{
  "network": {
    "protocol": "tcp",
    "p2pEnabled": true,
    "discoveryEnabled": true,
    "port": 8765,
    "timeoutSeconds": 10,
    "maxConnections": 20,
    "heartbeatInterval": "30s",
    "discoveryInterval": "5s"
  }
}
```

## 协议设计

### 消息帧格式（TCP + Binary，简化版）

```plaintext
+----------------+----------------+----------------+
|  magic (2B)    |  version (1B)  |  msg_type (1B) |
+----------------+----------------+----------------+
|  payload_len (4B, little-endian)                    |
+-----------------------------------------------------+
|  payload (bytes, bincode)                           |
+-----------------------------------------------------+
```

- **magic**：`0xCAFE`（辨识帧边界）
- **version**：协议版本 `0x01`
- **msg_type**：对照 `SyncMessage` 枚举
- **payload_len**：有效载荷长度（最大 10MB）
- **payload**：序列化的 `SyncMessage` 体

**传输层**：纯 TCP（无 TLS，局域网假设可信；如需加密可在 payload 层实现）

### 握手流程
1. 客户端发送 `Hello` 消息（含本设备信息）
2. 服务端回复 `Welcome` 消息（含服务端/对端设备信息）
3. 连接建立，进入数据同步阶段

### 同步策略
- **推模式（Push）**：本地剪切板变更立即广播给所有已连接设备
- **拉模式（Pull）**：设备上线后主动请求最近 N 条变更（避免历史洪水）
- **合并策略**：时间戳优先 + 设备 ID 冲突回退（发 Pull 确认）

## 数据模型

### DeviceInfo（设备信息）
```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub id: DeviceId,
    pub name: String,           // 用户设置的设备别名
    pub platform: Platform,     // Windows/macOS/Linux
    pub version: String,        // lanclipboard 版本
    pub地址: SocketAddr,      // 当前连接的 IP:Port（P2P 用）
    pub capabilities: Capabilities,
    pub last_seen: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Capabilities {
    pub supports_images: bool,
    pub max_item_size: usize,
    pub protocols: Vec<String>,  // ["websocket", "quic"]
}
```

### PeerInfo（对端信息，简化版设备信息）
```rust
pub type PeerInfo = DeviceInfo;  // 暂时相同，后续可裁剪字段
```

### Transport（传输层类型）
```rust
pub enum Transport {
    Tcp(TcpStream),
    WebSocket(WebSocketStream),
    Quic(quinn::Connection),
}
```

## 测试与质量

### 单元测试
- 协议编解码：`protocol_test.rs` 测试序列化/反序列化正确性
- 消息路由：`client_test.rs` 测试消息分发
- 心跳机制：`connection_test.rs` 测试超时断开
- 冲突合并：`p2p_test.rs` 模拟双端同时修改

### 集成测试
```rust
// 模拟两个设备互相同步
#[tokio::test]
async fn test_push_pull_sync() {
    let (alice, bob) = spawn_two_peers().await;
    alice.send_item(item1).await.unwrap();
    let received = bob.receive_item().await.unwrap();
    assert_eq!(received.content, item1.content);
}
```

### 性能测试
- 传输吞吐量：连续 Push 1000 条，测量带宽
- 延迟：Ping-Pong 测量 RTT
- 内存：连接数达到 maxConnections 时的内存占用

### 混沌测试（Chaos）
- 模拟网络中断、延迟、乱序
- 模拟设备突然掉线
- 模拟重复消息、消息丢失

## 常见问题 (FAQ)

**Q: 为什么只用局域网 P2P，没有中继服务器？**
A:
- **场景定位**：lanclipboard 专为同一局域网环境（如办公室、家庭）设计，无需公网穿透。
- **隐私与延迟**：数据不经过第三方服务器，降低延迟，保护隐私。
- **简化部署**：不需要维护云端服务，开箱即用。

**Q: 设备发现（mDNS）在不同子网能工作吗？**
A: mDNS 仅限同一广播域（VLAN）。如需跨子网，需要手动输入 IP 或配置 rendezvous server（未来可选扩展）。

**Q: 如何保证数据安全（防窃听）？**
A:
- 假设局域网可信；如需额外保护，可在 `config` 模块启用 payload 加密。
- 使用 AES-GCM 对称加密，密钥通过 QR 码/NFC 手动交换（first-run pairing）。
- 避免在公共 Wi-Fi 使用。

**Q: 冲突解决的示例？**
A: 双端同时修改同一文本：
- 时间戳策略：谁的 `timestamp` 更新，谁覆盖
- 合并策略：保留两者，历史中显示两条（用户手动选择）

**Q: Android 如何与其他端 P2P 通信？**
A:
- Android 端运行 Rust 网络栈，监听 TCP 端口（Wi-Fi 网络内）
- Android 通过 mDNS 广播服务（`_lanclipboard._tcp`）
- 桌面端发现 Android 设备后直接建立 TCP 连接
- 注意 Android 省电策略需保活长连接（Foreground Service）

## 相关文件清单

| 路径 | 用途 |
|------|------|
| `src/protocol.rs` | 消息格式定义与编解码 |
| `src/p2p.rs` | P2P 连接管理与消息路由 |
| `src/discovery.rs` | mDNS 局域网设备发现 |
| `src/connection.rs` | TCP 连接状态管理与心跳 |
| `examples/echo_server.rs` | 测试用回显服务器 |
| `tests/protocol_test.rs` | 协议编解码测试 |
| `tests/p2p_integration_test.rs` | P2P 端到端测试 |

## 变更记录 (Changelog)

### 2026-03-29 - 初始模块文档
- 定义网络层职责与协议框架
- 提供消息帧格式与握手流程
- 纯 P2P 局域网设计（无中继服务器）
- 使用 mDNS 实现设备自动发现

### 2026-03-29 - 主从架构支持
- 协议新增 `SetMaster`、`InputEvent`、`InputAck` 消息类型
- 支持主从角色广播与输入事件转发
- 事件优先级：输入事件 > 剪切板同步 > 控制消息

---

*本文档由 Claude Code 生成，遵循"根级简明 + 模块级详尽"策略*
