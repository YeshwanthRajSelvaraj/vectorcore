use std::hint::black_box;
use std::time::Instant;
use vectorcore::vector;
use vectorcore::Index;
fn main() {
    let mut seed = 42;
    let mut idx = Index::<32>::new(12);
    let build = Instant::now();
    for _ in 0..10000 {
        idx.insert(vector(&mut seed));
    }
    eprintln!("build: {:?}", build.elapsed());
    let queries: Vec<_> = (0..200).map(|_| vector(&mut seed)).collect();
    let truth: Vec<_> = queries.iter().map(|q| idx.exact(q, 10)).collect();
    println!("method,recall_pct,p50_us,p95_us,mean_distances");
    for ef in [0, 10, 20, 40, 80, 160] {
        let mut ns = vec![];
        let mut correct = 0;
        let mut evals = 0;
        for (q, expected) in queries.iter().zip(&truth) {
            let start = Instant::now();
            let (ids, cost) = if ef == 0 {
                (idx.exact(black_box(q), 10), 10000)
            } else {
                let r = idx.search(black_box(q), 10, ef);
                (r.ids, r.distances_evaluated)
            };
            ns.push(start.elapsed().as_nanos());
            correct += ids.iter().filter(|id| expected.contains(id)).count();
            evals += cost;
        }
        ns.sort();
        println!(
            "{},{:.2},{:.2},{:.2},{:.1}",
            if ef == 0 {
                "exact".into()
            } else {
                ef.to_string()
            },
            correct as f64 / 20.,
            ns[99] as f64 / 1000.,
            ns[189] as f64 / 1000.,
            evals as f64 / 200.
        );
    }
}
