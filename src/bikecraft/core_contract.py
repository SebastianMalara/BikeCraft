"""Version 1 JSON boundary models; no filesystem, catalog, or solver access."""
import math
from typing import Annotated, Any, Literal

from pydantic import BaseModel, ConfigDict, Field, StrictStr, field_validator, model_validator


MiterCadJoint = Literal['top_seat', 'top_head', 'down_head', 'down_bb', 'down_bb_seat',
                        'seat_left_seat', 'seat_drive_seat', 'chain_left_bb', 'chain_drive_bb',
                        'seat_left_dropout', 'seat_drive_dropout', 'chain_left_dropout', 'chain_drive_dropout',
                        'seat_bridge_drive', 'seat_bridge_left', 'chain_bridge_drive', 'chain_bridge_left']
# #295: `seat_bb` is a study and template joint only (no CAD or CNC cut).
MiterStudyJoint = MiterCadJoint | Literal['seat_bb'] | Annotated[str, Field(pattern=r"^extra:[a-z][a-z0-9-]{0,23}:(start|end)$")]
ConnectivityKind = Literal['frame', 'bakfiets', 'tandem', 'power_unit', 'graph']
MiterCncJoint = MiterCadJoint


class ContractModel(BaseModel):
    model_config = ConfigDict(extra='forbid', allow_inf_nan=False)


def validate_json(value: Any) -> None:
    """Reject non-JSON values and non-finite floats recursively."""
    if value is None or type(value) in (str, bool, int):
        return
    if type(value) is float:
        if math.isfinite(value): return
        raise ValueError('Non-finite number is not valid JSON')
    if type(value) is list:
        for item in value: validate_json(item)
        return
    if type(value) is dict and all(type(key) is str for key in value):
        for item in value.values(): validate_json(item)
        return
    raise ValueError('Expected JSON values with string object keys')


class CoreRequest(ContractModel):
    contract_version: Literal[1]
    operation: StrictStr
    payload: dict[str, Any]
    request_id: StrictStr | None = None

    @field_validator('contract_version', mode='before')
    @classmethod
    def strict_version(cls, value):
        if type(value) is not int or value != 1: raise ValueError('Unsupported contract version')
        return value

    @field_validator('payload', mode='before')
    @classmethod
    def json_payload(cls, value):
        validate_json(value)
        return value


class EngineIdentity(ContractModel):
    id: StrictStr
    version: StrictStr


class CoreError(ContractModel):
    code: StrictStr
    path: StrictStr
    message: StrictStr


class CoreResponse(ContractModel):
    contract_version: Literal[1] = 1
    engine: EngineIdentity
    generator_versions: dict[str, str]
    host_adapter: dict[str, Any]
    request_id: str | None
    ok: bool
    result: Any = None
    errors: list[CoreError] = Field(default_factory=list)

    @field_validator('contract_version', mode='before')
    @classmethod
    def strict_version(cls, value):
        if type(value) is not int or value != 1: raise ValueError('Unsupported contract version')
        return value

    @model_validator(mode='after')
    def consistent(self):
        if self.ok and (self.errors or self.result is None):
            raise ValueError('Success requires a result and no errors')
        if not self.ok and (not self.errors or self.result is not None):
            raise ValueError('Failure requires errors and no result')
        validate_json(self.result)
        validate_json(self.host_adapter)
        return self
