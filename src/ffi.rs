//! FFI (Foreign Function Interface) module for mobile platform integration.
//! 
//! This module provides C-compatible functions that can be called from:
//! - Android (via JNI)
//! - iOS (via Swift/Objective-C)
//! - React Native (via native modules)
//! - Flutter (via platform channels)
//!
//! All functions use `#[no_mangle]` and `extern "C"` for C compatibility.
//! Memory management is handled carefully to prevent leaks across FFI boundaries.

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_float, c_int, c_uint};
use std::ptr;
use std::slice;
use std::collections::HashMap;

use crate::db::{NyxDB, SharedNyxDB};
use crate::types::{Metric, NyxConfig};

/// Opaque handle to a NyxDB instance for FFI#[repr(C)]
pub struct NyxDBHandle {
    db: SharedNyxDB,
}

/// C-compatible search result structure
#[repr(C)]
#[derive(Clone)]
pub struct CSearchResult {
    pub id: *mut c_char,
    pub score: c_float,
    pub metadata: *mut c_char,
}

/// C-compatible error codes
#[repr(C)]
pub enum NyxErrorCode {
    Success = 0,
    InvalidInput = 1,
    DatabaseError = 2,
    NotFound = 3,
    SerializationError = 4,
    MemoryError = 5,
    UnknownError = 99,
}

/// C-compatible metric enum
#[repr(C)]
pub enum CMetric {
    Cosine = 0,
    Euclidean = 1,
}

impl From<CMetric> for Metric {
    fn from(metric: CMetric) -> Self {
        match metric {
            CMetric::Cosine => Metric::Cosine,
            CMetric::Euclidean => Metric::Euclidean,
        }
    }
}

/// Create a new NyxDB instance
/// 
/// # Arguments
/// * `path` - Database path (null for in-memory)
/// * `metric` - Distance metric to use
/// * `persistent` - Whether to persist data
/// 
/// # Returns
/// * Opaque handle to NyxDB instance or null on error
/// 
/// # Safety
/// The caller must ensure that:
/// - If `path` is not null, it points to a valid null-terminated C string
/// - The returned handle must be freed with `nyx_db_free`
#[no_mangle]
pub unsafe extern "C" fn nyx_create_db(
    path: *const c_char,
    metric: u32,
    _persistent: bool,
) -> *mut NyxDBHandle {
    let c_metric = match metric {
        0 => CMetric::Cosine,
        1 => CMetric::Euclidean,
        _ => CMetric::Cosine, // Default to cosine for invalid values
    };
    
    let config = NyxConfig {
        metric: c_metric.into(),
        persistent: !path.is_null(),
        cache_size: None,
        num_threads: None,
        hnsw: None, // Use flat index by default in FFI
    };

    let db_result = if path.is_null() {
        Ok(NyxDB::new_temp(config.metric))
    } else {
        let path_str = match CStr::from_ptr(path).to_str() {
            Ok(s) => s,
            Err(_) => return ptr::null_mut(),
        };
        NyxDB::with_config(path_str, config)
    };

    match db_result {
        Ok(db) => {
            let handle = NyxDBHandle {
                db: SharedNyxDB::new(db),
            };
            Box::into_raw(Box::new(handle))
        }
        Err(_) => ptr::null_mut(),
    }
}

/// Free a NyxDB instance
/// 
/// # Arguments
/// * `handle` - NyxDB handle to free
/// 
/// # Safety
/// The caller must ensure that:
/// - `handle` was allocated by `nyx_create_db`
/// - `handle` has not been freed before
/// - `handle` will not be used after this call
#[no_mangle]
pub unsafe extern "C" fn nyx_db_free(handle: *mut NyxDBHandle) {
    if !handle.is_null() {
        let _ = Box::from_raw(handle);
    }
}

