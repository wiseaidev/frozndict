# pylint: disable=missing-function-docstring,unnecessary-dunder-call

# Copyright 2026 Mahmoud Harmouch.
#
# Licensed under the MIT license
# <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
# option. This file may not be copied, modified, or distributed
# except according to those terms.

import pytest

# pyrefly: ignore [missing-import]
from frozndict import frozendict


def test_constructor_auto_freezes_nested_builtin_containers_by_default():
    frozen = frozendict({"nums": [1, 2, 3], "tags": {"rust", "python"}})

    assert isinstance(frozen["nums"], tuple)
    assert isinstance(frozen["tags"], frozenset)


def test_deep_freeze_converts_nested_builtin_containers():
    source = {
        "items": [1, {"tags": {"rust", "python"}}],
        "tuple": ([2, 3],),
        "already_frozen": frozendict(value=[4]),
    }

    frozen = frozendict(source, deep=True)

    assert frozen["items"] == (1, frozendict(tags=frozenset({"rust", "python"})))
    assert frozen["tuple"] == ((2, 3),)
    assert frozen["already_frozen"] == frozendict(value=(4,))
    assert hash(frozen)


def test_deep_freeze_blocks_mutation_of_nested_containers():
    frozen = frozendict(
        payload={"items": [1, 2], "tags": {"rust"}},
        deep=True,
    )
    payload = frozen["payload"]

    with pytest.raises(AttributeError):
        payload["items"].append(3)

    with pytest.raises(TypeError):
        payload["items"][0] = 9

    with pytest.raises(AttributeError):
        payload["tags"].add("python")

    with pytest.raises(AttributeError):
        payload.__setitem__("new", 3)

    updated = payload.set("new", 3)

    assert "new" not in payload
    assert updated["new"] == 3


def test_deep_freeze_does_not_retain_mutable_input_containers():
    nested = [1, {"values": [2]}]
    source = {"nested": nested}

    frozen = frozendict(source, deep=True)
    nested[1]["values"].append(3)
    source["other"] = [4]

    assert frozen["nested"] == (1, frozendict(values=(2,)))
    assert "other" not in frozen


def test_deep_freeze_converts_bytearray_and_memoryview_to_bytes():
    value = bytearray(b"frozen")
    view = memoryview(value)

    frozen = frozendict(value=value, view=view, deep=True)
    value[0] = ord("X")

    assert frozen["value"] == b"frozen"
    assert frozen["view"] == b"frozen"


def test_copy_returning_builders_auto_freeze_new_values():
    original = frozendict(base=1)

    set_result = original.set("items", [2, 3])
    merge_result = original.merge({"items": [4, 5]})
    union_result = original | {"items": [6, 7]}

    assert set_result["items"] == (2, 3)
    assert merge_result["items"] == (4, 5)
    assert union_result["items"] == (6, 7)
    assert original == frozendict(base=1)


def test_fromkeys_auto_freezes_shared_mutable_values():
    frozen = frozendict.fromkeys(("first", "second"), [1, 2])

    assert frozen["first"] == (1, 2)
    assert frozen["first"] is frozen["second"]


def test_deep_freeze_applies_to_keyword_values():
    frozen = frozendict(values=[1, {"nested": [2]}], deep=True)

    assert frozen["values"] == (1, frozendict(nested=(2,)))


def test_deep_freeze_applies_when_constructing_from_frozendict():
    original = frozendict(values=[1, {"nested": [2]}])

    frozen = frozendict(original, deep=True)

    assert frozen == frozendict(values=(1, frozendict(nested=(2,))))
    assert frozen is not original


def test_default_construction_refreezes_a_shallow_frozendict():
    shallow = frozendict(values=[1, {"nested": [2]}], deep=False)

    frozen = frozendict(shallow)

    assert frozen["values"] == (1, frozendict(nested=(2,)))


def test_deep_freeze_preserves_repeated_container_identity():
    shared = [1, 2]

    frozen = frozendict(first=shared, second=shared, deep=True)

    assert frozen["first"] is frozen["second"]


def test_shallow_construction_preserves_existing_mutable_value_semantics():
    values = [1]
    frozen = frozendict(values=values, deep=False)

    values.append(2)

    assert frozen["values"] == [1, 2]


def test_deep_freeze_rejects_self_referential_list():
    values = []
    values.append(values)

    with pytest.raises(ValueError, match="cyclic container graphs"):
        frozendict({"values": values}, deep=True)


def test_deep_freeze_rejects_self_referential_mapping():
    source = {}
    source["self"] = source

    with pytest.raises(ValueError, match="cyclic container graphs"):
        frozendict(source, deep=True)


def test_deep_freeze_rejects_mutual_container_cycles():
    first = []
    second = {"first": first}
    first.append(second)

    with pytest.raises(ValueError, match="cyclic container graphs"):
        frozendict(value=first, deep=True)


def test_deep_freeze_accepts_empty_containers():
    frozen = frozendict({"list": [], "dict": {}, "set": set()}, deep=True)

    assert frozen == frozendict(list=(), dict=frozendict(), set=frozenset())
