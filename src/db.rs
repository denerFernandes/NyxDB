//! Main database engine that integrates storage, indexing, and search functionality

use crate::types::{
    Metric, SearchResult, VectorRecord, NyxConfig, NyxError, Result, 
    DatabaseStats, BatchInsert, SearchParams, SearchResultWithMetadata
};
use crate::storage::{VectorStorage, SharedStorage};
use crate::index::VectorIndex;
use crate::hnsw::{HnswIndex, storage::HnswStorage};
use crate::traits::VectorIndexTrait;
use crate::utils::validate_vector;
use std::path::Path;
use std::sync::{Arc, RwLock};
use std::collections::HashMap;
use std::time::Instant;

/// Cache entry with access tracking
#[derive(Clone)]
struct CacheEntry {
    vector: Arc<Vec<f32>>,
    last_accessed: Instant,
    access_count: u32,
}

/// Main vector database that combines in-memory indexing with persistent storage
pub struct NyxDB {
    /// In-memory vector index for fast search (flat index)
    flat_index: Option<VectorIndex>,
    /// HNSW index for approximate nearest neighbor search
    hnsw_index: Option<HnswIndex>,
    /// Persistent storage backend
    storage: Option<SharedStorage>,
    /// HNSW persistent storage
    hnsw_storage: Option<HnswStorage>,
    /// Database configuration
    config: NyxConfig,
    /// Cache for recently accessed vectors with LRU tracking
    cache: Arc<RwLock<HashMap<String, CacheEntry>>>,
    /// Maximum cache size
    max_cache_size: usize,
}

impl NyxDB {
    /// Helper method to get the appropriate index based on configuration
    fn get_index(&self) -> &dyn VectorIndexTrait {
        if self.config.hnsw.is_some() {
            self.hnsw_index.as_ref().unwrap()
        } else {
            self.flat_index.as_ref().unwrap()
        }
    }

    /// Helper method to get the appropriate mutable index based on configuration
    fn get_index_mut(&mut self) -> &mut dyn VectorIndexTrait {
        if self.config.hnsw.is_some() {
            self.hnsw_index.as_mut().unwrap()
        } else {
            self.flat_index.as_mut().unwrap()
        }
    }
    /// Create a new NyxDB instance
    pub fn new<P: AsRef<Path>>(db_path: P, metric: Metric, persistent: bool) -> Result<Self> {
        let config = NyxConfig {
            metric,
            persistent,
            ..Default::default()
        };
        Self::with_config(db_path, config)
    }

    /// Create a new NyxDB instance with custom configuration
    pub fn with_config<P: AsRef<Path>>(db_path: P, config: NyxConfig) -> Result<Self> {
        let (flat_index, hnsw_index, hnsw_storage) = if let Some(hnsw_config) = &config.hnsw {
            // Use HNSW index
            let hnsw_storage = if config.persistent {
                Some(HnswStorage::new(db_path.as_ref().join("hnsw"))?)
            } else {
                Some(HnswStorage::new_temp()?)
            };
            
            let hnsw_index = HnswIndex::with_config(hnsw_config.clone());
            (None, Some(hnsw_index), hnsw_storage)
        } else {
            // Use flat index
            let flat_index = VectorIndex::new(config.metric);
            (Some(flat_index), None, None)
        };
        
        let storage = if config.persistent {
            let storage = VectorStorage::new(db_path)?;
            Some(SharedStorage::new(storage))
        } else {
            None
        };

        let max_cache_size = config.cache_size.unwrap_or(10000);

        let mut db = Self {
            flat_index,
            hnsw_index,
            storage,
            hnsw_storage,
            config,
            cache: Arc::new(RwLock::new(HashMap::new())),
            max_cache_size,
        };

        // Load existing vectors from storage if persistent
        if let Some(ref _storage) = db.storage {
            db.load_from_storage()?;
        }

        // Configure rayon thread pool if specified
        if let Some(num_threads) = db.config.num_threads {
            rayon::ThreadPoolBuilder::new()
                .num_threads(num_threads)
                .build_global()
                .map_err(|e| NyxError::InvalidConfig {
                    message: format!("Failed to configure thread pool: {}", e),
                })?;
        }

        Ok(db)
    }

