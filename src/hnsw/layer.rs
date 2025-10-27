//! HNSW Layer implementation

use super::{HnswNode, NodeId};
use crate::types::{Result, NyxError};
use std::collections::HashMap;

/// A layer in the HNSW graph
#[derive(Debug)]
pub struct HnswLayer {
    /// All nodes in this layer
    nodes: HashMap<NodeId, HnswNode>,
    /// Layer index (0 is the bottom layer)
    layer_index: usize,
}

impl HnswLayer {
    /// Create a new empty layer
    pub fn new() -> Self {
        Self {
            nodes: HashMap::new(),
            layer_index: 0,
        }
    }

    /// Create a new layer with a specific index
    pub fn with_index(layer_index: usize) -> Self {
        Self {
            nodes: HashMap::new(),
            layer_index,
        }
    }

    /// Get the layer index
    pub fn index(&self) -> usize {
        self.layer_index
    }

    /// Set the layer index
    pub fn set_index(&mut self, index: usize) {
        self.layer_index = index;
    }

    /// Add a node to this layer
    pub fn add_node(&mut self, node: HnswNode) {
        self.nodes.insert(node.id, node);
    }

    /// Remove a node from this layer
    pub fn remove_node(&mut self, node_id: NodeId) -> Option<HnswNode> {
        // First, remove all connections to this node from other nodes
        if let Some(node) = self.nodes.get(&node_id) {
            let connections_to_remove: Vec<_> = node.get_connections(self.layer_index)
                .map(|conns| conns.iter().copied().collect())
                .unwrap_or_default();
            
            for connected_id in connections_to_remove {
                if let Some(connected_node) = self.nodes.get_mut(&connected_id) {
                    connected_node.remove_connection(self.layer_index, node_id);
                }
            }
        }
        
        // Then remove the node itself
        self.nodes.remove(&node_id)
    }

    /// Get a node by ID
    pub fn get_node(&self, node_id: NodeId) -> Option<&HnswNode> {
        self.nodes.get(&node_id)
    }

    /// Get a mutable reference to a node by ID
    pub fn get_node_mut(&mut self, node_id: NodeId) -> Option<&mut HnswNode> {
        self.nodes.get_mut(&node_id)
    }

    /// Check if a node exists in this layer
    pub fn contains_node(&self, node_id: NodeId) -> bool {
        self.nodes.contains_key(&node_id)
    }

    /// Get the number of nodes in this layer
    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Check if this layer is empty
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    /// Get all node IDs in this layer
    pub fn node_ids(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.nodes.keys().copied()
    }

    /// Get all nodes in this layer
    pub fn nodes(&self) -> &HashMap<NodeId, HnswNode> {
        &self.nodes
    }

    /// Get mutable reference to all nodes
    pub fn nodes_mut(&mut self) -> &mut HashMap<NodeId, HnswNode> {
        &mut self.nodes
    }

    /// Add a bidirectional connection between two nodes
    pub fn add_connection(&mut self, node_id1: NodeId, node_id2: NodeId) -> Result<()> {
        if !self.nodes.contains_key(&node_id1) {
            return Err(NyxError::VectorNotFound { id: node_id1.to_string() });
        }
        if !self.nodes.contains_key(&node_id2) {
            return Err(NyxError::VectorNotFound { id: node_id2.to_string() });
        }

        // Add bidirectional connections
        if let Some(node1) = self.nodes.get_mut(&node_id1) {
            node1.add_connection(self.layer_index, node_id2);
        }
        if let Some(node2) = self.nodes.get_mut(&node_id2) {
            node2.add_connection(self.layer_index, node_id1);
        }

        Ok(())
    }

    /// Remove a bidirectional connection between two nodes
    pub fn remove_connection(&mut self, node_id1: NodeId, node_id2: NodeId) {
        if let Some(node1) = self.nodes.get_mut(&node_id1) {
            node1.remove_connection(self.layer_index, node_id2);
        }
        if let Some(node2) = self.nodes.get_mut(&node_id2) {
            node2.remove_connection(self.layer_index, node_id1);
        }
    }

    /// Get all connections for a node in this layer
    pub fn get_connections(&self, node_id: NodeId) -> Option<&std::collections::HashSet<NodeId>> {
        self.nodes.get(&node_id)?.get_connections(self.layer_index)
    }

    /// Check if two nodes are connected in this layer
    pub fn are_connected(&self, node_id1: NodeId, node_id2: NodeId) -> bool {
        if let Some(node) = self.nodes.get(&node_id1) {
            node.is_connected(self.layer_index, node_id2)
        } else {
            false
        }
    }

    /// Get the degree (number of connections) of a node in this layer
    pub fn get_degree(&self, node_id: NodeId) -> usize {
        self.nodes.get(&node_id)
            .map(|node| node.connection_count(self.layer_index))
            .unwrap_or(0)
    }

    /// Get statistics about this layer
    pub fn stats(&self) -> LayerStats {
        let node_count = self.len();
        let total_connections: usize = self.nodes.values()
            .map(|node| node.connection_count(self.layer_index))
            .sum();
        
        let avg_degree = if node_count > 0 {
            total_connections as f64 / node_count as f64
        } else {
            0.0
        };

        let max_degree = self.nodes.values()
            .map(|node| node.connection_count(self.layer_index))
            .max()
            .unwrap_or(0);

        let min_degree = self.nodes.values()
            .map(|node| node.connection_count(self.layer_index))
            .min()
            .unwrap_or(0);

        LayerStats {
            layer_index: self.layer_index,
            node_count,
            total_connections: total_connections / 2, // Each connection is counted twice
            avg_degree,
            max_degree,
            min_degree,
        }
    }

