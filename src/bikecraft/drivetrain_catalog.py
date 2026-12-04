"""Evaluate published drivetrain fit requirements independently of study envelopes."""


def check(ok):
    status, reason = {
        True: ('compatible', 'matches_published_requirement'),
        False: ('incompatible', 'differs_from_published_requirement'),
        None: ('unknown', 'missing_published_or_project_value'),
    }[ok]
    return {'status': status, 'reason': reason}


def member(actual, allowed):
    return check(actual in allowed if actual is not None and allowed else None)


def bounded(actual, minimum, maximum):
    if minimum is None and maximum is None:
        return check(None)
    return check((minimum is None or actual >= minimum - 1e-8)
                 and (maximum is None or actual <= maximum + 1e-8))


def report(record, checks):
    statuses = {value['status'] for value in checks.values()}
    status = ('incompatible' if 'incompatible' in statuses else
              'compatible' if statuses == {'compatible'} else 'unknown')
    return {'id': record['id'], 'status': status, 'checks': checks}


def derailleur(record, mount, clamp_diameter_mm, chainrings, cassette):
    specs = record['drivetrain']
    mounts = specs.get('mounts', [])
    front = record['kind'] == 'front_derailleur'
    rings = [sprocket.teeth for sprocket in chainrings]
    cogs = [sprocket.teeth for sprocket in cassette]
    front_difference = max(rings) - min(rings)
    rear_speeds = specs.get('rear_speed_options', []) + [specs.get('rear_speeds')]
    checks = {'mount': member(mount, mounts),
              'rear_speeds': member(len(cogs), [x for x in rear_speeds if x is not None])}
    preset = {}
    if front or 'front_speeds' in specs:
        checks['front_speeds'] = member(len(rings), [specs['front_speeds']] if 'front_speeds' in specs else [])
    if front:
        lines = sorted(ring.chainline_mm for ring in chainrings)
        actual_chainline = sum(lines) / 2 if len(lines) == 2 else lines[len(lines) // 2]
        chainline = record.get('dimensions_mm', {}).get('chainline')
        checks.update(
            largest_ring=bounded(max(rings), specs.get('largest_ring_min_teeth'), specs.get('largest_ring_max_teeth')),
            capacity=bounded(front_difference, None, specs.get('capacity_teeth')),
            chainline=bounded(actual_chainline, chainline, chainline),
        )
        if mount == 'clamp_band':
            checks['clamp_diameter'] = member(clamp_diameter_mm, specs.get('clamp_diameters_mm', []))
        preset_mount = mount if mount in mounts else mounts[0] if mount is None and len(mounts) == 1 else None
        if family := {'braze_on': 'braze_on', 'clamp_band': 'clamp', 'direct_mount': 'direct'}.get(preset_mount):
            preset['mount_family'] = family
    else:
        checks.update(
            largest_cog=bounded(max(cogs), specs.get('largest_cog_min_teeth'), specs.get('largest_cog_max_teeth')),
            smallest_cog=bounded(min(cogs), specs.get('smallest_cog_min_teeth'), specs.get('smallest_cog_max_teeth')),
            capacity=bounded(front_difference + max(cogs) - min(cogs), None, specs.get('capacity_teeth')),
            front_difference=bounded(front_difference, None, specs.get('max_front_difference_teeth')),
        )
        preset.update({field: specs[field] for field in ('guide_teeth', 'tension_teeth') if field in specs})
    return {**report(record, checks), 'study_preset': preset, 'manufacturer_geometry_status': 'unknown'}
