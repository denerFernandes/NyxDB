# NyxDB Usage Guide

This guide provides practical examples and use cases for NyxDB, a high-performance vector database written in Rust.

## Table of Contents

- [Getting Started](#getting-started)
- [Basic Operations](#basic-operations)
- [Advanced Features](#advanced-features)
- [Use Cases](#use-cases)
- [Best Practices](#best-practices)
- [Troubleshooting](#troubleshooting)

## Getting Started

### Installation

Add NyxDB to your `Cargo.toml`:

```toml
[dependencies]
vectra-core = "0.1.0"
```

### Quick Start

```rust
use nyx_core::{NyxDB, Metric};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create a new in-memory database
    let mut db = NyxDB::new_temp(Metric::Cosine);
    
    // Insert a vector
    let vector = vec![0.1, 0.2, 0.3, 0.4];
    db.insert("my_vector", &vector)?;
    
    // Search for similar vectors
    let query = vec![0.1, 0.2, 0.3, 0.4];
    let results = db.search(&query, 5)?;
    
    println!("Found {} results", results.len());
    Ok(())
}
```

## Basic Operations

### 1. Creating Databases

#### In-Memory Database (Temporary)
```rust
use nyx_core::{NyxDB, Metric};

// Best for: Testing, temporary data, fast operations
let mut db = NyxDB::new_temp(Metric::Cosine);
```

#### Persistent Database
```rust
use nyx_core::{NyxDB, Metric};

// Best for: Production use, data that needs to persist
let mut db = NyxDB::new("./my_database", Metric::Cosine, true)?;
```

#### Non-Persistent Database with Path
```rust
use nyx_core::{NyxDB, Metric};

// Best for: Development, when you want a path but not persistence
let mut db = NyxDB::new("./temp_database", Metric::Cosine, false)?;
```

### 2. Working with Vectors

#### Inserting Vectors
```rust
// Simple insert
let embedding = vec![0.1, 0.2, 0.3, 0.4, 0.5];
db.insert("document_1", &embedding)?;

// Insert multiple vectors
let documents = vec![
    ("doc_1", vec![0.1, 0.2, 0.3]),
    ("doc_2", vec![0.4, 0.5, 0.6]),
    ("doc_3", vec![0.7, 0.8, 0.9]),
];

for (id, vector) in documents {
    db.insert(id, &vector)?;
}
```

#### Retrieving Vectors
```rust
// Get a specific vector
if let Some(vector) = db.get("document_1")? {
    println!("Vector: {:?}", vector);
}

// Check if vector exists
if db.contains("document_1")? {
    println!("Document exists in database");
}
```

#### Removing Vectors
```rust
// Remove a single vector
db.remove("document_1")?;

// Clear all vectors
db.clear()?;
```

### 3. Searching

#### Basic Search
```rust
let query_vector = vec![0.1, 0.2, 0.3, 0.4, 0.5];

// Find top 10 most similar vectors
let results = db.search(&query_vector, 10)?;

for result in results {
    println!("ID: {}, Similarity: {:.4}", result.id, result.score);
}
```

#### Threshold Search
```rust
let query_vector = vec![0.1, 0.2, 0.3, 0.4, 0.5];

// Find all vectors with similarity above 0.8
let results = db.search_threshold(&query_vector, 0.8)?;
println!("Found {} vectors above threshold", results.len());
```

## Advanced Features

### 1. Metadata Management

```rust
use std::collections::HashMap;

// Insert vector with metadata
let vector = vec![0.1, 0.2, 0.3];
let mut metadata = HashMap::new();
metadata.insert("title".to_string(), "Document Title".to_string());
metadata.insert("author".to_string(), "John Doe".to_string());
metadata.insert("category".to_string(), "research".to_string());

db.insert_with_metadata("doc_1", &vector, metadata)?;

// Retrieve metadata
if let Some(metadata) = db.get_metadata("doc_1")? {
    println!("Title: {}", metadata.get("title").unwrap_or(&"Unknown".to_string()));
    println!("Author: {}", metadata.get("author").unwrap_or(&"Unknown".to_string()));
}

// Update metadata
let mut updates = HashMap::new();
updates.insert("last_modified".to_string(), "2024-01-01".to_string());
db.update_metadata("doc_1", updates)?;
```

### 2. Batch Operations

```rust
use nyx_core::types::{BatchInsert, VectorRecord};
use std::collections::HashMap;

// Create a batch insert for better performance
let mut batch = BatchInsert::new();

// Add many vectors efficiently
for i in 0..10000 {
    let vector = generate_embedding(i); // Your embedding generation function
    let mut metadata = HashMap::new();
    metadata.insert("index".to_string(), i.to_string());
    metadata.insert("batch".to_string(), "import_2024".to_string());
    
    let record = VectorRecord {
        vector,
        metadata: Some(metadata),
    };
    
    batch.add_record(&format!("item_{}", i), record);
}

// Execute batch insert
db.batch_insert(batch)?;
```

### 3. Persistence Operations

```rust
// Save current index to disk
db.save_index("./backup/my_index_20240101")?;

// Load index from disk
db.load_index("./backup/my_index_20240101")?;
```

### 4. Database Statistics

```rust
let stats = db.get_stats()?;
println!("Vectors in database: {}", stats.vector_count);
println!("Vector dimension: {}", stats.dimension);
println!("Memory usage: {} bytes", stats.memory_usage);
```

## Use Cases

### 1. Document Similarity Search

```rust
use nyx_core::{NyxDB, Metric};
use std::collections::HashMap;

fn document_search_example() -> Result<(), Box<dyn std::error::Error>> {
    let mut db = NyxDB::new("./document_db", Metric::Cosine, true)?;
    
    // Insert documents with embeddings and metadata
    let documents = vec![
        ("doc1", "Machine learning is a subset of artificial intelligence", vec![0.1, 0.8, 0.3, 0.2]),
        ("doc2", "Deep learning uses neural networks with multiple layers", vec![0.2, 0.7, 0.4, 0.1]),
        ("doc3", "Natural language processing helps computers understand text", vec![0.3, 0.6, 0.5, 0.0]),
    ];
    
    for (id, content, embedding) in documents {
        let mut metadata = HashMap::new();
        metadata.insert("content".to_string(), content.to_string());
        metadata.insert("type".to_string(), "article".to_string());
        
        db.insert_with_metadata(id, &embedding, metadata)?;
    }
    
    // Search for similar documents
    let query_embedding = vec![0.15, 0.75, 0.35, 0.15]; // Query about "AI and ML"
    let results = db.search(&query_embedding, 3)?;
    
    println!("Most similar documents:");
    for result in results {
        if let Some(metadata) = db.get_metadata(&result.id)? {
            println!("ID: {}, Score: {:.4}", result.id, result.score);
            println!("Content: {}", metadata.get("content").unwrap_or(&"".to_string()));
            println!("---");
        }
    }
    
    Ok(())
}
```

### 2. Image Similarity Search

```rust
use nyx_core::{NyxDB, Metric};
use std::collections::HashMap;

fn image_search_example() -> Result<(), Box<dyn std::error::Error>> {
    let mut db = NyxDB::new("./image_db", Metric::Euclidean, true)?;
    
    // Simulate image feature vectors (e.g., from CNN)
    let images = vec![
        ("cat_001.jpg", vec![0.8, 0.2, 0.1, 0.9, 0.3]),
        ("dog_001.jpg", vec![0.7, 0.3, 0.2, 0.8, 0.4]),
        ("cat_002.jpg", vec![0.85, 0.15, 0.05, 0.95, 0.25]),
    ];
    
    for (filename, features) in images {
        let mut metadata = HashMap::new();
        metadata.insert("filename".to_string(), filename.to_string());
        metadata.insert("type".to_string(), "image".to_string());
        
        // Extract category from filename
        let category = if filename.contains("cat") { "cat" } else { "dog" };
        metadata.insert("category".to_string(), category.to_string());
        
        db.insert_with_metadata(filename, &features, metadata)?;
    }
    
    // Find similar images
    let query_features = vec![0.82, 0.18, 0.08, 0.92, 0.28]; // Similar to cat features
    let results = db.search(&query_features, 2)?;
    
    println!("Similar images:");
    for result in results {
        if let Some(metadata) = db.get_metadata(&result.id)? {
            println!("Image: {}, Similarity: {:.4}, Category: {}", 
                result.id, 
                result.score,
                metadata.get("category").unwrap_or(&"unknown".to_string())
            );
        }
    }
    
    Ok(())
}
```

### 3. Recommendation System

```rust
use nyx_core::{NyxDB, Metric};
use std::collections::HashMap;

fn recommendation_example() -> Result<(), Box<dyn std::error::Error>> {
    let mut db = NyxDB::new("./recommendations", Metric::Cosine, true)?;
    
    // User preference vectors (simplified)
    let users = vec![
        ("user_1", vec![0.8, 0.2, 0.6, 0.1, 0.9]), // Likes action, sci-fi
        ("user_2", vec![0.1, 0.9, 0.3, 0.8, 0.2]), // Likes romance, drama
        ("user_3", vec![0.7, 0.3, 0.8, 0.2, 0.6]), // Mixed preferences
    ];
    
    for (user_id, preferences) in users {
        let mut metadata = HashMap::new();
        metadata.insert("type".to_string(), "user_profile".to_string());
        
        db.insert_with_metadata(user_id, &preferences, metadata)?;
    }
    
    // Find similar users for recommendations
    let target_user = vec![0.75, 0.25, 0.7, 0.15, 0.8]; // Similar to user_1 and user_3
    let similar_users = db.search(&target_user, 2)?;
    
    println!("Users with similar preferences:");
    for user in similar_users {
        println!("User: {}, Similarity: {:.4}", user.id, user.score);
    }
    
    Ok(())
}
```

## Best Practices

### 1. Choosing the Right Metric

```rust
// Cosine Similarity - Best for:
// - Text embeddings (word2vec, BERT, etc.)
// - Normalized feature vectors
// - When direction matters more than magnitude
let db_cosine = NyxDB::new_temp(Metric::Cosine);

// Euclidean Distance - Best for:
// - Image features
// - Coordinate data
// - When absolute distance matters
let db_euclidean = NyxDB::new_temp(Metric::Euclidean);

// Dot Product - Best for:
// - When you want to consider both direction and magnitude
// - Specific mathematical applications
let db_dot = NyxDB::new_temp(Metric::Dot);
```

### 2. Memory Management

```rust
// Monitor database size
let stats = db.get_stats()?;
if stats.memory_usage > 1_000_000_000 { // 1GB
    println!("Warning: Database using {} bytes", stats.memory_usage);
    // Consider saving to disk and clearing memory
    db.save_index("./large_index_backup")?;
}

// Use batch operations for large datasets
let mut batch = BatchInsert::new();
// Add vectors in batches of 1000-10000 for optimal performance
```

### 3. Error Handling

```rust
use nyx_core::NyxError;

match db.insert("vector_id", &vector) {
    Ok(_) => println!("Insert successful"),
    Err(NyxError::DimensionMismatch { expected, actual }) => {
        println!("Vector dimension mismatch: expected {}, got {}", expected, actual);
        // Handle dimension mismatch
    },
    Err(NyxError::VectorNotFound(id)) => {
        println!("Vector {} not found", id);
        // Handle missing vector
    },
    Err(e) => {
        println!("Unexpected error: {:?}", e);
        // Handle other errors
    }
}
```

### 4. Performance Optimization

```rust
// 1. Use appropriate search limits
let results = db.search(&query, 10)?; // Don't search for more than needed

// 2. Use threshold searches when appropriate
let results = db.search_threshold(&query, 0.8)?; // Only high-similarity results

// 3. Batch operations for multiple inserts
let mut batch = BatchInsert::new();
// Add multiple vectors to batch before executing

// 4. Monitor and manage database size
let stats = db.get_stats()?;
println!("Current database size: {} vectors", stats.vector_count);
```

## Troubleshooting

### Common Issues

#### 1. Dimension Mismatch
```rust
// Problem: Vectors have different dimensions
let vector1 = vec![0.1, 0.2, 0.3];     // 3D
let vector2 = vec![0.1, 0.2, 0.3, 0.4]; // 4D

// Solution: Ensure all vectors have the same dimension
fn normalize_vector_dimension(vector: Vec<f32>, target_dim: usize) -> Vec<f32> {
    let mut normalized = vector;
    normalized.resize(target_dim, 0.0);
    normalized
}
```

#### 2. Memory Issues
```rust
// Problem: Database using too much memory
// Solution: Use persistent storage and periodic saves
let mut db = NyxDB::new("./large_db", Metric::Cosine, true)?;

// Periodically save and monitor
let stats = db.get_stats()?;
if stats.vector_count % 10000 == 0 {
    db.save_index(&format!("./backup_{}", stats.vector_count))?;
}
```

#### 3. Search Performance
```rust
// Problem: Slow search performance
// Solution: Use appropriate search parameters
use nyx_core::types::SearchParams;

let params = SearchParams {
    limit: Some(10),        // Limit results
    threshold: Some(0.7),   // Filter low-similarity results
};

let results = db.search_with_params(&query, &params)?;
```

### Debugging Tips

```rust
// Enable debug logging
env_logger::init();

// Check database state
let stats = db.get_stats()?;
println!("Debug info:");
println!("  Vectors: {}", stats.vector_count);
println!("  Dimension: {}", stats.dimension);
println!("  Memory: {} bytes", stats.memory_usage);

// Validate vector dimensions before insert
fn safe_insert(db: &mut NyxDB, id: &str, vector: &[f32]) -> Result<(), Box<dyn std::error::Error>> {
    if let Ok(stats) = db.get_stats() {
        if stats.vector_count > 0 && vector.len() != stats.dimension {
            return Err(format!("Dimension mismatch: expected {}, got {}", 
                stats.dimension, vector.len()).into());
        }
    }
    db.insert(id, vector)?;
    Ok(())
}
```

This usage guide should help you get started with NyxDB and implement it effectively in your applications. For more detailed API information, see the [API Documentation](API.md).