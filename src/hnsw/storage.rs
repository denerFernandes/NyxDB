//! Persistent storage for HNSW index

use super::{HnswIndex, HnswNode, HnswLayer, NodeId};
use crate::types::{Result, HnswConfig};
use serde::{Deserialize, Serialize};
use sled::{Db, Tree};
use std::path::Path;
use std::collections::HashMap;

/// Serializable representation of HNSW index for persistence
#[derive(Debug, Serialize, Deserialize)]
struct SerializableHnswIndex {
    config: HnswConfig,
    entry_point: Option<NodeId>,
    max_layer: usize,
    next_node_id: NodeId,
    id_to_node: HashMap<String, NodeId>,
    node_count: usize,
    nodes: Vec<HnswNode>, // All nodes flattened
}

/// Persistent storage for HNSW index
pub struct HnswStorage {
    /// Main database instance
    db: Db,
    /// Tree for storing HNSW index metadata
    index_tree: Tree,
    /// Tree for storing individual nodes
    nodes_tree: Tree,
    /// Tree for storing layer information
    layers_tree: Tree,
}

impl HnswStorage {
    /// Create a new HNSW storage instance
    pub fn new<P: AsRef<Path>>(db_path: P) -> Result<Self> {
        let db = sled::open(db_path)?;
        
        let index_tree = db.open_tree("hnsw_index")?;
        let nodes_tree = db.open_tree("hnsw_nodes")?;
        let layers_tree = db.open_tree("hnsw_layers")?;

        Ok(Self {
            db,
            index_tree,
            nodes_tree,
            layers_tree,
        })
    }

    /// Create an in-memory storage instance (for testing)
    pub fn new_temp() -> Result<Self> {
        let db = sled::Config::new().temporary(true).open()?;
        
        let index_tree = db.open_tree("hnsw_index")?;
        let nodes_tree = db.open_tree("hnsw_nodes")?;
        let layers_tree = db.open_tree("hnsw_layers")?;

        Ok(Self {
            db,
            index_tree,
            nodes_tree,
            layers_tree,
        })
    }

    /// Save the entire HNSW index to storage
    pub fn save_index(&self, index: &HnswIndex) -> Result<()> {
        // Collect all nodes from all layers
        let mut all_nodes = Vec::new();
        let mut seen_nodes = std::collections::HashSet::new();
        
        for layer in &index.layers {
            for node in layer.nodes().values() {
                if !seen_nodes.contains(&node.id) {
                    all_nodes.push(node.clone());
                    seen_nodes.insert(node.id);
                }
            }
        }

        // Create serializable representation
        let serializable = SerializableHnswIndex {
            config: index.config.clone(),
            entry_point: index.entry_point,
            max_layer: index.max_layer,
            next_node_id: index.next_node_id,
            id_to_node: index.id_to_node.clone(),
            node_count: index.node_count,
            nodes: all_nodes,
        };

        // Serialize and save
        let data = bincode::serialize(&serializable)?;
        self.index_tree.insert("main", data)?;
        self.db.flush()?;

        Ok(())
    }

    /// Load the HNSW index from storage
    pub fn load_index(&self) -> Result<Option<HnswIndex>> {
        if let Some(data) = self.index_tree.get("main")? {
            let serializable: SerializableHnswIndex = bincode::deserialize(&data)?;
            
            // Reconstruct the index
            let mut index = HnswIndex::with_config(serializable.config);
            index.entry_point = serializable.entry_point;
            index.max_layer = serializable.max_layer;
            index.next_node_id = serializable.next_node_id;
            index.id_to_node = serializable.id_to_node;
            index.node_count = serializable.node_count;

            // Reconstruct layers
            index.layers.clear();
            for layer_idx in 0..=serializable.max_layer {
                index.layers.push(HnswLayer::with_index(layer_idx));
            }

            // Add nodes to appropriate layers
            for node in serializable.nodes {
                for layer_idx in 0..=node.max_layer {
                    if layer_idx < index.layers.len() {
                        index.layers[layer_idx].add_node(node.clone());
                    }
                }
            }

            Ok(Some(index))
        } else {
            Ok(None)
        }
    }

    /// Save a single node to storage
    pub fn save_node(&self, node: &HnswNode) -> Result<()> {
        let key = node.id.to_be_bytes();
        let data = bincode::serialize(node)?;
        self.nodes_tree.insert(key, data)?;
        Ok(())
    }

