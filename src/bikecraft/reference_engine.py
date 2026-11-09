"""Python reference adapter for the core contract.

The legacy Python solver still loads the packaged catalog internally. This
adapter records its digest; it is not a pure or resource-injected core.
"""
import hashlib
from importlib.resources import files
from typing import Any, Literal

from pydantic import Field, StrictBool, StrictStr, ValidationError, ValidationInfo, field_validator

from . import __version__
from .assembly import AssemblyDocument, promote_assembly, add_front_end, add_seating, add_drivetrain, add_mass_properties, load_project, resolve_assembly
from .core_contract import ContractModel, CoreRequest, CoreResponse, MiterStudyJoint, MiterCncJoint
from .catalog import get_tube, trimmed_profile, tube_volume
from .geometry import solve
from .interfaces import PlacementRequest, frame_interfaces, place_component
from .presets import CSVImportPreset, RowIndex, import_with_preset
from .projects import create_project, list_project_presets
from .annotations import AnnotationList
from . import templates
from .specifications import (compare_documents, load_document, normalize_document,
                             NUMERIC_GEOMETRY_FIELDS, SpecDocument)
from .steering_mounted import MountedClearance, MountedClearanceError
from .cables import CableSweep, CableSweepError
from .boss_access import BossAccessConfiguration


class ProjectNew(ContractModel):
    preset: StrictStr = 'blank'
    name: StrictStr | None = None


class DocumentPayload(ContractModel):
    document: dict[str, Any]


class ProjectGeometry(DocumentPayload):
    changes: dict[str, Any] | None = None
    mode: StrictStr | None = None
    values: dict[str, Any] | None = None
    constraints: dict[str, Any] | None = None
    wheel_changes: dict[str, Any] = Field(default_factory=dict)
    front_end_changes: dict[str, Any] = Field(default_factory=dict)
    seating_changes: dict[str, Any] = Field(default_factory=dict)
    drivetrain_changes: dict[str, Any] = Field(default_factory=dict)
    brake_changes: dict[str, Any] = Field(default_factory=dict)
    mass_properties_changes: dict[str, Any] = Field(default_factory=dict)


class ProjectEvidence(DocumentPayload):
    changes: dict[str, Any]


class AssemblyFrontEnd(DocumentPayload):
    changes: dict[str, Any] = Field(default_factory=dict)


class ImportCSV(ContractModel):
    csv_text: StrictStr
    preset: dict[str, Any]
    rows: list[RowIndex] | None = None


class ImportBCAD(ContractModel):
    bcad_text: StrictStr
    preset: StrictStr
    name: StrictStr | None = None


class DocumentCompare(ContractModel):
    before: dict[str, Any]
    after: dict[str, Any]


class ComponentPlace(ContractModel):
    request: dict[str, Any]


class RearTrianglePayload(DocumentPayload):
    configuration: dict[str, Any] | None = None


class ComponentPresetPayload(ContractModel):
    preset: dict[str, Any]


class ComponentLibraryPayload(ContractModel):
    library: dict[str, Any]


class ComponentExtractPayload(DocumentPayload):
    slot: StrictStr
    id: StrictStr
    name: StrictStr
    revision: int = Field(default=1, strict=True)


class ComponentApplyPayload(DocumentPayload):
    slot: StrictStr
    preset: dict[str, Any]


class AssemblyOptionalEquipment(DocumentPayload):
    changes: dict | None


class AssemblyFenders(DocumentPayload):
    changes: dict


class AssemblyAccessories(DocumentPayload):
    mounts: list[dict]


class LeanPayload(DocumentPayload):
    side: Literal["left", "right"] = "right"
    angle_deg: float = Field(default=0, ge=0, le=80, strict=True)
    phase: Literal["lowest", "current"] = "lowest"


class PowerUnitPayload(DocumentPayload):
    configuration: dict = Field(default_factory=dict)


class TandemPayload(DocumentPayload):
    configuration: dict = Field(default_factory=dict)


