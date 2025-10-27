//! Core types and data structures for Vectra database

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use thiserror::Error;

/// Supported distance metrics for vector similarity
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[derive(Default)]
pub enum Metric {
    /// Cosine similarity (default, normalized vectors)
    #[default]
    Cosine,
    /// Euclidean distance
    Euclidean,
}


/// Result of a vector search operation
#[derive(Debug, Clone, PartialEq)]
pub struct SearchResult {
    /// Unique identifier of the vector
    pub id: String,
    /// Similarity score (higher is more similar for cosine, lower for euclidean)
    pub score: f32,
}

impl SearchResult {
    pub fn new(id: String, score: f32) -> Self {
        Self { id, score }
    }
}

/// Complete vector record with metadata
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VectorRecord {
    /// Unique identifier
    pub id: String,
    /// Vector data (normalized for cosine similarity)
    pub vector: Vec<f32>,
    /// Optional metadata
    pub metadata: Option<HashMap<String, String>>,
    /// Timestamp when the vector was inserted
    pub timestamp: u64,
}

impl VectorRecord {
    pub fn new(id: String, vector: Vec<f32>) -> Self {
        Self {
            id,
            vector,
            metadata: None,
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs(),
        }
    }

    pub fn with_metadata(mut self, metadata: HashMap<String, String>) -> Self {
        self.metadata = Some(metadata);
        self
    }

    /// Get the dimension of the vector
    pub fn dimension(&self) -> usize {
        self.vector.len()
    }
}

/// Configuration for the vector database
#[derive(Debug, Clone)]
pub struct NyxConfig {
    /// Distance metric to use
    pub metric: Metric,
    /// Whether to enable persistence
    pub persistent: bool,
    /// Maximum number of vectors to keep in memory cache
    pub cache_size: Option<usize>,
    /// Number of threads for parallel operations
    pub num_threads: Option<usize>,
    /// HNSW configuration (if None, uses flat index)
    pub hnsw: Option<HnswConfig>,
}

/// Configuration for HNSW index
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HnswConfig {
    /// Maximum number of connections per node (M parameter)
    pub max_connections: usize,
    /// Maximum number of connections for layer 0 (typically 2*M)
    pub max_connections_layer0: usize,
    /// Size of the dynamic candidate list during construction (efConstruction)
    pub ef_construction: usize,
    /// Size of the dynamic candidate list during search (ef)
    pub ef_search: usize,
    /// Level generation factor (mL parameter, typically 1/ln(2))
    pub ml: f64,
    /// Whether to use diverse neighbor selection heuristic
    pub use_heuristic: bool,
    /// Distance metric to use
    pub metric: Metric,
}

impl Default for NyxConfig {
    fn default() -> Self {
        Self {
            metric: Metric::Cosine,
            persistent: true,
            cache_size: Some(10000),
            num_threads: None, // Use rayon default
            hnsw: None, // Use flat index by default
        }
    }
}

impl Default for HnswConfig {
    fn default() -> Self {
        Self {
            max_connections: 16,
            max_connections_layer0: 32,
            ef_construction: 200,
            ef_search: 50,
            ml: 1.0 / (2.0_f64).ln(),
            use_heuristic: true,
            metric: Metric::Cosine,
        }
    }
}

impl HnswConfig {
    /// Create a new HNSW configuration with custom parameters
    pub fn new(max_connections: usize, ef_construction: usize, ef_search: usize) -> Self {
        Self {
            max_connections,
            max_connections_layer0: max_connections * 2,
            ef_construction,
            ef_search,
            ml: 1.0 / (2.0_f64).ln(),
            use_heuristic: true,
            metric: Metric::Cosine,
        }
    }

    /// Create a configuration optimized for speed (fewer connections, lower ef)
    pub fn fast() -> Self {
        Self {
            max_connections: 8,
            max_connections_layer0: 16,
            ef_construction: 100,
            ef_search: 25,
            ml: 1.0 / (2.0_f64).ln(),
            use_heuristic: false,
            metric: Metric::Cosine,
        }
    }

    /// Create a configuration optimized for accuracy (more connections, higher ef)
    pub fn accurate() -> Self {
        Self {
            max_connections: 32,
            max_connections_layer0: 64,
            ef_construction: 400,
            ef_search: 100,
            ml: 1.0 / (2.0_f64).ln(),
            use_heuristic: true,
            metric: Metric::Cosine,
        }
    }

    /// Set the maximum number of connections per node
    pub fn with_max_connections(mut self, max_connections: usize) -> Self {
        self.max_connections = max_connections;
        self.max_connections_layer0 = max_connections * 2;
        self
    }

    /// Set the ef_construction parameter
    pub fn with_ef_construction(mut self, ef_construction: usize) -> Self {
        self.ef_construction = ef_construction;
        self
    }

