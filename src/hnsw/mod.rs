//! HNSW (Hierarchical Navigable Small World) Index Implementation
//! 
//! This module provides a fast approximate nearest neighbor search using
//! the HNSW algorithm, which creates a multi-layer graph structure for
//! efficient vector similarity search.

use crate::types::{SearchResult, Result, HnswConfig, SearchParams, SearchResultWithMetadata, VectorRecord};
use crate::traits::VectorIndexTrait;
use std::collections::HashMap;
use std::cmp::Ordering;

pub mod node;
pub mod layer;
pub mod search;
pub mod insertion;
pub mod storage;

pub use node::*;
pub use layer::*;

/// Type alias for node identifiers
pub type NodeId = u64;

/// Main HNSW index structure
#[derive(Debug)]
pub struct HnswIndex {
    /// Configuration parameters
    config: HnswConfig,
    /// All layers in the index (layer 0 is the bottom layer)
    layers: Vec<HnswLayer>,
    /// Entry point node ID (highest layer)
    entry_point: Option<NodeId>,
    /// Current maximum layer
    max_layer: usize,
    /// Node ID counter for generating unique IDs
    next_node_id: NodeId,
    /// Mapping from vector ID to node ID
    id_to_node: HashMap<String, NodeId>,
    /// Total number of nodes in the index
    node_count: usize,
}

impl Default for HnswIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl HnswIndex {
    /// Create a new HNSW index with default configuration
    pub fn new() -> Self {
        Self::with_config(HnswConfig::default())
    }

    /// Create a new HNSW index with custom configuration
    pub fn with_config(config: HnswConfig) -> Self {
        Self {
            config,
            layers: vec![HnswLayer::new()], // Start with layer 0
            entry_point: None,
            max_layer: 0,
            next_node_id: 0,
            id_to_node: HashMap::new(),
            node_count: 0,
        }
    }

    /// Get the current configuration
    pub fn config(&self) -> &HnswConfig {
        &self.config
    }

    /// Get the number of nodes in the index
    pub fn len(&self) -> usize {
        self.node_count
    }

    /// Check if the index is empty
    pub fn is_empty(&self) -> bool {
        self.node_count == 0
    }

    /// Get the maximum layer
    pub fn max_layer(&self) -> usize {
        self.max_layer
    }

    /// Generate a random layer for a new node
    fn generate_layer(&self) -> usize {
        let mut layer = 0;
        let mut rng = rand::random::<f64>();
        
        while rng < 0.5 && layer < 16 { // Cap at 16 layers for practical reasons
            layer += 1;
            rng = rand::random::<f64>();
        }
        
        layer
    }

    /// Get the next available node ID
    fn next_node_id(&mut self) -> NodeId {
        let id = self.next_node_id;
        self.next_node_id += 1;
        id
    }

    /// Check if a vector ID exists in the index
    pub fn contains(&self, id: &str) -> bool {
        self.id_to_node.contains_key(id)
    }

    /// Get node ID for a vector ID
    pub fn get_node_id(&self, id: &str) -> Option<NodeId> {
        self.id_to_node.get(id).copied()
    }

    /// Get vector by ID
    pub fn get_vector(&self, id: &str) -> Option<&Vec<f32>> {
        let node_id = self.get_node_id(id)?;
        self.layers[0].get_node(node_id).map(|node| &node.vector)
    }

    /// Remove a vector from the index
    pub fn remove(&mut self, id: &str) -> Result<bool> {
        if let Some(node_id) = self.id_to_node.remove(id) {
            // Remove from all layers
            for layer in &mut self.layers {
                layer.remove_node(node_id);
            }
            
            // Update entry point if necessary
            if Some(node_id) == self.entry_point {
                self.entry_point = self.find_new_entry_point();
            }
            
            self.node_count -= 1;
            Ok(true)
        } else {
            Ok(false)
        }
    }

    /// Find a new entry point after removing the current one
    fn find_new_entry_point(&self) -> Option<NodeId> {
        // Start from the highest layer and find any node
        for layer_idx in (0..self.layers.len()).rev() {
            if let Some(node_id) = self.layers[layer_idx].nodes().keys().next() {
                return Some(*node_id);
            }
        }
        None
    }

    /// Clear all vectors from the index
    pub fn clear(&mut self) {
        self.layers.clear();
        self.layers.push(HnswLayer::new()); // Keep layer 0
        self.entry_point = None;
        self.max_layer = 0;
        self.next_node_id = 0;
        self.id_to_node.clear();
        self.node_count = 0;
    }
}

impl VectorIndexTrait for HnswIndex {
    fn insert(&mut self, id: String, vector: Vec<f32>) -> Result<()> {
        self.insert(id, vector)
    }

