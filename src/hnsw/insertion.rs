//! HNSW insertion algorithm implementation

use crate::hnsw::{HnswIndex, HnswNode, NodeId};
use crate::types::{NyxError, Result};
use crate::utils::distance;
use std::collections::HashSet;

impl HnswIndex {
    /// Insert a new vector into the HNSW index
    pub fn insert(&mut self, id: String, vector: Vec<f32>) -> Result<()> {
        if vector.is_empty() {
            return Err(NyxError::EmptyVector);
        }

        // Check if vector already exists
        if self.contains(&id) {
            return self.update(id, vector);
        }

        // Normalize vector if using cosine similarity
        let normalized_vector = if self.config.metric == crate::types::Metric::Cosine {
            self.normalize_vector(&vector)
        } else {
            vector
        };

        // Generate layer for new node
        let node_layer = self.generate_layer();
        let node_id = self.next_node_id();

        // Create new node
        let new_node = HnswNode::new(node_id, id.clone(), normalized_vector.clone(), node_layer);

        // Extend layers if necessary
        while self.layers.len() <= node_layer {
            self.layers.push(super::HnswLayer::with_index(self.layers.len()));
        }

        // Update max layer if necessary
        if node_layer > self.max_layer {
            self.max_layer = node_layer;
        }

        // If this is the first node, make it the entry point
        if self.is_empty() {
            self.entry_point = Some(node_id);
            
            // Add to all layers up to its max layer
            for layer in 0..=node_layer {
                self.layers[layer].add_node(new_node.clone());
            }
            
            self.id_to_node.insert(id, node_id);
            self.node_count += 1;
            return Ok(());
        }

        // Find entry points for insertion
        let mut current_closest = vec![self.entry_point.unwrap()];

        // Search from top layer down to node_layer + 1
        for layer in (node_layer + 1..=self.max_layer).rev() {
            current_closest = self.search_layer(&normalized_vector, &current_closest, 1, layer)?;
        }

        // Add node to all its layers first
        for layer in 0..=node_layer {
            self.layers[layer].add_node(new_node.clone());
        }

        // Insert into layers from top to bottom
        let mut current_closest = vec![self.entry_point.unwrap()];
        
        for layer in (0..=node_layer).rev() {
            let candidates = self.search_layer(
                &normalized_vector,
                &current_closest,
                self.config.ef_construction,
                layer,
            )?;

            // Select neighbors using heuristic
            let max_connections = if layer == 0 {
                self.config.max_connections_layer0
            } else {
                self.config.max_connections
            };

            let selected_neighbors = self.select_neighbors_heuristic(
                &normalized_vector,
                &candidates,
                max_connections,
                layer,
            )?;

            // Add bidirectional connections
            for &neighbor_id in &selected_neighbors {
                self.layers[layer].add_connection(node_id, neighbor_id)?;
            }

            // Add connections to the new node
            for &neighbor_id in &selected_neighbors {
                if let Some(node) = self.layers[layer].get_node_mut(node_id) {
                    node.add_connection(layer, neighbor_id);
                }
            }

            // Prune connections of neighbors if necessary
            for &neighbor_id in &selected_neighbors {
                self.prune_connections(neighbor_id, layer)?;
            }

            // Update current_closest for next layer
            current_closest = selected_neighbors;
        }

        // Update entry point if this node is at a higher layer
        if node_layer > self.max_layer {
            self.entry_point = Some(node_id);
            self.max_layer = node_layer;
        }

        self.id_to_node.insert(id, node_id);
        self.node_count += 1;

        Ok(())
    }

    /// Update an existing vector
    pub fn update(&mut self, id: String, vector: Vec<f32>) -> Result<()> {
        // For now, we'll implement update as remove + insert
        // This is not optimal but ensures correctness
        self.remove(&id)?;
        self.insert(id, vector)
    }

