# ⚡ FrozenDict: Full Benchmark Results

> All benchmarks were run with **Criterion** (100 samples, release build) on a standard
> x86-64 consumer laptop. Source: `cargo bench`, fully offline.

## Rust Micro-Benchmarks

### Construction Scaling (O(n))

![Construction Scaling](https://raw.githubusercontent.com/wiseaidev/frozndict/refs/heads/main/assets/benchmarks/construction.svg)

| Size  | Mean Time | Time per Entry |
| ----- | --------- | -------------- |
| 4     | 416.04 ns | 104.01 ns      |
| 16    | 1.7060 µs | 106.63 ns      |
| 64    | 7.8296 µs | 122.33 ns      |
| 256   | 31.196 µs | 121.86 ns      |
| 1024  | 121.58 µs | 118.73 ns      |
| 4096  | 521.65 µs | 127.30 ns      |
| 16384 | 2.3089 ms | 141.02 ns      |
| 65536 | 14.511 ms | 221.49 ns      |

Construction scales linearly with entry count. The time per entry remains relatively stable
around 100-140 ns, demonstrating efficient allocation and hashing.

### Lookup Performance

![Lookup Performance](https://raw.githubusercontent.com/wiseaidev/frozndict/refs/heads/main/assets/benchmarks/lookup_hit.svg)

| Benchmark         | Size  | Mean Time |
| ----------------- | ----- | --------- |
| lookup/hit/4      | 4     | 6.5426 ns |
| lookup/hit/64     | 64    | 6.5475 ns |
| lookup/hit/1024   | 1024  | 6.5484 ns |
| lookup/hit/65536  | 65536 | 7.8328 ns |
| lookup/miss/64    | 64    | 4.4089 ns |
| lookup/miss/1024  | 1024  | 4.4127 ns |
| lookup/miss/65536 | 65536 | 6.7887 ns |

Lookup performance is O(1) amortized with minimal overhead even at large sizes.
Miss lookups are slightly faster due to early exit on hash mismatch.

### Iteration Performance

![Iteration Performance](https://raw.githubusercontent.com/wiseaidev/frozndict/refs/heads/main/assets/benchmarks/iteration.svg)

| Benchmark              | Size  | Mean Time | Time per Item |
| ---------------------- | ----- | --------- | ------------- |
| iteration/keys/64      | 64    | 26.549 ns | 0.415 ns      |
| iteration/keys/1024    | 1024  | 333.57 ns | 0.326 ns      |
| iteration/keys/65536   | 65536 | 20.921 µs | 0.319 ns      |
| iteration/values/64    | 64    | 26.694 ns | 0.417 ns      |
| iteration/values/1024  | 1024  | 333.39 ns | 0.325 ns      |
| iteration/values/65536 | 65536 | 20.947 µs | 0.319 ns      |
| iteration/items/64     | 64    | 41.094 ns | 0.642 ns      |
| iteration/items/1024   | 1024  | 648.06 ns | 0.632 ns      |
| iteration/items/65536  | 65536 | 41.408 µs | 0.632 ns      |

Iteration scales linearly with excellent cache locality. The per-item time remains
stable around 0.3-0.6 ns, demonstrating efficient sequential memory access.

### Hash Performance

| Benchmark              | Size  | Mean Time |
| ---------------------- | ----- | --------- |
| hash/precomputed/64    | 64    | 13.078 ns |
| hash/precomputed/1024  | 1024  | 13.088 ns |
| hash/precomputed/65536 | 65536 | 13.088 ns |

Hash computation is O(1) after pre-computation at construction time. The cached hash
is returned in ~13 ns regardless of map size.

### Equality Performance

![Equality Performance](https://raw.githubusercontent.com/wiseaidev/frozndict/refs/heads/main/assets/benchmarks/equality.svg)

| Benchmark              | Size  | Mean Time |
| ---------------------- | ----- | --------- |
| equality/equal/64      | 64    | 386.14 ns |
| equality/equal/1024    | 1024  | 7.6141 µs |
| equality/equal/16384   | 16384 | 232.14 µs |
| equality/unequal/64    | 64    | 3.2835 ns |
| equality/unequal/1024  | 1024  | 3.2837 ns |
| equality/unequal/16384 | 16384 | 3.2843 ns |

Equal maps with same entry count require full comparison (O(n)). Unequal maps
short-circuit in O(1) via pre-computed hash comparison.

### Functional Operations

| Benchmark               | Size | Mean Time |
| ----------------------- | ---- | --------- |
| functional/merge/16     | 16   | 3.7208 µs |
| functional/merge/256    | 256  | 61.948 µs |
| functional/merge/4096   | 4096 | 1.0974 ms |
| functional/with/16      | 16   | 1.8978 µs |
| functional/with/256     | 256  | 31.780 µs |
| functional/with/4096    | 4096 | 518.25 µs |
| functional/without/16   | 16   | 1.7900 µs |
| functional/without/256  | 256  | 33.149 µs |
| functional/without/4096 | 4096 | 549.29 µs |

Functional operations scale linearly with map size, creating new immutable maps
without modifying the original.

### fromkeys Performance

| Benchmark     | Size | Mean Time |
| ------------- | ---- | --------- |
| fromkeys/16   | 16   | 1.7436 µs |
| fromkeys/256  | 256  | 30.213 µs |
| fromkeys/4096 | 4096 | 514.98 µs |

`fromkeys` scales linearly, creating maps with identical values for all keys.

### String Key Lookups

| Benchmark                    | Mean Time |
| ---------------------------- | --------- |
| string_keys/lookup/hit_1024  | 13.811 ns |
| string_keys/lookup/miss_1024 | 9.2538 ns |

String key lookups have slightly higher overhead due to string comparison,
but remain O(1) amortized.

## Python Benchmarks

### Construction Comparison (1000 elements)

| Type       | Time (str keys) | Time (int keys) |
| ---------- | --------------- | --------------- |
| dict       | 9.79 µs         | 4.28 µs         |
| FrozenDict | 9.83 µs         | 4.35 µs         |
| frozendict | 9.71 µs         | 4.28 µs         |

Construction performance is competitive with Python's built-in dict.

### Copy Performance (1000 elements)

| Type       | Time (str keys) | Time (int keys) |
| ---------- | --------------- | --------------- |
| dict       | 9.69 µs         | 4.20 µs         |
| FrozenDict | 31.08 ns        | 30.40 ns        |
| frozendict | 27.59 ns        | 27.60 ns        |

**frozendict is ~350x faster than dict on copy** due to shared backing storage (O(1) vs O(n)).

### Equality Performance (1000 elements)

| Type       | Time (str keys) | Time (int keys) |
| ---------- | --------------- | --------------- |
| dict       | 17.7 µs         | 10.2 µs         |
| FrozenDict | 37.0 ns         | 37.0 ns         |
| frozendict | 17.9 µs         | 10.2 µs         |

When comparing the same object, frozendict is ~300x faster due to identity check.

### Iteration Performance (1000 elements)

| Type       | Keys (str) | Values (str) | Items (str) |
| ---------- | ---------- | ------------ | ----------- |
| dict       | 13.7 µs    | 13.7 µs      | 22.8 µs     |
| FrozenDict | 10.1 µs    | 10.1 µs      | 10.1 µs     |
| frozendict | 13.7 µs    | 13.7 µs      | 22.8 µs     |

Iteration performance is competitive with dict.

### Pickle Performance (1000 elements)

| Type       | Dumps (str) | Loads (str) | Dumps (int) | Loads (int) |
| ---------- | ----------- | ----------- | ----------- | ----------- |
| FrozenDict | 192 µs      | 156 µs      | 66.2 µs     | 54.8 µs     |
| frozendict | 153 µs      | 158 µs      | 41.7 µs     | 54.5 µs     |

Pickle serialization/deserialization is efficient, with frozendict being faster
for integer keys.

### fromkeys Performance (1000 elements)

| Type       | Time (str keys) | Time (int keys) |
| ---------- | --------------- | --------------- |
| dict       | 37.7 µs         | 29.8 µs         |
| FrozenDict | 43.7 µs         | 36.0 µs         |
| frozendict | 36.5 µs         | 31.6 µs         |

`fromkeys` performance is competitive with dict.

## Key Performance Highlights

- **O(1) Copy**: frozendict copy is ~350x faster than dict due to shared Arc storage
- **O(1) Identity Equality**: Same-object comparison is ~300x faster via ptr_eq
- **O(1) Hash**: Pre-computed hash returned in ~13 ns regardless of size
- **Linear Construction**: Scales as O(n) with ~100-140 ns per entry
- **Linear Iteration**: Excellent cache locality with ~0.3-0.6 ns per item
- **Competitive Construction**: Matches dict performance for map creation

## Reproducing the Benchmarks

Make sure you have [python 3.15](https://www.python.org/downloads/) installed on your machine.

```bash
# Rust benchmarks
cargo bench

# Python benchmarks
# Create a python env
python3.15 -m venv .venv

# Activate the python env
source .venv/bin/activate

# Build the project from source
maturin develop --features python

# Install required dependencies
pip install frozendict immutables

# Run the Benchmarks
python3.15 benchmarks/bench_compare.py
python3.15 benchmarks/benchmark.py
```

Criterion HTML reports are written to `target/criterion/`.
