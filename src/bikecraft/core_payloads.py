"""Version 1 operation payload schemas shared by schema export and the reference adapter."""
from typing import Any, Literal

from pydantic import Field, StrictBool, StrictStr, ValidationInfo, field_validator

from .annotations import AnnotationList
from .boss_access import BossAccessConfiguration
from .cables import CableSweep
from .core_contract import ConnectivityKind, ContractModel, MiterCncJoint, MiterStudyJoint
from .presets import RowIndex
from .steering_mounted import MountedClearance
from .templates import TemplateKind


class ProjectNew(ContractModel):
    preset: StrictStr = 'blank'
    name: StrictStr | None = None
    language: Literal['it', 'en', 'de', 'fr', 'es', 'pt'] | None = None


class DocumentPayload(ContractModel):
    document: dict[str, Any]


class DrivetrainLabAnalyze(ContractModel):
    study: dict[str, Any] | None = None
    document: dict[str, Any] | None = None


class DrivetrainLabExport(DrivetrainLabAnalyze):
    format: Literal["study", "json", "csv"] = "json"


class DrivetrainLabSave(DocumentPayload):
    study: dict[str, Any]


class UseVariantOptions(ContractModel):
    target: Literal['gravel', 'touring']
    gravel_tires: StrictBool = False
    front_fender: StrictBool = False
    rear_fender: StrictBool = False
    rear_rack: StrictBool = False


class ProjectUseVariant(DocumentPayload):
    options: UseVariantOptions


class SpatialDocument(DocumentPayload):
    space: Literal['frame', 'ground'] = 'frame'


class ProjectGeometry(DocumentPayload):
    ground_targets: dict[str, float] | None = None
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


class ImportBikegeocalc(ContractModel):
    kind: Literal['file', 'link']
    source: StrictStr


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


class CatalogComponentApplyPayload(DocumentPayload):
    slot: StrictStr
    snapshot: dict[str, Any]
    gear_rows: list[dict[str, Any]] | None = None


class DrivetrainPickerGear(ContractModel):
    teeth: int = Field(strict=True, ge=0, le=2**32-1)
    chainline_mm: float


class DrivetrainPickerSelection(ContractModel):
    chainrings: list[DrivetrainPickerGear]
    cassette: list[DrivetrainPickerGear]
    crankset_id: StrictStr | None = None
    chain_id: StrictStr | None = None
    cassette_id: StrictStr | None = None
    front_derailleur_id: StrictStr | None = None
    rear_derailleur_id: StrictStr | None = None
    front_derailleur_mount: StrictStr | None = None
    rear_derailleur_mount: StrictStr | None = None
    front_clamp_diameter_mm: float | None = None


class DrivetrainPickerCandidate(ContractModel):
    id: StrictStr
    gears: list[DrivetrainPickerGear] | None = None


class DrivetrainPickerPayload(ContractModel):
    selection: DrivetrainPickerSelection
    slot: Literal['chain', 'crankset', 'cassette', 'front_derailleur', 'rear_derailleur']
    candidates: list[DrivetrainPickerCandidate]


class AssemblyOptionalEquipment(DocumentPayload):
    changes: dict | None


class AssemblyFenders(DocumentPayload):
    changes: dict


class AssemblyAccessories(DocumentPayload):
    mounts: list[dict]


class CrankSweepPayload(DocumentPayload):
    min_clearance_mm: float = Field(default=50, ge=0, le=200, strict=True)


class LongtailApplyPayload(ContractModel):
    document: dict | None = None
    configuration: dict | None = None
    geometry: dict | None = None
    topology: dict | None = None


class SpecialFramePayload(ContractModel):
    change_type: Literal[True] | None = None
    document: dict | None = None
    family: StrictStr
    variant: StrictStr | None = None
    configuration: dict | None = None
    geometry: dict | None = None
    name: StrictStr | None = None


class LeanPayload(DocumentPayload):
    side: Literal["left", "right"] = "right"
    angle_deg: float = Field(default=0, ge=0, le=80, strict=True)
    phase: Literal["lowest", "current"] = "lowest"


class ProjectConnectivityPayload(DocumentPayload):
    kind: ConnectivityKind
    configuration: dict = Field(default_factory=dict)
    handlebar_deg: float = Field(default=0, ge=-70, le=70, strict=True)


class PowerUnitPayload(DocumentPayload):
    configuration: dict = Field(default_factory=dict)


class TandemPayload(DocumentPayload):
    configuration: dict = Field(default_factory=dict)


class BakfietsPayload(DocumentPayload):
    configuration: dict = Field(default_factory=dict)
    handlebar_deg: float = Field(default=0, ge=-70, le=70, strict=True)


