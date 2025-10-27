//! Vector indexing and search implementation with optimized linear search

use crate::types::{Metric, SearchResult, VectorRecord, SearchParams, SearchResultWithMetadata, NyxError, Result};
use crate::utils::{dot_product_simd, normalize_vector};
use crate::traits::VectorIndexTrait;
use rayon::prelude::*;
use std::collections::HashMap;
use std::sync::Arc;

/// In-memory vector index for fast similarity search
pub struct VectorIndex {
    /// Stored vectors with their IDs
    vectors: HashMap<String, Arc<Vec<f32>>>,
    /// Distance metric to use
    metric: Metric,
    /// Vector dimension (all vectors must have same dimension)
    dimension: Option<usize>,
    /// Optional metadata for each vector
    metadata: HashMap<String, HashMap<String, String>>,
}

impl VectorIndex {
    /// Create a new empty vector index
    pub fn new(metric: Metric) -> Self {
        Self {
            vectors: HashMap::new(),
            metric,
            dimension: None,
            metadata: HashMap::new(),
        }
    }

    /// Insert a vector into the index
    pub fn insert(&mut self, id: String, vector: Vec<f32>) -> Result<()> {
        self.insert_with_metadata(id, vector, None)
    }

    /// Insert a vector with metadata into the index
    pub fn insert_with_metadata(
        &mut self, 
        id: String, 
        vector: Vec<f32>, 
        metadata: Option<HashMap<String, String>>
    ) -> Result<()> {
        if vector.is_empty() {
            return Err(NyxError::EmptyVector);
        }

        // Validate dimension consistency
        if let Some(expected_dim) = self.dimension {
            if vector.len() != expected_dim {
                return Err(NyxError::InvalidDimension {
                    expected: expected_dim,
                    actual: vector.len(),
                });
            }
        } else {
            self.dimension = Some(vector.len());
        }

        // Normalize vector for cosine similarity
        let processed_vector = match self.metric {
            Metric::Cosine => normalize_vector(&vector)?,
            Metric::Euclidean => vector,
        };

        self.vectors.insert(id.clone(), Arc::new(processed_vector));
        
        if let Some(meta) = metadata {
            self.metadata.insert(id, meta);
        }

        Ok(())
    }

    /// Remove a vector from the index
    pub fn remove(&mut self, id: &str) -> bool {
        let removed = self.vectors.remove(id).is_some();
        self.metadata.remove(id);
        removed
    }

    /// Check if a vector exists in the index
    pub fn contains(&self, id: &str) -> bool {
        self.vectors.contains_key(id)
    }

    /// Get the number of vectors in the index
    pub fn len(&self) -> usize {
        self.vectors.len()
    }

    /// Check if the index is empty
    pub fn is_empty(&self) -> bool {
        self.vectors.is_empty()
    }

    /// Get the dimension of vectors in this index
    pub fn dimension(&self) -> Option<usize> {
        self.dimension
    }

    /// Clear all vectors from the index
    pub fn clear(&mut self) {
        self.vectors.clear();
        self.metadata.clear();
        self.dimension = None;
    }

    /// Search for similar vectors using basic parameters
    pub fn search(&self, query: &[f32], top_k: usize) -> Result<Vec<SearchResult>> {
        let params = SearchParams::new(top_k);
        let results = self.search_with_params(query, &params)?;
        Ok(results.into_iter().map(|r| r.result).collect())
    }

    /// Search for similar vectors with advanced parameters
    pub fn search_with_params(
        &self, 
        query: &[f32], 
        params: &SearchParams
    ) -> Result<Vec<SearchResultWithMetadata>> {
        if query.is_empty() {
            return Err(NyxError::EmptyVector);
        }

        if self.vectors.is_empty() {
            return Ok(Vec::new());
        }

        // Validate query dimension
        if let Some(expected_dim) = self.dimension {
            if query.len() != expected_dim {
                return Err(NyxError::InvalidDimension {
                    expected: expected_dim,
                    actual: query.len(),
                });
            }
        }

        // Normalize query for cosine similarity
        let processed_query = match self.metric {
            Metric::Cosine => normalize_vector(query)?,
            Metric::Euclidean => query.to_vec(),
        };

        // For small result sets, use early termination optimization
        let _threshold = params.threshold.unwrap_or(f32::NEG_INFINITY);

        // Parallel search using rayon for larger result sets
        let mut results: Vec<_> = self.vectors
            .par_iter()
            .filter_map(|(id, vector)| {
                let score = self.calculate_score(&processed_query, vector);
                
                // Apply threshold filter early
                if let Some(threshold) = params.threshold {
                    if match self.metric {
                        Metric::Cosine => score < threshold,
                        Metric::Euclidean => score < threshold,
                    } {
                        return None;
                    }
                }
                
                Some((id.clone(), score))
            })
            .collect();

        // Sort by score (descending for cosine, ascending for euclidean when converted to similarity)
        results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

        // Take top_k results
        results.truncate(params.top_k);

        // Convert to SearchResultWithMetadata
        let final_results: Vec<_> = results
            .into_iter()
            .map(|(id, score)| {
                let result = SearchResult::new(id.clone(), score);
                let metadata = if params.include_metadata {
                    self.metadata.get(&id).cloned()
                } else {
                    None
                };
                SearchResultWithMetadata::new(result, metadata)
            })
            .collect();

        Ok(final_results)
    }

