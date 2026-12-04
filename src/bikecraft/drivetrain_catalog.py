"""Evaluate published drivetrain fit requirements independently of study envelopes."""


UNOFFICIAL_VALUE_LABELS = {
    'it': 'Valore non ufficiale',
    'en': 'Unofficial value',
    'de': 'Inoffizieller Wert',
    'es': 'Valor no oficial',
    'fr': 'Valeur non officielle',
    'pt': 'Valor não oficial',
}


def export_evidence(catalog, language):
    """Flatten resolved evidence for the human-readable assembly artifacts."""
    label = UNOFFICIAL_VALUE_LABELS[language]
    return [dict(component_id=row['id'], component_name=row['name'], field=field,
                 provenance='third_party', label=label, **evidence)
            for row in catalog.values()
            for field, evidence in row.get('unofficial_values', {}).items()]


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
    result = {'id': record['id'], 'status': status, 'checks': checks}
    if fields := record.get('unofficial_values'):
        result.update(name=record['name'], unofficial_values=fields)
    return result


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


def internal_drive(record, declaration, frame, chainrings, cassette, selected_cog, gearing_known):
    specs = record['drivetrain']
    dims = record.get('dimensions_mm', {})
    fit = specs.get('fit', {})
    checks = {}
    single = len(chainrings) == len(cassette) == 1
    if fit.get('single_sprocket_pair'):
        checks['external_sprockets'] = check(single)
    if 'minimum_primary_ratio' in fit:
        ok = chainrings[0].teeth / cassette[0].teeth >= fit['minimum_primary_ratio'] - 1e-8 if single else None
        checks['primary_ratio'] = check(ok)

    def matches(field):
        return member(getattr(declaration, field, None), fit.get(field, []))

    gearbox = specs.get('system_type') == 'gearbox'
    rear_hub = specs.get('system_type') in ('hub', 'cvt_hub')
    if gearbox:
        checks['gearbox_mount'] = matches('gearbox_mount')
        verified = getattr(declaration, 'gearbox_clearance_verified', None)
        checks['gearbox_clearance'] = check(verified)
        if verified is not None:
            checks['gearbox_clearance']['reason'] = 'project_clearance_check'
    if rear_hub:
        checks['rear_old'] = bounded(frame.rear_old, dims.get('old'), dims.get('old'))
        if record.get('unofficial_values', {}).get('dimensions_mm.old', {}).get('note_only') is False:
            check_old = checks['rear_old']
            check_old.update(provenance='third_party', reason=(
                'matches_unofficial_requirement' if check_old['status'] == 'compatible'
                else 'differs_from_unofficial_requirement'
            ))
        for field in ('rear_dropout', 'rear_axle', 'rear_torque_reaction'):
            checks[field] = matches(field)
        actual = getattr(declaration, 'rear_axle_diameter_mm', None)
        if getattr(declaration, 'rear_dropout', None) == 'closed_thru' and frame.rear_triangle:
            actual = frame.rear_triangle.dropouts.axle_diameter_mm
        expected = dims.get('axle_diameter')
        checks['rear_axle_diameter'] = check(abs(actual - expected) <= 1e-8
                                            if actual is not None and expected is not None else None)
    if gearbox or rear_hub:
        line = {'chain': 'chainline', 'belt': 'beltline'}.get(getattr(declaration, 'drive_line', None))
        measured = chainrings[0].chainline_mm if gearbox else cassette[selected_cog].chainline_mm
        expected = dims.get(line)
        applicable = not gearbox or 'chainline_configuration' not in record.get('interfaces', {}) or (
            getattr(declaration, 'gearbox_stock_sprocket', None) is True
        )
        checks['drive_line'] = check(abs(measured - expected) <= dims.get('line_tolerance', 0) + 1e-8
                                     if expected is not None and single and applicable else None)
    unofficial = record.get('unofficial_values', {}).get('drivetrain.ratios', {}).get('note_only') is False
    status = ('unofficial' if unofficial else 'published') if gearing_known else 'unknown'
    return {**report(record, checks), 'gearing_status': status}