    /// Create an in-memory only database (for testing)
    pub fn new_temp(metric: Metric) -> Self {
        let config = NyxConfig {
            metric,
            persistent: false,
            ..Default::default()
        };

        Self {
            flat_index: Some(VectorIndex::new(metric)),
            hnsw_index: None,
            storage: None,
            hnsw_storage: None,
            config,
            cache: Arc::new(RwLock::new(HashMap::new())),
            max_cache_size: 10000,
        }
    }

    /// Insert a vector into the database
    pub fn insert(&mut self, id: &str, vector: &[f32]) -> Result<()> {
        validate_vector(vector)?;
        
        let record = VectorRecord::new(id.to_string(), vector.to_vec());
        self.insert_record(record)
    }

    /// Insert a vector with metadata
    pub fn insert_with_metadata(
        &mut self, 
        id: &str, 
        vector: &[f32], 
        metadata: HashMap<String, String>
    ) -> Result<()> {
        validate_vector(vector)?;
        
        let record = VectorRecord::new(id.to_string(), vector.to_vec())
            .with_metadata(metadata);
        self.insert_record(record)
    }

    /// Insert a complete vector record
    pub fn insert_record(&mut self, record: VectorRecord) -> Result<()> {
        validate_vector(&record.vector)?;

        // Insert into the appropriate index
        if let Some(ref mut hnsw_index) = self.hnsw_index {
            hnsw_index.insert_with_metadata(
                record.id.clone(),
                record.vector.clone(),
                record.metadata.clone(),
            )?;
            
            // Save to HNSW storage if persistent
            if let Some(ref hnsw_storage) = self.hnsw_storage {
                hnsw_storage.save_index(hnsw_index)?;
            }
        } else if let Some(ref mut flat_index) = self.flat_index {
            flat_index.insert_with_metadata(
                record.id.clone(),
                record.vector.clone(),
                record.metadata.clone(),
            )?;
        }

        // Persist to storage if enabled
        if let Some(ref storage) = self.storage {
            storage.insert_vector(&record)?;
        }

        // Update cache
        self.update_cache(record.id.clone(), record.vector);

        Ok(())
    }

    /// Search for similar vectors
    pub fn search(&self, query: &[f32], top_k: usize) -> Result<Vec<SearchResult>> {
        validate_vector(query)?;
        
        if let Some(ref hnsw_index) = self.hnsw_index {
            hnsw_index.search(query, top_k)
        } else if let Some(ref flat_index) = self.flat_index {
            flat_index.search(query, top_k)
        } else {
            Err(NyxError::DatabaseNotInitialized)
        }
    }

    /// Search with advanced parameters
    pub fn search_with_params(
        &self, 
        query: &[f32], 
        params: &SearchParams
    ) -> Result<Vec<SearchResultWithMetadata>> {
        validate_vector(query)?;
        
        if let Some(ref hnsw_index) = self.hnsw_index {
            hnsw_index.search_with_params(query, params)
        } else if let Some(ref flat_index) = self.flat_index {
            flat_index.search_with_params(query, params)
        } else {
            Err(NyxError::DatabaseNotInitialized)
        }
    }

    /// Remove a vector from the database
    pub fn remove(&mut self, id: &str) -> Result<bool> {
        let removed_from_index = self.get_index_mut().remove(id);
        
        let removed_from_storage = if let Some(ref storage) = self.storage {
            storage.delete_vector(id)?
        } else {
            false
        };

        // Remove from cache
        if let Ok(mut cache) = self.cache.write() {
            cache.remove(id);
        }

        Ok(removed_from_index || removed_from_storage)
    }

    /// Check if a vector exists
    pub fn contains(&self, id: &str) -> bool {
        self.get_index().contains(id)
    }

    /// Get the number of vectors in the database
    pub fn len(&self) -> usize {
        self.get_index().len()
    }

    /// Check if the database is empty
    pub fn is_empty(&self) -> bool {
        self.get_index().is_empty()
    }

