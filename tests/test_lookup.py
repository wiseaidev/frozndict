# pylint: disable=missing-function-docstring

# Copyright 2026 Mahmoud Harmouch.
#
# Licensed under the MIT license
# <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
# option. This file may not be copied, modified, or distributed
# except according to those terms.

import pytest

# pyrefly: ignore [missing-import]
from frozndict import frozendict

SIZE = 1000


def fresh(key):
    """Return an equal copy of key stored as a distinct string object."""
    copy = key.encode().decode()
    assert copy == key
    assert copy is not key
    return copy


@pytest.fixture
def keys():
    return [f"key_{i:04}" for i in range(SIZE)]


@pytest.fixture
def fd(keys):
    return frozendict({k: i for i, k in enumerate(keys)})


def test_repeated_lookup_of_same_key_object(fd, keys):
    key = keys[SIZE // 2]
    for _ in range(3):
        assert fd[key] == SIZE // 2


def test_rotating_lookups_over_all_keys(fd, keys):
    for _ in range(2):
        for i, key in enumerate(keys):
            assert fd[key] == i


def test_alternating_two_keys(fd, keys):
    a, b = keys[10], keys[900]
    for _ in range(5):
        assert fd[a] == 10
        assert fd[b] == 900


def test_equal_but_distinct_string_objects(fd, keys):
    for i in (0, 1, SIZE // 2, SIZE - 1):
        key = keys[i]
        assert fd[key] == i
        assert fd[fresh(key)] == i
        assert fd.get(fresh(key)) == i
        assert fresh(key) in fd


def test_rotating_lookups_with_fresh_string_objects(fd, keys):
    for i, key in enumerate(keys):
        assert fd[fresh(key)] == i


def test_first_lookup_does_not_shadow_other_keys(keys):
    fd = frozendict({k: i for i, k in enumerate(keys)})
    assert fd[keys[0]] == 0
    assert fd[keys[1]] == 1
    assert fd[keys[0]] == 0


def test_missing_keys_between_hits(fd, keys):
    assert fd[keys[5]] == 5
    with pytest.raises(KeyError):
        _ = fd[fresh("key_9999")]
    assert fd.get(fresh("missing")) is None
    assert fd[fresh(keys[5])] == 5


def test_non_string_keys_mixed_with_string_keys():
    fd = frozendict({"alpha": 1, 2: "two", (3, 4): "tuple"})
    assert fd["alpha"] == 1
    assert fd[2] == "two"
    assert fd[(3, 4)] == "tuple"
    assert fd[fresh("alpha")] == 1
    assert fd[2] == "two"


# Copyright 2026 Mahmoud Harmouch.
#
# Licensed under the MIT license
# <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
# option. This file may not be copied, modified, or distributed
# except according to those terms.
