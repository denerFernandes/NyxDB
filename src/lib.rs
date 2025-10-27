//! # Nyx Core
//! 
//! An embedded vector database optimized for mobile devices.
//! 
//! ## Features
//! 
//! - Fast vector similarity search using cosine similarity or euclidean distance
//! - Persistent storage with sled database
//! - Optimized for mobile platforms (iOS, Android)
//! - Thread-safe operations with rayon
//! - FFI bindings for mobile integration
//! 
//! ## Example
//! 
//! ```rust
//! use nyx_core::{NyxDB, Metric};
//! 
//! let mut db = NyxDB::new("my_db", Metric::Cosine, true).unwrap();
//! 
//! // Insert vectors
//! db.insert("doc1", &[0.1, 0.2, 0.3]).unwrap();
//! db.insert("doc2", &[0.4, 0.5, 0.6]).unwrap();
//! 
//! // Search for similar vectors
//! let results = db.search(&[0.12, 0.21, 0.31], 5).unwrap();
//! for result in results {
//!     println!("{}: {}", result.id, result.score);
//! }
//! ```

pub mod types;
pub mod utils;
pub mod storage;
pub mod index;
pub mod db;
pub mod hnsw;
pub mod traits;
pub mod ffi;

// Re-export main types for convenience
pub use db::{NyxDB, SharedNyxDB};
pub use types::{
    Metric, SearchResult, VectorRecord, NyxConfig, HnswConfig, NyxError, Result,
    DatabaseStats, BatchInsert, SearchParams, SearchResultWithMetadata
};
pub use hnsw::HnswIndex;

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_basic_operations() {
        let temp_dir = tempdir().unwrap();
        let db_path = temp_dir.path().join("test_db");
        
        let mut db = NyxDB::new(db_path.to_str().unwrap(), Metric::Cosine, true).unwrap();
        
        // Insert some vectors
        db.insert("vec1", &[1.0, 0.0, 0.0]).unwrap();
        db.insert("vec2", &[0.0, 1.0, 0.0]).unwrap();
        db.insert("vec3", &[0.0, 0.0, 1.0]).unwrap();
        
        // Search for similar vectors
        let results = db.search(&[1.0, 0.1, 0.0], 2).unwrap();
        
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].id, "vec1");
        assert!(results[0].score > results[1].score);
    }

    #[test]
    fn test_persistence() {
        let temp_dir = tempdir().unwrap();
        let db_path = temp_dir.path().join("persist_test");
        
        // Create and populate database
        {
            let mut db = NyxDB::new(db_path.to_str().unwrap(), Metric::Cosine, true).unwrap();
            db.insert("persistent_vec", &[0.5, 0.5, 0.5]).unwrap();
        }
        
        // Reopen database and verify data persists
        {
            let db = NyxDB::new(db_path.to_str().unwrap(), Metric::Cosine, true).unwrap();
            let results = db.search(&[0.5, 0.5, 0.5], 1).unwrap();
            
            assert_eq!(results.len(), 1);
            assert_eq!(results[0].id, "persistent_vec");
        }
    }
}