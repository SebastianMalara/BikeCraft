"""Order-independent matching of STEP solids to validated native geometry."""
import math


def _close(source, target):
    return (math.isclose(source['volume_mm3'], target['volume_mm3'], rel_tol=1e-7, abs_tol=1e-5)
            and math.dist(source['center_mm'], target['center_mm']) <= 1e-5
            and max(abs(a-b) for x,y in zip(source['bbox_mm'],target['bbox_mm'])
                    for a,b in zip(x,y)) <= 1e-5)


def matches_multiset(source, measured):
    """Match every body once, including duplicate or ambiguous candidates."""
    if len(source) != len(measured):
        return False
    choices=[[j for j,target in enumerate(measured) if _close(body,target)] for body in source]
    assigned={}
    def assign(i,seen):
        for j in choices[i]:
            if j in seen: continue
            seen.add(j)
            if j not in assigned or assign(assigned[j],seen): assigned[j]=i; return True
        return False
    return all(assign(i,set()) for i in range(len(source)))
