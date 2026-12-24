# VectorCore

**[Compare live search results](https://yeshwanthrajselvaraj.github.io/vectorcore/)** | [Rust index](src/lib.rs) | [Benchmark](src/main.rs) | [Raw data](docs/results.csv)

A dependency-free Rust implementation of a hierarchical navigable small-world graph variant. The lab runs the index in WebAssembly and compares each result with an exhaustive search over the same vectors.

**Try it.** Choose a query and widen the beam from 10 to 160. Inspect the IDs that the graph missed at each setting. The demo reports recall for your query separately from the native benchmark across 200 queries.

## Preview from a fresh clone

Use Git and Python 3.8+ for this local preview. Substitute `python3` or `py` if needed.

```sh
git clone https://github.com/YeshwanthRajSelvaraj/vectorcore.git
cd vectorcore
python -m http.server 8790 --bind 127.0.0.1 --directory docs
```

Open [localhost:8790](http://127.0.0.1:8790/). Choose query 1 and widen the beam. The browser builds its own graph using `vectorcore.wasm`. The native benchmark table is loaded separately from `results.csv`. Allow a few seconds for indexing. Stop the preview with Ctrl+C.

## Architecture

```mermaid
flowchart LR
    V[32-dimensional vectors] --> L[Seeded level assignment]
    L --> G[Greedy upper-layer descent]
    G --> B[Candidate search per layer]
    B --> E[Connect and prune edges]
    E --> I[In-memory graph]
    V --> X[Exact scan oracle]
    I --> R[Graph top ten]
    X --> C[Recall at 10]
    R --> C
```

The sparse upper layers supply an entry point. The base layer uses a min-heap for pending candidates and a bounded max-heap for the best results. The stopping rule compares the next candidate with the worst retained distance.

```mermaid
flowchart TD
    Q[Begin at highest entry point] --> G[Greedy descent]
    G --> F[Pop closest candidate]
    F --> T{Can it improve the beam?}
    T -->|Yes| N[Score unseen neighbors]
    N --> H[Update both heaps]
    H --> F
    T -->|No or exhausted| K[Return best K IDs]
```

## Measurements

10,000 synthetic vectors with 32 uniform coordinates, 200 held-out queries, seed 42. Squared Euclidean distance with f64 accumulation, M = 12, construction breadth 48. Rust 1.100.1 release build on Windows x86-64 GNU, Intel Core i5-1135G7.

| Search breadth | Recall@10 | p50 | p95 | Mean distance evaluations |
| --- | ---: | ---: | ---: | ---: |
| Exact | 100% | 672.30 us | 848.70 us | 10,000 |
| 10 | 60.75% | 44.80 us | 63.30 us | 366.4 |
| 20 | 74.95% | 71.60 us | 106.80 us | 537.2 |
| 40 | 87.30% | 125.60 us | 363.70 us | 835.2 |
| 80 | 94.50% | 222.00 us | 283.10 us | 1,363.8 |
| 160 | 97.65% | 357.70 us | 502.40 us | 2,210.3 |

At width 80, the graph recovered 1,890 of 2,000 exact neighbor IDs at about one third of the median scan time. Timings include per-query allocation and exclude graph construction. The exact baseline uses partial selection followed by sorting the top ten. The p95 ordering at widths 40 and 80 illustrates the noise in one run. These measurements describe the synthetic corpus only.

## Reproduce

```sh
cargo test --locked
cargo run --release --locked
```

If the Windows GNU toolchain reports missing startup objects such as `crt2.o`, use the Rust toolchain's bundled linker libraries for this PowerShell session. This assumes the `stable-gnu` toolchain is installed via rustup.

```powershell
$env:Path = "$HOME\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained;$env:Path"
$env:RUSTFLAGS = "-C link-self-contained=yes"
cargo +stable-gnu test --locked
```

The CLI emits CSV on stdout. Tests cover empty input, duplicate vectors, stable tie breaking, nonfinite input, graph degree bounds and agreement with the oracle on a grid.

```sh
rustup target add wasm32-unknown-unknown
cargo build --release --lib --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/vectorcore.wasm docs/
python -m http.server 8790 --bind 127.0.0.1 --directory docs
```

Open [localhost:8790](http://127.0.0.1:8790). The graph builds locally in chunks.

## Trade-offs

This variant prunes by distance without the full HNSW neighbor diversity heuristic. Reciprocal pruning can leave asymmetric edges and poorly connected regions. Approximate search can miss neighbors even at high breadth. Each layer search allocates a visited bitmap proportional to the corpus. The index supports insertion and lookup in memory, with no deletion, persistence or concurrent updates.

---

If you find this project useful, please consider giving it a ⭐ star!
