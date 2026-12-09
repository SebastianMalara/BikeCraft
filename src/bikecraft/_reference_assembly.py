"""Python reference implementation of the assembly solve."""
import math

from .assembly import effective_frame, wheel_profiles
from .geometry import solve
from .fenders import resolve_fenders
from .frontend import resolve_front_end
from .seating import resolve_seating
from .drivetrain import resolve_drivetrain
from .accessories import resolve_accessories
from .brakes import resolve_brakes
from .cables import cable_inventory, resolve_cables
from .cargo import resolve_cargo
from .mass_properties import resolve_mass_properties
from .pump import resolve_pump
from .rack import resolve_rack


def resolve_assembly(document, *, geometry=None):
    spec = effective_frame(document)
    geometry = solve(spec) if geometry is None else geometry
    wheels = {}
    for position in ("front", "rear"):
        wheel = getattr(document.wheels, position)
        wheels[position] = {
            "id": f"wheel.{position}",
            "center_mm": geometry["points"][f"{position}_axle"],
            "axis": [0, 1, 0],
            "parameters": wheel.model_dump(mode="json"),
            "profiles": wheel_profiles(wheel),
        }
    pitch = math.radians(geometry["ground_pitch_deg"])
    contacts = {}
    for position, wheel in wheels.items():
        x, _, z = wheel["center_mm"]
        radius = max(radial for _, radial in wheel["profiles"]["tire"])
        contacts[position] = [x * math.cos(pitch) - z * math.sin(pitch),
                              x * math.sin(pitch) + z * math.cos(pitch) - radius]
    ground_z = contacts["rear"][1]
    front_end = resolve_front_end(document.front_end, geometry) if document.front_end is not None else None
    if front_end is not None:
        front_end['warnings'].append('Generic promoted wheels use assumed tire, rim, hub and axle dimensions; verify wheel dimensions before use.')
    rear_brake = document.brakes.rear if document.brakes is not None else None
    rear_brake_kind = ('rim' if getattr(rear_brake, 'kind', 'disc') == 'rim' else 'disc') if rear_brake is not None else None
    rear_brake_mount = getattr(rear_brake, 'mount_family', None) if rear_brake_kind == 'disc' else None
    drive_ctx = {
        'component_presets': document.component_presets,
        'rear_hub_old_mm': document.wheels.rear.hub_old_mm,
        'rear_axle_diameter_mm': document.wheels.rear.axle_diameter_mm,
        'rear_brake_kind': rear_brake_kind,
        'rear_brake_mount': rear_brake_mount,
    }
    drivetrain=resolve_drivetrain(document.drivetrain, geometry, spec, context=drive_ctx) if document.drivetrain is not None else None
    if 'rear_triangle' in geometry:
        from .rear_clearance import analyze
        from .rear_triangle import interface_check
        geometry['rear_triangle']['clearance']=analyze(geometry['rear_triangle'],wheels['rear'],drivetrain)
        d=geometry['rear_triangle']['dropouts']
        d['interface_check']=interface_check(d['axle_diameter_mm'],document.wheels.rear.axle_diameter_mm)
    if 'proxy_seat_stays' in geometry:
        from .rear_clearance import seat_tire
        proxy_stays = geometry['proxy_seat_stays']
        proxy_stays['clearance'] = seat_tire(proxy_stays['stays'], wheels['rear'])
    fenders = resolve_fenders(document.fenders, wheels) if document.fenders else None
    accessories = resolve_accessories(document.accessories, geometry, spec, front_end) if document.accessories else None
    rack = resolve_rack(document.rack, geometry, wheels["rear"], fenders) if document.rack else None
    cables = resolve_cables(document.cables, geometry, spec) if document.cables else None
    mass = resolve_mass_properties(document, geometry)
    if cables:
        cable_inventory(mass['inventory'], document, cables)
    return {
        **({"cargo": resolve_cargo(document.cargo, geometry, spec, accessories, rack, wheels["rear"], fenders, drivetrain)}
           if document.cargo else {}),
        **({"cables": cables} if cables else {}),
        **({"rack": rack} if rack is not None else {}),
        **({"pump": resolve_pump(document.pump, geometry, spec)} if document.pump else {}),
        **({"fenders": fenders} if fenders is not None else {}),
        **({"accessories": accessories} if accessories is not None else {}),
        "front_end": front_end,
        "seating": resolve_seating(document.seating, geometry, spec) if document.seating is not None else None,
        "drivetrain": drivetrain,
        "brakes": resolve_brakes(document.brakes, geometry, document.wheels, front_end),
        "mass_properties": mass,
        "geometry": geometry,
        "wheels": wheels,
        "ground": {
            **geometry["ground_metrics"],
            "pitch_deg": geometry["ground_pitch_deg"],
            "bb_height_mm": -ground_z,
            **({"pedal_axle_height_mm": -ground_z-document.drivetrain.crank_length_mm}
               if document.drivetrain is not None else {}),
            "wheelbase_mm": contacts["front"][0] - contacts["rear"][0],
            "contacts_xz_mm": {name: [x, z - ground_z] for name, (x, z) in contacts.items()},
        },
        "front_hub_fit": ("not_evaluated" if document.front_end is None else
                          "matched_old_only" if document.front_end.fork_axle_diameter_mm is None else "matched_old_and_axle"),
    }