    /// Calculate similarity score between query and vector
    fn calculate_score(&self, query: &[f32], vector: &[f32]) -> f32 {
        match self.metric {
            Metric::Cosine => {
                // Use SIMD-optimized dot product for cosine similarity
                dot_product_simd(query, vector)
            }
            Metric::Euclidean => {
                // Convert euclidean distance to similarity score
                let distance = euclidean_distance_simd(query, vector);
                if distance == 0.0 {
                    1.0
                } else {
                    1.0 / (1.0 + distance)
                }
            }
        }
    }

    /// Get all vector IDs
    pub fn get_all_ids(&self) -> Vec<String> {
        self.vectors.keys().cloned().collect()
    }

    /// Get a vector by ID
    pub fn get_vector(&self, id: &str) -> Option<&[f32]> {
        self.vectors.get(id).map(|v| v.as_slice())
    }

    /// Get metadata for a vector
    pub fn get_metadata(&self, id: &str) -> Option<&HashMap<String, String>> {
        self.metadata.get(id)
    }

    /// Update metadata for a vector
    pub fn update_metadata(&mut self, id: &str, metadata: HashMap<String, String>) -> bool {
        if self.vectors.contains_key(id) {
            self.metadata.insert(id.to_string(), metadata);
            true
        } else {
            false
        }
    }

    /// Batch insert multiple vectors efficiently
    pub fn batch_insert(&mut self, records: Vec<VectorRecord>) -> Result<usize> {
        if records.is_empty() {
            return Ok(0);
        }

        // Pre-allocate capacity for better performance
        let initial_capacity = self.vectors.len() + records.len();
        if self.vectors.capacity() < initial_capacity {
            self.vectors.reserve(records.len());
            self.metadata.reserve(records.len());
        }

        let mut inserted = 0;
        let mut errors = Vec::new();
        
        // Validate all vectors first to fail fast
        for (idx, record) in records.iter().enumerate() {
            if record.vector.is_empty() {
                errors.push((idx, NyxError::EmptyVector));
                continue;
            }
            
            // Check dimension consistency
            if let Some(expected_dim) = self.dimension {
                if record.vector.len() != expected_dim {
                    errors.push((idx, NyxError::InvalidDimension {
                        expected: expected_dim,
                        actual: record.vector.len(),
                    }));
                    continue;
                }
            } else {
                // Set dimension from first valid vector
                self.dimension = Some(record.vector.len());
            }
        }

        // If we have too many errors, return early
        if errors.len() > records.len() / 2 {
            return Err(errors.into_iter().next().unwrap().1);
        }

        // Process valid records
        for (idx, record) in records.into_iter().enumerate() {
            // Skip records that failed validation
            if errors.iter().any(|(error_idx, _)| *error_idx == idx) {
                continue;
            }

            // Normalize vector based on metric
            let normalized_vector = match self.metric {
                Metric::Cosine => normalize_vector(&record.vector)?,
                Metric::Euclidean => record.vector,
            };

            // Insert the vector
            self.vectors.insert(record.id.clone(), Arc::new(normalized_vector));
            
            // Insert metadata if provided
            if let Some(metadata) = record.metadata {
                self.metadata.insert(record.id, metadata);
            }
            
            inserted += 1;
        }
        
        Ok(inserted)
    }

    /// Get memory usage statistics
    pub fn memory_usage(&self) -> usize {
        let vectors_size: usize = self.vectors
            .values()
            .map(|v| v.len() * std::mem::size_of::<f32>())
            .sum();
        
        let metadata_size: usize = self.metadata
            .iter()
            .map(|(k, v)| {
                k.len() + v.iter().map(|(mk, mv)| mk.len() + mv.len()).sum::<usize>()
            })
            .sum();
        
        vectors_size + metadata_size
    }

