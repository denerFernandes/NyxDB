//! Persistent storage example for Vectra-Core
//! 
//! This example demonstrates:
//! - Creating a persistent database
//! - Saving and loading from disk
//! - Database configuration options
//! - Database compaction and optimization

use nyx_core::{NyxDB, Metric};
use std::collections::HashMap;
use std::path::Path;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    println!("🚀 Vectra-Core Persistent Storage Example");
    println!("=========================================\n");

    let db_path = "/tmp/vectra_example_db";
    
    // Clean up any existing database
    if Path::new(db_path).exists() {
        std::fs::remove_dir_all(db_path)?;
        println!("🧹 Cleaned up existing database");
    }

    // Create a persistent database with custom configuration
    println!("📊 Creating persistent database...");
    let mut db = NyxDB::new(db_path, Metric::Cosine, true)?;
    println!("✅ Created persistent database at: {}\n", db_path);

    // Insert sample data
    println!("📝 Inserting sample vectors...");
    
    // Insert vectors with metadata
    let documents = vec![
        ("article_1", vec![0.1, 0.2, 0.3, 0.4], "Technology trends in 2024"),
        ("article_2", vec![0.2, 0.3, 0.1, 0.4], "Machine learning advances"),
        ("article_3", vec![0.3, 0.1, 0.4, 0.2], "Quantum computing breakthrough"),
        ("article_4", vec![0.4, 0.2, 0.1, 0.3], "Sustainable energy solutions"),
        ("article_5", vec![0.1, 0.4, 0.2, 0.3], "Space exploration updates"),
    ];

    for (id, vector, title) in documents {
        let mut metadata = HashMap::new();
        metadata.insert("title".to_string(), title.to_string());
        metadata.insert("type".to_string(), "article".to_string());
        metadata.insert("indexed_at".to_string(), chrono::Utc::now().to_rfc3339());
        
        db.insert_with_metadata(id, &vector, metadata)?;
        println!("  ➕ Inserted: {} - {}", id, title);
    }

    println!("\n📊 Database statistics:");
    println!("  📈 Total vectors: {}", db.len());
    println!("  📁 Database path: {}", db_path);

    // Perform searches
    println!("\n🔍 Performing similarity searches...");
    
    let query1 = [0.15, 0.25, 0.25, 0.35]; // Tech-related query
    let results1 = db.search(&query1, 3)?;
    
    println!("📊 Tech-related search results:");
     for (i, result) in results1.iter().enumerate() {
         if let Some(metadata) = db.get_metadata(&result.id) {
             let title = metadata.get("title").unwrap_or(&"Unknown".to_string()).clone();
             println!("  {}. {} (score: {:.4}) - {}", i + 1, result.id, result.score, title);
         }
     }

    // Save the database state
    println!("\n💾 Saving database to disk...");
    db.save_index("/tmp/vectra_index")?;
    println!("✅ Database saved successfully!");

    // Simulate closing and reopening the database
    println!("\n🔄 Simulating database reload...");
    drop(db); // Close the current database

    // Reopen the database
    let mut db_reloaded = NyxDB::new(db_path, Metric::Cosine, true)?;
    println!("✅ Database reloaded from: {}", db_path);
    
    println!("📊 Reloaded database statistics:");
    println!("  📈 Total vectors: {}", db_reloaded.len());

    // Verify data persistence
    println!("\n🔍 Verifying data persistence...");
    let query2 = [0.2, 0.2, 0.3, 0.3];
    let results2 = db_reloaded.search(&query2, 2)?;
    
    println!("📊 Post-reload search results:");
     for (i, result) in results2.iter().enumerate() {
         if let Some(metadata) = db_reloaded.get_metadata(&result.id) {
             let title = metadata.get("title").unwrap_or(&"Unknown".to_string()).clone();
             println!("  {}. {} (score: {:.4}) - {}", i + 1, result.id, result.score, title);
         }
     }

    // Add more data to the reloaded database
    println!("\n📝 Adding more data to reloaded database...");
    let mut new_metadata = HashMap::new();
    new_metadata.insert("title".to_string(), "AI Ethics and Society".to_string());
    new_metadata.insert("type".to_string(), "research".to_string());
    new_metadata.insert("indexed_at".to_string(), chrono::Utc::now().to_rfc3339());
    
    db_reloaded.insert_with_metadata("research_1", &[0.5, 0.1, 0.2, 0.2], new_metadata)?;
    println!("  ➕ Added new research article");
    println!("  📈 New total vectors: {}", db_reloaded.len());

    // Final save
    println!("\n💾 Final save...");
    db_reloaded.save_index("/tmp/vectra_final_index")?;
    println!("✅ Final state saved!");

    // Cleanup
    println!("\n🧹 Cleaning up...");
    drop(db_reloaded);
    if Path::new(db_path).exists() {
        std::fs::remove_dir_all(db_path)?;
        println!("✅ Cleaned up database files");
    }

    println!("\n🎉 Persistent storage example completed successfully!");
    Ok(())
}