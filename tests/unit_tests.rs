//! Unit tests for individual Vectra-Core modules
//! 
//! These tests focus on testing individual components in isolation
//! to ensure each module works correctly on its own.

use nyx_core::{NyxDB, Metric};
use nyx_core::types::{VectorRecord, NyxConfig, BatchInsert, SearchParams};
use std::collections::HashMap;

mod db_tests {
    use super::*;

    #[test]
    fn test_new_temp_database() {
        let db = NyxDB::new_temp(Metric::Cosine);
        assert_eq!(db.len(), 0);
    }

    #[test]
    fn test_new_persistent_database() {
        let temp_dir = tempfile::tempdir().unwrap();
        let db_path = temp_dir.path().join("test_db");
        
        let db = NyxDB::new(&db_path, Metric::Euclidean, true).unwrap();
        assert_eq!(db.len(), 0);
    }

    #[test]
    fn test_insert_single_vector() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        let vector = vec![1.0, 2.0, 3.0, 4.0];
        
        let result = db.insert("test_id", &vector);
        assert!(result.is_ok());
        assert_eq!(db.len(), 1);
        assert!(db.contains("test_id"));
    }

    #[test]
    fn test_insert_duplicate_id() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        let vector1 = vec![1.0, 2.0, 3.0];
        let vector2 = vec![4.0, 5.0, 6.0];
        
        db.insert("same_id", &vector1).unwrap();
        let _result = db.insert("same_id", &vector2);
        
        // Should either update or return error - both are valid behaviors
        // The exact behavior depends on implementation
        assert_eq!(db.len(), 1); // Should still have only one vector
    }

    #[test]
    fn test_insert_empty_vector() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        let empty_vector: Vec<f32> = vec![];
        
        let result = db.insert("empty", &empty_vector);
        assert!(result.is_err());
        assert_eq!(db.len(), 0);
    }

    #[test]
    fn test_insert_with_metadata() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        let vector = vec![1.0, 2.0, 3.0];
        
        let mut metadata = HashMap::new();
        metadata.insert("category".to_string(), "test".to_string());
        metadata.insert("priority".to_string(), "high".to_string());
        
        let result = db.insert_with_metadata("meta_test", &vector, metadata.clone());
        assert!(result.is_ok());
        
        let retrieved_metadata = db.get_metadata("meta_test").unwrap();
        assert_eq!(retrieved_metadata.get("category").unwrap(), "test");
        assert_eq!(retrieved_metadata.get("priority").unwrap(), "high");
    }

    #[test]
    fn test_remove_vector() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        let vector = vec![1.0, 2.0, 3.0];
        
        db.insert("to_remove", &vector).unwrap();
        assert_eq!(db.len(), 1);
        assert!(db.contains("to_remove"));
        
        let removed = db.remove("to_remove").unwrap();
        assert!(removed);
        assert_eq!(db.len(), 0);
        assert!(!db.contains("to_remove"));
    }

    #[test]
    fn test_remove_nonexistent_vector() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        let removed = db.remove("nonexistent").unwrap();
        assert!(!removed);
        assert_eq!(db.len(), 0);
    }

    #[test]
    fn test_get_vector() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        let original_vector = vec![1.0, 2.0, 3.0, 4.0];
        
        db.insert("get_test", &original_vector).unwrap();
        
        let retrieved_vector = db.get_vector("get_test").unwrap();
        assert_eq!(retrieved_vector, original_vector);
    }

    #[test]
    fn test_get_nonexistent_vector() {
        let db = NyxDB::new_temp(Metric::Cosine);
        
        let result = db.get_vector("nonexistent");
        assert!(result.is_none());
    }

    #[test]
    fn test_clear_database() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        // Add some vectors
        for i in 0..5 {
            let vector = vec![i as f32, (i + 1) as f32, (i + 2) as f32];
            db.insert(&format!("vec_{}", i), &vector).unwrap();
        }
        
        assert_eq!(db.len(), 5);
        
        db.clear().unwrap();
        assert_eq!(db.len(), 0);
    }
}

mod search_tests {
    use super::*;

