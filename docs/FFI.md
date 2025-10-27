# NyxDB FFI (Foreign Function Interface) Documentation

This document provides comprehensive documentation for using NyxDB from C/C++ applications and other languages that support C FFI.

## Table of Contents

- [Overview](#overview)
- [Getting Started](#getting-started)
- [API Reference](#api-reference)
- [Data Types](#data-types)
- [Memory Management](#memory-management)
- [Error Handling](#error-handling)
- [Platform Integration](#platform-integration)
- [Examples](#examples)
- [Best Practices](#best-practices)

## Overview

NyxDB provides a C-compatible FFI layer that allows integration with:
- **C/C++ applications**
- **Android (via JNI)**
- **iOS (via Swift/Objective-C)**
- **React Native (via native modules)**
- **Flutter (via platform channels)**
- **Python (via ctypes/cffi)**
- **Node.js (via N-API)**

All FFI functions use `extern "C"` linkage and are marked with `#[no_mangle]` for stable ABI compatibility.

## Getting Started

### 1. Build the Library

```bash
# Build the dynamic library
cargo build --release

# Generate C header file
cbindgen --config cbindgen.toml --crate vectra-core --output nyx_core.h
```

This produces:
- **Linux**: `libnyx_core.so`
- **macOS**: `libnyx_core.dylib`
- **Windows**: `nyx_core.dll`
- **Header**: `nyx_core.h`

### 2. Basic C Example

```c
#include "nyx_core.h"
#include <stdio.h>
#include <stdlib.h>

int main() {
    // Create a new database
    NyxDBHandle* db = nyx_db_new(NULL, 0, METRIC_COSINE);
    if (!db) {
        printf("Failed to create database\n");
        return 1;
    }
    
    // Insert a vector
    float vector[] = {0.1f, 0.2f, 0.3f, 0.4f};
    NyxErrorCode result = nyx_db_insert(db, "test_vector", vector, 4, NULL);
    
    if (result == SUCCESS) {
        printf("Vector inserted successfully\n");
    } else {
        printf("Insert failed with error: %d\n", result);
    }
    
    // Clean up
    nyx_db_free(db);
    return 0;
}
```

### 3. Compile and Link

```bash
# Linux/macOS
gcc -o example example.c -L./target/release -lnyx_core -lpthread -ldl -lm

# Windows (MinGW)
gcc -o example.exe example.c -L./target/release -lnyx_core -lws2_32 -luserenv

# Run
./example
```

## API Reference

### Database Management

#### `nyx_db_new`
```c
NyxDBHandle* nyx_db_new(
    const char* path,      // Database path (NULL for in-memory)
    unsigned int dimension, // Vector dimension (0 for auto-detect)
    CMetric metric         // Distance metric
);
```
Creates a new NyxDB instance.

**Parameters:**
- `path`: File path for persistent storage, or `NULL` for in-memory database
- `dimension`: Vector dimension (currently unused, auto-detected from first insert)
- `metric`: Distance metric (`METRIC_COSINE` or `METRIC_EUCLIDEAN`)

**Returns:** Handle to database instance, or `NULL` on error.

#### `nyx_db_free`
```c
void nyx_db_free(NyxDBHandle* handle);
```
Frees a NyxDB instance and all associated memory.

### Vector Operations

#### `nyx_db_insert`
```c
NyxErrorCode nyx_db_insert(
    NyxDBHandle* handle,
    const char* id,
    const float* vector,
    unsigned int vector_len,
    const char* metadata
);
```
Inserts a vector into the database.

**Parameters:**
- `handle`: Database handle
- `id`: Unique identifier for the vector (null-terminated string)
- `vector`: Vector data array
- `vector_len`: Number of elements in vector
- `metadata`: Optional metadata (JSON string, can be `NULL`)

**Returns:** `SUCCESS` on success, error code on failure.

#### `nyx_db_search`
```c
int nyx_db_search(
    NyxDBHandle* handle,
    const float* query_vector,
    unsigned int vector_len,
    unsigned int k,
    CSearchResult* results,
    unsigned int results_len
);
```
Searches for similar vectors.

**Parameters:**
- `handle`: Database handle
- `query_vector`: Query vector data
- `vector_len`: Query vector length
- `k`: Number of results to return
- `results`: Pre-allocated array for results
- `results_len`: Size of results array

**Returns:** Number of results found, or negative error code.

#### `nyx_db_remove`
```c
NyxErrorCode nyx_db_remove(
    NyxDBHandle* handle,
    const char* id
);
```
Removes a vector from the database.

#### `nyx_db_contains`
```c
int nyx_db_contains(
    NyxDBHandle* handle,
    const char* id
);
```
Checks if a vector exists in the database.

**Returns:** 1 if exists, 0 if not found, negative on error.

#### `nyx_db_len`
```c
int nyx_db_len(NyxDBHandle* handle);
```
Returns the number of vectors in the database.

#### `nyx_db_clear`
```c
NyxErrorCode nyx_db_clear(NyxDBHandle* handle);
```
Removes all vectors from the database.

### Persistence Operations

#### `nyx_db_save_index`
```c
NyxErrorCode nyx_db_save_index(NyxDBHandle* handle);
```
Saves the current index to disk (for persistent databases).

### Memory Management

#### `nyx_db_free_search_results`
```c
void nyx_db_free_search_results(
    CSearchResult* results,
    unsigned int results_len
);
```
Frees memory allocated for search results.

### Error Handling

#### `nyx_get_error_message`
```c
char* nyx_get_error_message(NyxErrorCode error_code);
```
Returns a human-readable error message for an error code.

#### `nyx_free_error_message`
```c
void nyx_free_error_message(char* message);
```
Frees memory allocated for error messages.

## Data Types

### NyxDBHandle
```c
typedef struct NyxDBHandle NyxDBHandle;
```
Opaque handle to a NyxDB instance. Always use through provided functions.

### CSearchResult
```c
typedef struct {
    char* id;           // Vector ID (null-terminated)
    float score;        // Similarity score
    char* metadata;     // Metadata JSON string
} CSearchResult;
```
Search result structure. Memory for `id` and `metadata` must be freed using `nyx_db_free_search_results`.

### NyxErrorCode
```c
typedef enum {
    SUCCESS = 0,
    INVALID_INPUT = 1,
    DATABASE_ERROR = 2,
    NOT_FOUND = 3,
    SERIALIZATION_ERROR = 4,
    MEMORY_ERROR = 5,
    UNKNOWN_ERROR = 99
} NyxErrorCode;
```

### CMetric
```c
typedef enum {
    METRIC_COSINE = 0,
    METRIC_EUCLIDEAN = 1
} CMetric;
```

## Memory Management

### Important Rules

1. **Always free database handles**: Call `nyx_db_free()` for every `nyx_db_new()`
2. **Free search results**: Call `nyx_db_free_search_results()` after using search results
3. **Free error messages**: Call `nyx_free_error_message()` for error message strings
4. **No double-free**: Don't free the same pointer twice
5. **Thread safety**: Database handles are thread-safe, but search results are not

### Memory Management Example

```c
#include "nyx_core.h"
#include <stdio.h>
#include <stdlib.h>

int main() {
    NyxDBHandle* db = NULL;
    CSearchResult* results = NULL;
    char* error_msg = NULL;
    
    // Create database
    db = nyx_db_new(NULL, 0, METRIC_COSINE);
    if (!db) {
        printf("Failed to create database\n");
        goto cleanup;
    }
    
    // Insert vectors
    float vec1[] = {0.1f, 0.2f, 0.3f};
    float vec2[] = {0.4f, 0.5f, 0.6f};
    
    if (nyx_db_insert(db, "vec1", vec1, 3, NULL) != SUCCESS) {
        printf("Failed to insert vec1\n");
        goto cleanup;
    }
    
    if (nyx_db_insert(db, "vec2", vec2, 3, NULL) != SUCCESS) {
        printf("Failed to insert vec2\n");
        goto cleanup;
    }
    
    // Search
    float query[] = {0.2f, 0.3f, 0.4f};
    results = malloc(sizeof(CSearchResult) * 2);
    if (!results) {
        printf("Memory allocation failed\n");
        goto cleanup;
    }
    
    int num_results = nyx_db_search(db, query, 3, 2, results, 2);
    if (num_results < 0) {
        NyxErrorCode error = (NyxErrorCode)(-num_results);
        error_msg = nyx_get_error_message(error);
        printf("Search failed: %s\n", error_msg);
        goto cleanup;
    }
    
    // Process results
    printf("Found %d results:\n", num_results);
    for (int i = 0; i < num_results; i++) {
        printf("  ID: %s, Score: %.4f\n", results[i].id, results[i].score);
    }
    
cleanup:
    // Free all allocated memory
    if (results) {
        nyx_db_free_search_results(results, 2);
        free(results);
    }
    if (error_msg) {
        nyx_free_error_message(error_msg);
    }
    if (db) {
        nyx_db_free(db);
    }
    
    return 0;
}
```

## Error Handling

### Error Checking Pattern

```c
NyxErrorCode check_and_handle_error(NyxErrorCode code) {
    if (code != SUCCESS) {
        char* error_msg = nyx_get_error_message(code);
        printf("Error: %s\n", error_msg);
        nyx_free_error_message(error_msg);
        return code;
    }
    return SUCCESS;
}

// Usage
NyxErrorCode result = nyx_db_insert(db, "id", vector, len, NULL);
if (check_and_handle_error(result) != SUCCESS) {
    // Handle error
    return -1;
}
```

### Robust Error Handling

```c
typedef struct {
    NyxDBHandle* db;
    int initialized;
} SafeDatabase;

SafeDatabase* safe_db_create(const char* path, CMetric metric) {
    SafeDatabase* safe_db = malloc(sizeof(SafeDatabase));
    if (!safe_db) return NULL;
    
    safe_db->db = nyx_db_new(path, 0, metric);
    safe_db->initialized = (safe_db->db != NULL);
    
    if (!safe_db->initialized) {
        free(safe_db);
        return NULL;
    }
    
    return safe_db;
}

void safe_db_destroy(SafeDatabase* safe_db) {
    if (safe_db) {
        if (safe_db->initialized && safe_db->db) {
            nyx_db_free(safe_db->db);
        }
        free(safe_db);
    }
}
```

## Platform Integration

### Android (JNI)

```c
// android_vectra.c
#include <jni.h>
#include "nyx_core.h"

JNIEXPORT jlong JNICALL
Java_com_example_NyxDB_nativeCreate(JNIEnv *env, jobject thiz, jstring path, jint metric) {
    const char* path_str = NULL;
    if (path != NULL) {
        path_str = (*env)->GetStringUTFChars(env, path, NULL);
    }
    
    NyxDBHandle* db = nyx_db_new(path_str, 0, (CMetric)metric);
    
    if (path_str) {
        (*env)->ReleaseStringUTFChars(env, path, path_str);
    }
    
    return (jlong)db;
}

JNIEXPORT jint JNICALL
Java_com_example_NyxDB_nativeInsert(JNIEnv *env, jobject thiz, jlong handle, 
                                       jstring id, jfloatArray vector) {
    NyxDBHandle* db = (NyxDBHandle*)handle;
    
    const char* id_str = (*env)->GetStringUTFChars(env, id, NULL);
    jfloat* vector_data = (*env)->GetFloatArrayElements(env, vector, NULL);
    jsize vector_len = (*env)->GetArrayLength(env, vector);
    
    NyxErrorCode result = nyx_db_insert(db, id_str, vector_data, vector_len, NULL);
    
    (*env)->ReleaseStringUTFChars(env, id, id_str);
    (*env)->ReleaseFloatArrayElements(env, vector, vector_data, JNI_ABORT);
    
    return (jint)result;
}
```

### iOS (Swift)

```swift
// NyxDB.swift
import Foundation

class NyxDB {
    private var handle: OpaquePointer?
    
    init?(path: String?, metric: CMetric) {
        if let path = path {
            handle = nyx_db_new(path, 0, metric)
        } else {
            handle = nyx_db_new(nil, 0, metric)
        }
        
        guard handle != nil else { return nil }
    }
    
    deinit {
        if let handle = handle {
            nyx_db_free(handle)
        }
    }
    
    func insert(id: String, vector: [Float], metadata: String? = nil) -> NyxErrorCode {
        guard let handle = handle else { return INVALID_INPUT }
        
        return vector.withUnsafeBufferPointer { buffer in
            return nyx_db_insert(handle, id, buffer.baseAddress, UInt32(vector.count), metadata)
        }
    }
    
    func search(query: [Float], k: Int) -> [(String, Float)] {
        guard let handle = handle else { return [] }
        
        var results = Array<CSearchResult>(repeating: CSearchResult(), count: k)
        
        let numResults = query.withUnsafeBufferPointer { buffer in
            return nyx_db_search(handle, buffer.baseAddress, UInt32(query.count), 
                                  UInt32(k), &results, UInt32(k))
        }
        
        guard numResults > 0 else { return [] }
        
        var swiftResults: [(String, Float)] = []
        for i in 0..<Int(numResults) {
            let id = String(cString: results[i].id)
            swiftResults.append((id, results[i].score))
        }
        
        nyx_db_free_search_results(&results, UInt32(numResults))
        return swiftResults
    }
}
```

### Python (ctypes)

```python
# nyx_python.py
import ctypes
from ctypes import c_char_p, c_float, c_int, c_uint, c_void_p, POINTER, Structure
from typing import List, Tuple, Optional

# Load the library
lib = ctypes.CDLL('./libnyx_core.so')  # Linux
# lib = ctypes.CDLL('./libnyx_core.dylib')  # macOS
# lib = ctypes.CDLL('./nyx_core.dll')  # Windows

# Define structures
class CSearchResult(Structure):
    _fields_ = [
        ("id", c_char_p),
        ("score", c_float),
        ("metadata", c_char_p)
    ]

# Define function signatures
lib.nyx_db_new.argtypes = [c_char_p, c_uint, c_int]
lib.nyx_db_new.restype = c_void_p

lib.nyx_db_free.argtypes = [c_void_p]
lib.nyx_db_free.restype = None

lib.nyx_db_insert.argtypes = [c_void_p, c_char_p, POINTER(c_float), c_uint, c_char_p]
lib.nyx_db_insert.restype = c_int

lib.nyx_db_search.argtypes = [c_void_p, POINTER(c_float), c_uint, c_uint, POINTER(CSearchResult), c_uint]
lib.nyx_db_search.restype = c_int

lib.nyx_db_free_search_results.argtypes = [POINTER(CSearchResult), c_uint]
lib.nyx_db_free_search_results.restype = None

class NyxDB:
    METRIC_COSINE = 0
    METRIC_EUCLIDEAN = 1
    
    def __init__(self, path: Optional[str] = None, metric: int = METRIC_COSINE):
        path_bytes = path.encode('utf-8') if path else None
        self.handle = lib.nyx_db_new(path_bytes, 0, metric)
        if not self.handle:
            raise RuntimeError("Failed to create NyxDB instance")
    
    def __del__(self):
        if hasattr(self, 'handle') and self.handle:
            lib.nyx_db_free(self.handle)
    
    def insert(self, id: str, vector: List[float], metadata: Optional[str] = None) -> bool:
        id_bytes = id.encode('utf-8')
        vector_array = (c_float * len(vector))(*vector)
        metadata_bytes = metadata.encode('utf-8') if metadata else None
        
        result = lib.nyx_db_insert(self.handle, id_bytes, vector_array, len(vector), metadata_bytes)
        return result == 0  # SUCCESS
    
    def search(self, query: List[float], k: int) -> List[Tuple[str, float]]:
        query_array = (c_float * len(query))(*query)
        results_array = (CSearchResult * k)()
        
        num_results = lib.nyx_db_search(
            self.handle, query_array, len(query), k, results_array, k
        )
        
        if num_results < 0:
            raise RuntimeError(f"Search failed with error code: {-num_results}")
        
        results = []
        for i in range(num_results):
            id_str = results_array[i].id.decode('utf-8')
            score = results_array[i].score
            results.append((id_str, score))
        
        lib.nyx_db_free_search_results(results_array, num_results)
        return results

# Example usage
if __name__ == "__main__":
    db = NyxDB()
    
    # Insert vectors
    db.insert("vec1", [0.1, 0.2, 0.3])
    db.insert("vec2", [0.4, 0.5, 0.6])
    
    # Search
    results = db.search([0.2, 0.3, 0.4], 2)
    for id, score in results:
        print(f"ID: {id}, Score: {score:.4f}")
```

## Examples

### Complete C++ Example

```cpp
// nyx_example.cpp
#include "nyx_core.h"
#include <iostream>
#include <vector>
#include <string>
#include <memory>

class NyxDBWrapper {
private:
    NyxDBHandle* handle;
    
public:
    NyxDBWrapper(const std::string& path, CMetric metric) {
        const char* path_ptr = path.empty() ? nullptr : path.c_str();
        handle = nyx_db_new(path_ptr, 0, metric);
        if (!handle) {
            throw std::runtime_error("Failed to create NyxDB instance");
        }
    }
    
    ~NyxDBWrapper() {
        if (handle) {
            nyx_db_free(handle);
        }
    }
    
    // Disable copy constructor and assignment
    NyxDBWrapper(const NyxDBWrapper&) = delete;
    NyxDBWrapper& operator=(const NyxDBWrapper&) = delete;
    
    bool insert(const std::string& id, const std::vector<float>& vector, 
                const std::string& metadata = "") {
        const char* metadata_ptr = metadata.empty() ? nullptr : metadata.c_str();
        NyxErrorCode result = nyx_db_insert(
            handle, id.c_str(), vector.data(), vector.size(), metadata_ptr
        );
        return result == SUCCESS;
    }
    
    std::vector<std::pair<std::string, float>> search(
        const std::vector<float>& query, int k) {
        
        std::vector<CSearchResult> results(k);
        int num_results = nyx_db_search(
            handle, query.data(), query.size(), k, results.data(), k
        );
        
        if (num_results < 0) {
            throw std::runtime_error("Search failed");
        }
        
        std::vector<std::pair<std::string, float>> cpp_results;
        for (int i = 0; i < num_results; i++) {
            cpp_results.emplace_back(std::string(results[i].id), results[i].score);
        }
        
        nyx_db_free_search_results(results.data(), num_results);
        return cpp_results;
    }
    
    bool remove(const std::string& id) {
        return nyx_db_remove(handle, id.c_str()) == SUCCESS;
    }
    
    bool contains(const std::string& id) {
        int result = nyx_db_contains(handle, id.c_str());
        return result == 1;
    }
    
    int size() {
        return nyx_db_len(handle);
    }
};

int main() {
    try {
        // Create database
        NyxDBWrapper db("", METRIC_COSINE);  // In-memory database
        
        // Insert some vectors
        std::vector<std::vector<float>> vectors = {
            {0.1f, 0.2f, 0.3f, 0.4f},
            {0.5f, 0.6f, 0.7f, 0.8f},
            {0.2f, 0.3f, 0.4f, 0.5f}
        };
        
        for (size_t i = 0; i < vectors.size(); i++) {
            std::string id = "vector_" + std::to_string(i);
            if (!db.insert(id, vectors[i])) {
                std::cerr << "Failed to insert " << id << std::endl;
                return 1;
            }
        }
        
        std::cout << "Inserted " << db.size() << " vectors" << std::endl;
        
        // Search for similar vectors
        std::vector<float> query = {0.15f, 0.25f, 0.35f, 0.45f};
        auto results = db.search(query, 2);
        
        std::cout << "Search results:" << std::endl;
        for (const auto& result : results) {
            std::cout << "  ID: " << result.first 
                      << ", Score: " << result.second << std::endl;
        }
        
        // Test other operations
        if (db.contains("vector_0")) {
            std::cout << "vector_0 exists in database" << std::endl;
        }
        
        if (db.remove("vector_1")) {
            std::cout << "Removed vector_1, new size: " << db.size() << std::endl;
        }
        
    } catch (const std::exception& e) {
        std::cerr << "Error: " << e.what() << std::endl;
        return 1;
    }
    
    return 0;
}
```

Compile with:
```bash
g++ -std=c++11 -o nyx_example nyx_example.cpp -L./target/release -lnyx_core -lpthread -ldl -lm
```

## Best Practices

### 1. Memory Management
- Always pair `nyx_db_new()` with `nyx_db_free()`
- Free search results with `nyx_db_free_search_results()`
- Use RAII in C++ for automatic cleanup
- Check for NULL pointers before use

### 2. Error Handling
- Always check return values
- Use `nyx_get_error_message()` for detailed error information
- Handle errors gracefully and clean up resources

### 3. Thread Safety
- Database handles are thread-safe for concurrent access
- Search results are not thread-safe - don't share between threads
- Consider using thread-local storage for search result buffers

### 4. Performance
- Reuse search result buffers when possible
- Use appropriate vector dimensions (avoid very high dimensions)
- Consider batch operations for multiple inserts

### 5. Platform-Specific Considerations
- Use appropriate library extensions (.so, .dylib, .dll)
- Handle path separators correctly across platforms
- Consider endianness for cross-platform data exchange
- Test thoroughly on target platforms

This FFI documentation provides everything needed to integrate NyxDB with C/C++ applications and other languages. For more information, see the [API Documentation](API.md) and [Build Instructions](BUILD.md).