//! Basic usage example for Vectra-Core
//! 
//! This example demonstrates:
//! - Creating an in-memory database
//! - Inserting vectors with and without metadata
//! - Performing similarity searches
//! - Basic database operations

use nyx_core::{NyxDB, Metric};
use std::collections::HashMap;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("🚀 Vectra-Core Basic Usage Example");
    println!("==================================\n");

    // Create an in-memory database with cosine similarity
    println!("📊 Creating in-memory database with cosine similarity...");
    let mut db = NyxDB::new_temp(Metric::Cosine);
    println!("✅ Database created successfully!\n");

    // Insert some vectors
    println!("📝 Inserting vectors...");
    
    // Simple vector insertion
    db.insert("doc1", &[0.1, 0.2, 0.3, 0.4])?;
    db.insert("doc2", &[0.2, 0.1, 0.4, 0.3])?;
    db.insert("doc3", &[0.3, 0.4, 0.1, 0.2])?;
    
    // Vector insertion with metadata
    let mut metadata = HashMap::new();
    metadata.insert("category".to_string(), "document".to_string());
    metadata.insert("author".to_string(), "Alice".to_string());
    
    db.insert_with_metadata("doc4", &[0.4, 0.3, 0.2, 0.1], metadata)?;
    
    println!("✅ Inserted {} vectors\n", db.len());

    // Perform similarity search
    println!("🔍 Performing similarity search...");
    let query = [0.15, 0.25, 0.35, 0.25];
    let results = db.search(&query, 3)?;
    
    println!("📊 Search results for query {:?}:", query);
    for (i, result) in results.iter().enumerate() {
        println!("  {}. ID: {}, Score: {:.4}", i + 1, result.id, result.score);
    }
    println!();

    // Check if vectors exist
    println!("🔍 Checking vector existence...");
    println!("  doc1 exists: {}", db.contains("doc1"));
    println!("  doc999 exists: {}\n", db.contains("doc999"));

    // Get vector data
    println!("📊 Retrieving vector data...");
    if let Some(vector) = db.get_vector("doc1") {
        println!("  doc1 vector: {:?}", vector);
    }
    
    if let Some(metadata) = db.get_metadata("doc4") {
        println!("  doc4 metadata: {:?}\n", metadata);
    }

    // Remove a vector
    println!("🗑️  Removing vector...");
    let removed = db.remove("doc2")?;
    println!("  Removed doc2: {}", removed);
    println!("  Database now has {} vectors\n", db.len());

    // Search within threshold
    println!("🎯 Searching within threshold (0.8)...");
    let threshold_results = db.find_within_threshold(&query, 0.8)?;
    println!("  Found {} vectors within threshold", threshold_results.len());
    for result in threshold_results {
        println!("    ID: {}, Score: {:.4}", result.id, result.score);
    }

    println!("\n✅ Basic example completed successfully!");
    Ok(())
}