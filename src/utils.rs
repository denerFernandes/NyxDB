//! Utility functions for vector operations, normalization, and distance calculations

use crate::types::{Metric, NyxError, Result};

/// Normalize a vector to unit length for cosine similarity
pub fn normalize_vector(vector: &[f32]) -> Result<Vec<f32>> {
    if vector.is_empty() {
        return Err(NyxError::EmptyVector);
    }

    let magnitude = vector_magnitude(vector);
    
    // Handle zero vectors
    if magnitude == 0.0 {
        return Ok(vec![0.0; vector.len()]);
    }

    Ok(vector.iter().map(|&x| x / magnitude).collect())
}

/// Calculate distance between two vectors based on the metric
pub fn distance(a: &[f32], b: &[f32], metric: Metric) -> f32 {
    match metric {
        Metric::Cosine => {
            // For cosine, we return 1 - similarity to get distance
            1.0 - cosine_similarity(a, b)
        }
        Metric::Euclidean => {
            euclidean_distance(a, b)
        }
    }
}
#[inline]
pub fn vector_magnitude(vector: &[f32]) -> f32 {
    vector.iter().map(|&x| x * x).sum::<f32>().sqrt()
}

/// Calculate cosine similarity between two normalized vectors
/// Returns a value between -1.0 and 1.0, where 1.0 means identical vectors
pub fn cosine_similarity(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return 0.0;
    }

    dot_product(a, b)
}

/// Calculate euclidean distance between two vectors
/// Returns a value >= 0.0, where 0.0 means identical vectors
pub fn euclidean_distance(a: &[f32], b: &[f32]) -> f32 {
    if a.len() != b.len() {
        return f32::INFINITY;
    }

    a.iter()
        .zip(b.iter())
        .map(|(&x, &y)| {
            let diff = x - y;
            diff * diff
        })
        .sum::<f32>()
        .sqrt()
}

/// Calculate dot product of two vectors
#[inline]
pub fn dot_product(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b.iter()).map(|(&x, &y)| x * y).sum()
}

/// Calculate similarity score based on the specified metric
pub fn calculate_similarity(a: &[f32], b: &[f32], metric: Metric) -> f32 {
    match metric {
        Metric::Cosine => cosine_similarity(a, b),
        Metric::Euclidean => {
            // Convert distance to similarity (invert and normalize)
            let distance = euclidean_distance(a, b);
            if distance == 0.0 {
                1.0
            } else {
                1.0 / (1.0 + distance)
            }
        }
    }
}

/// Optimized dot product using SIMD when available (x86_64)
#[cfg(target_arch = "x86_64")]
pub fn dot_product_simd(a: &[f32], b: &[f32]) -> f32 {
    use wide::f32x8;
    
    if a.len() != b.len() {
        return 0.0;
    }
    
    // For very small vectors, use regular dot product
    if a.len() < 16 {
        return dot_product(a, b);
    }

    let mut sum = f32x8::ZERO;
    let chunks = a.len() / 8;
    
    // Process 8 elements at a time with better loop unrolling
    let mut i = 0;
    while i + 1 < chunks {
        let start1 = i * 8;
        let start2 = (i + 1) * 8;
        
        let a_chunk1 = f32x8::from(&a[start1..start1 + 8]);
        let b_chunk1 = f32x8::from(&b[start1..start1 + 8]);
        let a_chunk2 = f32x8::from(&a[start2..start2 + 8]);
        let b_chunk2 = f32x8::from(&b[start2..start2 + 8]);
        
        sum += a_chunk1 * b_chunk1 + a_chunk2 * b_chunk2;
        i += 2;
    }
    
    // Handle remaining chunk if odd number of chunks
    if i < chunks {
        let start = i * 8;
        let a_chunk = f32x8::from(&a[start..start + 8]);
        let b_chunk = f32x8::from(&b[start..start + 8]);
        sum += a_chunk * b_chunk;
    }
    
    let mut result = sum.to_array().iter().sum::<f32>();
    
    // Handle remaining elements (less than 8)
    let remainder_start = chunks * 8;
    for i in remainder_start..a.len() {
        result += a[i] * b[i];
    }
    
    result
}

/// Fallback dot product for non-x86_64 architectures
#[cfg(not(target_arch = "x86_64"))]
pub fn dot_product_simd(a: &[f32], b: &[f32]) -> f32 {
    dot_product(a, b)
}

/// Validate vector dimensions match
pub fn validate_dimensions(a: &[f32], b: &[f32]) -> Result<()> {
    if a.len() != b.len() {
        return Err(NyxError::InvalidDimension {
            expected: a.len(),
            actual: b.len(),
        });
    }
    Ok(())
}

/// Validate that a vector is not empty and has valid values
pub fn validate_vector(vector: &[f32]) -> Result<()> {
    if vector.is_empty() {
        return Err(NyxError::EmptyVector);
    }

    // Check for NaN or infinite values
    for &value in vector {
        if !value.is_finite() {
            return Err(NyxError::InvalidConfig {
                message: "Vector contains NaN or infinite values".to_string(),
            });
        }
    }

    Ok(())
}