/// Insert a vector into the database
/// 
/// # Arguments
/// * `handle` - NyxDB handle
/// * `id` - Vector ID (null-terminated string)
/// * `vector` - Vector data
/// * `vector_len` - Vector length
/// * `metadata` - Optional metadata (null-terminated string, can be null)
/// 
/// # Returns
/// * Error code
/// 
/// # Safety
/// The caller must ensure that:
/// - `handle` is a valid pointer to a NyxDBHandle
/// - `id` is a valid null-terminated C string
/// - `vector` points to a valid array of `vector_len` f32 values
/// - `metadata` is either null or a valid null-terminated C string
#[no_mangle]
pub unsafe extern "C" fn nyx_db_insert(
    handle: *mut NyxDBHandle,
    id: *const c_char,
    vector: *const c_float,
    vector_len: c_uint,
    metadata: *const c_char,
) -> NyxErrorCode {
    if handle.is_null() || id.is_null() || vector.is_null() {
        return NyxErrorCode::InvalidInput;
    }

    let handle = &*handle;
    
    let id_str = match CStr::from_ptr(id).to_str() {
        Ok(s) => s.to_string(),
        Err(_) => return NyxErrorCode::InvalidInput,
    };

    let vector_slice = slice::from_raw_parts(vector, vector_len as usize);
    let vector_data: Vec<f32> = vector_slice.to_vec();

    let metadata_opt = if metadata.is_null() {
        None
    } else {
        match CStr::from_ptr(metadata).to_str() {
            Ok(s) => Some(s.to_string()),
            Err(_) => return NyxErrorCode::InvalidInput,
        }
    };

    let metadata_map = if let Some(metadata_str) = metadata_opt {
        let mut map = HashMap::new();
        map.insert("data".to_string(), metadata_str);
        Some(map)
    } else {
        None
    };

    match handle.db.insert_with_metadata(&id_str, &vector_data, metadata_map.unwrap_or_default()) {
        Ok(_) => NyxErrorCode::Success,
        Err(_) => NyxErrorCode::DatabaseError,
    }
}

/// Search for similar vectors
/// 
/// # Arguments
/// * `handle` - NyxDB handle
/// * `query_vector` - Query vector data
/// * `vector_len` - Query vector length
/// * `k` - Number of results to return
/// * `results` - Output array for results (must be pre-allocated)
/// * `results_len` - Length of results array
/// 
/// # Returns
/// * Number of results found, or negative error code
/// 
/// # Safety
/// The caller must ensure that:
/// - `handle` is a valid pointer to a NyxDBHandle
/// - `query_vector` points to a valid array of `vector_len` f32 values
/// - `results` points to a valid array of `results_len` CSearchResult structs
#[no_mangle]
pub unsafe extern "C" fn nyx_db_search(
    handle: *mut NyxDBHandle,
    query_vector: *const c_float,
    vector_len: c_uint,
    k: c_uint,
    results: *mut CSearchResult,
    results_len: c_uint,
) -> c_int {
    if handle.is_null() || query_vector.is_null() || results.is_null() {
        return -(NyxErrorCode::InvalidInput as c_int);
    }

    let handle = &*handle;
    
    let query_slice = slice::from_raw_parts(query_vector, vector_len as usize);
    let query_data: Vec<f32> = query_slice.to_vec();

    match handle.db.search(&query_data, k as usize) {
        Ok(search_results) => {
            let num_results = search_results.len().min(results_len as usize);
            let results_slice = slice::from_raw_parts_mut(results, num_results);

            for (i, result) in search_results.iter().take(num_results).enumerate() {
                // Allocate C strings for ID and metadata
                let id_cstring = match CString::new(result.id.clone()) {
                    Ok(s) => s,
                    Err(_) => continue,
                };
                
                let metadata_cstring = CString::new("{}").unwrap(); // Empty JSON for now

                results_slice[i] = CSearchResult {
                    id: id_cstring.into_raw(),
                    score: result.score,
                    metadata: metadata_cstring.into_raw(),
                };
            }

            num_results as c_int
        }
        Err(_) => -(NyxErrorCode::DatabaseError as c_int),
    }
}

/// Free search results memory
/// 
/// # Arguments
/// * `results` - Results array to free
/// * `results_len` - Number of results
/// 
/// # Safety
/// The caller must ensure that:
/// - `results` points to a valid array of `results_len` CSearchResult structs
/// - Each CSearchResult was allocated by nyx_db_search
/// - This function is called exactly once for each results array
#[no_mangle]
pub unsafe extern "C" fn nyx_db_free_search_results(
    results: *mut CSearchResult,
    results_len: c_uint,
) {
    if results.is_null() {
        return;
    }

    let results_slice = slice::from_raw_parts_mut(results, results_len as usize);
    
    for result in results_slice.iter_mut() {
        if !result.id.is_null() {
            let _ = CString::from_raw(result.id);
            result.id = ptr::null_mut();
        }
        
        if !result.metadata.is_null() {
            let _ = CString::from_raw(result.metadata);
            result.metadata = ptr::null_mut();
        }
    }
}