    /// Get a vector by ID
    pub fn get_vector(&self, id: &str) -> Option<Vec<f32>> {
        // Try cache first with access tracking
        if let Some(cached_vector) = self.get_from_cache(id) {
            return Some(cached_vector.as_ref().clone());
        }

        // Try in-memory index
        if let Some(vector) = self.get_index().get_vector(id) {
            let vector_clone = vector.to_vec();
            // Update cache for future access
            self.update_cache(id.to_string(), vector_clone.clone());
            return Some(vector_clone);
        }

        // Try storage as last resort
        if let Some(ref storage) = self.storage {
            if let Ok(Some(record)) = storage.get_vector(id) {
                let vector_clone = record.vector.clone();
                // Update cache for future access
                self.update_cache(id.to_string(), vector_clone.clone());
                return Some(vector_clone);
            }
        }

        None
    }

    /// Get metadata for a vector
    pub fn get_metadata(&self, id: &str) -> Option<HashMap<String, String>> {
        self.get_index().get_metadata(id).cloned()
    }

    /// Update metadata for a vector
    pub fn update_metadata(&mut self, id: &str, metadata: HashMap<String, String>) -> Result<bool> {
        if !self.get_index_mut().update_metadata(id, metadata.clone()) {
            return Ok(false);
        }

        // Update in storage if persistent
        if let Some(ref storage) = self.storage {
            if let Ok(Some(mut record)) = storage.get_vector(id) {
                record.metadata = Some(metadata);
                storage.insert_vector(&record)?;
            }
        }

        Ok(true)
    }

    /// Batch insert multiple vectors
    pub fn batch_insert(&mut self, batch: BatchInsert) -> Result<usize> {
        let mut inserted = 0;

        // Validate all vectors first
        for record in &batch.records {
            validate_vector(&record.vector)?;
        }

        // Insert into index
        inserted += self.get_index_mut().batch_insert(batch.records.clone())?;

        // Persist to storage if enabled
        if let Some(ref storage) = self.storage {
            storage.batch_insert(&batch.records)?;
        }

        // Update cache for recently inserted vectors
        for record in batch.records {
            self.update_cache(record.id, record.vector);
        }

        Ok(inserted)
    }

    /// Clear all vectors from the database
    pub fn clear(&mut self) -> Result<()> {
        self.get_index_mut().clear();
        
        if let Some(ref _storage) = self.storage {
            // Note: sled doesn't have a clear_vectors method, so we'd need to implement it
            // For now, we'll just clear the index
        }

        if let Ok(mut cache) = self.cache.write() {
            cache.clear();
        }

        Ok(())
    }

    /// Get database statistics
    pub fn get_stats(&self) -> Result<DatabaseStats> {
        let mut stats = if let Some(ref storage) = self.storage {
            storage.get_stats()?
        } else {
            DatabaseStats {
                total_vectors: self.len(),
                cached_vectors: 0,
                avg_dimension: 0.0,
                disk_size: 0,
                memory_usage: 0,
            }
        };

        // Update with in-memory statistics
        stats.cached_vectors = if let Ok(cache) = self.cache.read() {
            cache.len()
        } else {
            0
        };

        stats.memory_usage = self.get_index().memory_usage() as u64;
        
        if let Some(dim) = self.get_index().dimension() {
            stats.avg_dimension = dim as f32;
        }

        Ok(stats)
    }

