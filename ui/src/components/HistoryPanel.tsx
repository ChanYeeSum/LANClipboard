import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { useStore } from '../store'
import { Clipboard, Trash2, Copy, Tag } from 'lucide-react'

interface HistoryItem {
  id: string
  text: string | null
  timestamp: string
  tags: string[]
}

export default function HistoryPanel() {
  const { clipboardHistory, setClipboardHistory } = useStore()
  const [searchQuery, setSearchQuery] = useState('')
  const [loading, setLoading] = useState(false)
  
  useEffect(() => {
    loadHistory()
  }, [])
  
  const loadHistory = async () => {
    setLoading(true)
    try {
      const items = await invoke<HistoryItem[]>('get_history', { limit: 100 })
      setClipboardHistory(items.map(item => ({
        id: item.id,
        text: item.text || '',
        timestamp: item.timestamp,
        tags: item.tags
      })))
    } catch (error) {
      console.error('Failed to load history:', error)
    } finally {
      setLoading(false)
    }
  }
  
  const copyToClipboard = async (text: string) => {
    try {
      await invoke('set_clipboard_text', { text })
    } catch (error) {
      console.error('Failed to copy:', error)
    }
  }
  
  const filteredItems = clipboardHistory.filter(item =>
    item.text.toLowerCase().includes(searchQuery.toLowerCase())
  )
  
  if (loading) {
    return (
      <div className="history-panel loading">
        <div className="spinner"></div>
        <p>Loading history...</p>
      </div>
    )
  }
  
  return (
    <div className="history-panel">
      {/* Search */}
      <div className="search-bar">
        <input
          type="text"
          placeholder="Search clipboard history..."
          value={searchQuery}
          onChange={(e) => setSearchQuery(e.target.value)}
          className="search-input"
        />
      </div>
      
      {/* History List */}
      <div className="history-list">
        {filteredItems.length === 0 ? (
          <div className="empty-state">
            <Clipboard className="icon-lg" />
            <p>No clipboard history yet</p>
            <p className="hint">Copy some text to see it here</p>
          </div>
        ) : (
          filteredItems.map((item) => (
            <div 
              key={item.id} 
              className="history-item"
              onClick={() => copyToClipboard(item.text)}
            >
              <div className="item-content">
                <p className="item-text">{item.text.slice(0, 200)}</p>
                <div className="item-meta">
                  <span className="item-time">
                    {new Date(item.timestamp).toLocaleString()}
                  </span>
                  {item.tags.length > 0 && (
                    <div className="item-tags">
                      <Tag className="icon-xs" />
                      {item.tags.map(tag => (
                        <span key={tag} className="tag">{tag}</span>
                      ))}
                    </div>
                  )}
                </div>
              </div>
              <div className="item-actions">
                <button 
                  className="action-btn"
                  onClick={(e) => {
                    e.stopPropagation()
                    copyToClipboard(item.text)
                  }}
                  title="Copy"
                >
                  <Copy className="icon-sm" />
                </button>
                <button 
                  className="action-btn delete"
                  onClick={(e) => {
                    e.stopPropagation()
                    // Delete item
                  }}
                  title="Delete"
                >
                  <Trash2 className="icon-sm" />
                </button>
              </div>
            </div>
          ))
        )}
      </div>
    </div>
  )
}