/// Remove a vector from the database
/// 
/// # Arguments
/// * `handle` - NyxDB handle
/// * `id` - Vector ID to remove
/// 
/// # Returns
/// Remove a vector from the database
/// 
/// # Arguments
/// * `handle` - NyxDB handle
/// * `id` - Vector ID to remove
/// 
/// # Returns
/// * Error code
/// 
/// # Safety
/// The caller must ensure that `handle` is a valid pointer to a NyxDBHandle
/// and `id` is a valid null-terminated C string
#[no_mangle]
pub unsafe extern "C" fn nyx_db_remove(
    handle: *mut NyxDBHandle,
    id: *const c_char,
) -> NyxErrorCode {
    if handle.is_null() || id.is_null() {
        return NyxErrorCode::InvalidInput;
    }

    let handle = &*handle;
    
    let id_str = match CStr::from_ptr(id).to_str() {
        Ok(s) => s,
        Err(_) => return NyxErrorCode::InvalidInput,
    };

    match handle.db.remove(id_str) {
        Ok(true) => NyxErrorCode::Success,
        Ok(false) => NyxErrorCode::NotFound,
        Err(_) => NyxErrorCode::DatabaseError,
    }
}

/// Check if a vector exists in the database
/// 
/// # Arguments
/// * `handle` - NyxDB handle
/// * `id` - Vector ID to check
/// 
/// # Returns
/// * 1 if exists, 0 if not exists, negative error code on error
/// 
/// # Safety
/// The caller must ensure that `handle` is a valid pointer to a NyxDBHandle
/// and `id` is a valid null-terminated C string
#[no_mangle]
pub unsafe extern "C" fn nyx_db_contains(
    handle: *mut NyxDBHandle,
    id: *const c_char,
) -> c_int {
    if handle.is_null() || id.is_null() {
        return -1;
    }

    let handle = &*handle;
    
    let id_str = match CStr::from_ptr(id).to_str() {
        Ok(s) => s,
        Err(_) => return -1,
    };

    if handle.db.contains(id_str) { 1 } else { 0 }
}

/// Get the number of vectors in the database
/// 
/// # Arguments
/// * `handle` - NyxDB handle
/// 
/// # Returns
/// * Number of vectors, or negative error code on error
/// 
/// # Safety
/// The caller must ensure that `handle` is a valid pointer to a NyxDBHandle
#[no_mangle]
pub unsafe extern "C" fn nyx_db_len(handle: *mut NyxDBHandle) -> c_int {
    if handle.is_null() {
        return -1;
    }

    let handle = &*handle;
    handle.db.len() as c_int
}

/// Save the index to disk
/// 
/// # Arguments
/// * `handle` - NyxDB handle
/// 
/// # Returns
/// * Error code
/// 
/// # Safety
/// The caller must ensure that `handle` is a valid pointer to a NyxDBHandle
#[no_mangle]
pub unsafe extern "C" fn nyx_db_save_index(handle: *mut NyxDBHandle) -> NyxErrorCode {
    if handle.is_null() {
        return NyxErrorCode::InvalidInput;
    }

    let handle = &*handle;
    
    match handle.db.save_index("/tmp/nyx_index") {
        Ok(_) => NyxErrorCode::Success,
        Err(_) => NyxErrorCode::DatabaseError,
    }
}

/// Clear all vectors from the database
/// 
/// # Arguments
/// * `handle` - NyxDB handle
/// 
/// # Returns
/// * Error code
/// 
/// # Safety
/// The caller must ensure that `handle` is a valid pointer to a NyxDBHandle
#[no_mangle]
pub unsafe extern "C" fn nyx_db_clear(handle: *mut NyxDBHandle) -> NyxErrorCode {
    if handle.is_null() {
        return NyxErrorCode::InvalidInput;
    }

    let handle = &*handle;
    
    match handle.db.clear() {
        Ok(_) => NyxErrorCode::Success,
        Err(_) => NyxErrorCode::DatabaseError,
    }
}