    /// Save the current index to a file
    pub fn save_index<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        if let Some(ref storage) = self.storage {
            storage.export_to_file(path)?;
        } else {
            return Err(NyxError::InvalidConfig {
                message: "Cannot save index without persistent storage".to_string(),
            });
        }
        Ok(())
    }

    /// Load index from a file
    pub fn load_index<P: AsRef<Path>>(&mut self, path: P) -> Result<usize> {
        if let Some(ref storage) = self.storage {
            let count = storage.import_from_file(path)?;
            self.load_from_storage()?;
            Ok(count)
        } else {
            Err(NyxError::InvalidConfig {
                message: "Cannot load index without persistent storage".to_string(),
            })
        }
    }

    /// Find vectors within a similarity threshold
    pub fn find_within_threshold(&self, query: &[f32], threshold: f32) -> Result<Vec<SearchResult>> {
        validate_vector(query)?;
        self.get_index().find_within_threshold(query, threshold)
    }

    /// Get k-nearest neighbors with both similarity and distance scores
    pub fn knn_with_distances(&self, query: &[f32], k: usize) -> Result<Vec<(String, f32, f32)>> {
        validate_vector(query)?;
        self.get_index().knn_with_distances(query, k)
    }

    /// Compact the database to optimize storage
    pub fn compact(&self) -> Result<()> {
        if let Some(ref storage) = self.storage {
            storage.get_stats()?; // This will trigger any internal compaction
        }
        Ok(())
    }

    /// Get the current configuration
    pub fn get_config(&self) -> &NyxConfig {
        &self.config
    }

    /// Load vectors from persistent storage into memory index
    fn load_from_storage(&mut self) -> Result<()> {
        if let Some(ref storage) = self.storage {
            let records = storage.get_all_vectors()?;
            
            for record in records {
                // Insert into index without re-persisting
                self.get_index_mut().insert_with_metadata(
                    record.id.clone(),
                    record.vector.clone(),
                    record.metadata.clone(),
                )?;
                
                // Add to cache
                self.update_cache(record.id, record.vector);
            }
        }
        Ok(())
    }

    /// Update the cache with a new vector
    /// Update cache with access tracking
    fn update_cache(&self, id: String, vector: Vec<f32>) {
        if let Ok(mut cache) = self.cache.write() {
            self.manage_cache_size(&mut cache);
            let entry = CacheEntry {
                vector: Arc::new(vector),
                last_accessed: Instant::now(),
                access_count: 1,
            };
            cache.insert(id, entry);
        }
    }

    /// Get from cache and update access tracking
    fn get_from_cache(&self, id: &str) -> Option<Arc<Vec<f32>>> {
        if let Ok(mut cache) = self.cache.write() {
            if let Some(entry) = cache.get_mut(id) {
                entry.last_accessed = Instant::now();
                entry.access_count += 1;
                return Some(entry.vector.clone());
            }
        }
        None
    }

    /// Manage cache size using LRU eviction policy
    fn manage_cache_size(&self, cache: &mut HashMap<String, CacheEntry>) {
        if cache.len() >= self.max_cache_size {
            // Collect entries with their access times for sorting
            let mut entries: Vec<(String, Instant)> = cache
                .iter()
                .map(|(id, entry)| (id.clone(), entry.last_accessed))
                .collect();
            
            // Sort by access time (oldest first)
            entries.sort_by_key(|(_, last_accessed)| *last_accessed);
            
            // Remove oldest 25% of entries
            let remove_count = cache.len() / 4;
            for (id, _) in entries.iter().take(remove_count) {
                cache.remove(id);
            }
        }
    }
}

/// Thread-safe wrapper around NyxDB
pub struct SharedNyxDB {
    db: Arc<RwLock<NyxDB>>,
}

impl SharedNyxDB {
    pub fn new(db: NyxDB) -> Self {
        Self {
            db: Arc::new(RwLock::new(db)),
        }
    }

    pub fn insert(&self, id: &str, vector: &[f32]) -> Result<()> {
        let mut db = self.db.write().unwrap();
        db.insert(id, vector)
    }

    pub fn insert_with_metadata(&self, id: &str, vector: &[f32], metadata: HashMap<String, String>) -> Result<()> {
        let mut db = self.db.write().unwrap();
        db.insert_with_metadata(id, vector, metadata)
    }

    pub fn search(&self, query: &[f32], top_k: usize) -> Result<Vec<SearchResult>> {
        let db = self.db.read().unwrap();
        db.search(query, top_k)
    }

    pub fn remove(&self, id: &str) -> Result<bool> {
        let mut db = self.db.write().unwrap();
        db.remove(id)
    }

    pub fn contains(&self, id: &str) -> bool {
        let db = self.db.read().unwrap();
        db.contains(id)
    }

    pub fn len(&self) -> usize {
        let db = self.db.read().unwrap();
        db.len()
    }

    pub fn is_empty(&self) -> bool {
        let db = self.db.read().unwrap();
        db.is_empty()
    }

    pub fn clear(&self) -> Result<()> {
        let mut db = self.db.write().unwrap();
        db.clear()
    }

    pub fn save_index<P: AsRef<Path>>(&self, path: P) -> Result<()> {
        let db = self.db.read().unwrap();
        db.save_index(path)
    }