    /// Load a single node from storage
    pub fn load_node(&self, node_id: NodeId) -> Result<Option<HnswNode>> {
        let key = node_id.to_be_bytes();
        if let Some(data) = self.nodes_tree.get(key)? {
            let node: HnswNode = bincode::deserialize(&data)?;
            Ok(Some(node))
        } else {
            Ok(None)
        }
    }

    /// Delete a node from storage
    pub fn delete_node(&self, node_id: NodeId) -> Result<bool> {
        let key = node_id.to_be_bytes();
        Ok(self.nodes_tree.remove(key)?.is_some())
    }

    /// Save layer information
    pub fn save_layer_info(&self, layer_idx: usize, node_ids: &[NodeId]) -> Result<()> {
        let key = layer_idx.to_be_bytes();
        let data = bincode::serialize(node_ids)?;
        self.layers_tree.insert(key, data)?;
        Ok(())
    }

    /// Load layer information
    pub fn load_layer_info(&self, layer_idx: usize) -> Result<Option<Vec<NodeId>>> {
        let key = layer_idx.to_be_bytes();
        if let Some(data) = self.layers_tree.get(key)? {
            let node_ids: Vec<NodeId> = bincode::deserialize(&data)?;
            Ok(Some(node_ids))
        } else {
            Ok(None)
        }
    }

    /// Get storage statistics
    pub fn get_stats(&self) -> Result<HnswStorageStats> {
        let index_size = self.calculate_tree_size(&self.index_tree)?;
        let nodes_size = self.calculate_tree_size(&self.nodes_tree)?;
        let layers_size = self.calculate_tree_size(&self.layers_tree)?;
        
        let node_count = self.nodes_tree.len();
        let layer_count = self.layers_tree.len();

        Ok(HnswStorageStats {
            total_size: index_size + nodes_size + layers_size,
            index_size,
            nodes_size,
            layers_size,
            node_count,
            layer_count,
        })
    }

    /// Calculate the approximate size of a tree
    fn calculate_tree_size(&self, tree: &Tree) -> Result<u64> {
        let mut size = 0u64;
        for result in tree.iter() {
            let (key, value) = result?;
            size += key.len() as u64 + value.len() as u64;
        }
        Ok(size)
    }

    /// Compact the storage
    pub fn compact(&self) -> Result<()> {
        self.db.flush()?;
        Ok(())
    }

    /// Clear all HNSW data
    pub fn clear(&self) -> Result<()> {
        self.index_tree.clear()?;
        self.nodes_tree.clear()?;
        self.layers_tree.clear()?;
        self.db.flush()?;
        Ok(())
    }

    /// Export HNSW index to a file
    pub fn export_to_file<P: AsRef<Path>>(&self, path: P, index: &HnswIndex) -> Result<()> {
        let serializable = self.create_serializable_index(index)?;
        let data = bincode::serialize(&serializable)?;
        std::fs::write(path, data)?;
        Ok(())
    }

    /// Import HNSW index from a file
    pub fn import_from_file<P: AsRef<Path>>(&self, path: P) -> Result<HnswIndex> {
        let data = std::fs::read(path)?;
        let serializable: SerializableHnswIndex = bincode::deserialize(&data)?;
        self.reconstruct_index(serializable)
    }

    /// Create a serializable representation of the index
    fn create_serializable_index(&self, index: &HnswIndex) -> Result<SerializableHnswIndex> {
        let mut all_nodes = Vec::new();
        let mut seen_nodes = std::collections::HashSet::new();
        
        for layer in &index.layers {
            for node in layer.nodes().values() {
                if !seen_nodes.contains(&node.id) {
                    all_nodes.push(node.clone());
                    seen_nodes.insert(node.id);
                }
            }
        }

        Ok(SerializableHnswIndex {
            config: index.config.clone(),
            entry_point: index.entry_point,
            max_layer: index.max_layer,
            next_node_id: index.next_node_id,
            id_to_node: index.id_to_node.clone(),
            node_count: index.node_count,
            nodes: all_nodes,
        })
    }

    /// Reconstruct index from serializable representation
    fn reconstruct_index(&self, serializable: SerializableHnswIndex) -> Result<HnswIndex> {
        let mut index = HnswIndex::with_config(serializable.config);
        index.entry_point = serializable.entry_point;
        index.max_layer = serializable.max_layer;
        index.next_node_id = serializable.next_node_id;
        index.id_to_node = serializable.id_to_node;
        index.node_count = serializable.node_count;

        // Reconstruct layers
        index.layers.clear();
        for layer_idx in 0..=serializable.max_layer {
            index.layers.push(HnswLayer::with_index(layer_idx));
        }

        // Add nodes to appropriate layers
        for node in serializable.nodes {
            for layer_idx in 0..=node.max_layer {
                if layer_idx < index.layers.len() {
                    index.layers[layer_idx].add_node(node.clone());
                }
            }
        }

        Ok(index)
    }