/// Get error message for error code
/// 
/// # Arguments
/// * `error_code` - Error code
/// 
/// # Returns
/// * Error message string (caller must free)
#[no_mangle]
pub extern "C" fn nyx_get_error_message(error_code: NyxErrorCode) -> *mut c_char {
    let message = match error_code {
        NyxErrorCode::Success => "Success",
        NyxErrorCode::InvalidInput => "Invalid input parameters",
        NyxErrorCode::DatabaseError => "Database operation failed",
        NyxErrorCode::NotFound => "Vector not found",
        NyxErrorCode::SerializationError => "Serialization/deserialization error",
        NyxErrorCode::MemoryError => "Memory allocation error",
        NyxErrorCode::UnknownError => "Unknown error",
    };

    match CString::new(message) {
        Ok(cstring) => cstring.into_raw(),
        Err(_) => ptr::null_mut(),
    }
}

/// Free error message string
/// 
/// # Arguments
/// * `message` - Message string to free
/// 
/// # Safety
/// The caller must ensure that `message` was allocated by nyx_get_error_message
/// and has not been freed before
#[no_mangle]
pub unsafe extern "C" fn nyx_free_error_message(message: *mut c_char) {
    if !message.is_null() {
        let _ = CString::from_raw(message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::ptr;

    #[test]
    fn test_ffi_create_and_free() {
        let path = CString::new("").unwrap();
        let handle = unsafe { nyx_create_db(path.as_ptr(), 0, true) };
        assert!(!handle.is_null());
        
        unsafe { nyx_db_free(handle) };
    }

    #[test]
    fn test_ffi_insert_and_search() {
        let handle = unsafe { nyx_create_db(ptr::null(), 0, false) };
        assert!(!handle.is_null());

        // Insert a vector
        let id = CString::new("test1").unwrap();
        let vector = [1.0f32, 2.0, 3.0];
        let metadata = CString::new("test metadata").unwrap();
        
        let result = unsafe {
            nyx_db_insert(
                handle,
                id.as_ptr(),
                vector.as_ptr(),
                vector.len() as c_uint,
                metadata.as_ptr(),
            )
        };
        assert_eq!(result as i32, NyxErrorCode::Success as i32);

        // Search for similar vectors
        let query = [1.1f32, 2.1, 3.1];
        let mut results = vec![CSearchResult {
            id: ptr::null_mut(),
            score: 0.0,
            metadata: ptr::null_mut(),
        }; 1];

        let num_results = unsafe {
            nyx_db_search(
                handle,
                query.as_ptr(),
                query.len() as c_uint,
                1,
                results.as_mut_ptr(),
                1,
            )
        };
        
        assert_eq!(num_results, 1);
        assert!(!results[0].id.is_null());

        // Free search results
        unsafe { nyx_db_free_search_results(results.as_mut_ptr(), 1) };
        
        unsafe { nyx_db_free(handle) };
    }

    #[test]
    fn test_ffi_contains_and_remove() {
        let handle = unsafe { nyx_create_db(ptr::null(), 0, false) };
        assert!(!handle.is_null());

        let id = CString::new("test1").unwrap();
        let vector = [1.0f32, 2.0, 3.0];
        
        // Insert vector
        let result = unsafe {
            nyx_db_insert(
                handle,
                id.as_ptr(),
                vector.as_ptr(),
                vector.len() as c_uint,
                ptr::null(),
            )
        };
        assert_eq!(result as i32, NyxErrorCode::Success as i32);

        // Check if exists
        let exists = unsafe { nyx_db_contains(handle, id.as_ptr()) };
        assert_eq!(exists, 1);

        // Remove vector
        let result = unsafe { nyx_db_remove(handle, id.as_ptr()) };
        assert_eq!(result as i32, NyxErrorCode::Success as i32);

        // Check if still exists
        let exists = unsafe { nyx_db_contains(handle, id.as_ptr()) };
        assert_eq!(exists, 0);

        unsafe { nyx_db_free(handle) };
    }

    #[test]
    fn test_ffi_error_handling() {
        // Test null handle
        let result = unsafe {
            nyx_db_insert(
                ptr::null_mut(),
                ptr::null(),
                ptr::null(),
                0,
                ptr::null(),
            )
        };
        assert_eq!(result as i32, NyxErrorCode::InvalidInput as i32);

        // Test error message
        let message = nyx_get_error_message(NyxErrorCode::InvalidInput);
        assert!(!message.is_null());
        
        unsafe { nyx_free_error_message(message) };
    }
}