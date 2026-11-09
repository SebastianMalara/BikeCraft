"""Order-independent matching of STEP solids to validated native geometry."""

import math


def _close(source, target):
    return (
        math.isclose(
            source['volume_mm3'], target['volume_mm3'], rel_tol=1e-7, abs_tol=1e-5
        )
        and math.dist(source['center_mm'], target['center_mm']) <= 1e-5
        and max(
            abs(source_value - target_value)
            for source_corner, target_corner in zip(
                source['bbox_mm'], target['bbox_mm']
            )
            for source_value, target_value in zip(source_corner, target_corner)
        )
        <= 1e-5
    )


def matches_multiset(source, measured):
    """Match every body once, including duplicate or ambiguous candidates."""
    if len(source) != len(measured):
        return False
    candidates = [
        [index for index, target in enumerate(measured) if _close(body, target)]
        for body in source
    ]
    assigned = {}

    def assign(source_index, seen_targets):
        for target_index in candidates[source_index]:
            if target_index in seen_targets:
                continue
            seen_targets.add(target_index)
            if target_index not in assigned or assign(
                assigned[target_index], seen_targets
            ):
                assigned[target_index] = source_index
                return True
        return False

    return all(assign(source_index, set()) for source_index in range(len(source)))