    /// Incremental save - only save changed nodes
    pub fn incremental_save(&self, index: &HnswIndex, changed_nodes: &[NodeId]) -> Result<()> {
        // Save only the changed nodes
        for &node_id in changed_nodes {
            if let Some(node) = index.layers[0].get_node(node_id) {
                self.save_node(node)?;
            }
        }

        // Update index metadata
        let metadata = IndexMetadata {
            entry_point: index.entry_point,
            max_layer: index.max_layer,
            next_node_id: index.next_node_id,
            node_count: index.node_count,
        };

        let data = bincode::serialize(&metadata)?;
        self.index_tree.insert("metadata", data)?;
        self.db.flush()?;

        Ok(())
    }

    /// Load index metadata only
    pub fn load_metadata(&self) -> Result<Option<IndexMetadata>> {
        if let Some(data) = self.index_tree.get("metadata")? {
            let metadata: IndexMetadata = bincode::deserialize(&data)?;
            Ok(Some(metadata))
        } else {
            Ok(None)
        }
    }
}

/// HNSW storage statistics
#[derive(Debug, Clone)]
pub struct HnswStorageStats {
    pub total_size: u64,
    pub index_size: u64,
    pub nodes_size: u64,
    pub layers_size: u64,
    pub node_count: usize,
    pub layer_count: usize,
}

/// Index metadata for incremental saves
#[derive(Debug, Serialize, Deserialize)]
pub struct IndexMetadata {
    pub entry_point: Option<NodeId>,
    pub max_layer: usize,
    pub next_node_id: NodeId,
    pub node_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::types::Metric;
    use tempfile::tempdir;

    #[test]
    fn test_storage_creation() {
        let temp_dir = tempdir().unwrap();
        let storage = HnswStorage::new(temp_dir.path().join("test_hnsw")).unwrap();
        
        // Should be able to get stats on empty storage
        let stats = storage.get_stats().unwrap();
        assert_eq!(stats.node_count, 0);
        assert_eq!(stats.layer_count, 0);
    }

    #[test]
    fn test_index_save_load() {
        let temp_dir = tempdir().unwrap();
        let storage = HnswStorage::new(temp_dir.path().join("test_hnsw")).unwrap();
        
        // Create a simple index
        let config = HnswConfig {
            max_connections: 4,
            max_connections_layer0: 8,
            ef_construction: 200,
            ef_search: 50,
            ml: 8.0,
            use_heuristic: true,
            metric: Metric::Cosine,
        };
        
        let index = HnswIndex::with_config(config);
        
        // Save the index
        storage.save_index(&index).unwrap();
        
        // Load the index
        let loaded = storage.load_index().unwrap().unwrap();
        assert_eq!(loaded.config().max_connections, 4);
        assert_eq!(loaded.config().metric, Metric::Cosine);
        assert_eq!(loaded.len(), 0);
    }

    #[test]
    fn test_node_operations() {
        let storage = HnswStorage::new_temp().unwrap();
        
        let node = super::super::HnswNode::new(
            1, 
            "test_vector".to_string(), 
            vec![1.0, 2.0, 3.0], 
            2
        );
        
        // Save node
        storage.save_node(&node).unwrap();
        
        // Load node
        let loaded = storage.load_node(1).unwrap().unwrap();
        assert_eq!(loaded.id, 1);
        assert_eq!(loaded.vector_id, "test_vector");
        assert_eq!(loaded.vector, vec![1.0, 2.0, 3.0]);
        
        // Delete node
        assert!(storage.delete_node(1).unwrap());
        assert!(storage.load_node(1).unwrap().is_none());
    }

    #[test]
    fn test_export_import() {
        let temp_dir = tempdir().unwrap();
        let storage = HnswStorage::new_temp().unwrap();
        
        let index = HnswIndex::new();
        let export_path = temp_dir.path().join("export.hnsw");
        
        // Export
        storage.export_to_file(&export_path, &index).unwrap();
        assert!(export_path.exists());
        
        // Import
        let imported = storage.import_from_file(&export_path).unwrap();
        assert_eq!(imported.len(), index.len());
    }
}