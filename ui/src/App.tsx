import { useState, useEffect } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { ClipboardList, Settings, Wifi, WifiOff, Users, X } from 'lucide-react'
import { useStore } from './store'
import HistoryPanel from './components/HistoryPanel'
import SettingsPanel from './components/SettingsPanel'
import DeviceList from './components/DeviceList'

export default function App() {
  const { 
    showHistory, 
    showSettings, 
    syncEnabled,
    setShowHistory, 
    setShowSettings 
  } = useStore()
  
  const [deviceInfo, setDeviceInfo] = useState<{
    id: string
    name: string
    platform: string
  } | null>(null)
  
  useEffect(() => {
    // Listen for events from backend
    const unlisten = Promise.all([
      listen('show-history', () => setShowHistory(true)),
      listen('show-settings', () => setShowSettings(true)),
    ])
    
    // Get device info
    invoke<{ id: string; name: string; platform: string }>('get_device_info')
      .then(setDeviceInfo)
      .catch(console.error)
    
    return () => {
      unlisten.then(listeners => listeners.forEach(fn => fn()))
    }
  }, [])
  
  return (
    <div className="app">
      {/* Header */}
      <header className="header">
        <div className="header-left">
          <ClipboardList className="icon" />
          <h1>LanClipboard</h1>
        </div>
        <div className="header-right">
          <div className={`sync-status ${syncEnabled ? 'enabled' : 'disabled'}`}>
            {syncEnabled ? <Wifi className="icon-sm" /> : <WifiOff className="icon-sm" />}
            <span>{syncEnabled ? 'Sync On' : 'Sync Off'}</span>
          </div>
          <button 
            className="icon-btn"
            onClick={() => setShowSettings(true)}
            title="Settings"
          >
            <Settings className="icon" />
          </button>
        </div>
      </header>
      
      {/* Main Content */}
      <main className="main">
        {/* Device Info */}
        {deviceInfo && (
          <div className="device-info">
            <div className="device-name">{deviceInfo.name}</div>
            <div className="device-id">{deviceInfo.id.slice(0, 8)}...</div>
          </div>
        )}
        
        {/* Tabs */}
        <div className="tabs">
          <button 
            className={`tab ${showHistory ? 'active' : ''}`}
            onClick={() => setShowHistory(true)}
          >
            History
          </button>
          <button 
            className={`tab ${!showHistory ? 'active' : ''}`}
            onClick={() => setShowHistory(false)}
          >
            <Users className="icon-sm" />
            Devices
          </button>
        </div>
        
        {/* Content */}
        <div className="content">
          {showHistory ? <HistoryPanel /> : <DeviceList />}
        </div>
      </main>
      
      {/* Settings Modal */}
      {showSettings && (
        <div className="modal-overlay" onClick={() => setShowSettings(false)}>
          <div className="modal" onClick={e => e.stopPropagation()}>
            <div className="modal-header">
              <h2>Settings</h2>
              <button className="icon-btn" onClick={() => setShowSettings(false)}>
                <X className="icon" />
              </button>
            </div>
            <SettingsPanel />
          </div>
        </div>
      )}
    </div>
  )
}
