//! Persistent storage layer using sled database

use crate::types::{VectorRecord, Result, DatabaseStats};
use sled::{Db, Tree};
use std::path::Path;
use std::sync::Arc;

/// Storage backend for vector records using sled
pub struct VectorStorage {
    /// Main database instance
    db: Db,
    /// Tree for storing vector records
    vectors_tree: Tree,
    /// Tree for storing configuration
    config_tree: Tree,
}

impl VectorStorage {
    /// Create a new storage instance
    pub fn new<P: AsRef<Path>>(db_path: P) -> Result<Self> {
        let db = sled::open(db_path)?;
        
        let vectors_tree = db.open_tree("vectors")?;
        let config_tree = db.open_tree("config")?;

        Ok(Self {
            db,
            vectors_tree,
            config_tree,
        })
    }

    /// Create an in-memory storage instance (for testing)
    pub fn new_temp() -> Result<Self> {
        let db = sled::Config::new().temporary(true).open()?;
        
        let vectors_tree = db.open_tree("vectors")?;
        let config_tree = db.open_tree("config")?;

        Ok(Self {
            db,
            vectors_tree,
            config_tree,
        })
    }

    /// Insert or update a vector record
    pub fn insert_vector(&self, record: &VectorRecord) -> Result<()> {
        let key = record.id.as_bytes();
        let value = bincode::serialize(record)?;
        
        self.vectors_tree.insert(key, value)?;
        self.db.flush()?;
        
        Ok(())
    }

    /// Get a vector record by ID
    pub fn get_vector(&self, id: &str) -> Result<Option<VectorRecord>> {
        let key = id.as_bytes();
        
        if let Some(value) = self.vectors_tree.get(key)? {
            let record: VectorRecord = bincode::deserialize(&value)?;
            Ok(Some(record))
        } else {
            Ok(None)
        }
    }

    /// Delete a vector record by ID
    pub fn delete_vector(&self, id: &str) -> Result<bool> {
        let key = id.as_bytes();
        let existed = self.vectors_tree.remove(key)?.is_some();
        
        if existed {
            self.db.flush()?;
        }
        
        Ok(existed)
    }

    /// Get all vector IDs
    pub fn get_all_ids(&self) -> Result<Vec<String>> {
        let mut ids = Vec::new();
        
        for result in self.vectors_tree.iter() {
            let (key, _) = result?;
            let id = String::from_utf8_lossy(&key).to_string();
            ids.push(id);
        }
        
        Ok(ids)
    }

    /// Get all vector records
    pub fn get_all_vectors(&self) -> Result<Vec<VectorRecord>> {
        let mut records = Vec::new();
        
        for result in self.vectors_tree.iter() {
            let (_, value) = result?;
            let record: VectorRecord = bincode::deserialize(&value)?;
            records.push(record);
        }
        
        Ok(records)
    }

    /// Get vectors in batches for memory efficiency
    pub fn get_vectors_batch(&self, offset: usize, limit: usize) -> Result<Vec<VectorRecord>> {
        let mut records = Vec::new();
        let mut count = 0;
        let mut skipped = 0;
        
        for result in self.vectors_tree.iter() {
            if skipped < offset {
                skipped += 1;
                continue;
            }
            
            if count >= limit {
                break;
            }
            
            let (_, value) = result?;
            let record: VectorRecord = bincode::deserialize(&value)?;
            records.push(record);
            count += 1;
        }
        
        Ok(records)
    }

    /// Count total number of vectors
    pub fn count_vectors(&self) -> Result<usize> {
        Ok(self.vectors_tree.len())
    }

    /// Check if a vector exists
    pub fn contains_vector(&self, id: &str) -> Result<bool> {
        let key = id.as_bytes();
        Ok(self.vectors_tree.contains_key(key)?)
    }

    /// Clear all vectors
    pub fn clear_vectors(&self) -> Result<()> {
        self.vectors_tree.clear()?;
        self.db.flush()?;
        Ok(())
    }

    /// Get database statistics
    pub fn get_stats(&self) -> Result<DatabaseStats> {
        let total_vectors = self.count_vectors()?;
        let disk_size = self.calculate_disk_size()?;
        
        // Calculate average dimension by sampling
        let avg_dimension = if total_vectors > 0 {
            let sample_size = std::cmp::min(100, total_vectors);
            let sample_records = self.get_vectors_batch(0, sample_size)?;
            
            if !sample_records.is_empty() {
                let total_dims: usize = sample_records.iter().map(|r| r.dimension()).sum();
                total_dims as f32 / sample_records.len() as f32
            } else {
                0.0
            }
        } else {
            0.0
        };

        Ok(DatabaseStats {
            total_vectors,
            cached_vectors: 0, // This will be set by the main DB
            avg_dimension,
            disk_size,
            memory_usage: 0, // This will be calculated by the main DB
        })
    }

    /// Calculate approximate disk size
    fn calculate_disk_size(&self) -> Result<u64> {
        // sled doesn't provide direct size info, so we estimate
        let mut size = 0u64;
        
        for result in self.vectors_tree.iter() {
            let (key, value) = result?;
            size += key.len() as u64 + value.len() as u64;
        }
        
        Ok(size)
    }

    /// Store configuration value
    pub fn set_config(&self, key: &str, value: &str) -> Result<()> {
        self.config_tree.insert(key.as_bytes(), value.as_bytes())?;
        self.db.flush()?;
        Ok(())
    }

    /// Get configuration value
    pub fn get_config(&self, key: &str) -> Result<Option<String>> {
        if let Some(value) = self.config_tree.get(key.as_bytes())? {
            Ok(Some(String::from_utf8_lossy(&value).to_string()))
        } else {
            Ok(None)
        }
    }

