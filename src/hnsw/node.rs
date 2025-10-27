//! HNSW Node implementation

use super::NodeId;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

/// A node in the HNSW graph
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HnswNode {
    /// Unique node identifier
    pub id: NodeId,
    /// Original vector ID from the database
    pub vector_id: String,
    /// The vector data
    pub vector: Vec<f32>,
    /// Connections to other nodes at each layer
    /// connections[layer] = set of connected node IDs
    pub connections: Vec<HashSet<NodeId>>,
    /// The highest layer this node exists in
    pub max_layer: usize,
}

impl HnswNode {
    /// Create a new HNSW node
    pub fn new(id: NodeId, vector_id: String, vector: Vec<f32>, max_layer: usize) -> Self {
        let mut connections = Vec::with_capacity(max_layer + 1);
        for _ in 0..=max_layer {
            connections.push(HashSet::new());
        }

        Self {
            id,
            vector_id,
            vector,
            connections,
            max_layer,
        }
    }

    /// Get the dimension of the vector
    pub fn dimension(&self) -> usize {
        self.vector.len()
    }

    /// Add a connection to another node at a specific layer
    pub fn add_connection(&mut self, layer: usize, node_id: NodeId) {
        if layer <= self.max_layer {
            self.connections[layer].insert(node_id);
        }
    }

    /// Remove a connection to another node at a specific layer
    pub fn remove_connection(&mut self, layer: usize, node_id: NodeId) -> bool {
        if layer <= self.max_layer {
            self.connections[layer].remove(&node_id)
        } else {
            false
        }
    }

    /// Get all connections at a specific layer
    pub fn get_connections(&self, layer: usize) -> Option<&HashSet<NodeId>> {
        if layer <= self.max_layer {
            Some(&self.connections[layer])
        } else {
            None
        }
    }

    /// Get mutable reference to connections at a specific layer
    pub fn get_connections_mut(&mut self, layer: usize) -> Option<&mut HashSet<NodeId>> {
        if layer <= self.max_layer {
            Some(&mut self.connections[layer])
        } else {
            None
        }
    }

    /// Get the number of connections at a specific layer
    pub fn connection_count(&self, layer: usize) -> usize {
        if layer <= self.max_layer {
            self.connections[layer].len()
        } else {
            0
        }
    }

    /// Check if this node is connected to another node at a specific layer
    pub fn is_connected(&self, layer: usize, node_id: NodeId) -> bool {
        if layer <= self.max_layer {
            self.connections[layer].contains(&node_id)
        } else {
            false
        }
    }

    /// Get all connections across all layers
    pub fn all_connections(&self) -> Vec<&HashSet<NodeId>> {
        self.connections.iter().collect()
    }

    /// Remove all connections at a specific layer
    pub fn clear_connections(&mut self, layer: usize) {
        if layer <= self.max_layer {
            self.connections[layer].clear();
        }
    }

    /// Prune connections at a specific layer to keep only the best M connections
    pub fn prune_connections(&mut self, layer: usize, max_connections: usize, distance_fn: impl Fn(NodeId) -> f32) {
        if layer > self.max_layer || self.connections[layer].len() <= max_connections {
            return;
        }

        // Convert to vector and sort by distance
        let mut connections: Vec<_> = self.connections[layer].iter().copied().collect();
        connections.sort_by(|&a, &b| {
            distance_fn(a).partial_cmp(&distance_fn(b)).unwrap_or(std::cmp::Ordering::Equal)
        });

        // Keep only the closest connections
        self.connections[layer].clear();
        for &node_id in connections.iter().take(max_connections) {
            self.connections[layer].insert(node_id);
        }
    }

    /// Extend the node to exist in higher layers
    pub fn extend_to_layer(&mut self, new_max_layer: usize) {
        if new_max_layer > self.max_layer {
            // Add empty connection sets for new layers
            for _ in self.max_layer + 1..=new_max_layer {
                self.connections.push(HashSet::new());
            }
            self.max_layer = new_max_layer;
        }
    }

    /// Shrink the node to exist only up to a certain layer
    pub fn shrink_to_layer(&mut self, new_max_layer: usize) {
        if new_max_layer < self.max_layer {
            self.connections.truncate(new_max_layer + 1);
            self.max_layer = new_max_layer;
        }
    }

    /// Get memory usage estimate in bytes
    pub fn memory_usage(&self) -> usize {
        let base_size = std::mem::size_of::<Self>();
        let vector_size = self.vector.len() * std::mem::size_of::<f32>();
        let vector_id_size = self.vector_id.len();
        let connections_size: usize = self.connections.iter()
            .map(|set| set.len() * std::mem::size_of::<NodeId>())
            .sum();
        
        base_size + vector_size + vector_id_size + connections_size
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_node_creation() {
        let vector = vec![1.0, 2.0, 3.0];
        let node = HnswNode::new(0, "test_id".to_string(), vector.clone(), 2);
        
        assert_eq!(node.id, 0);
        assert_eq!(node.vector_id, "test_id");
        assert_eq!(node.vector, vector);
        assert_eq!(node.max_layer, 2);
        assert_eq!(node.dimension(), 3);
        assert_eq!(node.connections.len(), 3); // layers 0, 1, 2
    }

    #[test]
    fn test_connections() {
        let mut node = HnswNode::new(0, "test".to_string(), vec![1.0, 2.0], 1);
        
        // Add connections
        node.add_connection(0, 1);
        node.add_connection(0, 2);
        node.add_connection(1, 3);
        
        assert_eq!(node.connection_count(0), 2);
        assert_eq!(node.connection_count(1), 1);
        assert!(node.is_connected(0, 1));
        assert!(node.is_connected(0, 2));
        assert!(node.is_connected(1, 3));
        assert!(!node.is_connected(1, 1));
    }

    #[test]
    fn test_layer_extension() {
        let mut node = HnswNode::new(0, "test".to_string(), vec![1.0], 1);
        assert_eq!(node.max_layer, 1);
        assert_eq!(node.connections.len(), 2);
        
        node.extend_to_layer(3);
        assert_eq!(node.max_layer, 3);
        assert_eq!(node.connections.len(), 4);
        
        // Should be able to add connections to new layers
        node.add_connection(3, 5);
        assert!(node.is_connected(3, 5));
    }

    #[test]
    fn test_layer_shrinking() {
        let mut node = HnswNode::new(0, "test".to_string(), vec![1.0], 3);
        node.add_connection(2, 1);
        node.add_connection(3, 2);
        
        node.shrink_to_layer(1);
        assert_eq!(node.max_layer, 1);
        assert_eq!(node.connections.len(), 2);
        
        // Connections in removed layers should be gone
        assert_eq!(node.connection_count(2), 0);
    }

    #[test]
    fn test_connection_pruning() {
        let mut node = HnswNode::new(0, "test".to_string(), vec![1.0], 0);
        
        // Add many connections
        for i in 1..=10 {
            node.add_connection(0, i);
        }
        
        assert_eq!(node.connection_count(0), 10);
        
        // Prune to keep only 5 best connections (closest node IDs)
        node.prune_connections(0, 5, |node_id| node_id as f32);
        
        assert_eq!(node.connection_count(0), 5);
        // Should keep nodes 1-5 (smallest IDs)
        for i in 1..=5 {
            assert!(node.is_connected(0, i));
        }
        for i in 6..=10 {
            assert!(!node.is_connected(0, i));
        }
    }
}