class BakfietsPayload(DocumentPayload):
    configuration: dict = Field(default_factory=dict)
    handlebar_deg: float = Field(default=0, ge=-70, le=70, strict=True)


class BossAccessPayload(DocumentPayload):
    configuration: BossAccessConfiguration


class CableSteeringPayload(DocumentPayload):
    configuration: CableSweep


class SteeringPayload(DocumentPayload):
    analysis: Literal["toe", "front", "mounted"] = "toe"
    mounted_clearance: MountedClearance | None = None
    angle_deg: float = Field(default=0, strict=True)
    step_deg: float | None = Field(default=None, ge=1, le=35, strict=True)
    tolerance_mm: float = Field(default=1, ge=.2, le=5, strict=True)

    @field_validator("mounted_clearance", mode="before")
    @classmethod
    def mounted_mode(cls, value, info: ValidationInfo):
        if info.data.get("analysis") != "mounted":
            raise ValueError("Mounted clearance inputs require mounted analysis")
        return value

    @field_validator("angle_deg")
    @classmethod
    def angle_range(cls, value: float, info: ValidationInfo):
        limit = 110 if info.data.get("analysis") == "front" else 70
        if not -limit <= value <= limit:
            raise ValueError(f"angle_deg must be between {-limit} and {limit}")
        return value


class ForkSteeringEnvelopePayload(DocumentPayload):
    from_deg: float = Field(default=-30, ge=-110, le=110, strict=True)
    to_deg: float = Field(default=30, ge=-110, le=110, strict=True)
    max_step_deg: float = Field(default=15, ge=5, le=35, strict=True)
    max_step_mm: float = Field(default=10, ge=2.5, le=25, strict=True)
    tolerance_mm: float = Field(default=1, ge=.2, le=5, strict=True)


class ForkTravelPayload(DocumentPayload):
    steering_angle_deg: float = Field(default=0, ge=-110, le=110, strict=True)
    max_step_mm: float = Field(default=5, ge=2.5, le=25, strict=True)
    tolerance_mm: float = Field(default=1, ge=.2, le=5, strict=True)


class WorkshopSetup(ContractModel):
    origin: Literal['bb', 'rear_axle'] = 'bb'
    tilt_deg: float = Field(default=0, ge=-45, le=45, strict=True)
    head_lower_extension_mm: float = Field(default=0, ge=-100, le=100, strict=True)
    head_upper_extension_mm: float = Field(default=0, ge=-100, le=100, strict=True)


class FrameWorkshop(DocumentPayload):
    setup: WorkshopSetup = Field(default_factory=WorkshopSetup)


class FrameMiter(DocumentPayload):
    joint: MiterStudyJoint
    head_diameters_mm: tuple[float, float] | None = None
    measure_volume: StrictBool = False
    template_language: Literal["it", "en", "de", "es", "fr", "pt"] = "it"
    template_format: Literal["pdf", "dxf"] | None = None
    paper: Literal["a4", "a3", "letter"] | None = None


class FrameMiterCnc(DocumentPayload):
    joint: MiterCncJoint
    machine: dict
    end_joint: MiterCncJoint | None = None
    head_diameters_mm: tuple[float, float] | None = None


class UciPayload(DocumentPayload):
    profile: StrictStr = 'uci-road-mass-2026-02'
    measurements: dict = Field(default_factory=dict)


class TemplateExtract(DocumentPayload):
    kind: templates.TemplateKind


class TemplateApply(DocumentPayload):
    template: dict


class ProjectAppearance(DocumentPayload):
    appearance: dict


class ProjectAnnotations(DocumentPayload):
    annotations: AnnotationList


class TubeCut(ContractModel):
    code: StrictStr
    length: float = Field(strict=True)
    trim_start: float = Field(default=0, strict=True)
    reverse: StrictBool = False


class ProjectRider(DocumentPayload):
    configuration: dict[str, Any] | None = None
    phase_deg: float | None = Field(default=None, strict=True)
    include_frames: StrictBool = False


class AssemblyRider(DocumentPayload):
    configuration: dict[str, Any] | None


