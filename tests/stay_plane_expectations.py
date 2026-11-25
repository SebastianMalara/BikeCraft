"""Independent projection for drawings viewed in the chainstay attachment plane."""
import math


def chainstay_pitch(geometry):
    # The top view in docs/specs/studio-ux.md aligns the stays in XZ, retaining Y.
    if geometry.get('rear_triangle'):
        stays = geometry['rear_triangle']['stays']
        chords = [
            (stays[role]['start_mm'], stays[role]['end_mm'])
            for role in ('chain_left', 'chain_drive')
        ]
    else:
        path = geometry['chainstay_paths']['Left']['points']
        chords = [(path[0], path[-1])]
    return math.atan2(sum(end[2] - start[2] for start, end in chords),
                      sum(start[0] - end[0] for start, end in chords))


def rotate_in_xz(point, pitch):
    x, y, z = point
    return (x * math.cos(pitch) - z * math.sin(pitch), y,
            x * math.sin(pitch) + z * math.cos(pitch))