    /// Compact the database to reclaim space
    pub fn compact(&self) -> Result<()> {
        // sled automatically compacts, but we can force a flush
        self.db.flush()?;
        Ok(())
    }

    /// Export all data to a file
    pub fn export_to_file<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let records = self.get_all_vectors()?;
        let data = bincode::serialize(&records)?;
        std::fs::write(path, data)?;
        Ok(())
    }

    /// Import data from a file
    pub fn import_from_file<P: AsRef<Path>>(&self, path: P) -> Result<usize> {
        let data = std::fs::read(path)?;
        let records: Vec<VectorRecord> = bincode::deserialize(&data)?;
        
        let count = records.len();
        for record in records {
            self.insert_vector(&record)?;
        }
        
        Ok(count)
    }

    /// Batch insert multiple vectors efficiently
    pub fn batch_insert(&self, records: &[VectorRecord]) -> Result<()> {
        let mut batch = sled::Batch::default();
        
        for record in records {
            let key = record.id.as_bytes();
            let value = bincode::serialize(record)?;
            batch.insert(key, value);
        }
        
        self.vectors_tree.apply_batch(batch)?;
        self.db.flush()?;
        
        Ok(())
    }

    /// Get vectors by ID prefix (useful for namespacing)
    pub fn get_vectors_by_prefix(&self, prefix: &str) -> Result<Vec<VectorRecord>> {
        let mut records = Vec::new();
        let prefix_bytes = prefix.as_bytes();
        
        for result in self.vectors_tree.scan_prefix(prefix_bytes) {
            let (_, value) = result?;
            let record: VectorRecord = bincode::deserialize(&value)?;
            records.push(record);
        }
        
        Ok(records)
    }

    /// Close the database gracefully
    pub fn close(&self) -> Result<()> {
        self.db.flush()?;
        Ok(())
    }
}

/// Thread-safe wrapper around VectorStorage
#[derive(Clone)]
pub struct SharedStorage {
    storage: Arc<VectorStorage>,
}

impl SharedStorage {
    pub fn new(storage: VectorStorage) -> Self {
        Self {
            storage: Arc::new(storage),
        }
    }

    pub fn insert_vector(&self, record: &VectorRecord) -> Result<()> {
        self.storage.insert_vector(record)
    }

    pub fn get_vector(&self, id: &str) -> Result<Option<VectorRecord>> {
        self.storage.get_vector(id)
    }

    pub fn delete_vector(&self, id: &str) -> Result<bool> {
        self.storage.delete_vector(id)
    }

    pub fn get_all_vectors(&self) -> Result<Vec<VectorRecord>> {
        self.storage.get_all_vectors()
    }

    pub fn get_vectors_batch(&self, offset: usize, limit: usize) -> Result<Vec<VectorRecord>> {
        self.storage.get_vectors_batch(offset, limit)
    }

    pub fn count_vectors(&self) -> Result<usize> {
        self.storage.count_vectors()
    }

    pub fn get_stats(&self) -> Result<DatabaseStats> {
        self.storage.get_stats()
    }

    pub fn batch_insert(&self, records: &[VectorRecord]) -> Result<()> {
        self.storage.batch_insert(records)
    }

    pub fn export_to_file<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        self.storage.export_to_file(path)
    }

    pub fn import_from_file<P: AsRef<Path>>(&self, path: P) -> Result<usize> {
        self.storage.import_from_file(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::VectorRecord;


    #[test]
    fn test_storage_operations() {
        let storage = VectorStorage::new_temp().unwrap();
        
        // Test insert and get
        let record = VectorRecord::new("test1".to_string(), vec![1.0, 2.0, 3.0]);
        storage.insert_vector(&record).unwrap();
        
        let retrieved = storage.get_vector("test1").unwrap().unwrap();
        assert_eq!(retrieved.id, "test1");
        assert_eq!(retrieved.vector, vec![1.0, 2.0, 3.0]);
        
        // Test count
        assert_eq!(storage.count_vectors().unwrap(), 1);
        
        // Test delete
        assert!(storage.delete_vector("test1").unwrap());
        assert_eq!(storage.count_vectors().unwrap(), 0);
    }

    #[test]
    fn test_batch_operations() {
        let storage = VectorStorage::new_temp().unwrap();
        
        let records = vec![
            VectorRecord::new("batch1".to_string(), vec![1.0, 2.0]),
            VectorRecord::new("batch2".to_string(), vec![3.0, 4.0]),
            VectorRecord::new("batch3".to_string(), vec![5.0, 6.0]),
        ];
        
        storage.batch_insert(&records).unwrap();
        assert_eq!(storage.count_vectors().unwrap(), 3);
        
        let batch = storage.get_vectors_batch(1, 2).unwrap();
        assert_eq!(batch.len(), 2);
    }

    #[test]
    fn test_export_import() {
        let storage1 = VectorStorage::new_temp().unwrap();
        let storage2 = VectorStorage::new_temp().unwrap();
        
        // Insert data in first storage
        let record = VectorRecord::new("export_test".to_string(), vec![1.0, 2.0, 3.0]);
        storage1.insert_vector(&record).unwrap();
        
        // Export and import
        let temp_file = tempfile::NamedTempFile::new().unwrap();
        storage1.export_to_file(temp_file.path()).unwrap();
        
        let imported_count = storage2.import_from_file(temp_file.path()).unwrap();
        assert_eq!(imported_count, 1);
        
        let retrieved = storage2.get_vector("export_test").unwrap().unwrap();
        assert_eq!(retrieved.vector, vec![1.0, 2.0, 3.0]);
    }
}