class ProjectFit(DocumentPayload):
    scheme: dict[str, Any] | Literal['rider-direct'] | None = None
    measurements: dict[str, Any] | None = None


class ProjectFitApply(ProjectFit):
    target: StrictStr


_PAYLOADS = {'project.new': ProjectNew, 'project.presets': ContractModel,
             'project.evidence': ProjectEvidence, 'project.annotations': ProjectAnnotations, 'project.appearance': ProjectAppearance, 'project.rear_triangle': RearTrianglePayload, 'project.steering': SteeringPayload, 'project.cable_steering': CableSteeringPayload, 'project.boss_access': BossAccessPayload,
             'project.lean': LeanPayload, 'project.bakfiets': BakfietsPayload, 'project.tandem': TandemPayload, 'project.power_unit': PowerUnitPayload, 'assembly.accessories': AssemblyAccessories, 'assembly.fenders': AssemblyFenders, 'assembly.pump': AssemblyOptionalEquipment, 'assembly.rack': AssemblyOptionalEquipment, 'assembly.cables': AssemblyOptionalEquipment, 'assembly.cargo': AssemblyOptionalEquipment,
             'project.uci': UciPayload,
             'project.fit': ProjectFit, 'project.fit.apply': ProjectFitApply,
             'project.rider': ProjectRider, 'assembly.rider': AssemblyRider,
             'project.fork_travel': ForkTravelPayload, 'project.fork_steering_envelope': ForkSteeringEnvelopePayload,
             'project.template.extract': TemplateExtract, 'project.template.apply': TemplateApply,
             'document.normalize': DocumentPayload, 'document.compare': DocumentCompare,
             'component.place': ComponentPlace, 'tube.cut': TubeCut,
             'component.library': ContractModel, 'component.validate': ComponentPresetPayload,
             'component.validate_library': ComponentLibraryPayload, 'component.extract': ComponentExtractPayload,
             'component.apply': ComponentApplyPayload, 'component.inspect': DocumentPayload,
             'frame.solve': DocumentPayload, 'frame.interfaces': DocumentPayload, 'frame.connectivity': DocumentPayload, 'frame.miter': FrameMiter, 'frame.miter_cnc': FrameMiterCnc, 'frame.workshop': FrameWorkshop, 'project.geometry': ProjectGeometry,
             'assembly.solve': DocumentPayload, 'assembly.front_end': AssemblyFrontEnd, 'assembly.seating': AssemblyFrontEnd, 'assembly.drivetrain': AssemblyFrontEnd, 'assembly.brakes': AssemblyFrontEnd, 'assembly.mass_properties': AssemblyFrontEnd,
             'import.csv': ImportCSV, 'import.bcad': ImportBCAD}


def operation_schemas():
    """JSON schemas for each payload in the contract operation registry."""
    return {name: model.model_json_schema() for name, model in _PAYLOADS.items()}


def catalog_metadata():
    """Host-side I/O: fingerprint the package asset used by the legacy solver."""
    data = files('bikecraft').joinpath('data/catalog.json').read_bytes()
    return {'catalog_sha256': hashlib.sha256(data).hexdigest(),
            'catalog_source': 'packaged bikecraft/data/catalog.json'}


def _pointer(parts):
    return '/' + '/'.join(str(p).replace('~', '~0').replace('/', '~1') for p in parts) if parts else ''


def _json_ready(value):
    """Legacy solvers use tuples for vectors and profiles; JSON uses arrays."""
    if isinstance(value, (tuple, list)):
        return [_json_ready(item) for item in value]
    if isinstance(value, dict):
        return {key: _json_ready(item) for key, item in value.items()}
    return value