    /// Set the ef_search parameter
    pub fn with_ef_search(mut self, ef_search: usize) -> Self {
        self.ef_search = ef_search;
        self
    }

    /// Enable or disable the diverse neighbor selection heuristic
    pub fn with_heuristic(mut self, use_heuristic: bool) -> Self {
        self.use_heuristic = use_heuristic;
        self
    }
}

/// Database statistics
#[derive(Debug, Clone)]
pub struct DatabaseStats {
    /// Total number of vectors
    pub total_vectors: usize,
    /// Number of vectors in memory cache
    pub cached_vectors: usize,
    /// Average vector dimension
    pub avg_dimension: f32,
    /// Database size on disk (bytes)
    pub disk_size: u64,
    /// Memory usage (bytes)
    pub memory_usage: u64,
}

/// Errors that can occur in Vectra operations
#[derive(Error, Debug)]
pub enum NyxError {
    #[error("Storage error: {0}")]
    Storage(#[from] sled::Error),
    
    #[error("Serialization error: {0}")]
    Serialization(#[from] bincode::Error),
    
    #[error("Invalid vector dimension: expected {expected}, got {actual}")]
    InvalidDimension { expected: usize, actual: usize },
    
    #[error("Empty vector provided")]
    EmptyVector,
    
    #[error("Vector not found: {id}")]
    VectorNotFound { id: String },
    
    #[error("Database not initialized")]
    DatabaseNotInitialized,
    
    #[error("Invalid configuration: {message}")]
    InvalidConfig { message: String },
    
    #[error("IO error: {0}")]
    Io(#[from] std::io::Error),
    
    #[error("Invalid search parameters: {message}")]
    InvalidSearchParams { message: String },
}

pub type Result<T> = std::result::Result<T, NyxError>;

/// Batch operation for inserting multiple vectors
#[derive(Debug, Clone)]
pub struct BatchInsert {
    pub records: Vec<VectorRecord>,
}

impl BatchInsert {
    pub fn new() -> Self {
        Self {
            records: Vec::new(),
        }
    }

    pub fn add_vector(&mut self, id: String, vector: Vec<f32>) -> &mut Self {
        self.records.push(VectorRecord::new(id, vector));
        self
    }

    pub fn add_record(&mut self, record: VectorRecord) -> &mut Self {
        self.records.push(record);
        self
    }

    pub fn len(&self) -> usize {
        self.records.len()
    }

    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }
}

impl Default for BatchInsert {
    fn default() -> Self {
        Self::new()
    }
}

/// Search parameters for fine-tuning search behavior
#[derive(Debug, Clone)]
pub struct SearchParams {
    /// Number of results to return
    pub top_k: usize,
    /// Minimum similarity threshold (for cosine) or maximum distance (for euclidean)
    pub threshold: Option<f32>,
    /// Whether to include metadata in results
    pub include_metadata: bool,
}

impl SearchParams {
    pub fn new(top_k: usize) -> Self {
        Self {
            top_k,
            threshold: None,
            include_metadata: false,
        }
    }

    pub fn with_threshold(mut self, threshold: f32) -> Self {
        self.threshold = Some(threshold);
        self
    }

    pub fn with_metadata(mut self) -> Self {
        self.include_metadata = true;
        self
    }
}

/// Extended search result with metadata
#[derive(Debug, Clone)]
pub struct SearchResultWithMetadata {
    /// Basic search result
    pub result: SearchResult,
    /// Optional metadata
    pub metadata: Option<HashMap<String, String>>,
}

impl SearchResultWithMetadata {
    pub fn new(result: SearchResult, metadata: Option<HashMap<String, String>>) -> Self {
        Self { result, metadata }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vector_record_creation() {
        let record = VectorRecord::new("test".to_string(), vec![1.0, 2.0, 3.0]);
        assert_eq!(record.id, "test");
        assert_eq!(record.vector, vec![1.0, 2.0, 3.0]);
        assert_eq!(record.dimension(), 3);
        assert!(record.metadata.is_none());
    }

    #[test]
    fn test_batch_insert() {
        let mut batch = BatchInsert::new();
        batch.add_vector("vec1".to_string(), vec![1.0, 2.0]);
        batch.add_vector("vec2".to_string(), vec![3.0, 4.0]);
        
        assert_eq!(batch.len(), 2);
        assert!(!batch.is_empty());
    }

    #[test]
    fn test_search_params() {
        let params = SearchParams::new(10)
            .with_threshold(0.8)
            .with_metadata();
        
        assert_eq!(params.top_k, 10);
        assert_eq!(params.threshold, Some(0.8));
        assert!(params.include_metadata);
    }
}