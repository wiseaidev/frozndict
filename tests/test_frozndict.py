# Copyright 2026 Mahmoud Harmouch.
#
# Licensed under the MIT license
# <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
# option. This file may not be copied, modified, or distributed
# except according to those terms.
# pylint: disable=missing-function-docstring,redefined-outer-name

import copy
from operator import ior

import pytest

# pyrefly: ignore [missing-import]
from frozndict import __version__, frozendict


def test_version():
    assert __version__ == "2.2.1"


@pytest.fixture
def frozen_empty_dict():
    return frozendict()


@pytest.fixture
def frozen_dict():
    return frozendict.fromkeys(("foo",), 1)


def test_empty_dict(frozen_empty_dict):
    assert frozen_empty_dict == frozendict({}) == frozendict([]) == frozendict({}, **{})


def test_vars(frozen_dict):
    with pytest.raises(TypeError):
        vars(frozen_dict)


def test_copy(frozen_dict):
    assert frozen_dict.copy() == frozen_dict


def test_immutable_copies_return_self(frozen_dict):
    assert frozen_dict.copy() is frozen_dict
    assert copy.copy(frozen_dict) is frozen_dict
    assert copy.deepcopy(frozen_dict) is not frozen_dict


def test__dir(frozen_dict):
    with pytest.raises(AttributeError):
        dir(frozen_dict)


def test__del(frozen_dict):
    with pytest.raises(TypeError):
        del frozen_dict.foo


def test__delitem(frozen_dict):
    with pytest.raises(TypeError):
        del frozen_dict["foo"]


def test_setattr(frozen_dict):
    with pytest.raises(TypeError):
        frozen_dict.foo = 2


def test_setitem(frozen_dict):
    with pytest.raises(TypeError):
        frozen_dict["foo"] = 2


def test_pop(frozen_dict):
    with pytest.raises(TypeError):
        frozen_dict.pop()


def test__update(frozen_dict):
    with pytest.raises(TypeError):
        frozen_dict.update()


def test__clear(frozen_dict):
    with pytest.raises(TypeError):
        frozen_dict.clear()


def test__setdefault(frozen_dict):
    with pytest.raises(TypeError):
        frozen_dict.setdefault("foo")


def test_creation_inception(frozen_dict):
    frozen_dict = frozendict(frozen_dict)
    assert len(frozen_dict) == 1
    assert frozen_dict["foo"] == 1


def test_constructor_copies_mutable_dict_source():
    source = {"key": 1}
    frozen = frozendict(source)
    source["key"] = 2
    source["new"] = 3
    assert dict(frozen.items()) == {"key": 1}


def test_equal_distinct_maps_and_insertion_order():
    first = frozendict([("a", 1), ("b", 2)])
    second = frozendict([("b", 2), ("a", 1)])
    assert first is not second
    assert first == second
    assert first == {"a": 1, "b": 2}
    assert first != frozendict([("a", 1), ("b", 3)])


def test_duplicate_equal_keys_keep_first_key_and_last_value():
    class Key:
        def __init__(self, value):
            self.value = value

        def __hash__(self):
            return 1

        def __eq__(self, other):
            return isinstance(other, Key) and self.value == other.value

    first = Key("same")
    duplicate = Key("same")
    collision = Key("different")
    frozen = frozendict(
        [(first, "first"), (collision, "collision"), (duplicate, "last")]
    )

    assert len(frozen) == 2
    assert list(frozen)[0] is first
    assert frozen[first] == "last"
    assert frozen[collision] == "collision"


def test_constructor_deep_freezes_nested_containers():
    frozen = frozendict({"list": [], "dict": {}})

    assert frozen["list"] == ()
    assert frozen["dict"] == frozendict()
    assert hash(frozen) == hash(frozendict(list=(), dict=frozendict()))


def test_or(frozen_dict, frozen_empty_dict):
    result = frozen_dict | frozen_empty_dict
    assert result is not None
    assert result == frozen_dict
    assert result != frozen_empty_dict


def test_ior(frozen_dict, frozen_empty_dict):
    result = ior(frozen_dict, frozen_empty_dict)
    assert result is not None
    assert result == frozen_dict
    assert result != frozen_empty_dict


def test_hash_consistency():
    d1 = frozendict(a=1, b=2)
    d2 = frozendict(b=2, a=1)
    assert hash(d1) == hash(d2)
    assert d1 == d2


def test_equality_checks_simple_values():
    assert frozendict(value=1) != frozendict(value=2)
    assert frozendict(value=1) == {"value": 1}
    assert frozendict(value=1) != {"value": 2}


def test_equal_numeric_keys_with_matching_python_hash():
    result = frozendict([(-1, "first"), (-1.0, "last")])
    assert len(result) == 1
    assert result[-1] == "last"
    assert result[-1.0] == "last"


def test_string_subclasses_keep_custom_hash_behavior():
    hash_calls = []

    class Key(str):
        def __hash__(self):
            hash_calls.append(None)
            return super().__hash__()

    key = Key("key")
    frozen = frozendict([(key, 1)])
    hash_calls.clear()

    assert frozen[key] == 1
    assert frozen[key] == 1
    assert len(hash_calls) == 2


def test_fromkeys():
    d = frozendict.fromkeys(["a", "b"], 69)
    assert d["a"] == 69
    assert d["b"] == 69
    assert len(d) == 2


def test_pretty_repr():
    d = frozendict(a=1)
    assert "a" in d.pretty_repr()


# Copyright 2026 Mahmoud Harmouch.
#
# Licensed under the MIT license
# <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
# option. This file may not be copied, modified, or distributed
# except according to those terms.
