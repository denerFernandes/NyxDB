//! HNSW search algorithm implementation

use crate::hnsw::{HnswIndex, NodeId, Candidate, ReversedCandidate};
use crate::types::{Metric, SearchResult, NyxError, Result};
use crate::utils::distance;
use std::collections::{BinaryHeap, HashSet};

impl HnswIndex {
    /// Search for the k nearest neighbors using HNSW algorithm
    pub fn search(&self, query: &[f32], k: usize) -> Result<Vec<SearchResult>> {
        self.search_with_ef(query, k, self.config.ef_search)
    }

    /// Search with custom ef parameter
    pub fn search_with_ef(&self, query: &[f32], k: usize, ef: usize) -> Result<Vec<SearchResult>> {
        if query.is_empty() {
            return Err(NyxError::EmptyVector);
        }

        if self.is_empty() {
            return Ok(Vec::new());
        }

        // Normalize query vector if using cosine similarity
        let normalized_query = if self.config.metric == Metric::Cosine {
            self.normalize_vector(query)
        } else {
            query.to_vec()
        };

        // Start from entry point and search from top layer down to layer 1
        let mut current_closest = if let Some(entry_point) = self.entry_point {
            vec![entry_point]
        } else {
            return Ok(Vec::new());
        };

        // Search from top layer down to layer 1
        for layer in (1..=self.max_layer).rev() {
            current_closest = self.search_layer(&normalized_query, &current_closest, 1, layer)?;
        }

        // Search layer 0 with ef candidates
        let candidates = self.search_layer(&normalized_query, &current_closest, ef.max(k), 0)?;

        // Convert to search results and return top k
        let mut results = Vec::new();
        for &node_id in candidates.iter().take(k) {
            if let Some(node) = self.layers[0].get_node(node_id) {
                let distance = distance(&normalized_query, &node.vector, self.config.metric);
                let score = if self.config.metric == Metric::Cosine {
                    1.0 - distance // Convert distance to similarity
                } else {
                    1.0 / (1.0 + distance) // Convert distance to similarity
                };
                
                results.push(SearchResult::new(node.vector_id.clone(), score));
            }
        }

        // Sort by score (descending for similarity)
        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));

        Ok(results)
    }

    /// Search a single layer using beam search
    pub fn search_layer(
        &self,
        query: &[f32],
        entry_points: &[NodeId],
        num_closest: usize,
        layer: usize,
    ) -> Result<Vec<NodeId>> {
        if layer >= self.layers.len() {
            return Ok(Vec::new());
        }

        let layer_ref = &self.layers[layer];
        let mut visited = HashSet::new();
        let mut candidates = BinaryHeap::new(); // Max heap for farthest candidates
        let mut w = BinaryHeap::new(); // Min heap for closest candidates

        // Initialize with entry points
        for &entry_point in entry_points {
            if let Some(node) = layer_ref.get_node(entry_point) {
                let dist = distance(query, &node.vector, self.config.metric);
                candidates.push(Candidate::new(entry_point, dist));
                w.push(ReversedCandidate(Candidate::new(entry_point, dist)));
                visited.insert(entry_point);
            }
        }

        while let Some(current_candidate) = candidates.pop() {
            // If current candidate is farther than the farthest in w, stop
            if w.len() >= num_closest {
                if let Some(farthest) = w.peek() {
                    if current_candidate.distance > farthest.0.distance {
                        break;
                    }
                }
            }

            // Explore neighbors of current candidate
            if let Some(current_node) = layer_ref.get_node(current_candidate.node_id) {
                if let Some(connections) = current_node.get_connections(layer) {
                    for &neighbor_id in connections {
                        if !visited.contains(&neighbor_id) {
                            visited.insert(neighbor_id);

                            if let Some(neighbor_node) = layer_ref.get_node(neighbor_id) {
                                let dist = distance(query, &neighbor_node.vector, self.config.metric);
                                
                                // Add to candidates if we haven't found enough or if it's closer
                                if w.len() < num_closest {
                                    candidates.push(Candidate::new(neighbor_id, dist));
                                    w.push(ReversedCandidate(Candidate::new(neighbor_id, dist)));
                                } else if let Some(farthest) = w.peek() {
                                    if dist < farthest.0.distance {
                                        candidates.push(Candidate::new(neighbor_id, dist));
                                        w.push(ReversedCandidate(Candidate::new(neighbor_id, dist)));
                                        
                                        // Remove farthest if we exceed num_closest
                                        if w.len() > num_closest {
                                            w.pop();
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }

        // Extract node IDs from w (closest candidates)
        let mut result: Vec<_> = w.into_iter().map(|rc| rc.0.node_id).collect();
        
        // Sort by distance (closest first)
        result.sort_by(|&a, &b| {
            let dist_a = if let Some(node_a) = layer_ref.get_node(a) {
                distance(query, &node_a.vector, self.config.metric)
            } else {
                f32::INFINITY
            };
            let dist_b = if let Some(node_b) = layer_ref.get_node(b) {
                distance(query, &node_b.vector, self.config.metric)
            } else {
                f32::INFINITY
            };
            dist_a.partial_cmp(&dist_b).unwrap_or(std::cmp::Ordering::Equal)
        });

        Ok(result)
    }

    /// Find the closest node in a layer (used for entry point selection)
    pub fn find_closest_in_layer(&self, query: &[f32], layer: usize) -> Option<NodeId> {
        if layer >= self.layers.len() {
            return None;
        }

        let layer_ref = &self.layers[layer];
        let mut closest_id = None;
        let mut closest_distance = f32::INFINITY;

        for (&node_id, node) in layer_ref.nodes() {
            let dist = distance(query, &node.vector, self.config.metric);
            if dist < closest_distance {
                closest_distance = dist;
                closest_id = Some(node_id);
            }
        }

        closest_id
    }

    /// Greedy search to find the closest node (used during insertion)
    pub fn greedy_search_layer(
        &self,
        query: &[f32],
        entry_point: NodeId,
        layer: usize,
    ) -> Result<NodeId> {
        if layer >= self.layers.len() {
            return Err(NyxError::InvalidSearchParams {
                message: format!("Layer {} does not exist", layer),
            });
        }

        let layer_ref = &self.layers[layer];
        let mut current = entry_point;
        let mut current_distance = if let Some(node) = layer_ref.get_node(current) {
            distance(query, &node.vector, self.config.metric)
        } else {
            return Err(NyxError::InvalidSearchParams {
                message: format!("Entry point {} not found in layer {}", entry_point, layer),
            });
        };

        loop {
            let mut found_closer = false;
            
            if let Some(current_node) = layer_ref.get_node(current) {
                if let Some(connections) = current_node.get_connections(layer) {
                    for &neighbor_id in connections {
                        if let Some(neighbor_node) = layer_ref.get_node(neighbor_id) {
                            let neighbor_distance = distance(query, &neighbor_node.vector, self.config.metric);
                            
                            if neighbor_distance < current_distance {
                                current = neighbor_id;
                                current_distance = neighbor_distance;
                                found_closer = true;
                                break; // Greedy: take first improvement
                            }
                        }
                    }
                }
            }

            if !found_closer {
                break;
            }
        }

        Ok(current)
    }

    /// Normalize a vector for cosine similarity
    pub fn normalize_vector(&self, vector: &[f32]) -> Vec<f32> {
        let magnitude: f32 = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
        if magnitude > 0.0 {
            vector.iter().map(|x| x / magnitude).collect()
        } else {
            vector.to_vec()
        }
    }

    /// Range search - find all vectors within a certain distance threshold
    pub fn range_search(&self, query: &[f32], threshold: f32) -> Result<Vec<SearchResult>> {
        if self.is_empty() {
            return Ok(Vec::new());
        }

        if query.is_empty() {
            return Err(NyxError::EmptyVector);
        }

        let normalized_query = if self.config.metric == Metric::Cosine {
            self.normalize_vector(query)
        } else {
            query.to_vec()
        };

        let mut results = Vec::new();
        
        // Search through all nodes in layer 0 (brute force for range search)
        for node in self.layers[0].nodes().values() {
            let distance = distance(&normalized_query, &node.vector, self.config.metric);
            
            let score = if self.config.metric == Metric::Cosine {
                1.0 - distance
            } else {
                1.0 / (1.0 + distance)
            };

            // Check if within threshold
            let within_threshold = if self.config.metric == Metric::Cosine {
                score >= threshold // For similarity, higher is better
            } else {
                distance <= threshold // For distance, lower is better
            };

            if within_threshold {
                results.push(SearchResult::new(node.vector_id.clone(), score));
            }
        }

        // Sort by score (descending for similarity)
        results.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap_or(std::cmp::Ordering::Equal));

        Ok(results)
    }
}

#[cfg(test)]
mod tests {
    use super::*;


    #[test]
    fn test_empty_search() {
        let index = HnswIndex::new();
        let results = index.search(&[1.0, 2.0, 3.0], 5).unwrap();
        assert!(results.is_empty());
    }

    #[test]
    fn test_search_validation() {
        let index = HnswIndex::new();
        
        // Empty query should fail
        let result = index.search(&[], 5);
        assert!(result.is_err());
    }

    #[test]
    fn test_vector_normalization() {
        let index = HnswIndex::new();
        let vector = vec![3.0, 4.0]; // Magnitude = 5.0
        let normalized = index.normalize_vector(&vector);
        
        assert!((normalized[0] - 0.6).abs() < 1e-6);
        assert!((normalized[1] - 0.8).abs() < 1e-6);
        
        // Check magnitude is 1.0
        let magnitude: f32 = normalized.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((magnitude - 1.0).abs() < 1e-6);
    }

    #[test]
    fn test_range_search_empty() {
        let index = HnswIndex::new();
        let results = index.range_search(&[1.0, 2.0], 0.5).unwrap();
        assert!(results.is_empty());
    }
}