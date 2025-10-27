use crate::types::{Result, SearchResult, SearchParams, SearchResultWithMetadata};
use std::collections::HashMap;

/// Trait for vector indexing implementations
pub trait VectorIndexTrait {
    /// Insert a vector into the index
    fn insert(&mut self, id: String, vector: Vec<f32>) -> Result<()>;

    /// Insert a vector with metadata into the index
    fn insert_with_metadata(
        &mut self, 
        id: String, 
        vector: Vec<f32>, 
        metadata: Option<HashMap<String, String>>
    ) -> Result<()>;

    /// Remove a vector from the index
    fn remove(&mut self, id: &str) -> bool;

    /// Check if a vector exists in the index
    fn contains(&self, id: &str) -> bool;

    /// Get the number of vectors in the index
    fn len(&self) -> usize;

    /// Check if the index is empty
    fn is_empty(&self) -> bool;

    /// Get the dimension of vectors in the index
    fn dimension(&self) -> Option<usize>;

    /// Clear all vectors from the index
    fn clear(&mut self);

    /// Search for similar vectors
    fn search(&self, query: &[f32], top_k: usize) -> Result<Vec<SearchResult>>;

    /// Search with parameters
    fn search_with_params(
        &self, 
        query: &[f32], 
        params: &SearchParams
    ) -> Result<Vec<SearchResultWithMetadata>>;

    /// Get a vector by ID
    fn get_vector(&self, id: &str) -> Option<&[f32]>;

    /// Get metadata for a vector
    fn get_metadata(&self, id: &str) -> Option<&HashMap<String, String>>;

    /// Update metadata for a vector
    fn update_metadata(&mut self, id: &str, metadata: HashMap<String, String>) -> bool;

    /// Batch insert multiple vectors
    fn batch_insert(&mut self, records: Vec<crate::types::VectorRecord>) -> Result<usize>;

    /// Get memory usage in bytes
    fn memory_usage(&self) -> usize;

    /// Find vectors within a similarity threshold
    fn find_within_threshold(&self, query: &[f32], threshold: f32) -> Result<Vec<SearchResult>>;

    /// Get k-nearest neighbors with distances
    fn knn_with_distances(&self, query: &[f32], k: usize) -> Result<Vec<(String, f32, f32)>>;
}