    /// Select neighbors using a heuristic to maintain connectivity
    fn select_neighbors_heuristic(
        &self,
        query: &[f32],
        candidates: &[NodeId],
        max_connections: usize,
        layer: usize,
    ) -> Result<Vec<NodeId>> {
        if candidates.len() <= max_connections {
            return Ok(candidates.to_vec());
        }

        let layer_ref = &self.layers[layer];
        let mut selected = Vec::new();
        let mut remaining: Vec<_> = candidates.to_vec();

        // Sort candidates by distance to query
        remaining.sort_by(|&a, &b| {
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

        // Simple heuristic: select closest candidates
        // TODO: Implement more sophisticated heuristics like those in the HNSW paper
        for &candidate in remaining.iter().take(max_connections) {
            selected.push(candidate);
        }

        Ok(selected)
    }

    /// Advanced neighbor selection using diversity heuristic
    #[allow(dead_code)]
    fn select_neighbors_diverse(
        &self,
        query: &[f32],
        candidates: &[NodeId],
        max_connections: usize,
        layer: usize,
    ) -> Result<Vec<NodeId>> {
        if candidates.len() <= max_connections {
            return Ok(candidates.to_vec());
        }

        let layer_ref = &self.layers[layer];
        let mut selected = Vec::new();
        let mut remaining: HashSet<_> = candidates.iter().copied().collect();

        while selected.len() < max_connections && !remaining.is_empty() {
            let mut best_candidate = None;
            let mut best_score = f32::NEG_INFINITY;

            for &candidate in &remaining {
                if let Some(candidate_node) = layer_ref.get_node(candidate) {
                    let dist_to_query = distance(query, &candidate_node.vector, self.config.metric);
                    
                    // Calculate minimum distance to already selected nodes
                    let mut min_dist_to_selected = f32::INFINITY;
                    for &selected_id in &selected {
                        if let Some(selected_node) = layer_ref.get_node(selected_id) {
                            let dist = distance(&candidate_node.vector, &selected_node.vector, self.config.metric);
                            min_dist_to_selected = min_dist_to_selected.min(dist);
                        }
                    }

                    // Score combines closeness to query and diversity from selected
                    let score = if selected.is_empty() {
                        -dist_to_query // First node: just pick closest
                    } else {
                        min_dist_to_selected - dist_to_query // Favor diverse and close nodes
                    };

                    if score > best_score {
                        best_score = score;
                        best_candidate = Some(candidate);
                    }
                }
            }

            if let Some(candidate) = best_candidate {
                selected.push(candidate);
                remaining.remove(&candidate);
            } else {
                break;
            }
        }

        Ok(selected)
    }

    /// Prune connections of a node if it exceeds the maximum allowed
    fn prune_connections(&mut self, node_id: NodeId, layer: usize) -> Result<()> {
        let max_connections = if layer == 0 {
            self.config.max_connections_layer0
        } else {
            self.config.max_connections
        };

        let current_connections: Vec<NodeId> = if let Some(node) = self.layers[layer].get_node(node_id) {
            if let Some(connections) = node.get_connections(layer) {
                connections.iter().copied().collect()
            } else {
                return Ok(());
            }
        } else {
            return Ok(());
        };

        if current_connections.len() <= max_connections {
            return Ok(());
        }

        // Get the node's vector for distance calculations
        let node_vector = if let Some(node) = self.layers[layer].get_node(node_id) {
            node.vector.clone()
        } else {
            return Ok(());
        };

        // Select best connections to keep
        let selected = self.select_neighbors_heuristic(
            &node_vector,
            &current_connections,
            max_connections,
            layer,
        )?;

        // Remove all current connections
        for &connection_id in &current_connections {
            self.layers[layer].remove_connection(node_id, connection_id);
        }

        // Add back only the selected connections
        for &connection_id in &selected {
            self.layers[layer].add_connection(node_id, connection_id)?;
        }

        Ok(())
    }

    /// Batch insert multiple vectors
    pub fn batch_insert(&mut self, vectors: Vec<(String, Vec<f32>)>) -> Result<Vec<String>> {
        let mut failed = Vec::new();

        for (id, vector) in vectors {
            if self.insert(id.clone(), vector).is_err() {
                failed.push(id);
            }
        }

        Ok(failed)
    }

    /// Insert with custom layer (for testing purposes)
    #[cfg(test)]
    pub fn insert_with_layer(&mut self, id: String, vector: Vec<f32>, layer: usize) -> Result<()> {
        if vector.is_empty() {
            return Err(NyxError::EmptyVector);
        }

        let normalized_vector = if self.config.metric == crate::types::Metric::Cosine {
            self.normalize_vector(&vector)
        } else {
            vector
        };

        let node_id = self.next_node_id();
        let new_node = HnswNode::new(node_id, id.clone(), normalized_vector, layer);

        // Extend layers if necessary
        while self.layers.len() <= layer {
            self.layers.push(super::HnswLayer::with_index(self.layers.len()));
        }

        if layer > self.max_layer {
            self.max_layer = layer;
        }

        if self.is_empty() {
            self.entry_point = Some(node_id);
        }

        // Add to all layers up to its max layer
        for l in 0..=layer {
            self.layers[l].add_node(new_node.clone());
        }

        self.id_to_node.insert(id, node_id);
        self.node_count += 1;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Metric;

    #[test]
    fn test_insert_first_node() {
        let mut index = HnswIndex::new();
        
        let result = index.insert("test1".to_string(), vec![1.0, 2.0, 3.0]);
        assert!(result.is_ok());
        assert_eq!(index.len(), 1);
        assert!(index.contains("test1"));
        assert!(index.entry_point.is_some());
    }

    #[test]
    fn test_insert_empty_vector() {
        let mut index = HnswIndex::new();
        
        let result = index.insert("test".to_string(), vec![]);
        assert!(result.is_err());
        assert_eq!(index.len(), 0);
    }

    #[test]
    fn test_insert_duplicate() {
        let mut index = HnswIndex::new();
        
        index.insert("test1".to_string(), vec![1.0, 2.0]).unwrap();
        assert_eq!(index.len(), 1);
        
        // Insert with same ID should update
        let result = index.insert("test1".to_string(), vec![3.0, 4.0]);
        assert!(result.is_ok());
        assert_eq!(index.len(), 1); // Should still be 1 after update
    }

    #[test]
    fn test_batch_insert() {
        let mut index = HnswIndex::new();
        
        let vectors = vec![
            ("vec1".to_string(), vec![1.0, 0.0]),
            ("vec2".to_string(), vec![0.0, 1.0]),
            ("vec3".to_string(), vec![1.0, 1.0]),
        ];
        
        let failed = index.batch_insert(vectors).unwrap();
        assert!(failed.is_empty());
        assert_eq!(index.len(), 3);
    }

    #[test]
    fn test_neighbor_selection() {
        let index = HnswIndex::new();
        let query = vec![1.0, 0.0];
        let candidates = vec![1, 2, 3]; // Mock node IDs
        
        // Test with more candidates than max connections
        let selected = index.select_neighbors_heuristic(&query, &candidates, 2, 0);
        assert!(selected.is_ok());
        let selected = selected.unwrap();
        assert!(selected.len() <= 2);
    }

    #[test]
    fn test_vector_normalization_in_insert() {
        let mut index = HnswIndex::with_config(super::super::HnswConfig {
            metric: Metric::Cosine,
            ..Default::default()
        });
        
        index.insert("test".to_string(), vec![3.0, 4.0]).unwrap(); // Magnitude = 5.0
        
        let vector = index.get_vector("test").unwrap();
        let magnitude: f32 = vector.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((magnitude - 1.0).abs() < 1e-6); // Should be normalized
    }
}