# pylint: disable=missing-function-docstring,unnecessary-dunder-call

# Copyright 2026 Mahmoud Harmouch.
#
# Licensed under the MIT license
# <LICENSE-MIT or http://opensource.org/licenses/MIT>, at your
# option. This file may not be copied, modified, or distributed
# except according to those terms.

import copy
import pickle

import pytest

# pyrefly: ignore [missing-import]
from frozndict import frozendict

DUNDER_NAMES = (
    "__init__",
    "__new__",
    "__getitem__",
    "__setitem__",
    "__delitem__",
    "__setattr__",
    "__delattr__",
    "__hash__",
    "__eq__",
    "__reduce__",
    "__reduce_ex__",
    "__getnewargs__",
    "__getstate__",
    "__dir__",
    "__class__",
)


@pytest.mark.parametrize("name", DUNDER_NAMES)
def test_dunder_attributes_are_hidden_from_instances(name):
    frozen = frozendict(value=1)

    with pytest.raises(AttributeError):
        getattr(frozen, name)


def test_mutation_slots_remain_immutable_when_called_through_type():
    frozen = frozendict(value=1)
    frozen_type = type(frozen)

    with pytest.raises(TypeError):
        frozen_type.__setitem__(frozen, "value", 2)

    with pytest.raises(TypeError):
        frozen_type.__delitem__(frozen, "value")

    assert frozen["value"] == 1


def test_hidden_initializer_cannot_reinitialize_instance():
    frozen = frozendict(value=1)

    with pytest.raises(AttributeError):
        frozen.__init__({"value": 2})

    assert frozen["value"] == 1


def test_type_level_initializer_cannot_change_instance():
    frozen = frozendict(value=1)
    initializer = type(frozen).__dict__.get("__init__")

    if initializer is not None:
        initializer(frozen, {"value": 2})

    assert frozen["value"] == 1


def test_builtin_protocols_continue_to_work_with_hidden_dunders():
    frozen = frozendict(value=1)

    assert len(frozen) == 1
    assert frozen["value"] == 1
    assert "value" in frozen
    assert copy.copy(frozen) is frozen
    assert hash(frozen) == hash(frozendict(value=1))
    assert pickle.loads(pickle.dumps(frozen)) == frozen


def test_dir_remains_unavailable():
    with pytest.raises(AttributeError):
        dir(frozendict(value=1))
