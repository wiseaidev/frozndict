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


def test_delete_returns_copy_without_requested_key():
    original = frozendict(a=1, b=2)

    result = original.delete("a")

    assert result == frozendict(b=2)
    assert original == frozendict(a=1, b=2)
    assert result is not original


def test_delete_missing_key_returns_equal_copy():
    original = frozendict(a=1)

    result = original.delete("missing")

    assert result == original
    assert result is not original


def test_delete_rejects_unhashable_key():
    original = frozendict(a=1)

    with pytest.raises(TypeError):
        original.delete([])


def test_delete_uses_python_key_equality():
    original = frozendict({1: "integer", "1": "string"})

    result = original.delete(True)

    assert result == frozendict({"1": "string"})
    assert original[1] == "integer"