    /// Clear all nodes from this layer
    pub fn clear(&mut self) {
        self.nodes.clear();
    }

    /// Get memory usage estimate in bytes
    pub fn memory_usage(&self) -> usize {
        let base_size = std::mem::size_of::<Self>();
        let nodes_size: usize = self.nodes.values()
            .map(|node| node.memory_usage())
            .sum();
        let hashmap_overhead = self.nodes.capacity() * std::mem::size_of::<(NodeId, HnswNode)>();
        
        base_size + nodes_size + hashmap_overhead
    }

    /// Validate the layer structure
    pub fn validate(&self) -> Result<()> {
        for (node_id, node) in &self.nodes {
            // Check if node ID matches
            if node.id != *node_id {
                return Err(NyxError::InvalidConfig { 
                    message: format!("Node ID mismatch: expected {}, got {}", node_id, node.id) 
                });
            }

            // Check if all connections are bidirectional
            if let Some(connections) = node.get_connections(self.layer_index) {
                for &connection_id in connections {
                    if let Some(connected_node) = self.nodes.get(&connection_id) {
                        if !connected_node.is_connected(self.layer_index, *node_id) {
                            return Err(NyxError::InvalidConfig { 
                                message: format!("Unidirectional connection found: {} -> {}", node_id, connection_id) 
                            });
                        }
                    } else {
                        return Err(NyxError::VectorNotFound { 
                            id: connection_id.to_string() 
                        });
                    }
                }
            }
        }
        Ok(())
    }
}

impl Default for HnswLayer {
    fn default() -> Self {
        Self::new()
    }
}

/// Statistics about a layer
#[derive(Debug, Clone)]
pub struct LayerStats {
    pub layer_index: usize,
    pub node_count: usize,
    pub total_connections: usize,
    pub avg_degree: f64,
    pub max_degree: usize,
    pub min_degree: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn create_test_node(id: NodeId, vector_id: &str, max_layer: usize) -> HnswNode {
        HnswNode::new(id, vector_id.to_string(), vec![1.0, 2.0, 3.0], max_layer)
    }

    #[test]
    fn test_layer_creation() {
        let layer = HnswLayer::new();
        assert_eq!(layer.index(), 0);
        assert_eq!(layer.len(), 0);
        assert!(layer.is_empty());
    }

    #[test]
    fn test_node_operations() {
        let mut layer = HnswLayer::new();
        let node = create_test_node(1, "test1", 0);
        
        layer.add_node(node);
        assert_eq!(layer.len(), 1);
        assert!(layer.contains_node(1));
        assert!(!layer.contains_node(2));
        
        let retrieved = layer.get_node(1).unwrap();
        assert_eq!(retrieved.id, 1);
        assert_eq!(retrieved.vector_id, "test1");
        
        let removed = layer.remove_node(1);
        assert!(removed.is_some());
        assert_eq!(layer.len(), 0);
        assert!(!layer.contains_node(1));
    }

    #[test]
    fn test_connections() {
        let mut layer = HnswLayer::new();
        let node1 = create_test_node(1, "test1", 0);
        let node2 = create_test_node(2, "test2", 0);
        
        layer.add_node(node1);
        layer.add_node(node2);
        
        // Add connection
        layer.add_connection(1, 2).unwrap();
        assert!(layer.are_connected(1, 2));
        assert!(layer.are_connected(2, 1)); // Should be bidirectional
        assert_eq!(layer.get_degree(1), 1);
        assert_eq!(layer.get_degree(2), 1);
        
        // Remove connection
        layer.remove_connection(1, 2);
        assert!(!layer.are_connected(1, 2));
        assert!(!layer.are_connected(2, 1));
        assert_eq!(layer.get_degree(1), 0);
        assert_eq!(layer.get_degree(2), 0);
    }

    #[test]
    fn test_layer_stats() {
        let mut layer = HnswLayer::new();
        let node1 = create_test_node(1, "test1", 0);
        let node2 = create_test_node(2, "test2", 0);
        let node3 = create_test_node(3, "test3", 0);
        
        layer.add_node(node1);
        layer.add_node(node2);
        layer.add_node(node3);
        
        layer.add_connection(1, 2).unwrap();
        layer.add_connection(2, 3).unwrap();
        
        let stats = layer.stats();
        assert_eq!(stats.node_count, 3);
        assert_eq!(stats.total_connections, 2);
        assert_eq!(stats.max_degree, 2); // Node 2 has 2 connections
        assert_eq!(stats.min_degree, 1); // Nodes 1 and 3 have 1 connection each
    }

    #[test]
    fn test_layer_validation() {
        let mut layer = HnswLayer::new();
        let node1 = create_test_node(1, "test1", 0);
        let node2 = create_test_node(2, "test2", 0);
        
        layer.add_node(node1);
        layer.add_node(node2);
        layer.add_connection(1, 2).unwrap();
        
        // Should validate successfully
        assert!(layer.validate().is_ok());
        
        // Manually break bidirectionality to test validation
        if let Some(node1) = layer.get_node_mut(1) {
            node1.remove_connection(0, 2);
        }
        
        // Should fail validation
        assert!(layer.validate().is_err());
    }
}