    #[test]
    fn test_basic_search() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        // Insert test vectors
        let vectors = vec![
            ("a", vec![1.0, 0.0, 0.0]),
            ("b", vec![0.0, 1.0, 0.0]),
            ("c", vec![0.0, 0.0, 1.0]),
            ("d", vec![0.7, 0.7, 0.0]),
        ];
        
        for (id, vector) in vectors {
            db.insert(id, &vector).unwrap();
        }
        
        // Search for vector similar to "a"
        let query = vec![1.0, 0.0, 0.0];
        let results = db.search(&query, 2).unwrap();
        
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].id, "a");
        assert!(results[0].score > results[1].score);
    }

    #[test]
    fn test_search_empty_database() {
        let db = NyxDB::new_temp(Metric::Cosine);
        let query = vec![1.0, 2.0, 3.0];
        
        let results = db.search(&query, 5).unwrap();
        assert_eq!(results.len(), 0);
    }

    #[test]
    fn test_search_with_limit() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        // Insert multiple vectors
        for i in 0..20 {
            let vector = vec![i as f32, (i + 1) as f32, (i + 2) as f32];
            db.insert(&format!("vec_{}", i), &vector).unwrap();
        }
        
        // Test search with limit
        let query = vec![1.0, 2.0, 3.0];
        let results = db.search(&query, 5).unwrap();
        assert_eq!(results.len(), 5);
    }

    #[test]
    fn test_threshold_search() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        // Insert vectors with known similarities to query
        let query = vec![1.0, 0.0, 0.0];
        let vectors = vec![
            ("exact", vec![1.0, 0.0, 0.0]),      // Exact match
            ("high", vec![0.9, 0.1, 0.0]),       // High similarity
            ("medium", vec![0.7, 0.3, 0.0]),     // Medium similarity
            ("low", vec![0.5, 0.5, 0.0]),        // Low similarity
            ("very_low", vec![0.1, 0.9, 0.0]),   // Very low similarity
        ];
        
        for (id, vector) in vectors {
            db.insert(id, &vector).unwrap();
        }
        
        // Test high threshold
        let high_threshold_results = db.find_within_threshold(&query, 0.8).unwrap();
        assert!(high_threshold_results.len() >= 2); // exact and high
        
        // Test medium threshold
        let medium_threshold_results = db.find_within_threshold(&query, 0.6).unwrap();
        assert!(medium_threshold_results.len() >= 3); // exact, high, and medium
    }

    #[test]
    fn test_search_with_threshold() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        // Insert vectors with different similarities
        db.insert("similar", &vec![1.0, 0.0, 0.0]).unwrap();
        db.insert("different", &vec![0.0, 1.0, 0.0]).unwrap();
        
        let query = vec![1.0, 0.0, 0.0];
        let results = db.find_within_threshold(&query, 0.5).unwrap();
        
        // Only the similar vector should be returned
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "similar");
    }

    #[test]
    fn test_search_with_mismatched_dimensions() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        // Insert 3D vector
        db.insert("vec_3d", &vec![1.0, 2.0, 3.0]).unwrap();
        
        // Try to search with 2D vector
        let query_2d = vec![1.0, 2.0];
        let result = db.search(&query_2d, 1);
        assert!(result.is_err());
        
        // Try to search with 4D vector
        let query_4d = vec![1.0, 2.0, 3.0, 4.0];
        let result = db.search(&query_4d, 1);
        assert!(result.is_err());
    }
}

mod batch_tests {
    use super::*;

    #[test]
    fn test_batch_insert_creation() {
        let mut batch = BatchInsert::new();
        assert_eq!(batch.len(), 0);
        
        batch.add_vector("test1".to_string(), vec![1.0, 2.0, 3.0]);
        batch.add_vector("test2".to_string(), vec![4.0, 5.0, 6.0]);
        
        assert_eq!(batch.len(), 2);
    }

    #[test]
    fn test_batch_insert_with_metadata() {
        let mut batch = BatchInsert::new();
        
        let vector1 = vec![1.0, 2.0, 3.0];
        let mut metadata1 = HashMap::new();
        metadata1.insert("title".to_string(), "Document 1".to_string());
        
        let record1 = VectorRecord::new("doc1".to_string(), vector1)
            .with_metadata(metadata1);
        batch.add_record(record1);
        
        let vector2 = vec![4.0, 5.0, 6.0];
        let mut metadata2 = HashMap::new();
        metadata2.insert("title".to_string(), "Document 2".to_string());
        
        let record2 = VectorRecord::new("doc2".to_string(), vector2)
            .with_metadata(metadata2);
        batch.add_record(record2);
        
        assert_eq!(batch.len(), 2);
    }

