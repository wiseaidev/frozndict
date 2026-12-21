=======
History
=======

2.3.0 (2026-12-21)
------------------
* **Deep immutability**: Constructor now recursively freezes built-in mutable containers by default:
  * Lists and nested tuples become tuples
  * Dictionaries become :class:`FrozenDict`
  * Sets become frozensets
  * Bytearrays and memoryviews become bytes
  * Pass ``deep=False`` to bypass deep immutability
  * Cyclic built-in container graphs raise ``ValueError``
  * Preserves object identity for shared containers
* **String lookup cache optimization**: Cache now uses pointer identity and automatically disables when distinct keys are observed
* **Identity equality optimization**: Added first-entry identity check before comparing cached sequences
* **New method**: ``delete(key)`` returns a copy without the requested key
* **Dunder attribute privacy**: ``__getattribute__`` raises ``AttributeError`` for dunder names while preserving type slots for operators and pickle
* **Performance optimizations for deeply frozen objects**:
  * ``from_owned_dict`` wraps owned dicts without copying entries
  * ``__reversed__`` uses CPython's dictionary iterator directly
  * ``__reduce__`` uses CPython's dict copy for pickle
  * ``fromkeys`` uses CPython's fromkeys with auto-freeze
  * Merge and union operations reuse existing frozen storage when possible
* **Python 3.15+**: Minimum Python version raised to 3.15
* **Test coverage**: Added comprehensive deep immutability, delete, and dunder privacy tests

2.2.0 (2026-12-19)
------------------
* :class:`FrozenKeysView` and :class:`FrozenItemsView` support full set algebra: ``&``, ``|``, ``-``, ``^``, and ``isdisjoint``.
* ``copy.copy()`` and ``copy.deepcopy()`` work correctly (O(1), return self).
* Pickle is fully supported across all protocols 0-5.
* :class:`FrozenDict` is registered as a :class:`collections.abc.Mapping`.
* :class:`FrozenDict` supports subclassing for polymorphism.
* ``FrozenDict[str, int]`` generic subscript syntax is supported.
* ``__reversed__`` is implemented.
* Insertion order is preserved exactly as in CPython ``dict`` (Python 3.7+).
* ``|`` and ``__ror__`` are supported; ``|=`` falls back to ``__or__``.

2.1.1 (2026-09-19)
------------------

* **Modular Architecture**: Refactored core Rust map into a cleaner, multi-module structure.
* **Full Python API Parity**:
  * Added `fromkeys` support.
  * Added mutation guard stubs (`update`, `clear`, `pop`, etc.) to strictly raise `TypeError`.
  * Implemented `__class_getitem__` support to return `None` or `types.GenericAlias`.
* **View Improvements**: Fixed `isdisjoint` and set operators (`&`, `|`, `-`, `^`) for views.
* **Correctness**: Ensured order-independent deep equality (`__eq__`) and fixed edge cases causing test failures.

2.1.0 (2026-07-13)
------------------

* **Insertion ordering**: keys, values, and items now iterate in
  first-insertion order, matching CPython ``dict`` (Python 3.7+).
* **View types with set algebra**: ``keys()`` and ``items()`` return
  ``FrozenKeysView`` / ``FrozenItemsView`` with ``&``, ``|``, ``-``,
  ``^``, and ``isdisjoint``; ``values()`` returns ``FrozenValuesView``.
* **Pickle**: full support for all protocols 0-5 via
  ``__reduce__`` + ``copyreg.dispatch_table``.
* **copy / deepcopy**: ``copy.copy()`` and ``copy.deepcopy()`` work
  in O(1) (immutable-object semantics, same as ``frozenset``).
* **Mapping ABC**: ``isinstance(fd, collections.abc.Mapping)`` is
  ``True``; all view types are registered too.
* **Subclassing**: ``FrozenDict`` can be subclassed from Python for
  polymorphism; ``__init_subclass__`` hook is provided.
* **Generic subscript**: ``frozendict[str, int]`` returns a
  ``types.GenericAlias``.
* **Reversed iteration**: ``reversed(fd)`` is supported.
* **``|`` / ``__ror__``**: ``dict | frozendict`` and ``frozendict | dict``
  both work; ``fd |= other`` rebinds via ``__or__``.
* **Arc inner**: all views share a single ``Arc<FrozenDictInner>``
  so ``keys()``, ``values()``, ``items()`` are O(1) with no copy.
* **O(1) ``__hash__``**: pre-computed at construction; order-independent.
* **O(1) short-circuit ``__eq__``**: hash mismatch exits without scan.

2.0.0 (2026-07-11)
------------------

* Complete rewrite in Rust with PyO3 / maturin.
* Added: O(1) cached hashing, ``fromkeys``, ``pretty_repr``, ``__or__`` merge.
* Strictly immutable: enforced at the Rust level.

1.0.0 (2022-03-21)
------------------

* First release on PyPI.
