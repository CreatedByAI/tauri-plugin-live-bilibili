<script>
  import { connect, disconnect, status, onMessage, onHeartbeat, onError } from 'tauri-plugin-live-bilibili-api'

	let messages = $state([])
	let isConnected = $state(false)

	function addMessage(type, content) {
		const timestamp = new Date().toLocaleTimeString()
		messages = [{ timestamp, type, content }, ...messages].slice(0, 50) // 保留最新50条
	}

  let unlisten = $state([])
  
  // 认证参数
  let idCode = $state('')
  let appId = $state('')
  let accessKey = $state('')
  let accessSecret = $state('')
  let host = $state('https://live-open.biliapi.com')

  async function start() {
    if (isConnected) return

    try {
      // 注册事件监听
      unlisten.push(await onMessage((messageData) => {
        try {
          if (typeof messageData === 'string') {
            // 尝试解析JSON字符串
            const msg = JSON.parse(messageData);
            handleParsedMessage(msg);
          } else {
            // 处理其他类型的消息
            addMessage('系统', JSON.stringify(messageData));
          }
        } catch (e) {
          addMessage('错误', `消息解析失败: ${e.message}`);
          addMessage('原始', String(messageData));
        }
      }))
      
      function handleParsedMessage(msg) {
        if (msg.cmd === 'LIVE_OPEN_PLATFORM_DM') {
          // 开放平台弹幕消息
          const username = msg.data.uname;
          const content = msg.data.msg;
          addMessage('弹幕', `${username}: ${content}`);
        } else if (msg.cmd === 'LIVE_OPEN_PLATFORM_SEND_GIFT') {
          // 开放平台礼物消息
          const username = msg.data.uname;
          const giftName = msg.data.gift_name;
          const num = msg.data.gift_num;
          addMessage('礼物', `${username} 送了 ${num} 个 ${giftName}`);
        } else if (msg.cmd === 'LIVE_OPEN_PLATFORM_INTERACT_WORD') {
          // 开放平台互动消息
          const username = msg.data.uname;
          addMessage('进入', `${username} 进入直播间`);
        } else if (msg.cmd === 'DANMU_MSG') {
          // 传统弹幕消息格式
          const username = msg.info[2][1];
          const content = msg.info[1];
          addMessage('弹幕', `${username}: ${content}`);
        } else if (msg.cmd === 'SEND_GIFT') {
          // 传统礼物消息格式
          const username = msg.data.uname;
          const giftName = msg.data.giftName;
          const num = msg.data.num;
          addMessage('礼物', `${username} 送了 ${num} 个 ${giftName}`);
        } else if (msg.cmd === 'INTERACT_WORD') {
          // 传统互动消息格式
          const username = msg.data.uname;
          addMessage('进入', `${username} 进入直播间`);
        } else {
          addMessage('消息', `${msg.cmd || '未知消息'}`);
        }
      }
      
      unlisten.push(await onHeartbeat((popularity) => {
        addMessage('人气', `当前人气: ${popularity}`)
      }))
      
      unlisten.push(await onError((error) => {
        addMessage('错误', error)
      }))
      
      // 构建认证对象
      const auth = {}
      if (idCode.trim()) auth.idCode = idCode.trim()
      if (appId.trim()) auth.appId = appId.trim()
      if (accessKey.trim()) auth.accessKey = accessKey.trim()
      if (accessSecret.trim()) auth.accessSecret = accessSecret.trim()
      if (host.trim()) auth.host = host.trim()
      
      const result = await connect(Object.keys(auth).length > 0 ? auth : undefined)
      isConnected = true
      addMessage('系统', '连接成功')
      
    } catch (e) {
      addMessage('错误', `连接失败: ${e}`)
    }
  }

  async function stop() {
    try { 
      await disconnect()
      isConnected = false
      addMessage('系统', '已断开连接')
    } catch (e) {
      addMessage('错误', `断开失败: ${e}`)
    }
    
    // 清理监听器
    for (const u of unlisten) {
      try { await u() } catch {}
    }
    unlisten = []
  }
</script>

