//! Integration tests for Vectra-Core
//! 
//! These tests verify the complete functionality of the vector database
//! including persistence, search accuracy, and performance characteristics.

use nyx_core::{NyxDB, Metric};
use nyx_core::types::BatchInsert;
use std::collections::HashMap;
use tempfile::tempdir;

#[test]
fn test_end_to_end_workflow() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("test_db");
    
    // Create database
    let mut db = NyxDB::new(&db_path, Metric::Cosine, true).unwrap();
    
    // Insert test data
    let test_vectors = vec![
        ("doc1", vec![1.0, 0.0, 0.0, 0.0], "Technology"),
        ("doc2", vec![0.0, 1.0, 0.0, 0.0], "Science"),
        ("doc3", vec![0.0, 0.0, 1.0, 0.0], "Arts"),
        ("doc4", vec![0.0, 0.0, 0.0, 1.0], "Sports"),
        ("doc5", vec![0.7, 0.7, 0.0, 0.0], "Tech-Science"),
    ];
    
    for (id, vector, category) in test_vectors {
        let mut metadata = HashMap::new();
        metadata.insert("category".to_string(), category.to_string());
        db.insert_with_metadata(id, &vector, metadata).unwrap();
    }
    
    // Test search functionality
    let query = vec![1.0, 0.0, 0.0, 0.0];
    let results = db.search(&query, 3).unwrap();
    
    assert_eq!(results.len(), 3);
    assert_eq!(results[0].id, "doc1");
    assert!(results[0].score > 0.9);
    
    // Test persistence
    db.save_index("/tmp/test_index").unwrap();
    drop(db);
    
    // Reload and verify
    let db_reloaded = NyxDB::new(&db_path, Metric::Cosine, true).unwrap();
    assert_eq!(db_reloaded.len(), 5);
    
    let results_after_reload = db_reloaded.search(&query, 3).unwrap();
    assert_eq!(results_after_reload[0].id, "doc1");
}

#[test]
fn test_large_dataset_performance() {
    let mut db = NyxDB::new_temp(Metric::Euclidean);
    
    // Insert 1000 deterministic vectors
    let dimension = 128;
    for i in 0..1000 {
        let vector: Vec<f32> = (0..dimension)
            .map(|j| (i as f32 + j as f32) * 0.01)
            .collect();
        
        let id = format!("vec_{}", i);
        db.insert(&id, &vector).unwrap();
    }
    
    assert_eq!(db.len(), 1000);
    
    // Test search performance
    let query: Vec<f32> = (0..dimension)
        .map(|i| (i as f32) * 0.01)
        .collect();
    
    let start = std::time::Instant::now();
    let results = db.search(&query, 10).unwrap();
    let duration = start.elapsed();
    
    assert_eq!(results.len(), 10);
    assert!(duration.as_millis() < 100); // Should be fast
}

#[test]
fn test_batch_operations() {
    let mut db = NyxDB::new_temp(Metric::Cosine);
    
    // Create batch insert
    let mut batch = BatchInsert::new();
    for i in 0..100 {
        let id = format!("batch_{}", i);
        let vector = vec![i as f32 / 100.0, 0.5, 0.3, 0.2];
        batch.add_vector(id, vector);
    }
    
    let inserted_count = db.batch_insert(batch).unwrap();
    assert_eq!(inserted_count, 100);
    assert_eq!(db.len(), 100);
    
    // Test batch search
    let query = vec![0.5, 0.5, 0.3, 0.2];
    let results = db.search(&query, 10).unwrap();
    assert_eq!(results.len(), 10);
}