def _dispatch(operation, payload):
    if operation == 'project.template.extract':
        return templates.extract(payload.document, payload.kind)
    if operation == 'project.template.apply':
        return templates.apply(payload.document, payload.template)
    if operation == 'project.appearance':
        from .appearance import Appearance
        doc = load_project(payload.document)
        look = Appearance.model_validate(payload.appearance)
        frame = doc.frame if hasattr(doc, 'frame') else doc
        if not frame.geometry.has_down_tube and any(mark.tube == 'down_tube' for mark in look.marks):
            raise ValueError('The standard down tube is absent from this topology')
        if isinstance(doc, AssemblyDocument):
            doc = doc.model_copy(update={'frame':doc.frame.model_copy(update={'appearance':look})})
        else:
            doc = doc.model_copy(update={'appearance':look})
        return {'document':doc.model_dump(mode='json')}
    if operation == 'project.annotations':
        doc = load_project(payload.document)
        if isinstance(doc, AssemblyDocument):
            frame = doc.frame.model_copy(update={'drawing_annotations':payload.annotations})
            doc = doc.model_copy(update={'frame':frame})
        else:
            doc = doc.model_copy(update={'drawing_annotations':payload.annotations})
        return {'document':doc.model_dump(mode='json')}
    if operation == 'assembly.rack':
        from .rack import RearRack
        doc = promote_assembly(load_project(payload.document))
        previous = doc.rack.model_dump(mode='json') if doc.rack else {}
        rack = None if payload.changes is None else RearRack.model_validate({**previous, **payload.changes})
        updated = doc.model_copy(update={'rack': rack})
        if rack or updated.cargo:
            resolve_assembly(updated)
        return {'document': updated.model_dump(mode='json')}
    if operation == 'assembly.cargo':
        from .cargo import apply_cargo
        doc = promote_assembly(load_project(payload.document))
        cargo = apply_cargo(doc.cargo, payload.changes)
        updated = doc.model_copy(update={'cargo': cargo})
        if cargo is not None:
            resolve_assembly(updated)
        return {'document': updated.model_dump(mode='json')}
    if operation == 'assembly.cables':
        from .cables import CableLayout
        doc = promote_assembly(load_project(payload.document))
        previous = doc.cables.model_dump(mode='json') if doc.cables else {}
        layout = None if payload.changes is None else CableLayout.model_validate({**previous, **payload.changes})
        updated = doc.model_copy(update={'cables': layout})
        if layout is not None:
            resolve_assembly(updated)
        return {'document': updated.model_dump(mode='json')}
    if operation == 'assembly.pump':
        from .pump import FramePump
        doc = promote_assembly(load_project(payload.document))
        previous = doc.pump.model_dump(mode='json') if doc.pump else {}
        pump = None if payload.changes is None else FramePump.model_validate({**previous, **payload.changes})
        updated = doc.model_copy(update={'pump': pump})
        if pump:
            resolve_assembly(updated)
        return {'document': updated.model_dump(mode='json')}
    if operation == 'assembly.fenders':
        from .fenders import apply_fender_changes
        doc = promote_assembly(load_project(payload.document))
        updated = doc.model_copy(update={'fenders': apply_fender_changes(doc.fenders, payload.changes)})
        if updated.fenders:
            resolve_assembly(updated)
        return {'document': updated.model_dump(mode='json')}
    if operation == 'assembly.accessories':
        doc = promote_assembly(load_project(payload.document))
        updated = AssemblyDocument.model_validate({**doc.model_dump(mode='json'), 'accessories': payload.mounts})
        if updated.accessories:
            resolve_assembly(updated)
        return {'document': updated.model_dump(mode='json')}
    if operation == 'project.lean':
        from .lean import analyze
        solved = resolve_assembly(promote_assembly(load_project(payload.document)))
        return analyze(solved, payload.side, payload.angle_deg, payload.phase)
    if operation == 'project.boss_access':
        from .assembly import effective_frame
        from .boss_access import analyze
        doc = promote_assembly(load_project(payload.document))
        head_diameters = None
        if payload.configuration.include_frame_tubes:
            frame = effective_frame(doc)
            head_diameters = (frame.head_od, frame.head_upper_od or frame.head_od)
        hosts = {mount.id: mount.tube for mount in doc.accessories or []}
        seat_diameter = effective_frame(doc).seat_od if payload.configuration.include_seat_tube else None
        return analyze(resolve_assembly(doc), payload.configuration, hosts, head_diameters, seat_diameter)
    if operation == 'project.cable_steering':
        from .cables import steering_sweep
        document = promote_assembly(load_project(payload.document))
        return steering_sweep(document.cables, resolve_assembly(document), payload.configuration, document.accessories or ())
    if operation == 'project.steering':
        from .steering import analyze
        solved = resolve_assembly(promote_assembly(load_project(payload.document)))
        if payload.analysis == 'mounted':
            from .steering_mounted import analyze as mounted_clearance
            from .assembly import effective_frame
            spec = effective_frame(promote_assembly(load_project(payload.document)))
            return mounted_clearance(solved, payload.document, payload.angle_deg, payload.step_deg,
                                     payload.tolerance_mm, payload.mounted_clearance,
                                     (spec.head_od, spec.head_upper_od or spec.head_od))
        return analyze(solved, payload.angle_deg, payload.step_deg, payload.tolerance_mm, payload.analysis)
    if operation == 'project.rear_triangle':
        from .rear_triangle import RearTriangle, defaults
        from .assembly import effective_frame
        from .project_edits import apply_project_changes
        doc=load_project(payload.document)
        spec=effective_frame(doc) if isinstance(doc,AssemblyDocument) else doc.geometry
        config=defaults(spec) if payload.configuration is None else RearTriangle.model_validate(payload.configuration)
        return {'document':apply_project_changes(doc,{'rear_triangle':config.model_dump(mode='json')},{}).model_dump(mode='json')}
    if operation.startswith('component.') and operation != 'component.place':
        from . import component_library as c
        if operation == 'component.library': return c.library()
        if operation == 'component.validate': return {'preset':c.validate_preset(payload.preset)}
        if operation == 'component.validate_library': return {'library':c.validate_library(payload.library)}
        if operation == 'component.extract': return {'preset':c.extract(payload.document,payload.slot,payload.id,payload.name,payload.revision)}
        if operation == 'component.apply': return c.apply(payload.document,payload.slot,payload.preset)
        if operation == 'component.inspect': return c.inspect(payload.document)
    if operation == 'project.presets':
        return {'presets': list_project_presets()}
    if operation == 'document.compare':
        return compare_documents(payload.before, payload.after)
    if operation == 'component.place':
        return place_component(PlacementRequest.model_validate(payload.request))
    if operation == 'tube.cut':
        tube = get_tube(payload.code)
        profile = trimmed_profile(tube, payload.length, payload.trim_start, payload.reverse)
        return {'tube': tube.model_dump(mode='json'), 'profile_mm': profile,
                'volume_mm3': tube_volume(tube, profile),
                'trim_end_mm': tube.length-payload.trim_start-payload.length}
    if operation == 'project.new':
        return {'document': create_project(payload.preset, payload.name).model_dump(mode='json')}
    if operation == 'document.normalize':
        if 'assembly_version' in payload.document:
            doc=AssemblyDocument.model_validate(payload.document)
            return {'document':doc.model_dump(mode='json'),'migrated':False,
                    'assumed_fields':sorted(k for k,v in doc.frame.evidence.items() if v.basis=='assumed'),
                    'warnings':['Migration preserves the legacy BB-to-seat-top chord interpretation of seat_angle.',
                                'Evidence is a recorded claim; references are not independently verified by normalization.']}
        return normalize_document(payload.document)
    if operation == 'frame.solve':
        return solve(load_document(payload.document).geometry)
    if operation == 'frame.interfaces':
        return frame_interfaces(load_document(payload.document).geometry)
    if operation == 'project.evidence':
        doc = load_project(payload.document)
        data = doc.model_dump(mode='json')
        frame = data['frame'] if isinstance(doc, AssemblyDocument) else data
        if not payload.changes:
            raise ValueError('Select at least one evidence field')
        for field, value in payload.changes.items():
            geometry_value = frame['geometry'].get(field)
            if field not in NUMERIC_GEOMETRY_FIELDS or type(geometry_value) not in (int, float):
                raise ValueError('Evidence field must be an existing numeric frame geometry field')
            frame['evidence'][field] = value
        validated = SpecDocument.model_validate(frame).model_dump(mode='json')
        if isinstance(doc, AssemblyDocument):
            data['frame'] = validated
            result = AssemblyDocument.model_validate(data)
        else:
            result = SpecDocument.model_validate(validated)
        return {'document': result.model_dump(mode='json')}
    if operation == 'project.geometry':
        from .project_edits import apply_project_changes
        doc = load_project(payload.document)
        updated = apply_project_changes(doc, payload.changes or {}, payload.wheel_changes,
                                        mode=payload.mode, values=payload.values,
                                        constraints=payload.constraints, front_end_changes=payload.front_end_changes, seating_changes=payload.seating_changes, drivetrain_changes=payload.drivetrain_changes, mass_properties_changes=payload.mass_properties_changes, brake_changes=payload.brake_changes)
        return {'document': updated.model_dump(mode='json')}
    if operation == 'assembly.solve':
        return resolve_assembly(AssemblyDocument.model_validate(payload.document))
    if operation == 'assembly.front_end':
        from .project_edits import apply_project_changes
        doc = add_front_end(load_project(payload.document))
        if payload.changes:
            doc = apply_project_changes(doc, {}, {}, front_end_changes=payload.changes)
        return {'document': doc.model_dump(mode='json')}
    if operation == 'assembly.seating':
        from .project_edits import apply_project_changes
        doc = add_seating(load_project(payload.document))
        if payload.changes:
            doc = apply_project_changes(doc, {}, {}, seating_changes=payload.changes)
        return {'document':doc.model_dump(mode='json')}
    if operation == 'assembly.brakes':
        from .project_edits import apply_project_changes
        doc = promote_assembly(load_project(payload.document))
        edits = payload.changes or ({"front": {}, "rear": {}} if doc.brakes is None else {})
        if edits:
            doc = apply_project_changes(doc, {}, {}, brake_changes=edits)
        return {'document': doc.model_dump(mode='json')}
    if operation == 'assembly.drivetrain':
        from .project_edits import apply_project_changes
        doc = add_drivetrain(load_project(payload.document))
        if payload.changes:
            doc = apply_project_changes(doc, {}, {}, drivetrain_changes=payload.changes)
        return {'document':doc.model_dump(mode='json')}
    if operation == 'assembly.mass_properties':
        from .project_edits import apply_project_changes
        doc = add_mass_properties(load_project(payload.document))
        if payload.changes:
            doc = apply_project_changes(doc, {}, {}, mass_properties_changes=payload.changes)
        return {'document':doc.model_dump(mode='json')}
    if operation == 'import.bcad':
        from .bcad import import_bcad
        return import_bcad(payload.bcad_text, payload.preset, payload.name,
                           run=lambda op, data: _dispatch(op, _PAYLOADS[op].model_validate(data)))
    if operation == 'import.csv':
        return import_with_preset(payload.csv_text, CSVImportPreset.model_validate(payload.preset), payload.rows)
    raise AssertionError('Operation was not validated')


