"""Studio's typed-value ranges (geometry-limits.js) match FrameSpec in both engines."""
import json
import re
from pathlib import Path

from annotated_types import Ge, Gt, Le, Lt

from bikecraft import native_runtime
from bikecraft.models import FrameSpec

ASSETS = Path(__file__).resolve().parents[1] / 'src/bikecraft/studio_assets'


def studio_limits():
    source = (ASSETS / 'geometry-limits.js').read_text()
    rows = re.findall(r'^  (\w+): \[(-?[\d.]+), (-?[\d.]+), (true|false), (true|false)\],$', source, re.M)
    return {key: (float(low), float(high), low_in == 'true', high_in == 'true')
            for key, low, high, low_in, high_in in rows}


def test_studio_limits_match_the_python_frame_spec():
    limits = studio_limits()
    assert len(limits) >= 20 and 'head_angle' in limits
    for key, (low, high, low_in, high_in) in limits.items():
        meta = FrameSpec.model_fields[key].metadata
        bounds = {type(item): getattr(item, {Ge: 'ge', Gt: 'gt', Le: 'le', Lt: 'lt'}[type(item)])
                  for item in meta if type(item) in (Ge, Gt, Le, Lt)}
        if key == 'reach':  # FrameSpec checks the wider front-cargo reach in a validator.
            continue
        assert bounds.get(Ge if low_in else Gt) == low, key
        assert bounds.get(Le if high_in else Lt) == high, key


def test_studio_limits_match_the_rust_frame_spec_edges():
    base = native_runtime.run('project.new', {'preset': 'road'})['document']

    def accepted(key, value):
        document = json.loads(json.dumps(base))
        document['geometry'][key] = value
        try:
            native_runtime.run('frame.solve', {'document': document})
        except Exception as error:  # noqa: BLE001 - any refusal counts
            return 'Invalid frame specification' not in str(error) and 'validation' not in str(error).lower()
        return True

    for key in ('head_angle', 'seat_angle', 'stack'):
        low, high, low_in, high_in = studio_limits()[key]
        assert not accepted(key, low) and not accepted(key, high), key