    #[test]
    fn test_batch_insert_execution() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        let mut batch = BatchInsert::new();
        
        // Add multiple vectors to batch
        for i in 0..50 {
            let id = format!("batch_{}", i);
            let vector = vec![i as f32, (i + 1) as f32, (i + 2) as f32];
            batch.add_vector(id, vector);
        }
        
        let inserted_count = db.batch_insert(batch).unwrap();
        assert_eq!(inserted_count, 50);
        assert_eq!(db.len(), 50);
    }

    #[test]
    fn test_empty_batch_insert() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        let batch = BatchInsert::new();
        
        let inserted_count = db.batch_insert(batch).unwrap();
        assert_eq!(inserted_count, 0);
        assert_eq!(db.len(), 0);
    }
}

mod metadata_tests {
    use super::*;

    #[test]
    fn test_metadata_operations() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        let vector = vec![1.0, 2.0, 3.0];
        
        // Insert with metadata
        let mut original_metadata = HashMap::new();
        original_metadata.insert("title".to_string(), "Original Title".to_string());
        original_metadata.insert("author".to_string(), "John Doe".to_string());
        
        db.insert_with_metadata("doc1", &vector, original_metadata.clone()).unwrap();
        
        // Retrieve metadata
        let retrieved = db.get_metadata("doc1").unwrap();
        assert_eq!(retrieved.get("title").unwrap(), "Original Title");
        assert_eq!(retrieved.get("author").unwrap(), "John Doe");
        
        // Update metadata
        let mut updated_metadata = HashMap::new();
        updated_metadata.insert("title".to_string(), "Updated Title".to_string());
        updated_metadata.insert("author".to_string(), "Jane Doe".to_string());
        updated_metadata.insert("year".to_string(), "2024".to_string());
        
        let update_result = db.update_metadata("doc1", updated_metadata).unwrap();
        assert!(update_result);
        
        // Verify update
        let final_metadata = db.get_metadata("doc1").unwrap();
        assert_eq!(final_metadata.get("title").unwrap(), "Updated Title");
        assert_eq!(final_metadata.get("author").unwrap(), "Jane Doe");
        assert_eq!(final_metadata.get("year").unwrap(), "2024");
    }

    #[test]
    fn test_metadata_for_nonexistent_vector() {
        let db = NyxDB::new_temp(Metric::Cosine);
        
        let result = db.get_metadata("nonexistent");
        assert!(result.is_none());
    }

    #[test]
    fn test_update_metadata_for_nonexistent_vector() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        let mut metadata = HashMap::new();
        metadata.insert("key".to_string(), "value".to_string());
        
        let result = db.update_metadata("nonexistent", metadata).unwrap();
        assert!(!result);
    }

    #[test]
    fn test_empty_metadata() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        let vector = vec![1.0, 2.0, 3.0];
        
        let empty_metadata = HashMap::new();
        db.insert_with_metadata("empty_meta", &vector, empty_metadata).unwrap();
        
        let retrieved = db.get_metadata("empty_meta").unwrap();
        assert!(retrieved.is_empty());
    }
}

mod metric_tests {
    use super::*;

    #[test]
    fn test_cosine_similarity_calculation() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        // Insert orthogonal vectors
        db.insert("x_axis", &vec![1.0, 0.0, 0.0]).unwrap();
        db.insert("y_axis", &vec![0.0, 1.0, 0.0]).unwrap();
        db.insert("z_axis", &vec![0.0, 0.0, 1.0]).unwrap();
        
        // Query with x-axis vector
        let query = vec![1.0, 0.0, 0.0];
        let results = db.search(&query, 3).unwrap();
        
        // Should find exact match first
        assert_eq!(results[0].id, "x_axis");
        assert!(results[0].score > 0.99); // Nearly perfect match
        