#[test]
fn test_metadata_operations() {
    let mut db = NyxDB::new_temp(Metric::Cosine);
    
    // Insert with metadata
    let mut metadata = HashMap::new();
    metadata.insert("title".to_string(), "Test Document".to_string());
    metadata.insert("author".to_string(), "John Doe".to_string());
    metadata.insert("year".to_string(), "2024".to_string());
    
    let vector = vec![0.1, 0.2, 0.3, 0.4];
    db.insert_with_metadata("doc1", &vector, metadata.clone()).unwrap();
    
    // Retrieve and verify metadata
    let retrieved_metadata = db.get_metadata("doc1").unwrap();
    assert_eq!(retrieved_metadata.get("title").unwrap(), "Test Document");
    assert_eq!(retrieved_metadata.get("author").unwrap(), "John Doe");
    assert_eq!(retrieved_metadata.get("year").unwrap(), "2024");
    
    // Update metadata
    let mut updated_metadata = HashMap::new();
    updated_metadata.insert("title".to_string(), "Updated Document".to_string());
    updated_metadata.insert("author".to_string(), "Jane Doe".to_string());
    updated_metadata.insert("year".to_string(), "2025".to_string());
    
    let updated = db.update_metadata("doc1", updated_metadata).unwrap();
    assert!(updated);
    
    let final_metadata = db.get_metadata("doc1").unwrap();
    assert_eq!(final_metadata.get("title").unwrap(), "Updated Document");
    assert_eq!(final_metadata.get("author").unwrap(), "Jane Doe");
}

#[test]
fn test_different_metrics() {
    let test_vector = vec![1.0, 0.0, 0.0, 0.0];
    let similar_vector = vec![0.9, 0.1, 0.0, 0.0];
    let different_vector = vec![0.0, 0.0, 1.0, 0.0];
    
    // Test Cosine similarity
    let mut db_cosine = NyxDB::new_temp(Metric::Cosine);
    db_cosine.insert("test", &test_vector).unwrap();
    db_cosine.insert("similar", &similar_vector).unwrap();
    db_cosine.insert("different", &different_vector).unwrap();
    
    let cosine_results = db_cosine.search(&test_vector, 3).unwrap();
    assert_eq!(cosine_results[0].id, "test");
    assert_eq!(cosine_results[1].id, "similar");
    assert_eq!(cosine_results[2].id, "different");
    
    // Test Euclidean distance
    let mut db_euclidean = NyxDB::new_temp(Metric::Euclidean);
    db_euclidean.insert("test", &test_vector).unwrap();
    db_euclidean.insert("similar", &similar_vector).unwrap();
    db_euclidean.insert("different", &different_vector).unwrap();
    
    let euclidean_results = db_euclidean.search(&test_vector, 3).unwrap();
    assert_eq!(euclidean_results[0].id, "test");
    assert_eq!(euclidean_results[1].id, "similar");
    assert_eq!(euclidean_results[2].id, "different");
}

#[test]
fn test_threshold_search() {
    let mut db = NyxDB::new_temp(Metric::Cosine);
    
    // Insert vectors with known similarities
    let base_vector = vec![1.0, 0.0, 0.0, 0.0];
    let high_sim = vec![0.9, 0.1, 0.0, 0.0];    // High similarity
    let med_sim = vec![0.7, 0.3, 0.0, 0.0];     // Medium similarity
    let low_sim = vec![0.5, 0.5, 0.0, 0.0];     // Low similarity
    let very_low_sim = vec![0.0, 1.0, 0.0, 0.0]; // Very low similarity
    
    db.insert("base", &base_vector).unwrap();
    db.insert("high", &high_sim).unwrap();
    db.insert("med", &med_sim).unwrap();
    db.insert("low", &low_sim).unwrap();
    db.insert("very_low", &very_low_sim).unwrap();
    
    // Test different thresholds
    let high_threshold_results = db.find_within_threshold(&base_vector, 0.9).unwrap();
    assert!(high_threshold_results.len() >= 2); // base and high
    
    let med_threshold_results = db.find_within_threshold(&base_vector, 0.7).unwrap();
    assert!(med_threshold_results.len() >= 3); // base, high, and med
    
    let low_threshold_results = db.find_within_threshold(&base_vector, 0.5).unwrap();
    assert!(low_threshold_results.len() >= 4); // base, high, med, and low
}

