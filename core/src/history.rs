//! History storage and retrieval
//!
//! Stores clipboard items in SQLite with tagging and search.
//! Provides timeline view and deduplication.

use shared::types::*;
use shared::{Error, Result};
use rusqlite::{Connection, params};
use std::path::PathBuf;
use tracing::{info, debug};

/// History manager for clipboard items
pub struct HistoryManager {
    db: Connection,
    max_items: usize,
}

impl HistoryManager {
    /// Create a new history manager with SQLite database
    pub async fn new(db_path: PathBuf, max_items: usize) -> Result<Self> {
        let conn = Connection::open(db_path)
            .map_err(|e| Error::Database(e.into()))?;
        Self::init_schema(&conn)?;
        Ok(Self { db: conn, max_items })
    }

    /// Create an in-memory history manager (for testing)
    pub fn in_memory(max_items: usize) -> Result<Self> {
        let conn = Connection::open_in_memory()
            .map_err(|e| Error::Database(e.into()))?;
        Self::init_schema(&conn)?;
        Ok(Self { db: conn, max_items })
    }

    /// Initialize database schema
    fn init_schema(conn: &Connection) -> Result<()> {
        conn.execute(
            "CREATE TABLE IF NOT EXISTS items (
                id TEXT PRIMARY KEY,
                content_type INTEGER NOT NULL,
                text TEXT,
                image_data BLOB,
                image_format TEXT,
                width INTEGER,
                height INTEGER,
                html TEXT,
                source_app TEXT,
                timestamp TEXT NOT NULL,
                device_id TEXT NOT NULL,
                content_hash TEXT
            )",
            [],
        ).map_err(|e| Error::Database(e.into()))?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS tags (
                item_id TEXT NOT NULL,
                tag TEXT NOT NULL,
                PRIMARY KEY (item_id, tag),
                FOREIGN KEY (item_id) REFERENCES items(id) ON DELETE CASCADE
            )",
            [],
        ).map_err(|e| Error::Database(e.into()))?;

        conn.execute(
            "CREATE TABLE IF NOT EXISTS metadata (
                item_id TEXT NOT NULL,
                key TEXT NOT NULL,
                value TEXT NOT NULL,
                PRIMARY KEY (item_id, key),
                FOREIGN KEY (item_id) REFERENCES items(id) ON DELETE CASCADE
            )",
            [],
        ).map_err(|e| Error::Database(e.into()))?;

        // Indexes for performance
        conn.execute("CREATE INDEX IF NOT EXISTS idx_timestamp ON items(timestamp DESC)", [])
            .map_err(|e| Error::Database(e.into()))?;
        conn.execute("CREATE INDEX IF NOT EXISTS idx_tag ON tags(tag)", [])
            .map_err(|e| Error::Database(e.into()))?;
        conn.execute("CREATE INDEX IF NOT EXISTS idx_content_hash ON items(content_hash)", [])
            .map_err(|e| Error::Database(e.into()))?;

        Ok(())
    }

    /// Add a clipboard item to history
    pub fn add(&self, item: &ClipboardItem) -> Result<()> {
        // Compute content hash for deduplication
        let content_hash = self.compute_hash(item);
        
        // Check for duplicates
        if self.is_duplicate(&content_hash)? {
            debug!("Skipping duplicate item with hash: {}", content_hash);
            return Ok(());
        }

        // Evict old items if exceeding max
        self.evict_if_needed()?;

        // Insert item
        let id_str = item.id.to_string();
        let device_id_str = item.device_id.to_string();
        let timestamp = item.timestamp.to_rfc3339();
        
        let (image_data, image_format, width, height) = match &item.image {
            Some(img) => (Some(&img.data), Some(img.format.as_str()), Some(img.width), Some(img.height)),
            None => (None, None, None, None),
        };

        self.db.execute(
            "INSERT INTO items (id, content_type, text, image_data, image_format, width, height, html, source_app, timestamp, device_id, content_hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            params![
                id_str,
                item.content_type as u8,
                item.text,
                image_data,
                image_format,
                width,
                height,
                item.html,
                item.source_app,
                timestamp,
                device_id_str,
                content_hash,
            ],
        ).map_err(|e| Error::Database(e.into()))?;

        // Insert tags
        for tag in &item.tags {
            self.db.execute(
                "INSERT OR IGNORE INTO tags (item_id, tag) VALUES (?1, ?2)",
                params![id_str, tag.0],
            ).map_err(|e| Error::Database(e.into()))?;
        }

        // Insert metadata
        for (key, value) in &item.metadata {
            self.db.execute(
                "INSERT OR IGNORE INTO metadata (item_id, key, value) VALUES (?1, ?2, ?3)",
                params![id_str, key, value],
            ).map_err(|e| Error::Database(e.into()))?;
        }

        info!("Added item {} to history", item.id);
        Ok(())
    }

    /// Search for items by text content and/or tags
    pub fn search(&self, query: &str, tags: &[Tag]) -> Vec<ClipboardItem> {
        let mut items = Vec::new();
        let pattern = format!("%{}%", query);
        
        if tags.is_empty() {
            let sql = "SELECT id, content_type, text, image_data, image_format, width, height, html, source_app, timestamp, device_id 
                       FROM items 
                       WHERE text LIKE ?1 
                       ORDER BY timestamp DESC 
                       LIMIT 100";
            
            if let Ok(mut stmt) = self.db.prepare(sql) {
                if let Ok(rows) = stmt.query_map(params![pattern], |row| self.row_to_item(row)) {
                    for row in rows.flatten() {
                        items.push(row);
                    }
                }
            }
        } else {
            // Simple tag search - check each tag
            let placeholders: Vec<String> = tags.iter().map(|_| "?".to_string()).collect();
            let placeholders = placeholders.join(",");
            let sql = format!(
                "SELECT DISTINCT i.id, i.content_type, i.text, i.image_data, i.image_format, i.width, i.height, i.html, i.source_app, i.timestamp, i.device_id 
                 FROM items i 
                 JOIN tags t ON i.id = t.item_id 
                 WHERE i.text LIKE ?1 AND t.tag IN ({})
                 ORDER BY i.timestamp DESC 
                 LIMIT 100",
                placeholders
            );
            
            let tag_values: Vec<&str> = tags.iter().map(|t| t.0.as_str()).collect();
            
            if let Ok(mut stmt) = self.db.prepare(&sql) {
                let params = rusqlite::params_from_iter(
                    std::iter::once(pattern.as_str()).chain(tag_values.iter().map(|s| *s))
                );
                if let Ok(rows) = stmt.query_map(params, |row| self.row_to_item(row)) {
                    for row in rows.flatten() {
                        items.push(row);
                    }
                }
            }
        }

        items
    }

    /// Get recent items
    pub fn get_recent(&self, limit: usize) -> Vec<ClipboardItem> {
        let mut items = Vec::new();
        
        let sql = "SELECT id, content_type, text, image_data, image_format, width, height, html, source_app, timestamp, device_id 
                   FROM items 
                   ORDER BY timestamp DESC 
                   LIMIT ?1";

        if let Ok(mut stmt) = self.db.prepare(sql) {
            if let Ok(rows) = stmt.query_map(params![limit as i32], |row| self.row_to_item(row)) {
                for row in rows.flatten() {
                    items.push(row);
                }
            }
        }

        items
    }

    /// Get item by ID
    pub fn get_by_id(&self, id: &ItemId) -> Option<ClipboardItem> {
        let id_str = id.to_string();
        let sql = "SELECT id, content_type, text, image_data, image_format, width, height, html, source_app, timestamp, device_id 
                   FROM items WHERE id = ?1";

        if let Ok(mut stmt) = self.db.prepare(sql) {
            if let Ok(row) = stmt.query_row(params![id_str], |row| {
                // Just get the raw values, don't call self methods
                let id_str: String = row.get(0)?;
                let content_type_u8: u8 = row.get(1)?;
                let text: Option<String> = row.get(2)?;
                let image_data: Option<Vec<u8>> = row.get(3)?;
                let image_format: Option<String> = row.get(4)?;
                let width: Option<u32> = row.get(5)?;
                let height: Option<u32> = row.get(6)?;
                let html: Option<String> = row.get(7)?;
                let source_app: Option<String> = row.get(8)?;
                let timestamp_str: String = row.get(9)?;
                let device_id_str: String = row.get(10)?;
                
                Ok((id_str, content_type_u8, text, image_data, image_format, width, height, html, source_app, timestamp_str, device_id_str))
            }) {
                return Some(self.build_item_from_row(row));
            }
        }
        None
    }

    /// Build ClipboardItem from raw row data
    fn build_item_from_row(&self, row: (String, u8, Option<String>, Option<Vec<u8>>, Option<String>, Option<u32>, Option<u32>, Option<String>, Option<String>, String, String)) -> ClipboardItem {
        let (id_str, content_type_u8, text, image_data, image_format, width, height, html, source_app, timestamp_str, device_id_str) = row;

        let id = ItemId::parse_str(&id_str).unwrap_or_else(|_| ItemId::nil());
        let device_id = DeviceId::parse_str(&device_id_str).unwrap_or_else(|_| DeviceId::nil());
        let timestamp = chrono::DateTime::parse_from_rfc3339(&timestamp_str)
            .map(|dt| dt.with_timezone(&chrono::Utc))
            .unwrap_or_else(|_| chrono::Utc::now());

        let content_type = match content_type_u8 {
            0 => ContentType::Text,
            1 => ContentType::Image,
            2 => ContentType::Html,
            _ => ContentType::Text,
        };

        let image = match (image_data, image_format, width, height) {
            (Some(data), Some(format), Some(w), Some(h)) => Some(ImageData {
                format,
                width: w,
                height: h,
                data,
            }),
            _ => None,
        };

        // Load tags
        let tags: Vec<Tag> = self.db.prepare("SELECT tag FROM tags WHERE item_id = ?1")
            .ok()
            .and_then(|mut stmt| {
                let rows = stmt.query_map(params![id_str], |row| row.get(0)).ok()?;
                Some(rows.filter_map(|r| r.ok()).map(Tag).collect())
            })
            .unwrap_or_default();

        // Load metadata
        let metadata: std::collections::HashMap<String, String> = self.db
            .prepare("SELECT key, value FROM metadata WHERE item_id = ?1")
            .ok()
            .and_then(|mut stmt| {
                let rows = stmt.query_map(params![id_str], |row| Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))).ok()?;
                Some(rows.filter_map(|r| r.ok()).collect())
            })
            .unwrap_or_default();

        ClipboardItem {
            id,
            content_type,
            text,
            image,
            html,
            source_app,
            timestamp,
            device_id,
            tags,
            metadata,
        }
    }

    /// Convert database row to ClipboardItem (simplified version for query_map)
    fn row_to_item(&self, row: &rusqlite::Row) -> rusqlite::Result<ClipboardItem> {
        let id_str: String = row.get(0)?;
        let content_type_u8: u8 = row.get(1)?;
        let text: Option<String> = row.get(2)?;
        let image_data: Option<Vec<u8>> = row.get(3)?;
        let image_format: Option<String> = row.get(4)?;
        let width: Option<u32> = row.get(5)?;
        let height: Option<u32> = row.get(6)?;
        let html: Option<String> = row.get(7)?;
        let source_app: Option<String> = row.get(8)?;
        let timestamp_str: String = row.get(9)?;
        let device_id_str: String = row.get(10)?;

        let id = ItemId::parse_str(&id_str).unwrap_or_else(|_| ItemId::nil());
        let device_id = DeviceId::parse_str(&device_id_str).unwrap_or_else(|_| DeviceId::nil());
        let timestamp = chrono::DateTime::parse_from_rfc3339(&timestamp_str)
            .map(|dt| dt.with_timezone(&chrono::Utc))
            .unwrap_or_else(|_| chrono::Utc::now());

        let content_type = match content_type_u8 {
            0 => ContentType::Text,
            1 => ContentType::Image,
            2 => ContentType::Html,
            _ => ContentType::Text,
        };

        let image = match (image_data, image_format, width, height) {
            (Some(data), Some(format), Some(w), Some(h)) => Some(ImageData {
                format,
                width: w,
                height: h,
                data,
            }),
            _ => None,
        };

        // Note: tags and metadata are loaded separately when needed
        Ok(ClipboardItem {
            id,
            content_type,
            text,
            image,
            html,
            source_app,
            timestamp,
            device_id,
            tags: vec![],
            metadata: std::collections::HashMap::new(),
        })
    }

    /// Delete item by ID
    pub fn delete(&self, id: &ItemId) -> Result<()> {
        let id_str = id.to_string();
        self.db.execute("DELETE FROM items WHERE id = ?1", params![id_str])
            .map_err(|e| Error::Database(e.into()))?;
        info!("Deleted item {}", id);
        Ok(())
    }

    /// Clear all history
    pub fn clear(&self) -> Result<()> {
        self.db.execute("DELETE FROM items", [])
            .map_err(|e| Error::Database(e.into()))?;
        info!("Cleared all history");
        Ok(())
    }

    /// Get item count
    pub fn count(&self) -> usize {
        self.db.query_row("SELECT COUNT(*) FROM items", [], |row| row.get(0))
            .unwrap_or(0)
    }

    /// Compute content hash for deduplication
    fn compute_hash(&self, item: &ClipboardItem) -> String {
        use std::collections::hash_map::DefaultHasher;
        use std::hash::{Hash, Hasher};
        
        let mut hasher = DefaultHasher::new();
        match &item.content_type {
            ContentType::Text => {
                item.text.hash(&mut hasher);
            }
            ContentType::Image => {
                if let Some(img) = &item.image {
                    img.data.hash(&mut hasher);
                }
            }
            ContentType::Html => {
                item.html.hash(&mut hasher);
            }
        }
        format!("{:x}", hasher.finish())
    }

    /// Check if item is a duplicate
    fn is_duplicate(&self, content_hash: &str) -> Result<bool> {
        let count: i32 = self.db.query_row(
            "SELECT COUNT(*) FROM items WHERE content_hash = ?1",
            params![content_hash],
            |row| row.get(0),
        ).map_err(|e| Error::Database(e.into()))?;
        
        Ok(count > 0)
    }

    /// Evict old items if exceeding max
    fn evict_if_needed(&self) -> Result<()> {
        let count = self.count();
        if count >= self.max_items {
            let to_remove = count - self.max_items + 1;
            self.db.execute(
                "DELETE FROM items WHERE id IN (
                    SELECT id FROM items ORDER BY timestamp ASC LIMIT ?1
                )",
                params![to_remove as i32],
            ).map_err(|e| Error::Database(e.into()))?;
            info!("Evicted {} old items", to_remove);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_in_memory_history() {
        let manager = HistoryManager::in_memory(100).unwrap();
        assert_eq!(manager.count(), 0);
    }

    #[test]
    fn test_add_item() {
        let manager = HistoryManager::in_memory(100).unwrap();
        let item = ClipboardItem {
            id: ItemId::new_v4(),
            content_type: ContentType::Text,
            text: Some("Hello, World!".to_string()),
            image: None,
            html: None,
            source_app: Some("test".to_string()),
            timestamp: chrono::Utc::now(),
            device_id: DeviceId::new_v4(),
            tags: vec![Tag::new("test")],
            metadata: std::collections::HashMap::new(),
        };
        
        manager.add(&item).unwrap();
        assert_eq!(manager.count(), 1);
    }

    #[test]
    fn test_deduplication() {
        let manager = HistoryManager::in_memory(100).unwrap();
        
        let item1 = ClipboardItem {
            id: ItemId::new_v4(),
            content_type: ContentType::Text,
            text: Some("Same content".to_string()),
            image: None,
            html: None,
            source_app: None,
            timestamp: chrono::Utc::now(),
            device_id: DeviceId::new_v4(),
            tags: vec![],
            metadata: std::collections::HashMap::new(),
        };
        
        let item2 = ClipboardItem {
            id: ItemId::new_v4(),
            content_type: ContentType::Text,
            text: Some("Same content".to_string()),
            image: None,
            html: None,
            source_app: None,
            timestamp: chrono::Utc::now(),
            device_id: DeviceId::new_v4(),
            tags: vec![],
            metadata: std::collections::HashMap::new(),
        };
        
        manager.add(&item1).unwrap();
        manager.add(&item2).unwrap(); // Should be skipped as duplicate
        assert_eq!(manager.count(), 1);
    }
}