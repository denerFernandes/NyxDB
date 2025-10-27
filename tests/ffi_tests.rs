//! FFI (Foreign Function Interface) tests for Vectra-Core
//! 
//! These tests verify that the C interface works correctly and can be
//! safely called from C/C++ applications.

use std::ffi::{CString, CStr};
use std::ptr;
use std::os::raw::c_uint;
use nyx_core::ffi::*;

#[test]
fn test_ffi_database_lifecycle() {
    unsafe {
        // Create in-memory database
        let handle = nyx_create_db(ptr::null(), 0, false);
        assert!(!handle.is_null());
        
        // Check initial length
        let initial_len = nyx_db_len(handle);
        assert_eq!(initial_len, 0);
        
        // Insert a vector
        let id = CString::new("test_vector").unwrap();
        let vector = vec![1.0f32, 2.0, 3.0, 4.0];
        let result = nyx_db_insert(
            handle, 
            id.as_ptr(), 
            vector.as_ptr(), 
            vector.len() as c_uint,
            ptr::null() // no metadata
        );
        assert_eq!(result as i32, NyxErrorCode::Success as i32);
        
        // Check length after insert
        let len_after_insert = nyx_db_len(handle);
        assert_eq!(len_after_insert, 1);
        
        // Check if vector exists
        let contains_result = nyx_db_contains(handle, id.as_ptr());
        assert_eq!(contains_result, 1); // True
        
        // Search for similar vectors
        let mut results = vec![CSearchResult {
            id: ptr::null_mut(),
            score: 0.0,
            metadata: ptr::null_mut(),
        }];
        
        let search_result = nyx_db_search(
            handle,
            vector.as_ptr(),
            vector.len() as c_uint,
            1, // limit
            results.as_mut_ptr(),
            1 // results buffer size
        );
        
        assert_eq!(search_result, 1); // Found 1 result
        
        // Verify search result
        let result_id = CStr::from_ptr(results[0].id).to_str().unwrap();
        assert_eq!(result_id, "test_vector");
        assert!(results[0].score > 0.99); // Should be nearly perfect match
        
        // Free search results
        nyx_db_free_search_results(results.as_mut_ptr(), 1);
        
        // Remove vector
        let remove_result = nyx_db_remove(handle, id.as_ptr());
        assert_eq!(remove_result as i32, NyxErrorCode::Success as i32);
        
        // Check length after removal
        let len_after_remove = nyx_db_len(handle);
        assert_eq!(len_after_remove, 0);
        
        // Cleanup
        nyx_db_free(handle);
    }
}