#[test]
fn test_concurrent_access() {
    use std::sync::Arc;
    use std::thread;
    
    let mut db = NyxDB::new_temp(Metric::Cosine);
    
    // Insert initial data
    for i in 0..100 {
        let vector = vec![i as f32 / 100.0, 0.5, 0.3, 0.2];
        db.insert(&format!("vec_{}", i), &vector).unwrap();
    }
    
    // Convert to Arc for sharing (read-only access)
    let db = Arc::new(db);
    let mut handles = vec![];
    
    // Spawn multiple reader threads
    for i in 0..5 {
        let db_clone = Arc::clone(&db);
        let handle = thread::spawn(move || {
            let query = vec![i as f32 / 10.0, 0.5, 0.3, 0.2];
            let results = db_clone.search(&query, 10).unwrap();
            assert_eq!(results.len(), 10);
        });
        handles.push(handle);
    }
    
    // Wait for all threads to complete
    for handle in handles {
        handle.join().unwrap();
    }
}

#[test]
fn test_error_handling() {
    let mut db = NyxDB::new_temp(Metric::Cosine);
    
    // Test empty vector
    let empty_vector: Vec<f32> = vec![];
    assert!(db.insert("empty", &empty_vector).is_err());
    
    // Test mismatched dimensions
    db.insert("first", &vec![1.0, 2.0, 3.0]).unwrap();
    assert!(db.insert("second", &vec![1.0, 2.0]).is_err()); // Different dimension
    
    // Test search on empty database
    let empty_db = NyxDB::new_temp(Metric::Cosine);
    let query = vec![1.0, 2.0, 3.0];
    let results = empty_db.search(&query, 5).unwrap();
    assert_eq!(results.len(), 0);
    
    // Test remove non-existent vector
    let removed = db.remove("non_existent").unwrap();
    assert!(!removed);
}

#[test]
fn test_database_stats() {
    let mut db = NyxDB::new_temp(Metric::Cosine);
    
    // Initially empty
    let initial_stats = db.get_stats().unwrap();
    assert_eq!(initial_stats.total_vectors, 0);
    
    // Add some vectors
    for i in 0..50 {
        let vector = vec![i as f32, (i + 1) as f32, (i + 2) as f32];
        db.insert(&format!("vec_{}", i), &vector).unwrap();
    }
    
    let stats = db.get_stats().unwrap();
    assert_eq!(stats.total_vectors, 50);
    assert!(stats.memory_usage > 0);
}

#[test]
fn test_persistence_across_sessions() {
    let temp_dir = tempdir().unwrap();
    let db_path = temp_dir.path().join("persistence_test");
    
    // Session 1: Create and populate database
    {
        let mut db = NyxDB::new(&db_path, Metric::Cosine, true).unwrap();
        
        for i in 0..20 {
            let vector = vec![i as f32 / 20.0, 0.5, 0.3, 0.2];
            let mut metadata = HashMap::new();
            metadata.insert("session".to_string(), "1".to_string());
            metadata.insert("index".to_string(), i.to_string());
            
            db.insert_with_metadata(&format!("session1_{}", i), &vector, metadata).unwrap();
        }
        
        db.save_index("/tmp/session1_index").unwrap();
        assert_eq!(db.len(), 20);
    } // Database is dropped here
    
    // Session 2: Reload and add more data
    {
        let mut db = NyxDB::new(&db_path, Metric::Cosine, true).unwrap();
        assert_eq!(db.len(), 20); // Data should persist
        
        // Verify existing data
        let query = vec![0.5, 0.5, 0.3, 0.2];
        let results = db.search(&query, 5).unwrap();
        assert_eq!(results.len(), 5);
        
        // Add more data
        for i in 0..10 {
            let vector = vec![(i + 20) as f32 / 30.0, 0.4, 0.3, 0.3];
            let mut metadata = HashMap::new();
            metadata.insert("session".to_string(), "2".to_string());
            metadata.insert("index".to_string(), i.to_string());
            
            db.insert_with_metadata(&format!("session2_{}", i), &vector, metadata).unwrap();
        }
        
        assert_eq!(db.len(), 30);
        db.save_index("/tmp/session2_index").unwrap();
    }
    
    // Session 3: Final verification
    {
        let db = NyxDB::new(&db_path, Metric::Cosine, true).unwrap();
        assert_eq!(db.len(), 30);
        
        // Verify we can find data from both sessions
        let session1_metadata = db.get_metadata("session1_0").unwrap();
        assert_eq!(session1_metadata.get("session").unwrap(), "1");
        
        let session2_metadata = db.get_metadata("session2_0").unwrap();
        assert_eq!(session2_metadata.get("session").unwrap(), "2");
    }
}