    /// Find vectors within a certain distance/similarity threshold
    pub fn find_within_threshold(&self, query: &[f32], threshold: f32) -> Result<Vec<SearchResult>> {
        let params = SearchParams::new(usize::MAX).with_threshold(threshold);
        let results = self.search_with_params(query, &params)?;
        Ok(results.into_iter().map(|r| r.result).collect())
    }

    /// Get k-nearest neighbors with distances
    pub fn knn_with_distances(&self, query: &[f32], k: usize) -> Result<Vec<(String, f32, f32)>> {
        if query.is_empty() {
            return Err(NyxError::EmptyVector);
        }

        let processed_query = match self.metric {
            Metric::Cosine => normalize_vector(query)?,
            Metric::Euclidean => query.to_vec(),
        };

        let mut results: Vec<_> = self.vectors
            .par_iter()
            .map(|(id, vector)| {
                let similarity = self.calculate_score(&processed_query, vector);
                let distance = match self.metric {
                    Metric::Cosine => 1.0 - similarity, // Convert similarity to distance
                    Metric::Euclidean => euclidean_distance_simd(&processed_query, vector),
                };
                (id.clone(), similarity, distance)
            })
            .collect();

        // Sort by similarity (descending)
        results.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        results.truncate(k);

        Ok(results)
    }
}

impl VectorIndexTrait for VectorIndex {
    fn insert(&mut self, id: String, vector: Vec<f32>) -> Result<()> {
        self.insert(id, vector)
    }

    fn insert_with_metadata(
        &mut self, 
        id: String, 
        vector: Vec<f32>, 
        metadata: Option<HashMap<String, String>>
    ) -> Result<()> {
        self.insert_with_metadata(id, vector, metadata)
    }

    fn remove(&mut self, id: &str) -> bool {
        self.remove(id)
    }

    fn contains(&self, id: &str) -> bool {
        self.contains(id)
    }

    fn len(&self) -> usize {
        self.len()
    }

    fn is_empty(&self) -> bool {
        self.is_empty()
    }

    fn dimension(&self) -> Option<usize> {
        self.dimension()
    }

    fn clear(&mut self) {
        self.clear()
    }

    fn search(&self, query: &[f32], top_k: usize) -> Result<Vec<SearchResult>> {
        self.search(query, top_k)
    }

    fn search_with_params(
        &self, 
        query: &[f32], 
        params: &SearchParams
    ) -> Result<Vec<SearchResultWithMetadata>> {
        self.search_with_params(query, params)
    }

    fn get_vector(&self, id: &str) -> Option<&[f32]> {
        self.get_vector(id)
    }

    fn get_metadata(&self, id: &str) -> Option<&HashMap<String, String>> {
        self.get_metadata(id)
    }

    fn update_metadata(&mut self, id: &str, metadata: HashMap<String, String>) -> bool {
        self.update_metadata(id, metadata)
    }

    fn batch_insert(&mut self, records: Vec<VectorRecord>) -> Result<usize> {
        self.batch_insert(records)
    }

    fn memory_usage(&self) -> usize {
        self.memory_usage()
    }

    fn find_within_threshold(&self, query: &[f32], threshold: f32) -> Result<Vec<SearchResult>> {
        self.find_within_threshold(query, threshold)
    }

    fn knn_with_distances(&self, query: &[f32], k: usize) -> Result<Vec<(String, f32, f32)>> {
        self.knn_with_distances(query, k)
    }
}

/// SIMD-optimized euclidean distance calculation
#[cfg(target_arch = "x86_64")]
fn euclidean_distance_simd(a: &[f32], b: &[f32]) -> f32 {
    use wide::f32x8;
    
    if a.len() != b.len() || a.len() < 8 {
        return euclidean_distance_fallback(a, b);
    }

    let mut sum = f32x8::ZERO;
    let chunks = a.len() / 8;
    
    // Process 8 elements at a time
    for i in 0..chunks {
        let start = i * 8;
        let a_chunk = f32x8::from(&a[start..start + 8]);
        let b_chunk = f32x8::from(&b[start..start + 8]);
        let diff = a_chunk - b_chunk;
        sum += diff * diff;
    }
    
    let mut result = sum.to_array().iter().sum::<f32>();
    
    // Handle remaining elements
    let remainder_start = chunks * 8;
    for i in remainder_start..a.len() {
        let diff = a[i] - b[i];
        result += diff * diff;
    }
    
    result.sqrt()
}

/// Fallback euclidean distance for non-x86_64 architectures
#[cfg(not(target_arch = "x86_64"))]
fn euclidean_distance_simd(a: &[f32], b: &[f32]) -> f32 {
    euclidean_distance_fallback(a, b)
}