class LongtailPayload(DocumentPayload):
    configuration: dict[str, Any]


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
    head_top_allowance_mm: float = Field(default=0, ge=0, le=50, strict=True)
    head_bottom_allowance_mm: float = Field(default=0, ge=0, le=50, strict=True)
    bb_left_allowance_mm: float = Field(default=0, ge=0, le=50, strict=True)
    bb_drive_allowance_mm: float = Field(default=0, ge=0, le=50, strict=True)


class StockPiece(ContractModel):
    id: str | None = Field(default=None, min_length=1, max_length=80)
    spec: str = Field(min_length=1, max_length=80)
    length_mm: float = Field(ge=1, le=10000, strict=True)
    quantity: int = Field(default=1, ge=1, le=100, strict=True)
    location: str | None = Field(default=None, max_length=80)


class StockRequest(ContractModel):
    """#240: saw kerf and the stock pieces in hand for the cut plan."""
    kerf_mm: float = Field(default=2.5, ge=0, le=10, strict=True)
    pieces: list[StockPiece] = Field(default_factory=list, max_length=500)


class FrameWorkshop(DocumentPayload):
    setup: WorkshopSetup = Field(default_factory=WorkshopSetup)
    fillers: bool = Field(default=False, strict=True)
    stock: StockRequest = Field(default_factory=StockRequest)


class FrameMiter(SpatialDocument):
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
    kind: TemplateKind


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


PAYLOAD_MODELS = {'drivetrain.lab.analyze': DrivetrainLabAnalyze, 'drivetrain.lab.export': DrivetrainLabExport,
             'project.drivetrain_lab.save': DrivetrainLabSave, 'project.new': ProjectNew, 'project.use_variant': ProjectUseVariant, 'project.presets': ContractModel,
             'project.evidence': ProjectEvidence, 'project.annotations': ProjectAnnotations, 'project.appearance': ProjectAppearance, 'project.rear_triangle': RearTrianglePayload, 'project.steering': SteeringPayload, 'project.cable_steering': CableSteeringPayload, 'project.boss_access': BossAccessPayload,
             'project.crank_sweep': CrankSweepPayload, 'project.special_frame.catalog': ContractModel, 'project.special_frame.apply': SpecialFramePayload, 'project.special_frame.resolve': DocumentPayload, 'project.lean': LeanPayload, 'project.bakfiets': BakfietsPayload, 'project.longtail': LongtailPayload, 'project.longtail.apply': LongtailApplyPayload, 'project.tandem': TandemPayload, 'project.power_unit': PowerUnitPayload, 'assembly.accessories': AssemblyAccessories, 'assembly.fenders': AssemblyFenders, 'assembly.pump': AssemblyOptionalEquipment, 'assembly.rack': AssemblyOptionalEquipment, 'assembly.cables': AssemblyOptionalEquipment, 'assembly.cargo': AssemblyOptionalEquipment,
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
             'component.catalog_apply': CatalogComponentApplyPayload, 'drivetrain.picker': DrivetrainPickerPayload,
             'frame.solve': SpatialDocument, 'frame.interfaces': SpatialDocument, 'frame.connectivity': DocumentPayload, 'frame.connectivity_geometry': DocumentPayload, 'project.connectivity': ProjectConnectivityPayload, 'frame.miter': FrameMiter, 'frame.miter_cnc': FrameMiterCnc, 'frame.workshop': FrameWorkshop, 'project.geometry': ProjectGeometry,
             'assembly.solve': SpatialDocument, 'project.frame_bag_template': DocumentPayload, 'assembly.front_end': AssemblyFrontEnd, 'assembly.seating': AssemblyFrontEnd, 'assembly.drivetrain': AssemblyFrontEnd, 'assembly.brakes': AssemblyFrontEnd, 'assembly.mass_properties': AssemblyFrontEnd,
             'import.csv': ImportCSV, 'import.bcad': ImportBCAD, 'import.bikegeocalc': ImportBikegeocalc}


def operation_schemas():
    """JSON schemas for each payload in the contract operation registry."""
    return {name: model.model_json_schema() for name, model in PAYLOAD_MODELS.items()}


def workshop_allowance(head_mm=(0, 0), bb_mm=(0, 0)):
    """#245: the workshop setup keys of a facing allowance per head tube end and BB shell side."""
    return {'head_top_allowance_mm': float(head_mm[0]), 'head_bottom_allowance_mm': float(head_mm[1]),
            'bb_left_allowance_mm': float(bb_mm[0]), 'bb_drive_allowance_mm': float(bb_mm[1])}
