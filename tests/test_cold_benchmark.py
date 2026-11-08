import importlib.util
from pathlib import Path
import sys

import pytest


spec = importlib.util.spec_from_file_location('benchmark_cold', Path('scripts/benchmark_cold.py'))
sys.path.insert(0, str(Path('scripts').resolve()))
cold = importlib.util.module_from_spec(spec)
spec.loader.exec_module(cold)


def test_child_measurement_and_timeout():
    response, measurement = cold.measure_process(
        [sys.executable, '-c', 'import json,sys; print(json.dumps(json.load(sys.stdin)))'], b'{"ok":true}', 5)
    assert response == {'ok': True}
    assert measurement['wall_ms'] > 0 and measurement['peak_rss_bytes'] > 0
    with pytest.raises(TimeoutError):
        cold.measure_process([sys.executable, '-c', 'import time; time.sleep(2)'], b'', .05)


def test_parity_rejects_structural_or_numeric_differences():
    cold.assert_parity({'point': [1.0, 2.0]}, {'point': [1.0, 2.0]})
    with pytest.raises(ValueError): cold.assert_parity({'point': [1.1, 2]}, {'point': [1, 2]})
    with pytest.raises(ValueError): cold.assert_parity({}, {'point': [1, 2]})
