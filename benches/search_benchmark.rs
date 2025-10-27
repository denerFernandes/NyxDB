use criterion::{black_box, criterion_group, criterion_main, Criterion, BenchmarkId};
use vectra_core::{VectraDB, Metric};
use std::collections::HashMap;

fn generate_random_vector(dim: usize) -> Vec<f32> {
    (0..dim).map(|i| (i as f32 * 0.1) % 1.0).collect()
}

fn setup_database(size: usize, dim: usize) -> VectraDB {
    let mut db = VectraDB::new_temp(Metric::Cosine);
    
    for i in 0..size {
        let vector = generate_random_vector(dim);
        let mut metadata = HashMap::new();
        metadata.insert("index".to_string(), i.to_string());
        metadata.insert("category".to_string(), format!("cat_{}", i % 10));
        
        db.insert_with_metadata(&format!("vec_{}", i), vector, Some(metadata))
            .expect("Failed to insert vector");
    }
    
    db
}

fn bench_search_performance(c: &mut Criterion) {
    let mut group = c.benchmark_group("vector_search");
    
    // Test different database sizes
    for size in [1_000, 10_000, 50_000].iter() {
        let db = setup_database(*size, 128);
        let query = generate_random_vector(128);
        
        group.bench_with_input(
            BenchmarkId::new("search", size),
            size,
            |b, _| {
                b.iter(|| {
                    let results = db.search(black_box(&query), black_box(10))
                        .expect("Search failed");
                    black_box(results);
                });
            },
        );
    }
    
    group.finish();
}

fn bench_insertion_performance(c: &mut Criterion) {
    let mut group = c.benchmark_group("vector_insertion");
    
    for dim in [64, 128, 256, 512].iter() {
        let mut db = VectraDB::new_temp(Metric::Cosine);
        let vector = generate_random_vector(*dim);
        
        group.bench_with_input(
            BenchmarkId::new("insert", dim),
            dim,
            |b, _| {
                let mut counter = 0;
                b.iter(|| {
                    let id = format!("vec_{}", counter);
                    counter += 1;
                    db.insert(black_box(&id), black_box(&vector))
                        .expect("Insert failed");
                });
            },
        );
    }
    
    group.finish();
}

fn bench_batch_operations(c: &mut Criterion) {
    let mut group = c.benchmark_group("batch_operations");
    
    for batch_size in [100, 500, 1000].iter() {
        let mut db = VectraDB::new_temp(Metric::Cosine);
        let mut batch = Vec::new();
        
        for i in 0..*batch_size {
            let vector = generate_random_vector(128);
            let mut metadata = HashMap::new();
            metadata.insert("batch_id".to_string(), i.to_string());
            
            batch.push((format!("batch_vec_{}", i), vector, Some(metadata)));
        }
        
        group.bench_with_input(
            BenchmarkId::new("batch_insert", batch_size),
            batch_size,
            |b, _| {
                b.iter(|| {
                    let batch_clone = batch.clone();
                    db.batch_insert(black_box(batch_clone))
                        .expect("Batch insert failed");
                });
            },
        );
    }
    
    group.finish();
}

fn bench_different_metrics(c: &mut Criterion) {
    let mut group = c.benchmark_group("metric_comparison");
    
    let query = generate_random_vector(128);
    
    for metric in [Metric::Cosine, Metric::Euclidean].iter() {
        let db = {
            let mut db = VectraDB::new_temp(*metric);
            for i in 0..10_000 {
                let vector = generate_random_vector(128);
                db.insert(&format!("vec_{}", i), &vector)
                    .expect("Failed to insert vector");
            }
            db
        };
        
        group.bench_with_input(
            BenchmarkId::new("search", format!("{:?}", metric)),
            metric,
            |b, _| {
                b.iter(|| {
                    let results = db.search(black_box(&query), black_box(10))
                        .expect("Search failed");
                    black_box(results);
                });
            },
        );
    }
    
    group.finish();
}

fn bench_memory_usage(c: &mut Criterion) {
    let mut group = c.benchmark_group("memory_operations");
    
    // Test memory efficiency with different vector dimensions
    for dim in [32, 64, 128, 256, 512, 1024].iter() {
        group.bench_with_input(
            BenchmarkId::new("create_and_populate", dim),
            dim,
            |b, &dim| {
                b.iter(|| {
                    let mut db = VectraDB::new_temp(Metric::Cosine);
                    for i in 0..1000 {
                        let vector = generate_random_vector(dim);
                        db.insert(black_box(&format!("vec_{}", i)), black_box(&vector))
                            .expect("Insert failed");
                    }
                    black_box(db);
                });
            },
        );
    }
    
    group.finish();
}

criterion_group!(
    benches,
    bench_search_performance,
    bench_insertion_performance,
    bench_batch_operations,
    bench_different_metrics,
    bench_memory_usage
);

criterion_main!(benches);