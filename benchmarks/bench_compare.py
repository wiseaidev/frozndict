#!/usr/bin/env python3
"""
bench_compare.py: Cross-library micro-benchmark comparison.

Compares:
  - Python built-in dict
  - frozendict (C extension)
  - immutables.Map (Rust-backed)
  - frozndict (our Rust via PyO3)

Usage:
  pip install frozendict immutables frozndict
  python benchmarks/bench_compare.py
"""
from __future__ import annotations

import builtins
import copy
import sys
import timeit
from itertools import cycle
from statistics import median
from typing import Any

N = 1000
REPEAT = 7
NUMBER = 5000

DATA: dict[str, Any] = {str(i): i for i in range(N)}
KEYS = list(DATA.keys())

results: dict[str, dict[str, float | None]] = {}


def bench(stmt: str, setup: str = "", globals_: dict | None = None) -> float:
    g = globals_ or {}
    times = timeit.repeat(stmt, setup=setup, repeat=REPEAT, number=NUMBER, globals=g)
    return median(times) / NUMBER


def rotating(keys):
    """Cycle through keys so each lookup gets the next key."""
    return cycle(keys)


def fresh_copies(key: str, count: int) -> list[str]:
    """Return equal copies of key stored as distinct string objects."""
    return [key.encode().decode() for _ in range(count)]


FRESH_KEYS = fresh_copies("500", N)

py_dict = dict(DATA)

py_dict_equal = dict(DATA)
py_dict_reordered = dict(reversed(list(DATA.items())))

results["Python dict"] = {
    "Construction": bench("dict(DATA)", globals_={"DATA": DATA}),
    "Clone O(1)": bench("d.copy()", globals_={"d": py_dict}),
    "Equality": bench(
        "d == d_equal", globals_={"d": py_dict, "d_equal": py_dict_equal}
    ),
    "Equality reordered": bench(
        "d == d_reordered", globals_={"d": py_dict, "d_reordered": py_dict_reordered}
    ),
    "Identity equality": bench("d == d", globals_={"d": py_dict}),
    "Iteration": bench("list(d)", globals_={"d": py_dict}),
    "copy.copy()": bench("copy.copy(d)", globals_={"d": py_dict, "copy": copy}),
    "hash()": None,  # dict is not hashable
    "Lookup": bench("d['500']", globals_={"d": py_dict}),
    "Lookup mixed keys": bench(
        "d[next(mixed)]",
        globals_={"d": py_dict, "mixed": rotating(KEYS)},
    ),
    "Lookup equal new str": bench(
        "d[next(fresh)]",
        globals_={"d": py_dict, "fresh": rotating(FRESH_KEYS)},
    ),
}

try:
    from frozendict import frozendict as FD_C

    fd_c = FD_C(DATA)
    fd_c_equal = FD_C(dict(DATA))
    fd_c_reordered = FD_C(dict(reversed(list(DATA.items()))))
    results["frozendict (C)"] = {
        "Construction": bench("FD_C(DATA)", globals_={"FD_C": FD_C, "DATA": DATA}),
        "Clone O(1)": bench("fd.copy()", globals_={"fd": fd_c}),
        "Equality": bench(
            "fd == fd_equal", globals_={"fd": fd_c, "fd_equal": fd_c_equal}
        ),
        "Equality reordered": bench(
            "fd == fd_reordered", globals_={"fd": fd_c, "fd_reordered": fd_c_reordered}
        ),
        "Identity equality": bench("fd == fd", globals_={"fd": fd_c}),
        "Iteration": bench("list(fd)", globals_={"fd": fd_c}),
        "copy.copy()": bench("copy.copy(fd)", globals_={"fd": fd_c, "copy": copy}),
        "hash()": bench("hash(fd)", globals_={"fd": fd_c}),
        "Lookup": bench("fd['500']", globals_={"fd": fd_c}),
        "Lookup mixed keys": bench(
            "fd[next(mixed)]",
            globals_={"fd": fd_c, "mixed": rotating(KEYS)},
        ),
        "Lookup equal new str": bench(
            "fd[next(fresh)]",
            globals_={"fd": fd_c, "fresh": rotating(FRESH_KEYS)},
        ),
    }
except ImportError:
    results["frozendict (C)"] = {}
    print("  [skipped] frozendict not installed", file=sys.stderr)

try:
    py_frozendict: Any = vars(builtins)["frozendict"]
    py315_dict = py_frozendict(DATA)
    py315_equal = py_frozendict(dict(DATA))
    py315_reordered = py_frozendict(dict(reversed(list(DATA.items()))))

    results["Python3.15 frozendict"] = {
        "Construction": bench(
            "frozendict(DATA)", globals_={"frozendict": py_frozendict, "DATA": DATA}
        ),
        "Clone O(1)": bench("fd315.copy()", globals_={"fd315": py315_dict}),
        "Equality": bench(
            "fd315 == fd_equal", globals_={"fd315": py315_dict, "fd_equal": py315_equal}
        ),
        "Equality reordered": bench(
            "fd315 == fd_reordered",
            globals_={"fd315": py315_dict, "fd_reordered": py315_reordered},
        ),
        "Identity equality": bench("fd315 == fd315", globals_={"fd315": py315_dict}),
        "Iteration": bench("list(fd315)", globals_={"fd315": py315_dict}),
        "copy.copy()": bench(
            "copy.copy(fd315)", globals_={"fd315": py315_dict, "copy": copy}
        ),
        "hash()": bench("hash(fd315)", globals_={"fd315": py315_dict}),
        "Lookup": bench("fd315['500']", globals_={"fd315": py315_dict}),
        "Lookup mixed keys": bench(
            "fd315[next(mixed)]",
            globals_={"fd315": py315_dict, "mixed": rotating(KEYS)},
        ),
        "Lookup equal new str": bench(
            "fd315[next(fresh)]",
            globals_={"fd315": py315_dict, "fresh": rotating(FRESH_KEYS)},
        ),
    }

