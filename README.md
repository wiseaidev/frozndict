<div align="center">

# 🧊 FrozenDict

[![frozendict logo](https://raw.githubusercontent.com/wiseaidev/frozndict/refs/heads/main/assets/banner.png)](https://github.com/wiseaidev/frozndict)

[![pre-commit.ci status](https://results.pre-commit.ci/badge/github/wiseaidev/frozndict/main.svg)](https://results.pre-commit.ci/latest/github/wiseaidev/frozndict/main)
[![Crates.io](https://img.shields.io/crates/v/frozendict.svg)](https://crates.io/crates/frozendict)
[![Docs.rs](https://docs.rs/frozendict/badge.svg)](https://docs.rs/frozendict)
[![PyPI](https://img.shields.io/pypi/v/frozndict.svg)](https://pypi.org/project/frozndict)
[![Python](https://img.shields.io/badge/python-3.15+-blue.svg)](https://www.python.org/downloads/)
[![Rust](https://img.shields.io/badge/Rust-1.89%2B-blue.svg)](https://www.rust-lang.org)
[![npm](https://img.shields.io/npm/v/frozendict.svg)](https://www.npmjs.com/package/frozendict)
[![License: MIT](https://img.shields.io/badge/License-MIT-yellow.svg)](https://github.com/wiseaidev/frozndict/blob/main/LICENSE)
[![CI](https://github.com/wiseaidev/frozndict/actions/workflows/ci.yml/badge.svg)](https://github.com/wiseaidev/frozndict/actions/workflows/ci.yml)
[![Maintenance](https://img.shields.io/badge/Maintained%3F-yes-green.svg)](https://github.com/wiseaidev)

> `frozendict` is a state of the art world's most memory-efficient deeply immutable hashmap written in **100% safe Rust**, with native Python and Node.js bindings 🗿.

<div align="center">

|                                                   Construction Scaling                                                    |                                                Lookup Performance                                                 |                                                Iteration Performance                                                |                                               Equality Performance                                                |
| :-----------------------------------------------------------------------------------------------------------------------: | :---------------------------------------------------------------------------------------------------------------: | :-----------------------------------------------------------------------------------------------------------------: | :---------------------------------------------------------------------------------------------------------------: |
| ![Construction](https://raw.githubusercontent.com/wiseaidev/frozndict/refs/heads/main/assets/benchmarks/construction.svg) | ![Lookup](https://raw.githubusercontent.com/wiseaidev/frozndict/refs/heads/main/assets/benchmarks/lookup_hit.svg) | ![Iteration](https://raw.githubusercontent.com/wiseaidev/frozndict/refs/heads/main/assets/benchmarks/iteration.svg) | ![Equality](https://raw.githubusercontent.com/wiseaidev/frozndict/refs/heads/main/assets/benchmarks/equality.svg) |

</div>

</div>

## 🚀 Installation

| Platform          | Command                                                                                 |
| ----------------- | --------------------------------------------------------------------------------------- |
| **Rust library**  | `cargo add frozendict`                                                                  |
| **Python**        | `pip install frozndict`                                                                 |
| **Node.js**       | `npm i frozendict`                                                                      |
| **Debian/Ubuntu** | Download `.deb` from [GitHub Releases](https://github.com/wiseaidev/frozndict/releases) |
| **RHEL/Fedora**   | Download `.rpm` from [GitHub Releases](https://github.com/wiseaidev/frozndict/releases) |

## 🦀 Rust

```toml
[dependencies]
frozendict = "2.3.0"
```

```rust
use frozendict::frozen_map::FrozenMap;

let map: FrozenMap<&str, i32> = FrozenMap::new([("b", 2), ("a", 1)]);
assert_eq!(map["a"], 1);
assert_eq!(map.len(), 2);

let updated = map.with("c", 3);
assert_eq!(updated.len(), 3);

let merged = updated.merge(&FrozenMap::new([("a", 99)]));
assert_eq!(merged["a"], 99);
```

For the full API reference see **[RUST.md](https://github.com/wiseaidev/frozndict/blob/main/RUST.md)**.

## 🐍 Python

```sh
pip install frozndict
```

```python
from frozndict import FrozenDict

d = FrozenDict({"a": 1, "b": 2})
print(d["a"])          # 1
print(hash(d))         # stable integer (pre-computed at construction)

d2 = d | {"c": 3}      # returns a new FrozenDict
print(d2.keys())
```

For full docs see **[PYTHON.md](https://github.com/wiseaidev/frozndict/blob/main/PYTHON.md)**.

## 🟩 Node.js

```sh
npm install frozendict
```

```javascript
const { frozenDict, FrozenDict } = require("frozendict");

const d = frozenDict({ a: 1, b: "hello", c: [1, 2, 3] });
console.log(d.get("a")); // 1
console.log(d.size); // 3
console.log(d.has("z")); // false

const d2 = d.merge({ d: true });
console.log(d2.size); // 4
console.log(d2.toJSON()); // '{"a":1,"b":"hello","c":[1,2,3],"d":true}'
```

For full docs see **[NODE.md](https://github.com/wiseaidev/frozndict/blob/main/NODE.md)**.

## ⚡ Performance

`frozendict` operates at the mathematical speed limits of the hardware, heavily outperforming C counterparts and standard dictionary data structures.

### Key Highlights

- **O(1) Copy**: ~350x faster than dict due to shared Arc storage
- **O(1) Identity Equality**: ~300x faster via ptr_eq
- **O(1) Hash**: Pre-computed hash returned in ~13 ns regardless of size
- **Linear Construction**: Scales as O(n) with ~100-140 ns per entry
- **Linear Iteration**: Excellent cache locality with ~0.3-0.6 ns per item

### Benchmark Results

Refer to [BENCH.md](https://github.com/wiseaidev/frozndict/blob/main/BENCH.md) for full benchmark tables, methodology, and Python comparisons.

## 🔭 Features

| Feature  | Default | Description                              |
| -------- | ------- | ---------------------------------------- |
| `python` | ❌      | Python extension module via PyO3/maturin |
| `node`   | ❌      | Node.js native add-on via napi-rs        |

## 🔒 Safety

This crate uses `#![forbid(unsafe_code)]` in all Rust modules except the Node.js FFI layer, which requires `unsafe` for napi-rs interop. Every other byte of implementation is safe Rust.

## 🤝 Contributions

Contributions are welcome! Refer to [CONTRIBUTING.rst](https://github.com/wiseaidev/frozndict/blob/main/CONTRIBUTING.rst) for guidance on how to contribute to this repo from scratch.

## 📚 Further Reading

- [RUST.md](https://github.com/wiseaidev/frozndict/blob/main/RUST.md): Rust API guide
- [PYTHON.md](https://github.com/wiseaidev/frozndict/blob/main/PYTHON.md): Python bindings guide
- [NODE.md](https://github.com/wiseaidev/frozndict/blob/main/NODE.md): Node.js bindings guide
- [BENCH.md](https://github.com/wiseaidev/frozndict/blob/main/BENCH.md): Full benchmark results
- [PACKAGING.md](https://github.com/wiseaidev/frozndict/blob/main/PACKAGING.md): Debian/RPM packaging
- [Open addressing](https://en.wikipedia.org/wiki/Open_addressing): Hash table fundamentals
- [AHash](https://github.com/tkaitchuck/aHash): the underlying hasher
- [napi-rs](https://napi.rs/): Node.js native bindings framework
- [PyO3](https://pyo3.rs/): Rust-Python interop library

## 📄 License

Licensed under the [MIT License](https://github.com/wiseaidev/frozndict/blob/main/LICENSE).
