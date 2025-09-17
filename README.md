# Tauri Plugin Live Bilibili

一个用于 Tauri 应用的哔哩哔哩直播开放平台插件，支持实时弹幕、礼物等直播间消息接收。

## 功能特性

- ✅ 完整的哔哩哔哩开放平台认证流程
- ✅ WebSocket 实时连接管理
- ✅ 双重心跳机制保证连接稳定
- ✅ 支持弹幕、礼物等各种直播间消息
- ✅ 事件驱动的消息处理
- ✅ 优雅的连接关闭处理

## 快速开始

### 构建插件

```bash
# 构建 JavaScript 绑定
npm install
npm run build

# 构建 Rust 插件
cargo build
```

### 运行示例应用

```bash
cd examples/tauri-app
npm install
npm run tauri dev
```

### 在你的项目中使用

1. **注册插件**

```rust
// src-tauri/src/main.rs
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_live_bilibili::init())
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
```

2. **前端调用**

```typescript
import { connect, disconnect, listen, ConnectAuth } from 'tauri-plugin-live-bilibili';

// 认证配置
const auth: ConnectAuth = {
  idCode: "你的身份码",
  appId: "你的应用ID", 
  accessKey: "你的访问密钥",
  accessSecret: "你的密钥",
  host: "https://live-open.biliapi.com"
};

// 连接直播间
try {
  const response = await connect(22603225, auth);
  console.log('连接成功:', response);
} catch (error) {
  console.error('连接失败:', error);
}

// 监听消息
listen('live-bilibili://message', (event) => {
  const message = JSON.parse(event.payload);
  console.log('收到消息:', message);
});

// 监听心跳
listen('live-bilibili://heartbeat', (event) => {
  console.log('人气值:', event.payload);
});

// 监听错误
listen('live-bilibili://error', (event) => {
  console.error('错误:', event.payload);
});

// 断开连接
await disconnect();
```

## API 参考

### 方法

- `connect(roomId: number, auth?: ConnectAuth)` - 连接直播间
- `disconnect()` - 断开连接
- `status()` - 获取连接状态
- `ping(value: string)` - 测试命令

### 事件

- `live-bilibili://message` - 业务消息（弹幕、礼物等）
- `live-bilibili://heartbeat` - 心跳消息
- `live-bilibili://error` - 错误消息

### ConnectAuth 接口

```typescript
interface ConnectAuth {
  idCode?: string;      // 主播身份码
  appId?: string;       // 应用ID
  accessKey?: string;   // 访问密钥
  accessSecret?: string; // 密钥
  host?: string;        // API地址
}
```

## 常见问题

**Q: 连接不上或收不到弹幕？**
A: 检查网络连接和防火墙设置，确保可以访问哔哩哔哩服务器。

**Q: 如何解析消息？**
A: 消息是 JSON 格式，可通过 `JSON.parse()` 解析后根据 `cmd` 字段分发处理。

**Q: 支持哪些平台？**
A: 目前支持桌面端（Windows/macOS/Linux），移动端可按需扩展。

## 许可证

MIT License