/// Serialize vector data to bytes using bincode
pub fn serialize_vector(vector: &[f32]) -> Result<Vec<u8>> {
    bincode::serialize(vector).map_err(NyxError::from)
}

/// Deserialize vector data from bytes using bincode
pub fn deserialize_vector(data: &[u8]) -> Result<Vec<f32>> {
    bincode::deserialize(data).map_err(NyxError::from)
}

/// Calculate memory usage of a vector in bytes
pub fn vector_memory_size(vector: &[f32]) -> usize {
    std::mem::size_of_val(vector)
}

/// Generate a unique ID using UUID v4
pub fn generate_id() -> String {
    uuid::Uuid::new_v4().to_string()
}

/// Batch normalize multiple vectors efficiently
pub fn batch_normalize(vectors: &[Vec<f32>]) -> Result<Vec<Vec<f32>>> {
    use rayon::prelude::*;
    
    if vectors.is_empty() {
        return Ok(Vec::new());
    }
    
    // Use parallel processing for large batches
    if vectors.len() > 100 {
        vectors
            .par_iter()
            .map(|v| normalize_vector(v))
            .collect()
    } else {
        vectors
            .iter()
            .map(|v| normalize_vector(v))
            .collect()
    }
}

/// Calculate centroid of multiple vectors
pub fn calculate_centroid(vectors: &[Vec<f32>]) -> Result<Vec<f32>> {
    if vectors.is_empty() {
        return Err(NyxError::EmptyVector);
    }

    let dimension = vectors[0].len();
    
    // Validate all vectors have same dimension
    for vector in vectors {
        if vector.len() != dimension {
            return Err(NyxError::InvalidDimension {
                expected: dimension,
                actual: vector.len(),
            });
        }
    }

    let mut centroid = vec![0.0; dimension];
    let count = vectors.len() as f32;

    for vector in vectors {
        for (i, &value) in vector.iter().enumerate() {
            centroid[i] += value / count;
        }
    }

    Ok(centroid)
}

/// Linear interpolation between two vectors
pub fn lerp_vectors(a: &[f32], b: &[f32], t: f32) -> Result<Vec<f32>> {
    validate_dimensions(a, b)?;
    
    let t = t.clamp(0.0, 1.0);
    let result = a
        .iter()
        .zip(b.iter())
        .map(|(&a_val, &b_val)| a_val + t * (b_val - a_val))
        .collect();
    
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_normalize_vector() {
        let vector = vec![3.0, 4.0];
        let normalized = normalize_vector(&vector).unwrap();
        
        // Should have magnitude 1.0
        let magnitude = vector_magnitude(&normalized);
        assert!((magnitude - 1.0).abs() < 1e-6);
        
        // Check actual values
        assert!((normalized[0] - 0.6).abs() < 1e-6);
        assert!((normalized[1] - 0.8).abs() < 1e-6);
    }

    #[test]
    fn test_cosine_similarity() {
        let a = vec![1.0, 0.0];
        let b = vec![1.0, 0.0];
        let c = vec![0.0, 1.0];
        
        assert!((cosine_similarity(&a, &b) - 1.0).abs() < 1e-6);
        assert!((cosine_similarity(&a, &c) - 0.0).abs() < 1e-6);
    }

    #[test]
    fn test_euclidean_distance() {
        let a = vec![0.0, 0.0];
        let b = vec![3.0, 4.0];
        
        let distance = euclidean_distance(&a, &b);
        assert!((distance - 5.0).abs() < 1e-6);
    }

    #[test]
    fn test_validate_vector() {
        assert!(validate_vector(&[1.0, 2.0, 3.0]).is_ok());
        assert!(validate_vector(&[]).is_err());
        assert!(validate_vector(&[f32::NAN]).is_err());
        assert!(validate_vector(&[f32::INFINITY]).is_err());
    }

    #[test]
    fn test_calculate_centroid() {
        let vectors = vec![
            vec![1.0, 2.0],
            vec![3.0, 4.0],
            vec![5.0, 6.0],
        ];
        
        let centroid = calculate_centroid(&vectors).unwrap();
        assert_eq!(centroid, vec![3.0, 4.0]);
    }

    #[test]
    fn test_lerp_vectors() {
        let a = vec![0.0, 0.0];
        let b = vec![10.0, 20.0];
        
        let result = lerp_vectors(&a, &b, 0.5).unwrap();
        assert_eq!(result, vec![5.0, 10.0]);
    }

    #[test]
    fn test_serialization() {
        let vector = vec![1.0, 2.0, 3.0];
        let serialized = serialize_vector(&vector).unwrap();
        let deserialized = deserialize_vector(&serialized).unwrap();
        
        assert_eq!(vector, deserialized);
    }
}