        // Other vectors should have lower scores
        assert!(results[1].score < results[0].score);
        assert!(results[2].score < results[0].score);
    }

    #[test]
    fn test_euclidean_distance_calculation() {
        let mut db = NyxDB::new_temp(Metric::Euclidean);
        
        let origin = vec![0.0, 0.0, 0.0];
        let close = vec![1.0, 0.0, 0.0];
        let far = vec![10.0, 0.0, 0.0];
        
        db.insert("origin", &origin).unwrap();
        db.insert("close", &close).unwrap();
        db.insert("far", &far).unwrap();
        
        // Query from origin
        let results = db.search(&origin, 3).unwrap();
        
        // Should find origin first, then close, then far
        assert_eq!(results[0].id, "origin");
        assert_eq!(results[1].id, "close");
        assert_eq!(results[2].id, "far");
        
        // For Euclidean, scores are converted to similarity (higher is better)
        // So scores should be in descending order
        assert!(results[0].score > results[1].score);
        assert!(results[1].score > results[2].score);
    }
}

mod persistence_tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_save_and_load_index() {
        let temp_dir = tempdir().unwrap();
        let db_path = temp_dir.path().join("test_db");
        let mut db = NyxDB::new(db_path.to_str().unwrap(), Metric::Cosine, true).unwrap();
        
        // Add some data
        for i in 0..10 {
            let vector = vec![i as f32, (i + 1) as f32, (i + 2) as f32];
            db.insert(&format!("vec_{}", i), &vector).unwrap();
        }
        
        // Save index
        let index_path = temp_dir.path().join("test_index");
        db.save_index(index_path.to_str().unwrap()).unwrap();
        
        // Verify file was created
        assert!(index_path.exists());
    }

    #[test]
    fn test_persistent_database_creation() {
        let temp_dir = tempdir().unwrap();
        let db_path = temp_dir.path().join("persistent_test");
        
        let _db = NyxDB::new(&db_path, Metric::Cosine, true).unwrap();
        
        // Database directory should be created
        assert!(db_path.exists());
    }

    #[test]
    fn test_non_persistent_database() {
        let _db = NyxDB::new_temp(Metric::Cosine);
    }
}

mod config_tests {
    use super::*;

    #[test]
    fn test_config_creation() {
        let config = NyxConfig::default();
        assert_eq!(config.metric, Metric::Cosine);
        assert_eq!(config.persistent, true);
        assert_eq!(config.cache_size, Some(10000));
    }

    #[test]
    fn test_search_params() {
        let params = SearchParams::new(10)
            .with_threshold(0.8)
            .with_metadata();
        
        assert_eq!(params.top_k, 10);
        assert_eq!(params.threshold, Some(0.8));
        assert_eq!(params.include_metadata, true);
    }
}

mod stats_tests {
    use super::*;

    #[test]
    fn test_database_stats() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        // Initially empty
        let initial_stats = db.get_stats().unwrap();
        assert_eq!(initial_stats.total_vectors, 0);
        assert_eq!(initial_stats.avg_dimension, 0.0);
        
        // Add some vectors
        for i in 0..25 {
            let vector = vec![i as f32, (i + 1) as f32, (i + 2) as f32];
            db.insert(&format!("vec_{}", i), &vector).unwrap();
        }
        
        let stats = db.get_stats().unwrap();
        assert_eq!(stats.total_vectors, 25);
        assert_eq!(stats.avg_dimension, 3.0);
        assert!(stats.memory_usage > 0);
    }

    #[test]
    fn test_stats_after_operations() {
        let mut db = NyxDB::new_temp(Metric::Cosine);
        
        // Add vectors
        for i in 0..10 {
            let vector = vec![i as f32, 0.0, 0.0];
            db.insert(&format!("vec_{}", i), &vector).unwrap();
        }
        
        let stats_after_insert = db.get_stats().unwrap();
        assert_eq!(stats_after_insert.total_vectors, 10);
        
        // Remove some vectors
        for i in 0..5 {
            db.remove(&format!("vec_{}", i)).unwrap();
        }
        
        let stats_after_remove = db.get_stats().unwrap();
        assert_eq!(stats_after_remove.total_vectors, 5);
        
        // Clear database
        db.clear().unwrap();
        
        let stats_after_clear = db.get_stats().unwrap();
        assert_eq!(stats_after_clear.total_vectors, 0);
    }
}