/// Standard euclidean distance calculation
fn euclidean_distance_fallback(a: &[f32], b: &[f32]) -> f32 {
    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| {
            let diff = x - y;
            diff * diff
        })
        .sum::<f32>()
        .sqrt()
}

/// Thread-safe wrapper around VectorIndex
#[derive(Clone)]
pub struct SharedIndex {
    index: Arc<std::sync::RwLock<VectorIndex>>,
}

impl SharedIndex {
    pub fn new(metric: Metric) -> Self {
        Self {
            index: Arc::new(std::sync::RwLock::new(VectorIndex::new(metric))),
        }
    }

    pub fn insert(&self, id: String, vector: Vec<f32>) -> Result<()> {
        let mut index = self.index.write().unwrap();
        index.insert(id, vector)
    }

    pub fn search(&self, query: &[f32], top_k: usize) -> Result<Vec<SearchResult>> {
        let index = self.index.read().unwrap();
        index.search(query, top_k)
    }

    pub fn len(&self) -> usize {
        let index = self.index.read().unwrap();
        index.len()
    }

    pub fn is_empty(&self) -> bool {
        let index = self.index.read().unwrap();
        index.is_empty()
    }

    pub fn remove(&self, id: &str) -> bool {
        let mut index = self.index.write().unwrap();
        index.remove(id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_vector_index_basic_operations() {
        let mut index = VectorIndex::new(Metric::Cosine);
        
        // Test insertion
        index.insert("vec1".to_string(), vec![1.0, 0.0, 0.0]).unwrap();
        index.insert("vec2".to_string(), vec![0.0, 1.0, 0.0]).unwrap();
        index.insert("vec3".to_string(), vec![0.0, 0.0, 1.0]).unwrap();
        
        assert_eq!(index.len(), 3);
        assert_eq!(index.dimension(), Some(3));
        
        // Test search
        let results = index.search(&[1.0, 0.1, 0.0], 2).unwrap();
        assert_eq!(results.len(), 2);
        assert_eq!(results[0].id, "vec1");
        
        // Test removal
        assert!(index.remove("vec2"));
        assert_eq!(index.len(), 2);
        assert!(!index.contains("vec2"));
    }

    #[test]
    fn test_euclidean_distance() {
        let mut index = VectorIndex::new(Metric::Euclidean);
        
        index.insert("origin".to_string(), vec![0.0, 0.0]).unwrap();
        index.insert("point1".to_string(), vec![3.0, 4.0]).unwrap();
        index.insert("point2".to_string(), vec![1.0, 1.0]).unwrap();
        
        let results = index.search(&[0.0, 0.0], 3).unwrap();
        
        // Closest should be origin (distance 0)
        assert_eq!(results[0].id, "origin");
        // Then point2 (distance ~1.41)
        assert_eq!(results[1].id, "point2");
        // Then point1 (distance 5)
        assert_eq!(results[2].id, "point1");
    }

    #[test]
    fn test_search_with_metadata() {
        let mut index = VectorIndex::new(Metric::Cosine);
        
        let mut metadata = HashMap::new();
        metadata.insert("category".to_string(), "test".to_string());
        
        index.insert_with_metadata(
            "vec1".to_string(), 
            vec![1.0, 0.0], 
            Some(metadata)
        ).unwrap();
        
        let params = SearchParams::new(1).with_metadata();
        let results = index.search_with_params(&[1.0, 0.0], &params).unwrap();
        
        assert_eq!(results.len(), 1);
        assert!(results[0].metadata.is_some());
        assert_eq!(
            results[0].metadata.as_ref().unwrap().get("category").unwrap(),
            "test"
        );
    }

    #[test]
    fn test_batch_insert() {
        let mut index = VectorIndex::new(Metric::Cosine);
        
        let records = vec![
            VectorRecord::new("batch1".to_string(), vec![1.0, 0.0]),
            VectorRecord::new("batch2".to_string(), vec![0.0, 1.0]),
        ];
        
        let inserted = index.batch_insert(records).unwrap();
        assert_eq!(inserted, 2);
        assert_eq!(index.len(), 2);
    }

    #[test]
    fn test_threshold_search() {
        let mut index = VectorIndex::new(Metric::Cosine);
        
        index.insert("similar".to_string(), vec![1.0, 0.1]).unwrap();
        index.insert("different".to_string(), vec![0.0, 1.0]).unwrap();
        
        let results = index.find_within_threshold(&[1.0, 0.0], 0.8).unwrap();
        
        // Only the similar vector should be returned
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].id, "similar");
    }
}