def execute(request: dict, *, host_metadata: dict | None = None) -> dict:
    """Execute a contract request without mutating it; return a JSON envelope."""
    metadata = catalog_metadata() if host_metadata is None else host_metadata
    request_id = request.get('request_id') if isinstance(request, dict) and type(request.get('request_id')) is str else None
    envelope = {'engine': {'id': 'python-reference', 'version': __version__},
                'generator_versions': {'geometry': 'legacy-python-0.4.0', 'front_end': 'legacy-python-0.2.0',
                                       'wheels': 'legacy-python-0.1.0', 'tubes': 'legacy-python-0.1.0', 'seating': 'legacy-python-0.3.0', 'drivetrain': 'legacy-python-0.1.0', 'brakes': 'legacy-python-0.1.0', 'mass_properties': 'legacy-python-0.1.0', 'component_library':'legacy-python-0.1.0'},
                'host_adapter': metadata, 'request_id': request_id}
    def reply(*, result=None, errors=None):
        response = CoreResponse(**envelope, ok=not errors, result=_json_ready(result), errors=errors or [])
        data = response.model_dump(mode='json')
        if errors: data.pop('result')
        return data
    if isinstance(request, dict) and 'contract_version' in request and (type(request['contract_version']) is not int or request['contract_version'] != 1):
        return reply(errors=[{'code':'unsupported_version', 'path':'/contract_version', 'message':'Expected contract version 1'}])
    try:
        parsed = CoreRequest.model_validate(request)
    except ValidationError as exc:
        return reply(errors=[{'code':'invalid_request', 'path':_pointer(error['loc']), 'message':error['msg']}
                             for error in exc.errors(include_url=False)])
    if parsed.operation not in _PAYLOADS:
        return reply(errors=[{'code':'unknown_operation', 'path':'/operation', 'message':'Unknown operation'}])
    try:
        payload = _PAYLOADS[parsed.operation].model_validate(parsed.payload)
    except ValidationError as exc:
        errors = exc.errors(include_url=False)
        # The native steering contract locates shape validation at the mounted option.
        if parsed.operation == 'project.steering':
            for error in errors:
                if error['loc'][:1] == ('mounted_clearance',):
                    error['loc'] = ('mounted_clearance',)
        if parsed.operation == 'project.cable_steering':
            for error in errors:
                if error['loc'][:1] == ('configuration',):
                    error['loc'] = ('configuration',)
        return reply(errors=[{'code':'validation_error', 'path':_pointer(('payload', *error['loc'])), 'message':error['msg']}
                             for error in errors])
    if parsed.operation == 'project.uci':
        return reply(errors=[{'code':'native_operation', 'path':'/operation', 'message':'UCI checks require the native or WASM core'}])
    if parsed.operation == 'project.power_unit':
        return reply(errors=[{'code':'native_operation', 'path':'/operation', 'message':'Power-unit studies require the native or WASM core'}])
    if parsed.operation == 'project.tandem':
        return reply(errors=[{'code':'native_operation', 'path':'/operation', 'message':'Tandem studies require the native or WASM core'}])
    if parsed.operation == 'project.bakfiets':
        return reply(errors=[{'code':'native_operation', 'path':'/operation', 'message':'Cargo steering requires the native or WASM core'}])
    if parsed.operation in ('project.rider', 'assembly.rider'):
        return reply(errors=[{'code':'native_operation', 'path':'/operation', 'message':'Rider studies require the native or WASM core'}])
    if parsed.operation in ('project.fork_travel', 'project.fork_steering_envelope'):
        return reply(errors=[{'code':'native_operation', 'path':'/operation', 'message':'Fork travel studies require the native or WASM core'}])
    if parsed.operation in ('project.fit', 'project.fit.apply'):
        return reply(errors=[{'code':'native_operation', 'path':'/operation', 'message':'Fit studies require the native or WASM core'}])
    if parsed.operation == 'frame.connectivity':
        return reply(errors=[{'code':'native_operation', 'path':'/operation', 'message':'Connectivity report requires the native or WASM core'}])
    if parsed.operation in ('frame.miter', 'frame.miter_cnc', 'frame.workshop'):
        return reply(errors=[{'code':'native_operation', 'path':'/operation', 'message':'Workshop studies require the native or WASM core'}])
    try:
        return reply(result=_dispatch(parsed.operation, payload))
    except ValidationError as exc:
        return reply(errors=[{'code':'validation_error', 'path':'/payload', 'message':error['msg']}
                             for error in exc.errors(include_url=False)])
    except CableSweepError as exc:
        return reply(errors=[{'code':'validation_error', 'path':'/payload/configuration', 'message':str(exc)}])
    except MountedClearanceError as exc:
        return reply(errors=[{'code':'validation_error', 'path':'/payload/mounted_clearance', 'message':str(exc)}])
    except (ValueError, TypeError, ArithmeticError, KeyError) as exc:
        return reply(errors=[{'code':'geometry_error', 'path':'/payload', 'message':str(exc)}])
    except Exception:
        return reply(errors=[{'code':'internal_error', 'path':'', 'message':'Reference adapter failed'}])
