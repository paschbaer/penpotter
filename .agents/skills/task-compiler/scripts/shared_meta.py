#!/usr/bin/env python3
"""Value helpers shared by the compiler and the preflight.

This module holds the range rule in exactly one place. Two copies of it were
free to drift, so a wave row of ``T010–T013`` and a dependency of
``T010–T013`` could have expanded to different id sets.
"""
from __future__ import annotations

import re

RANGE_RE = re.compile(r'\s*(T\d+)\s*[–\-—]\s*(T\d+)\s*')


def expand_id_range(tokens):
    """Expand range tokens like 'T024–T029' (en-dash/hyphen/em-dash) to the
    inclusive list of task ids, zero-padded to the wider operand."""
    out = []
    for tok in tokens:
        m = RANGE_RE.fullmatch(tok)
        if m:
            a_str, b_str = m.group(1), m.group(2)
            a, b = int(a_str[1:]), int(b_str[1:])
            width = max(len(a_str) - 1, len(b_str) - 1)
            lo, hi = min(a, b), max(a, b)
            out.extend(f'T{i:0{width}d}' for i in range(lo, hi + 1))
        else:
            out.append(tok.strip())
    return out
