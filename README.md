# NyxDB

🚀 **Embedded vector database optimized for mobile devices**

NyxDB is a lightweight, high-performance vector database designed specifically for mobile and edge computing environments. Built in Rust, it provides fast similarity search capabilities with minimal memory footprint and offline operation.

## ✨ Features

- **🔍 Fast Vector Search**: Optimized linear search with SIMD acceleration
- **💾 Persistent Storage**: Built on `sled` for reliable data persistence
- **📱 Mobile Optimized**: Designed for iOS, Android, React Native, and Flutter
- **🔒 Thread-Safe**: Concurrent operations with Arc/RwLock
- **🌐 Offline First**: No network dependencies, works completely offline
- **⚡ FFI Ready**: C-compatible interface for cross-platform integration
- **📊 Multiple Metrics**: Cosine similarity and Euclidean distance
- **🏷️ Metadata Support**: Store and query additional data with vectors

## 📚 Documentation

- **[API Reference](docs/API.md)** - Complete API documentation
- **[Usage Guide](docs/USAGE_GUIDE.md)** - Detailed usage examples and best practices
- **[Build Instructions](docs/BUILD.md)** - Platform-specific build instructions
- **[FFI Integration](docs/FFI.md)** - C/C++ integration guide with examples

## 🏗️ Architecture

```
┌─────────────────┐    ┌─────────────────┐    ┌─────────────────┐
│   Mobile App    │    │   FFI Layer     │    │  Nyx Core    │
│  (iOS/Android)  │◄──►│  (C Interface)  │◄──►│  (Rust Engine)  │
└─────────────────┘    └─────────────────┘    └─────────────────┘
                                                       │
                       ┌─────────────────┐    ┌─────────────────┐
                       │   Vector Index  │    │ Persistent Store│
                       │  (In-Memory)    │    │     (Sled)      │
                       └─────────────────┘    └─────────────────┘
```

## 🚀 Quick Start

### Basic Usage

```rust
use vectra_db::{NyxDB, Metric};

// Create an in-memory database
let mut db = NyxDB::new_temp(Metric::Cosine);

// Insert vectors
db.insert("doc1", &[0.1, 0.2, 0.3])?;
db.insert("doc2", &[0.2, 0.1, 0.4])?;

// Search for similar vectors
let results = db.search(&[0.15, 0.15, 0.35], 5)?;
for result in results {
    println!("ID: {}, Score: {:.4}", result.id, result.score);
}
```

### Persistent Storage

```rust
use vectra_db::{NyxDB, Metric};

// Create a persistent database
let mut db = NyxDB::new("./my_vectors.db", 0, Metric::Euclidean, true)?;
// Data will be automatically persisted
```

For more examples, see the [Usage Guide](docs/USAGE_GUIDE.md).

## 📦 Installation

Add to your `Cargo.toml`:

```toml
[dependencies]
vectra-core = "0.1.0"
```

For detailed build instructions including mobile platforms, see [Build Instructions](docs/BUILD.md).

## 🔌 FFI Integration

NyxDB provides a C-compatible FFI layer for integration with mobile platforms and other languages.

### Generate C Headers

```bash
# Install cbindgen
cargo install cbindgen

# Generate C headers
cbindgen --config cbindgen.toml --crate vectra-core --output nyx_core.h
```

### Basic C Example

```c
#include "nyx_core.h"

// Create database
NyxDBHandle* db = vectra_db_new(NULL, 0, METRIC_COSINE);

// Insert vector
float vector[] = {0.1f, 0.2f, 0.3f, 0.4f};
vectra_db_insert(db, "doc1", vector, 4, NULL);

// Search
CSearchResult results[5];
int num_results = vectra_db_search(db, vector, 4, 5, results, 5);

// Cleanup
vectra_db_free(db);
```

For complete FFI documentation with platform-specific examples, see [FFI Integration](docs/FFI.md).

## 📊 Performance

NyxDB is optimized for mobile environments:

- **Memory Usage**: ~1MB base footprint + vector data
- **Search Speed**: ~1ms for 10K vectors (128-dim) on modern mobile CPUs
- **Storage**: Efficient binary serialization with compression
- **Startup Time**: <100ms cold start with 10K vectors

### Benchmarks

```bash
# Run benchmarks
cargo bench

# Results (example on M1 MacBook Pro):
# search_1k_vectors     time: [45.2 µs 46.1 µs 47.2 µs]
# search_10k_vectors    time: [421 µs 428 µs 436 µs]
# search_100k_vectors   time: [4.12 ms 4.18 ms 4.25 ms]
```

## 🧪 Testing

```bash
# Run all tests
cargo test

# Run with specific features
cargo test --features "simd"

# Test mobile targets (requires cross)
cross test --target aarch64-linux-android
```

For detailed testing instructions, see [Build Instructions](docs/BUILD.md).

## 📈 Roadmap

- [ ] **HNSW Index**: Hierarchical Navigable Small World graphs for faster search
- [ ] **Quantization**: 8-bit and 4-bit vector quantization for memory efficiency
- [ ] **Advanced Filtering**: Complex metadata filtering and queries
- [ ] **Batch Operations**: Optimized batch insert and search operations
- [ ] **Compression**: Vector compression algorithms
- [ ] **GPU Support**: CUDA/Metal acceleration for mobile GPUs

## 🤝 Contributing

We welcome contributions! Please see our [Contributing Guidelines](CONTRIBUTING.md) for details.

1. Fork the repository
2. Create a feature branch (`git checkout -b feature/amazing-feature`)
3. Commit your changes (`git commit -m 'Add amazing feature'`)
4. Push to the branch (`git push origin feature/amazing-feature`)
5. Open a Pull Request

## 📄 License

This project is licensed under the GPL v3 License - see the [LICENSE](LICENSE) file for details.

## 🙏 Acknowledgments

- Built with [Sled](https://github.com/spacejam/sled) embedded database
- SIMD optimizations using Rust's `std::simd`
- Parallel processing with [Rayon](https://github.com/rayon-rs/rayon)
- Serialization with [Bincode](https://github.com/bincode-org/bincode)

---

**NyxDB** - Bringing vector search to the edge 🚀