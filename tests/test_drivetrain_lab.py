"""Single-cable lab evidence, calculation and project/MCP round trips."""
import copy
import csv
import io
import json
import math
from pathlib import Path

import pytest

from bikecraft import native_runtime, reference_engine
from bikecraft.assembly import load_project
from bikecraft.server import drivetrain_lab_analyze, drivetrain_lab_export, drivetrain_lab_save


REFERENCE = [52.9, 47.8, 42.6, 37.8, 32.5, 27.7, 21.1, 15.8, 11.1, 5.9, 0]


def study(**values):
    return native_runtime.run("drivetrain.lab.analyze", {"study": values})


def test_alfine_sequence_exposes_source_and_unknown_engagement():
    result = drivetrain_lab_analyze()
    assert [row["target_mm"] for row in result["rows"]] == REFERENCE
    assert [row["signed_step_mm"] for row in result["rows"][:-1]] == pytest.approx(
        [-5.1, -5.2, -4.8, -5.3, -4.8, -6.6, -5.3, -4.7, -5.2, -5.9]
    )
    assert result["rows"][-1]["signed_step_mm"] is None
    assert all(row["take_up_mm"] is None for row in result["rows"])
    assert result["target_span_mm"] == 52.9
    assert result["alignment_gear"] == 6 and result["fixing_mm"] == 184
    assert result["source_data"]["sources"]["allen"]["official"] is False
    assert result["source_data"]["reference"]["alternative_release_6_to_7_mm"] == 6.4
    assert result["support"]["status"] == "green"
    assert result["verdict"]["status"] == "unknown"


@pytest.mark.parametrize(("hub", "control", "support", "fixing"), [
    ("s700", "sl_s700", "green", 184),
    ("s700", "jtek", "green", 184),
    ("s7001_chain", "jtek", "unknown", 184),
    ("s7001_chain", "sb_n110", "green", 184),
    ("s7001_belt", "sb_n110_short", "green", None),
])
def test_exact_hub_joint_and_alternative_remain_distinct(hub, control, support, fixing):
    result = study(hub=hub, shifter=control)
    assert result["hub"]["id"] == hub and result["shifter"]["id"] == control
    assert result["support"]["status"] == support
    assert result["fixing_mm"] == fixing
    assert result["engagement"]["status"] == "unknown"


def test_equal_travel_is_a_hard_minimum_with_no_percentage_allowance():
    data = study(shifter="equal", drum="4", personal_margin_percent=100)
    assert [row["check"]["status"] for row in data["drums"]] == ["red", "red", "red", "red", "green"]
    assert data["verdict"]["reason"] == "travel_too_short"
    assert data["verdict"]["overshoot_percent"] == pytest.approx(5.8)
    assert data["engagement"]["status"] == "unknown"
    assert data["drums"][-1]["check"]["headroom_mm"] == pytest.approx(2.1)
    assert data["plate_check"]["reason"] == "no_alfine_plate"
    enough = study(shifter="equal", drum="5", overrides={"reserve_mm": 4})
    assert enough["selected_travel"]["status"] == "green"
    assert enough["requested_reserve_met"] is False
    assert enough["verdict"]["reason"] == "missing_windows"
    stock = study(shifter="equal", drum="5", plate="002", lever_revision="0101")
    assert stock["plate"]["diameter_mm"] == 18.5
    assert stock["plate_check"]["reason"] == "plate_outside_lineup"
    assert stock["verdict"]["status"] == "unknown"


def test_equal_detents_use_radius_and_windows_with_unused_travel():
    angles = [math.degrees((position + 0.5) / 12) for position in REFERENCE]
    setup = {"detent_deg": angles,
             "engagement_min_mm": [position - 0.15 for position in REFERENCE],
             "engagement_max_mm": [position + 0.15 for position in REFERENCE],
             "offset_mm": -0.5, "uncertainty_mm": 0.1}
    fit = study(shifter="equal", drum="5", overrides=setup)
    assert fit["selected_travel"]["status"] == "green"
    assert fit["verdict"] == {"status": "green", "reason": "modeled_windows"}
    assert fit["rows"][5]["detent_mm"] == pytest.approx(28.2)
    assert fit["rows"][5]["detent_error_mm"] == pytest.approx(0.)
    assert fit["rows"][0]["detent_mm"] == pytest.approx(53.4)
    assert fit["rows"][-1]["detent_mm"] == pytest.approx(0.5)
    assert study(shifter="equal", drum="5", overrides={"detent_deg":angles})["engagement"]["status"] == "unknown"

    uniform = [math.degrees((52.9 * (10 - gear) / 10 + 0.5) / 12) for gear in range(11)]
    wrong_pitch = study(shifter="equal", drum="5", overrides={**setup, "detent_deg":uniform})
    assert wrong_pitch["selected_travel"]["status"] == "green"
    assert wrong_pitch["verdict"]["reason"] == "no_engagement_offset"
    assert wrong_pitch["rows"][5]["detent_error_mm"] == pytest.approx(-1.25)
    radius = study(shifter="equal", drum="5", overrides={**setup, "effective_radius_mm":12.5})
    assert radius["engagement"]["reason"] == "detent_beyond_stop"
    short_drum = study(shifter="equal", drum="4", overrides={**setup, "diameter_mm":24})
    assert short_drum["verdict"]["reason"] == "travel_too_short"
    assert short_drum["engagement"]["reason"] == "detent_beyond_stop"


