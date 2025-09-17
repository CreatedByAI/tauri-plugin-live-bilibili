import { invoke } from '@tauri-apps/api/core'
import { listen, UnlistenFn } from '@tauri-apps/api/event'

export async function ping(value: string): Promise<string | null> {
  return await invoke<{value?: string}>('plugin:live-bilibili|ping', {
    payload: {
      value,
    },
  }).then((r) => (r.value ? r.value : null));
}

export interface ConnectAuth {
  idCode?: string;
  appId?: string;
  accessKey?: string;
  accessSecret?: string;
  host?: string; // B站开放平台 API 地址，如 https://live-open.biliapi.com
}

export async function connect(auth?: ConnectAuth) {
  return await invoke<{ connected: boolean }>('plugin:live-bilibili|connect', {
    payload: { auth },
  })
}

export async function disconnect() {
  return await invoke<void>('plugin:live-bilibili|disconnect')
}

export async function status() {
  return await invoke<{ connected: boolean }>('plugin:live-bilibili|status')
}

// Events
export const EVENT_MESSAGE = 'live-bilibili://message'
export const EVENT_HEARTBEAT = 'live-bilibili://heartbeat'
export const EVENT_ERROR = 'live-bilibili://error'

export async function onMessage(handler: (raw: string) => void): Promise<UnlistenFn> {
  return await listen<string>(EVENT_MESSAGE, (e) => handler(e.payload))
}

export async function onHeartbeat(handler: (popularity: number) => void): Promise<UnlistenFn> {
  return await listen<number>(EVENT_HEARTBEAT, (e) => handler(e.payload))
}

export async function onError(handler: (message: string) => void): Promise<UnlistenFn> {
  return await listen<string>(EVENT_ERROR, (e) => handler(e.payload))
}
