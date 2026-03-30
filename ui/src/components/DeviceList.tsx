import { useState, useEffect } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { useStore } from '../store'
import { RefreshCw, Link, Unlink, Monitor, Smartphone } from 'lucide-react'

interface Device {
  id: string
  name: string
  platform: string
  address: string
  last_seen: string
}

export default function DeviceList() {
  const { devices, connectedDevices, setDevices, addConnectedDevice, removeConnectedDevice } = useStore()
  const [discovering, setDiscovering] = useState(false)
  
  useEffect(() => {
    discoverDevices()
  }, [])
  
  const discoverDevices = async () => {
    setDiscovering(true)
    try {
      const found = await invoke<Device[]>('discover_devices')
      setDevices(found)
    } catch (error) {
      console.error('Failed to discover devices:', error)
    } finally {
      setDiscovering(false)
    }
  }
  
  const connectDevice = async (deviceId: string) => {
    try {
      await invoke('connect_device', { deviceId })
      addConnectedDevice(deviceId)
    } catch (error) {
      console.error('Failed to connect:', error)
    }
  }
  
  const disconnectDevice = async (deviceId: string) => {
    try {
      await invoke('disconnect_device', { deviceId })
      removeConnectedDevice(deviceId)
    } catch (error) {
      console.error('Failed to disconnect:', error)
    }
  }
  
  const isConnected = (deviceId: string) => connectedDevices.includes(deviceId)
  
  const getPlatformIcon = (platform: string) => {
    switch (platform.toLowerCase()) {
      case 'android':
        return <Smartphone className="icon" />
      default:
        return <Monitor className="icon" />
    }
  }
  
  return (
    <div className="device-list">
      {/* Header */}
      <div className="device-header">
        <h3>Available Devices</h3>
        <button 
          className="btn icon-btn"
          onClick={discoverDevices}
          disabled={discovering}
        >
          <RefreshCw className={`icon ${discovering ? 'spinning' : ''}`} />
        </button>
      </div>
      
      {/* Device List */}
      <div className="devices">
        {devices.length === 0 ? (
          <div className="empty-state">
            <Monitor className="icon-lg" />
            <p>No devices found</p>
            <p className="hint">Make sure other devices are running LanClipboard</p>
          </div>
        ) : (
          devices.map((device) => (
            <div key={device.id} className="device-item">
              <div className="device-icon">
                {getPlatformIcon(device.platform)}
              </div>
              <div className="device-info">
                <div className="device-name">{device.name}</div>
                <div className="device-meta">
                  <span className="device-platform">{device.platform}</span>
                  <span className="device-address">{device.address}</span>
                </div>
              </div>
              <div className="device-actions">
                {isConnected(device.id) ? (
                  <button 
                    className="btn danger"
                    onClick={() => disconnectDevice(device.id)}
                  >
                    <Unlink className="icon-sm" />
                    Disconnect
                  </button>
                ) : (
                  <button 
                    className="btn primary"
                    onClick={() => connectDevice(device.id)}
                  >
                    <Link className="icon-sm" />
                    Connect
                  </button>
                )}
              </div>
            </div>
          ))
        )}
      </div>
      
      {/* Connected Status */}
      {connectedDevices.length > 0 && (
        <div className="connected-status">
          <span>{connectedDevices.length} device(s) connected</span>
        </div>
      )}
    </div>
  )
}