except (AttributeError, ImportError, KeyError) as err:
    print(err)
    results["frozendict (Python3.15)"] = {}
    print("  [skipped] Your Python version is below 3.15.", file=sys.stderr)

try:
    from immutables import Map as IMap

    im = IMap(DATA)
    im_equal = IMap(dict(DATA))
    im_reordered = IMap(dict(reversed(list(DATA.items()))))
    results["immutables.Map"] = {
        "Construction": bench("IMap(DATA)", globals_={"IMap": IMap, "DATA": DATA}),
        "Clone O(1)": bench("copy.copy(m)", globals_={"m": im, "copy": copy}),
        "Equality": bench("m == m_equal", globals_={"m": im, "m_equal": im_equal}),
        "Equality reordered": bench(
            "m == m_reordered", globals_={"m": im, "m_reordered": im_reordered}
        ),
        "Identity equality": bench("m == m", globals_={"m": im}),
        "Iteration": bench("list(m.keys())", globals_={"m": im}),
        "copy.copy()": bench("copy.copy(m)", globals_={"m": im, "copy": copy}),
        "hash()": bench("hash(m)", globals_={"m": im}),
        "Lookup": bench("m['500']", globals_={"m": im}),
        "Lookup mixed keys": bench(
            "m[next(mixed)]",
            globals_={"m": im, "mixed": rotating(KEYS)},
        ),
        "Lookup equal new str": bench(
            "m[next(fresh)]",
            globals_={"m": im, "fresh": rotating(FRESH_KEYS)},
        ),
    }
except ImportError:
    results["immutables.Map"] = {}
    print("  [skipped] immutables not installed", file=sys.stderr)

try:
    from frozndict import frozendict as FD_RS

    fd_rs = FD_RS(DATA)
    fd_rs_equal = FD_RS(dict(DATA))
    fd_rs_reordered = FD_RS(dict(reversed(list(DATA.items()))))
    results["frozndict 🧊"] = {
        "Construction": bench("FD_RS(DATA)", globals_={"FD_RS": FD_RS, "DATA": DATA}),
        "Clone O(1)": bench("fd.copy()", globals_={"fd": fd_rs}),
        "Equality": bench(
            "fd == fd_equal", globals_={"fd": fd_rs, "fd_equal": fd_rs_equal}
        ),
        "Equality reordered": bench(
            "fd == fd_reordered",
            globals_={"fd": fd_rs, "fd_reordered": fd_rs_reordered},
        ),
        "Identity equality": bench("fd == fd", globals_={"fd": fd_rs}),
        "Iteration": bench("list(fd)", globals_={"fd": fd_rs}),
        "copy.copy()": bench("copy.copy(fd)", globals_={"fd": fd_rs, "copy": copy}),
        "hash()": bench("hash(fd)", globals_={"fd": fd_rs}),
        "Lookup": bench("fd['500']", globals_={"fd": fd_rs}),
        "Lookup mixed keys": bench(
            "fd[next(mixed)]",
            globals_={"fd": fd_rs, "mixed": rotating(KEYS)},
        ),
        "Lookup equal new str": bench(
            "fd[next(fresh)]",
            globals_={"fd": fd_rs, "fresh": rotating(FRESH_KEYS)},
        ),
    }
except ImportError as err:
    print(err)
    results["frozndict 🧊"] = {}
    print("  [skipped] frozndict not installed", file=sys.stderr)


def fmt(v: float | None) -> str:
    if v is None:
        return "N/A"
    if v < 1e-6:
        return f"{v * 1e9:.2f} ns"
    if v < 1e-3:
        return f"{v * 1e6:.2f} µs"
    return f"{v * 1e3:.2f} ms"


OPS = [
    "Construction",
    "Clone O(1)",
    "Equality",
    "Equality reordered",
    "Identity equality",
    "Iteration",
    "copy.copy()",
    "hash()",
    "Lookup",
    "Lookup mixed keys",
    "Lookup equal new str",
]
LIBS = list(results.keys())


def trophy(op: str) -> str:
    """Return the library name with the best (lowest) time for `op`."""
    best_lib = None
    best_t = float("inf")
    for lib, rr in results.items():
        t = rr.get(op)
        if t is not None and t < best_t:
            best_t = t
            best_lib = lib
    return best_lib or ""


print(f"\n### Performance: {N}-element dictionary (smaller is better)\n")
HEADER = "| Operation" + "".join(f" | {lib}" for lib in LIBS) + " |"
SEP = "|" + "|".join(["-" * (len(s) + 2) for s in ["Operation"] + LIBS]) + "|"
print(HEADER)
print(SEP)

for op in OPS:
    winner = trophy(op)
    row = f"| {op}"
    for lib in LIBS:
        t = results[lib].get(op)
        cell = fmt(t)
        if lib == winner and t is not None:
            cell += " 🏆"
        row += f" | {cell}"
    row += " |"
    print(row)

print()
print(f"Benchmarked with `timeit` (median of {REPEAT} runs × {NUMBER:,} iterations).")
print(f"N = {N}, Python {sys.version.split()[0]}")
