# NyxDB API Documentation

NyxDB is a high-performance vector database written in Rust, designed for efficient similarity search and vector operations.

## Table of Contents

- [Core Types](#core-types)
- [Database Operations](#database-operations)
- [Search Operations](#search-operations)
- [Batch Operations](#batch-operations)
- [Metadata Operations](#metadata-operations)
- [Persistence Operations](#persistence-operations)
- [Configuration](#configuration)
- [Error Handling](#error-handling)

## Core Types

### NyxDB

The main database struct that provides all vector database functionality.

```rust
use nyx_core::{NyxDB, Metric};

// Create a new temporary database
let mut db = NyxDB::new_temp(Metric::Cosine);

// Create a new persistent database
let mut db = NyxDB::new("./my_database", Metric::Euclidean, true)?;
```

### Metric

Supported distance metrics for similarity calculations:

```rust
pub enum Metric {
    Cosine,     // Cosine similarity (recommended for normalized vectors)
    Euclidean,  // Euclidean distance (L2 norm)
    Dot,        // Dot product similarity
}
```

### SearchResult

Represents a search result with ID and similarity score:

```rust
pub struct SearchResult {
    pub id: String,
    pub score: f32,
}
```

### VectorRecord

Used for batch operations, contains a vector and optional metadata:

```rust
pub struct VectorRecord {
    pub vector: Vec<f32>,
    pub metadata: Option<HashMap<String, String>>,
}
```

## Database Operations

### Creating Databases

#### Temporary Database
```rust
use nyx_core::{NyxDB, Metric};

let mut db = NyxDB::new_temp(Metric::Cosine);
```

#### Persistent Database
```rust
use nyx_core::{NyxDB, Metric};

// Create a persistent database
let mut db = NyxDB::new("./my_database", Metric::Cosine, true)?;

// Create a non-persistent database with a path (data stored in memory)
let mut db = NyxDB::new("./my_database", Metric::Cosine, false)?;
```

### Inserting Vectors

#### Basic Insert
```rust
let vector = vec![0.1, 0.2, 0.3, 0.4];
db.insert("vector_1", &vector)?;
```

#### Insert with Metadata
```rust
use std::collections::HashMap;

let vector = vec![0.1, 0.2, 0.3, 0.4];
let mut metadata = HashMap::new();
metadata.insert("category".to_string(), "example".to_string());
metadata.insert("source".to_string(), "api".to_string());

db.insert_with_metadata("vector_1", &vector, metadata)?;
```

### Retrieving Vectors

```rust
// Get a vector by ID
if let Some(vector) = db.get("vector_1")? {
    println!("Found vector: {:?}", vector);
}

// Check if a vector exists
if db.contains("vector_1")? {
    println!("Vector exists");
}
```

### Removing Vectors

```rust
// Remove a vector by ID
db.remove("vector_1")?;

// Clear all vectors from the database
db.clear()?;
```

## Search Operations

### Basic Search

```rust
let query_vector = vec![0.1, 0.2, 0.3, 0.4];

// Search for the 5 most similar vectors
let results = db.search(&query_vector, 5)?;

for result in results {
    println!("ID: {}, Score: {}", result.id, result.score);
}
```

### Search with Parameters

```rust
use nyx_core::types::SearchParams;

let query_vector = vec![0.1, 0.2, 0.3, 0.4];
let params = SearchParams {
    limit: Some(10),
    threshold: Some(0.8),
};

let results = db.search_with_params(&query_vector, &params)?;
```

### Threshold Search

```rust
let query_vector = vec![0.1, 0.2, 0.3, 0.4];

// Find all vectors with similarity above 0.8
let results = db.search_threshold(&query_vector, 0.8)?;
```

## Batch Operations

### Batch Insert

```rust
use nyx_core::types::{BatchInsert, VectorRecord};
use std::collections::HashMap;

let mut batch = BatchInsert::new();

// Add vectors to batch
for i in 0..1000 {
    let vector = vec![i as f32, (i + 1) as f32, (i + 2) as f32];
    let mut metadata = HashMap::new();
    metadata.insert("index".to_string(), i.to_string());
    
    let record = VectorRecord {
        vector,
        metadata: Some(metadata),
    };
    
    batch.add_record(&format!("batch_vector_{}", i), record);
}

// Execute batch insert
db.batch_insert(batch)?;
```

## Metadata Operations

### Setting Metadata

```rust
use std::collections::HashMap;

let mut metadata = HashMap::new();
metadata.insert("category".to_string(), "updated".to_string());
metadata.insert("timestamp".to_string(), "2024-01-01".to_string());

db.set_metadata("vector_1", metadata)?;
```

### Getting Metadata

```rust
if let Some(metadata) = db.get_metadata("vector_1")? {
    for (key, value) in metadata {
        println!("{}: {}", key, value);
    }
}
```

### Updating Metadata

```rust
use std::collections::HashMap;

let mut updates = HashMap::new();
updates.insert("last_accessed".to_string(), "2024-01-02".to_string());

db.update_metadata("vector_1", updates)?;
```

## Persistence Operations

### Saving Index

```rust
// Save the current index to disk
db.save_index("./my_index_backup")?;
```

### Loading Index

```rust
// Load an index from disk
db.load_index("./my_index_backup")?;
```

## Configuration

### NyxConfig

```rust
use nyx_core::types::NyxConfig;

let config = NyxConfig {
    dimension: 128,
    metric: Metric::Cosine,
    max_elements: 10000,
};
```

### Database Statistics

```rust
use nyx_core::types::DatabaseStats;

let stats = db.get_stats()?;
println!("Vector count: {}", stats.vector_count);
println!("Dimension: {}", stats.dimension);
println!("Memory usage: {} bytes", stats.memory_usage);
```

## Error Handling

NyxDB uses the `NyxError` enum for error handling:

```rust
use nyx_core::NyxError;

match db.insert("vector_1", &vector) {
    Ok(_) => println!("Insert successful"),
    Err(NyxError::DimensionMismatch { expected, actual }) => {
        println!("Dimension mismatch: expected {}, got {}", expected, actual);
    },
    Err(NyxError::VectorNotFound(id)) => {
        println!("Vector not found: {}", id);
    },
    Err(NyxError::InvalidConfig(msg)) => {
        println!("Invalid configuration: {}", msg);
    },
    Err(NyxError::DatabaseError(msg)) => {
        println!("Database error: {}", msg);
    },
    Err(NyxError::StorageError(msg)) => {
        println!("Storage error: {}", msg);
    },
}
```

## Complete Example

```rust
use nyx_core::{NyxDB, Metric};
use std::collections::HashMap;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Create a new database
    let mut db = NyxDB::new_temp(Metric::Cosine);
    
    // Insert some vectors with metadata
    for i in 0..100 {
        let vector = vec![
            (i as f32) * 0.1,
            (i as f32 + 1.0) * 0.1,
            (i as f32 + 2.0) * 0.1,
        ];
        
        let mut metadata = HashMap::new();
        metadata.insert("category".to_string(), format!("group_{}", i % 5));
        metadata.insert("index".to_string(), i.to_string());
        
        db.insert_with_metadata(&format!("vec_{}", i), &vector, metadata)?;
    }
    
    // Search for similar vectors
    let query = vec![0.5, 0.6, 0.7];
    let results = db.search(&query, 5)?;
    
    println!("Top 5 similar vectors:");
    for result in results {
        println!("ID: {}, Score: {:.4}", result.id, result.score);
        
        if let Some(metadata) = db.get_metadata(&result.id)? {
            println!("  Metadata: {:?}", metadata);
        }
    }
    
    // Get database statistics
    let stats = db.get_stats()?;
    println!("\nDatabase stats:");
    println!("Vector count: {}", stats.vector_count);
    println!("Dimension: {}", stats.dimension);
    
    Ok(())
}
```

## Performance Tips

1. **Use appropriate metrics**: Cosine similarity works well for normalized vectors, while Euclidean distance is better for absolute distances.

2. **Batch operations**: Use `BatchInsert` for inserting multiple vectors efficiently.

3. **Persistent storage**: Use persistent databases for data that needs to survive application restarts.

4. **Memory management**: Monitor memory usage with `get_stats()` for large datasets.

5. **Search optimization**: Use threshold searches when you only need vectors above a certain similarity score.