    fn insert_with_metadata(
        &mut self, 
        id: String, 
        vector: Vec<f32>, 
        _metadata: Option<HashMap<String, String>>
    ) -> Result<()> {
        // HNSW doesn't support metadata directly, so we just insert the vector
        self.insert(id, vector)
    }

    fn remove(&mut self, id: &str) -> bool {
        self.remove(id).unwrap_or(false)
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
        // HNSW doesn't track dimension directly, return None for now
        None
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
        // Convert search results to include empty metadata
        let results = self.search(query, params.top_k)?;
        Ok(results.into_iter().map(|r| SearchResultWithMetadata {
            result: r,
            metadata: Some(HashMap::new()),
        }).collect())
    }

    fn get_vector(&self, id: &str) -> Option<&[f32]> {
        self.get_vector(id).map(|v| v.as_slice())
    }

    fn get_metadata(&self, _id: &str) -> Option<&HashMap<String, String>> {
        // HNSW doesn't support metadata
        None
    }

    fn update_metadata(&mut self, _id: &str, _metadata: HashMap<String, String>) -> bool {
        // HNSW doesn't support metadata
        false
    }

    fn batch_insert(&mut self, records: Vec<VectorRecord>) -> Result<usize> {
        let mut count = 0;
        for record in records {
            self.insert(record.id, record.vector)?;
            count += 1;
        }
        Ok(count)
    }

    fn memory_usage(&self) -> usize {
        // Rough estimate of memory usage
        self.node_count * std::mem::size_of::<HnswNode>()
    }

    fn find_within_threshold(&self, query: &[f32], threshold: f32) -> Result<Vec<SearchResult>> {
        // For HNSW, we'll search with a large k and filter by threshold
        let results = self.search(query, 1000)?;
        Ok(results.into_iter()
            .filter(|r| r.score >= threshold)
            .collect())
    }

    fn knn_with_distances(&self, query: &[f32], k: usize) -> Result<Vec<(String, f32, f32)>> {
        let results = self.search(query, k)?;
        Ok(results.into_iter()
            .map(|r| (r.id, r.score, r.score)) // For HNSW, score and distance are the same
            .collect())
    }
}

/// Priority queue element for search operations
#[derive(Debug, Clone)]
pub struct Candidate {
    pub node_id: NodeId,
    pub distance: f32,
}

impl Candidate {
    pub fn new(node_id: NodeId, distance: f32) -> Self {
        Self { node_id, distance }
    }
}

impl PartialEq for Candidate {
    fn eq(&self, other: &Self) -> bool {
        self.distance == other.distance
    }
}

impl Eq for Candidate {}

impl PartialOrd for Candidate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Candidate {
    fn cmp(&self, other: &Self) -> Ordering {
        // For max heap (farthest first)
        self.distance.partial_cmp(&other.distance).unwrap_or(Ordering::Equal)
    }
}

/// Reverse candidate for min heap (closest first)
#[derive(Debug, Clone)]
pub struct ReversedCandidate(pub Candidate);

impl PartialEq for ReversedCandidate {
    fn eq(&self, other: &Self) -> bool {
        self.0.distance == other.0.distance
    }
}

impl Eq for ReversedCandidate {}

impl PartialOrd for ReversedCandidate {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for ReversedCandidate {
    fn cmp(&self, other: &Self) -> Ordering {
        // For min heap (closest first)
        other.0.distance.partial_cmp(&self.0.distance).unwrap_or(Ordering::Equal)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BinaryHeap;
    use crate::types::Metric;

    #[test]
    fn test_hnsw_creation() {
        let index = HnswIndex::new();
        assert_eq!(index.len(), 0);
        assert!(index.is_empty());
        assert_eq!(index.max_layer(), 0);
    }

    #[test]
    fn test_hnsw_config() {
        let config = HnswConfig {
            max_connections: 8,
            max_connections_layer0: 16,
            ef_construction: 100,
            ef_search: 25,
            ml: 1.5,
            use_heuristic: true,
            metric: Metric::Euclidean,
        };
        
        let index = HnswIndex::with_config(config.clone());
        assert_eq!(index.config().max_connections, 8);
        assert_eq!(index.config().metric, Metric::Euclidean);
    }

    #[test]
    fn test_candidate_ordering() {
        let c1 = Candidate::new(1, 0.5);
        let c2 = Candidate::new(2, 0.3);
        let c3 = Candidate::new(3, 0.7);
        
        let mut heap = BinaryHeap::new();
        heap.push(c1);
        heap.push(c2);
        heap.push(c3);
        
        // Should pop in descending order of distance (max heap)
        assert_eq!(heap.pop().unwrap().distance, 0.7);
        assert_eq!(heap.pop().unwrap().distance, 0.5);
        assert_eq!(heap.pop().unwrap().distance, 0.3);
    }
}