    pub fn get_stats(&self) -> Result<DatabaseStats> {
        let db = self.db.read().unwrap();
        db.get_stats()
    }
}

impl Clone for SharedNyxDB {
    fn clone(&self) -> Self {
        Self {
            db: Arc::clone(&self.db),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_vectra_db_basic_operations() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        // Test insertion
        db.insert("vec1", &[1.0, 0.0, 0.0]).unwrap();
        db.insert("vec2", &[0.0, 1.0, 0.0]).unwrap();
        
        assert_eq!(db.len(), 2);
        assert!(db.contains("vec1"));
        
        // Test search
        let results = db.search(&[1.0, 0.1, 0.0], 2).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].id, "vec1");
        
        // Test removal
        assert!(db.remove("vec1").unwrap());
        assert_eq!(db.len(), 1);
        assert!(!db.contains("vec1"));
    }

    #[test]
    fn test_persistent_database() {
        let temp_dir = tempdir().unwrap();
        let db_path = temp_dir.path().join("test_db");
        
        // Create and populate database
        {
            let mut db = NyxDB::new(&db_path, Metric::Cosine, true).unwrap();
            db.insert("persistent_vec", &[0.5, 0.5, 0.5]).unwrap();
            assert_eq!(db.len(), 1);
        }
        
        // Reopen database and verify persistence
        {
            let db = NyxDB::new(&db_path, Metric::Cosine, true).unwrap();
            assert_eq!(db.len(), 1);
            assert!(db.contains("persistent_vec"));
            
            let vector = db.get_vector("persistent_vec").unwrap();
            // Note: vector will be normalized for cosine similarity
            assert_eq!(vector.len(), 3);
        }
    }

    #[test]
    fn test_batch_operations() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        let mut batch = BatchInsert::new();
        batch.add_vector("batch1".to_string(), vec![1.0, 0.0]);
        batch.add_vector("batch2".to_string(), vec![0.0, 1.0]);
        batch.add_vector("batch3".to_string(), vec![1.0, 1.0]);
        
        let inserted = db.batch_insert(batch).unwrap();
        assert_eq!(inserted, 3);
        assert_eq!(db.len(), 3);
    }

    #[test]
    fn test_metadata_operations() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        let mut metadata = HashMap::new();
        metadata.insert("category".to_string(), "test".to_string());
        metadata.insert("label".to_string(), "example".to_string());
        
        db.insert_with_metadata("meta_vec", &[1.0, 2.0, 3.0], metadata.clone()).unwrap();
        
        let retrieved_metadata = db.get_metadata("meta_vec").unwrap();
        assert_eq!(retrieved_metadata.get("category").unwrap(), "test");
        assert_eq!(retrieved_metadata.get("label").unwrap(), "example");
        
        // Update metadata
        let mut new_metadata = HashMap::new();
        new_metadata.insert("category".to_string(), "updated".to_string());
        
        assert!(db.update_metadata("meta_vec", new_metadata).unwrap());
        
        let updated_metadata = db.get_metadata("meta_vec").unwrap();
        assert_eq!(updated_metadata.get("category").unwrap(), "updated");
    }

    #[test]
    fn test_search_with_params() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        let mut metadata = HashMap::new();
        metadata.insert("type".to_string(), "similar".to_string());
        
        db.insert_with_metadata("similar", &[1.0, 0.1], metadata).unwrap();
        db.insert("different", &[0.0, 1.0]).unwrap();
        
        let params = SearchParams::new(10)
            .with_threshold(0.8)
            .with_metadata();
        
        let results = db.search_with_params(&[1.0, 0.0], &params).unwrap();
        
        // Only the similar vector should pass the threshold
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].result.id, "similar");
        assert!(results[0].metadata.is_some());
    }

    #[test]
    fn test_shared_vectra_db() {
        let db = NyxDB::new_temp(Metric::Cosine);
        let shared_db = SharedNyxDB::new(db);
        
        shared_db.insert("shared_vec", &[1.0, 2.0, 3.0]).unwrap();
        assert_eq!(shared_db.len(), 1);
        
        let results = shared_db.search(&[1.0, 2.0, 3.0], 1).unwrap();
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "shared_vec");
    }
}