<main class="container">
  <h1>哔哩哔哩直播间弹幕监听</h1>

  <div class="control-panel">
    <div class="status">
      状态: 
      <span class={isConnected ? 'connected' : 'disconnected'}>
        {isConnected ? '已连接' : '未连接'}
      </span>
    </div>
    
    <div class="actions">
      <button 
        onclick={start} 
        disabled={isConnected}
        class="connect-btn"
      >
        连接
      </button>
      <button 
        onclick={stop} 
        disabled={!isConnected}
        class="disconnect-btn"
      >
        断开
      </button>
    </div>
  </div>

  <details class="auth-section">
    <summary>高级设置 (开放平台认证)</summary>
    <div class="auth-form">
      <div class="input-group">
        <label for="id-code">ID Code:</label>
        <input id="id-code" type="text" bind:value={idCode} placeholder="身份码" />
      </div>
      
      <div class="input-group">
        <label for="app-id">App ID:</label>
        <input id="app-id" type="text" bind:value={appId} placeholder="应用ID" />
      </div>
      
      <div class="input-group">
        <label for="access-key">Access Key:</label>
        <input id="access-key" type="text" bind:value={accessKey} placeholder="访问密钥" />
      </div>
      
      <div class="input-group">
        <label for="access-secret">Access Secret:</label>
        <input id="access-secret" type="password" bind:value={accessSecret} placeholder="密钥" />
      </div>
      
      <div class="input-group">
        <label for="host">Host:</label>
        <input id="host" type="text" bind:value={host} placeholder="API地址" />
      </div>
    </div>
  </details>
  
  <div class="messages-container">
    <h3>实时消息 ({messages.length}/50)</h3>
    <div class="messages">
      {#each messages as message (message.timestamp + message.content)}
        <div class="message message-{message.type}">
          <span class="time">{message.timestamp}</span>
          <span class="type">[{message.type}]</span>
          <span class="content">{message.content}</span>
        </div>
      {/each}
      {#if messages.length === 0}
        <div class="empty">暂无消息，点击"连接"开始监听...</div>
      {/if}
    </div>
  </div>

</main>

<style>
  .container {
    max-width: 800px;
    margin: 0 auto;
    padding: 20px;
    font-family: system-ui, -apple-system, sans-serif;
  }

  h1 {
    text-align: center;
    color: #333;
    margin-bottom: 30px;
  }

  .control-panel {
    background: #f5f5f5;
    padding: 20px;
    border-radius: 8px;
    margin-bottom: 20px;
    display: flex;
    align-items: center;
    gap: 20px;
    flex-wrap: wrap;
  }

  .status {
    font-weight: bold;
  }

  .connected {
    color: #28a745;
  }

  .disconnected {
    color: #dc3545;
  }

  .actions {
    display: flex;
    gap: 10px;
  }

  button {
    padding: 10px 20px;
    border: none;
    border-radius: 4px;
    cursor: pointer;
    font-weight: bold;
    transition: all 0.2s;
  }

  button:disabled {
    opacity: 0.6;
    cursor: not-allowed;
  }

  .connect-btn {
    background: #28a745;
    color: white;
  }

  .connect-btn:hover:not(:disabled) {
    background: #218838;
  }

  .disconnect-btn {
    background: #dc3545;
    color: white;
  }

  .disconnect-btn:hover:not(:disabled) {
    background: #c82333;
  }

  .auth-section {
    margin-bottom: 20px;
    border: 1px solid #ddd;
    border-radius: 8px;
    padding: 15px;
  }

  .auth-section summary {
    cursor: pointer;
    font-weight: bold;
    color: #666;
  }

  .auth-form {
    margin-top: 15px;
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(250px, 1fr));
    gap: 15px;
  }

  .input-group {
    display: flex;
    flex-direction: column;
    gap: 5px;
  }

  .input-group label {
    font-size: 14px;
    color: #555;
    font-weight: bold;
  }

  .input-group input {
    padding: 8px 12px;
    border: 1px solid #ddd;
    border-radius: 4px;
  }

  .messages-container {
    background: white;
    border: 1px solid #ddd;
    border-radius: 8px;
    overflow: hidden;
  }

  .messages-container h3 {
    background: #f8f9fa;
    margin: 0;
    padding: 15px 20px;
    border-bottom: 1px solid #ddd;
    color: #495057;
  }

  .messages {
    height: 400px;
    overflow-y: auto;
    padding: 10px;
  }

  .message {
    padding: 8px 12px;
    margin-bottom: 4px;
    border-radius: 4px;
    font-size: 14px;
    display: flex;
    gap: 10px;
    align-items: flex-start;
  }

  .message-弹幕 { background: #e3f2fd; }
  .message-礼物 { background: #fff3e0; }
  .message-进入 { background: #e8f5e8; }
  .message-人气 { background: #f3e5f5; }
  .message-系统 { background: #e0e0e0; }
  .message-错误 { background: #ffebee; }
  .message-消息 { background: #f5f5f5; }
  .message-原始 { background: #fafafa; }

  .time {
    color: #666;
    font-size: 12px;
    min-width: 80px;
    font-family: monospace;
  }

  .type {
    color: #666;
    font-weight: bold;
    min-width: 50px;
  }

  .content {
    flex: 1;
    word-break: break-word;
  }

  .empty {
    text-align: center;
    color: #999;
    padding: 40px 20px;
    font-style: italic;
  }
</style>