#[test]
fn test_ffi_insert_with_metadata() {
    unsafe {
        let handle = nyx_create_db(ptr::null(), 0, false);
        assert!(!handle.is_null());
        
        let id = CString::new("meta_test").unwrap();
        let vector = vec![1.0f32, 0.0, 0.0];
        let metadata = CString::new(r#"{"title": "Test Document", "category": "test"}"#).unwrap();
        
        let result = nyx_db_insert(
            handle,
            id.as_ptr(),
            vector.as_ptr(),
            vector.len() as c_uint,
            metadata.as_ptr()
        );
        
        assert_eq!(result as i32, NyxErrorCode::Success as i32);
        assert_eq!(nyx_db_len(handle), 1);
        
        nyx_db_free(handle);
    }
}

#[test]
fn test_ffi_multiple_vectors() {
    unsafe {
        let handle = nyx_create_db(ptr::null(), 0, false);
        assert!(!handle.is_null());
        
        // Insert multiple vectors
        for i in 0..5 {
            let id = CString::new(format!("vec_{}", i)).unwrap();
            let vector = vec![i as f32, (i + 1) as f32, (i + 2) as f32];
            
            let result = nyx_db_insert(
                handle,
                id.as_ptr(),
                vector.as_ptr(),
                vector.len() as c_uint,
                ptr::null()
            );
            assert_eq!(result as i32, NyxErrorCode::Success as i32);
        }
        
        // Verify database length
        assert_eq!(nyx_db_len(handle), 5);
        
        // Test search
        let query = vec![2.0f32, 3.0, 4.0];
        let mut results = vec![
            CSearchResult { id: ptr::null_mut(), score: 0.0, metadata: ptr::null_mut() },
            CSearchResult { id: ptr::null_mut(), score: 0.0, metadata: ptr::null_mut() },
            CSearchResult { id: ptr::null_mut(), score: 0.0, metadata: ptr::null_mut() },
        ];
        
        let search_result = nyx_db_search(
            handle,
            query.as_ptr(),
            query.len() as c_uint,
            3, // limit
            results.as_mut_ptr(),
            3 // results buffer size
        );
        
        assert!(search_result > 0); // Should find some results
        
        // Free search results
        nyx_db_free_search_results(results.as_mut_ptr(), search_result as c_uint);
        
        nyx_db_free(handle);
    }
}

#[test]
fn test_ffi_error_handling() {
    unsafe {
        // Test null handle operations
        assert_eq!(nyx_db_len(ptr::null_mut()), -1);
        assert_eq!(nyx_db_contains(ptr::null_mut(), ptr::null()), -1);
        
        // Test operations with invalid parameters
        let handle = nyx_create_db(ptr::null(), 0, false);
        assert!(!handle.is_null());
        
        // Insert with null ID
        let vector = vec![1.0f32, 2.0, 3.0];
        let result = nyx_db_insert(
            handle, 
            ptr::null(), 
            vector.as_ptr(), 
            vector.len() as c_uint,
            ptr::null()
        );
        assert_ne!(result as i32, NyxErrorCode::Success as i32); // Should fail
        
        // Insert with null vector
        let id = CString::new("test").unwrap();
        let result = nyx_db_insert(
            handle, 
            id.as_ptr(), 
            ptr::null(), 
            3,
            ptr::null()
        );
        assert_ne!(result as i32, NyxErrorCode::Success as i32); // Should fail
        
        nyx_db_free(handle);
    }
}

#[test]
fn test_ffi_save_index() {
    unsafe {
        // Create a temporary path for the database
        let temp_dir = std::env::temp_dir();
        let db_path = temp_dir.join("test_ffi_save.db");
        let path_cstring = CString::new(db_path.to_str().unwrap()).unwrap();
        
        let handle = nyx_create_db(path_cstring.as_ptr(), 0, true);
        assert!(!handle.is_null());
        
        // Insert some data
        for i in 0..5 {
            let id = CString::new(format!("vec_{}", i)).unwrap();
            let vector = vec![i as f32, (i + 1) as f32, (i + 2) as f32];
            
            let result = nyx_db_insert(
                handle, 
                id.as_ptr(), 
                vector.as_ptr(), 
                vector.len() as c_uint,
                ptr::null()
            );
            assert_eq!(result as i32, NyxErrorCode::Success as i32);
        }
        
        // Save index
        let save_result = nyx_db_save_index(handle);
        assert_eq!(save_result as i32, NyxErrorCode::Success as i32);
        
        nyx_db_free(handle);
        
        // Clean up the test database file
        let _ = std::fs::remove_file(&db_path);
    }
}

#[test]
fn test_ffi_clear_database() {
    unsafe {
        let handle = nyx_create_db(ptr::null(), 0, false);
        assert!(!handle.is_null());
        
        // Insert some vectors
        for i in 0..3 {
            let id = CString::new(format!("clear_test_{}", i)).unwrap();
            let vector = vec![i as f32, 0.0, 0.0];
            
            let result = nyx_db_insert(
                handle, 
                id.as_ptr(), 
                vector.as_ptr(), 
                vector.len() as c_uint,
                ptr::null()
            );
            assert_eq!(result as i32, NyxErrorCode::Success as i32);
        }
        
        assert_eq!(nyx_db_len(handle), 3);
        
        // Clear database
        let clear_result = nyx_db_clear(handle);
        assert_eq!(clear_result as i32, NyxErrorCode::Success as i32);
        assert_eq!(nyx_db_len(handle), 0);
        
        nyx_db_free(handle);
    }
}

#[test]
fn test_ffi_different_metrics() {
    unsafe {
        // Test Cosine metric
        let cosine_handle = nyx_create_db(ptr::null(), 0, false);
        assert!(!cosine_handle.is_null());
        
        // Test Euclidean metric
        let euclidean_handle = nyx_create_db(ptr::null(), 1, false);
        assert!(!euclidean_handle.is_null());
        
        // Insert same vectors in both databases
        let vector = vec![1.0f32, 2.0, 3.0];
        let id = CString::new("metric_test").unwrap();
        
        for handle in [cosine_handle, euclidean_handle] {
            let result = nyx_db_insert(
                handle, 
                id.as_ptr(), 
                vector.as_ptr(), 
                vector.len() as c_uint,
                ptr::null()
            );
            assert_eq!(result as i32, NyxErrorCode::Success as i32);
            assert_eq!(nyx_db_len(handle), 1);
        }
        
        // Cleanup
        nyx_db_free(cosine_handle);
        nyx_db_free(euclidean_handle);
    }
}

#[test]
fn test_ffi_error_messages() {
    unsafe {
        // Test error message retrieval
        let error_msg = nyx_get_error_message(NyxErrorCode::InvalidInput);
        assert!(!error_msg.is_null());
        
        let msg_str = CStr::from_ptr(error_msg).to_str().unwrap();
        assert!(!msg_str.is_empty());
        
        // Free error message
        nyx_free_error_message(error_msg);
    }
}