def test_engagement_uses_one_offset_for_both_sweeps_and_checks_end_gears():
    readings = [position - 0.3 for position in REFERENCE]
    adjustments = dict(take_up_mm=readings, release_mm=readings,
                       engagement_min_mm=[p - 0.15 for p in REFERENCE],
                       engagement_max_mm=[p + 0.15 for p in REFERENCE],
                       uncertainty_mm=0.1, adjustment_max_mm=1)
    result = study(shifter="custom", overrides=adjustments)
    assert result["engagement"]["reason"] == "modeled_windows"
    assert result["offset_mm"] == pytest.approx(0.25)
    assert result["rows"][0]["take_up_error_mm"] == pytest.approx(-0.05)
    pull_only = study(shifter="custom", overrides={**adjustments, "release_mm": [None] * 11})
    assert pull_only["engagement"]["status"] == "unknown"
    bad_release = [*readings[:-1], -0.75]
    refused = study(shifter="custom", overrides={**adjustments, "release_mm": bad_release})
    assert refused["engagement"] == {"status": "red", "reason": "no_engagement_offset"}


def test_project_migrations_retains_override_and_leaves_installed_parts():
    old = json.loads(Path("examples/gravel-drivetrain.json").read_text())
    baseline = native_runtime.run("document.normalize", {"document": old})["document"]
    assert "drivetrain_lab" not in baseline
    target = [None] * 11
    target[5] = 27.5
    saved = drivetrain_lab_save(old, {"hub":"s700", "shifter":"jtek",
                              "overrides":{"target_mm":target, "note":"User's documented value"}})["document"]
    assert {k:v for k,v in saved.items() if k != "drivetrain_lab"} == baseline
    assert load_project(saved).model_dump(mode="json")["drivetrain_lab"] == saved["drivetrain_lab"]
    assert native_runtime.run("document.normalize", {"document":saved})["document"] == saved
    assert drivetrain_lab_analyze(document=saved)["rows"][5]["target_mm"] == 27.5
    changed = copy.deepcopy(saved)
    changed["drivetrain"]["catalog"] = {"internal_drive":{"id":"shimano-sg-s7001-11"}}
    assert drivetrain_lab_analyze(document=changed)["baseline_changed"]
    edited = native_runtime.run("assembly.drivetrain", {"document":saved, "changes":{"cadence_rpm":77}})["document"]
    assert edited["drivetrain_lab"] == saved["drivetrain_lab"]


def test_exports_are_reopenable_and_keep_sources():
    original = study(shifter="equal", drum="4", overrides={"diameter_mm":21.9, "note":"Reference link"})
    saved = json.loads(drivetrain_lab_export(original["study"], "study")["content"])
    assert study(**saved) == original
    report = json.loads(drivetrain_lab_export(saved, "json")["content"])
    assert report["source_data"]["sources"]["growtac_manual"]["section"] == "p. 1, §6-2-3"
    rows = list(csv.DictReader(io.StringIO(drivetrain_lab_export(saved, "csv")["content"])))
    assert len(rows) == 11 and float(rows[5]["signed_step_mm"]) == pytest.approx(-6.6)
    assert rows[0]["reason"] == "travel_too_short"
    assert rows[0]["detent_deg"] == ""


@pytest.mark.parametrize(("overrides", "field"), [
    ({"target_mm": [0] * 11}, "overrides/target_mm"),
    ({"take_up_mm": [0, 5] + [None] * 9}, "overrides/take_up_mm"),
    ({"fixing_mm": -184}, "overrides/fixing_mm"),
    ({"detent_deg": [721] + [None] * 10}, "overrides/detent_deg"),
    ({"adjustment_max_mm": -1}, "overrides/adjustment_max_mm"),
    ({"note": "a" * 2001}, "overrides/note"),
])
def test_invalid_values_rejected_at_fields(overrides, field):
    with pytest.raises(native_runtime.NativeCoreError) as failure:
        study(overrides=overrides)
    assert failure.value.errors[0]["path"] == "/payload/study/" + field
    request = {"contract_version":1, "operation":"drivetrain.lab.analyze",
               "payload":{"study":{"overrides":overrides}}}
    assert reference_engine.execute(request)["errors"] == failure.value.errors


def test_unknown_study_version_rejected_without_migration():
    with pytest.raises(native_runtime.NativeCoreError, match="Unsupported"):
        study(evidence_version=2)
