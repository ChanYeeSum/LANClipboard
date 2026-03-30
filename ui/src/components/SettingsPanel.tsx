import { useState, useEffect } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { useStore } from '../store'

interface Settings {
  auto_start: boolean
  sync_enabled: boolean
  max_history: number
  theme: string
  hotkey_show_history: string
  hotkey_toggle_sync: string
}

export default function SettingsPanel() {
  const { settings, setSettings } = useStore()
  const [localSettings, setLocalSettings] = useState<Settings>({
    auto_start: settings.autoStart,
    sync_enabled: settings.syncEnabled,
    max_history: settings.maxHistory,
    theme: settings.theme,
    hotkey_show_history: settings.hotkeyShowHistory,
    hotkey_toggle_sync: settings.hotkeyToggleSync,
  })
  const [saving, setSaving] = useState(false)
  
  useEffect(() => {
    loadSettings()
  }, [])
  
  const loadSettings = async () => {
    try {
      const loaded = await invoke<Settings>('get_settings')
      setLocalSettings(loaded)
    } catch (error) {
      console.error('Failed to load settings:', error)
    }
  }
  
  const saveSettings = async () => {
    setSaving(true)
    try {
      await invoke('save_settings', { settings: localSettings })
      setSettings({
        autoStart: localSettings.auto_start,
        syncEnabled: localSettings.sync_enabled,
        maxHistory: localSettings.max_history,
        theme: localSettings.theme,
        hotkeyShowHistory: localSettings.hotkey_show_history,
        hotkeyToggleSync: localSettings.hotkey_toggle_sync,
      })
    } catch (error) {
      console.error('Failed to save settings:', error)
    } finally {
      setSaving(false)
    }
  }
  
  const handleChange = (key: keyof Settings, value: boolean | number | string) => {
    setLocalSettings(prev => ({ ...prev, [key]: value }))
  }
  
  return (
    <div className="settings-panel">
      {/* General Settings */}
      <section className="settings-section">
        <h3>General</h3>
        
        <div className="setting-item">
          <label>
            <input
              type="checkbox"
              checked={localSettings.auto_start}
              onChange={(e) => handleChange('auto_start', e.target.checked)}
            />
            <span>Start automatically on login</span>
          </label>
        </div>
        
        <div className="setting-item">
          <label>
            <input
              type="checkbox"
              checked={localSettings.sync_enabled}
              onChange={(e) => handleChange('sync_enabled', e.target.checked)}
            />
            <span>Enable clipboard sync</span>
          </label>
        </div>
        
        <div className="setting-item">
          <label>
            <span>Max history items</span>
            <input
              type="number"
              value={localSettings.max_history}
              onChange={(e) => handleChange('max_history', parseInt(e.target.value))}
              min={10}
              max={10000}
            />
          </label>
        </div>
        
        <div className="setting-item">
          <label>
            <span>Theme</span>
            <select
              value={localSettings.theme}
              onChange={(e) => handleChange('theme', e.target.value)}
            >
              <option value="system">System</option>
              <option value="light">Light</option>
              <option value="dark">Dark</option>
            </select>
          </label>
        </div>
      </section>
      
      {/* Keyboard Shortcuts */}
      <section className="settings-section">
        <h3>Keyboard Shortcuts</h3>
        
        <div className="setting-item">
          <label>
            <span>Show history popup</span>
            <input
              type="text"
              value={localSettings.hotkey_show_history}
              onChange={(e) => handleChange('hotkey_show_history', e.target.value)}
              placeholder="Ctrl+Shift+V"
            />
          </label>
        </div>
        
        <div className="setting-item">
          <label>
            <span>Toggle sync</span>
            <input
              type="text"
              value={localSettings.hotkey_toggle_sync}
              onChange={(e) => handleChange('hotkey_toggle_sync', e.target.value)}
              placeholder="Ctrl+Shift+S"
            />
          </label>
        </div>
      </section>
      
      {/* Save Button */}
      <div className="settings-actions">
        <button 
          className="btn primary"
          onClick={saveSettings}
          disabled={saving}
        >
          {saving ? 'Saving...' : 'Save Settings'}
        </button>
      </div>
    </div>
  )
}
