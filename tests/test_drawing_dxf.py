"""Independent DXF entity, scale and public entry-point witnesses."""
import json
import os
from pathlib import Path
import subprocess
import sys

import pytest
from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

from bikecraft import native_runtime
from bikecraft.solidcraft import decode_result

FIXTURES = Path("tests/fixtures/core_contract/v1")


def fixture(name):
    return json.loads((FIXTURES / f"{name}.json").read_text())


def entities(dxf):
    """Read only the entity portion as pairs of DXF group codes and values."""
    lines = dxf.splitlines()
    pairs = list(zip(lines[::2], lines[1::2], strict=True))
    assert pairs[-1] == ("0", "EOF")
    assert pairs[pairs.index(("9", "$INSUNITS")) + 1] == ("70", "4")
    start = pairs.index(("2", "ENTITIES")) + 1
    end = pairs.index(("0", "ENDSEC"), start)
    polylines = []
    for code, value in pairs[start:end]:
        if code == "0":
            assert value == "LWPOLYLINE"
            polylines.append({"x": [], "y": []})
        elif code in ("10", "20"):
            polylines[-1]["x" if code == "10" else "y"].append(float(value))
        elif code in ("8", "70", "90"):
            polylines[-1][code] = value
    for polyline in polylines:
        assert len(polyline["x"]) == len(polyline["y"]) == int(polyline["90"])
    return polylines


def test_dxf_preserves_model_origin_orientation_scale_and_revision():
    document = fixture("road")
    result = native_runtime.drawing_dxf(document)
    assert result == native_runtime.drawing_dxf(document)
    assert result["scale"] == 1 and result["units"] == "mm"
    assert result["revision"] == native_runtime.drawing_sheet(document)["sheet"]["revision"]
    assert result["revision"] in result["dxf"]
    paths = entities(result["dxf"])
    assert {path["8"] for path in paths} == {"CONTOURS", "LABELS", "STROKES"}
    rear_tire = next(path for path in paths if path["8"] == "STROKES" and
                     max(path["x"]) < 0 and max(path["y"]) - min(path["y"]) > 670)
    assert rear_tire["70"] == "1"
    assert max(rear_tire["y"]) - min(rear_tire["y"]) == pytest.approx(678, abs=0.001)
    assert (max(rear_tire["y"]) + min(rear_tire["y"])) / 2 == pytest.approx(70.653742, abs=0.001)
    rear_x = -(410**2 - 70.653742**2)**0.5
    assert (max(rear_tire["x"]) + min(rear_tire["x"])) / 2 == pytest.approx(rear_x, abs=0.001)


@pytest.mark.parametrize(("name", "view"), [("road", "top"), ("assembly_flat", "cockpit")])
def test_auxiliary_views_and_revision(name, view):
    document = fixture(name)
    result = native_runtime.drawing_dxf(document, view)
    assert result["view"] == view and result["filename"] == f"bikecraft-{view}.dxf"
    assert entities(result["dxf"])
    assert result["revision"] == native_runtime.drawing_dxf(document, "side")["revision"]


@pytest.mark.asyncio
async def test_dxf_cli_and_mcp_share_the_native_payload():
    source = FIXTURES / "road.json"
    document = fixture("road")
    output = subprocess.check_output(
        [sys.executable, "-m", "bikecraft.cli", "draw", str(source), "--format", "dxf", "--view", "top"],
        text=True,
    )
    env = {**os.environ, "PYTHONPATH": str(Path("src").resolve())}
    server = StdioServerParameters(command=sys.executable, args=["-m", "bikecraft.server"], env=env)
    async with stdio_client(server) as (reader, writer):
        async with ClientSession(reader, writer) as session:
            await session.initialize()
            reply = await session.call_tool("drawing_dxf", {"document": document, "view": "top"})
            assert not reply.isError
            assert decode_result(reply)["dxf"] == output
