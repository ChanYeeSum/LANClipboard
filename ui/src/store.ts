import { create } from 'zustand'

interface ClipboardItem {
  id: string
  text: string
  timestamp: string
  tags: string[]
}

interface Device {
  id: string
  name: string
  platform: string
  address: string
}

interface Settings {
  autoStart: boolean
  syncEnabled: boolean
  maxHistory: number
  theme: string
  hotkeyShowHistory: string
  hotkeyToggleSync: string
}

interface AppState {
  // UI state
  showHistory: boolean
  showSettings: boolean
  
  // App state
  syncEnabled: boolean
  clipboardHistory: ClipboardItem[]
  devices: Device[]
  connectedDevices: string[]
  settings: Settings
  
  // Actions
  setShowHistory: (show: boolean) => void
  setShowSettings: (show: boolean) => void
  setSyncEnabled: (enabled: boolean) => void
  setClipboardHistory: (items: ClipboardItem[]) => void
  setDevices: (devices: Device[]) => void
  addConnectedDevice: (deviceId: string) => void
  removeConnectedDevice: (deviceId: string) => void
  setSettings: (settings: Settings) => void
}

export const useStore = create<AppState>((set) => ({
  // Initial state
  showHistory: true,
  showSettings: false,
  syncEnabled: true,
  clipboardHistory: [],
  devices: [],
  connectedDevices: [],
  settings: {
    autoStart: false,
    syncEnabled: true,
    maxHistory: 1000,
    theme: 'system',
    hotkeyShowHistory: 'Ctrl+Shift+V',
    hotkeyToggleSync: 'Ctrl+Shift+S',
  },
  
  // Actions
  setShowHistory: (show) => set({ showHistory: show }),
  setShowSettings: (show) => set({ showSettings: show }),
  setSyncEnabled: (enabled) => set({ syncEnabled: enabled }),
  setClipboardHistory: (items) => set({ clipboardHistory: items }),
  setDevices: (devices) => set({ devices }),
  addConnectedDevice: (deviceId) => set((state) => ({
    connectedDevices: [...state.connectedDevices, deviceId]
  })),
  removeConnectedDevice: (deviceId) => set((state) => ({
    connectedDevices: state.connectedDevices.filter(id => id !== deviceId)
  })),
  setSettings: (settings) => set({ settings }),
}))
