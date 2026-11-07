import importlib.util
import tempfile
import unittest
from pathlib import Path

MODULE = Path(__file__).resolve().parents[1] / 'pro20_compare.py'
spec = importlib.util.spec_from_file_location('pro20_compare', MODULE)
pro = importlib.util.module_from_spec(spec)
spec.loader.exec_module(pro)


class Pro20ComparisonTests(unittest.TestCase):
    def test_csv_exact_match_and_duplicate_conflict(self):
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / 'export.csv'
            path.write_text('Categorie ,Dimensione ,Valore ,Unità \nTelaio ,Reach ,392,mm\nTelaio ,Reach ,392,mm\n', encoding='utf-8')
            result = pro.csv_value(path, 'Telaio', 'Reach', 'mm')
            self.assertEqual(result['value'], 392)
            self.assertEqual(len(result['matches']), 2)
            with self.assertRaises(ValueError):
                pro.csv_value(path, 'Telaio', 'Reach', '°')
            path.write_text(path.read_text(encoding='utf-8') + 'Telaio ,Reach ,393,mm\n', encoding='utf-8')
            with self.assertRaises(ValueError):
                pro.csv_value(path, 'Telaio', 'Reach', 'mm')

    def test_comparison_requires_hashed_sources_and_finite_tolerance(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp)
            source = root / 'witness.json'
            source.write_text('{}', encoding='utf-8')
            case = {'case_id': 'P35', 'pro_version': '20.1', 'setup': 'Example only',
                    'input_equivalence': 'Same test setup', 'acceptance_basis': 'Example tolerance',
                    'pro_source': {'path': source.name, 'sha256': pro.digest(source)},
                    'bikecraft_source': {'path': source.name, 'sha256': pro.digest(source)},
                    'measurements': [{'name': 'reach', 'unit': 'mm', 'pro': 392,
                                      'bikecraft': 392.3, 'absolute_tolerance': 0.5}]}
            result = pro.compare(case, root)
            self.assertEqual(result['status'], 'compared')
            self.assertTrue(result['measurements'][0]['within_tolerance'])
            source.write_text('changed', encoding='utf-8')
            self.assertEqual(pro.compare(case, root)['status'], 'incomplete')
            case['measurements'][0]['absolute_tolerance'] = float('nan')
            self.assertTrue(any('finite' in s for s in pro.compare(case, root)['issues']))

    def test_each_shipped_template_is_incomplete(self):
        import json
        directory = MODULE.parent.parent / 'docs' / 'research' / 'pro20-cases'
        cases = sorted(directory.glob('P*.json'))
        self.assertEqual(len(cases), 10)
        for path in cases:
            with self.subTest(path=path):
                self.assertEqual(pro.compare(json.loads(path.read_text()), directory)['status'], 'incomplete')

    def test_svg_landmarks_remove_scale_rotation_and_translation(self):
        result = pro.svg_landmarks({
            'rearHub': [100, 50], 'frontHub': [180, 110],
            'bottomBracket': [129, 78], 'headTop': [190, 55],
        })
        self.assertEqual(result['axle_span_svg_units'], 100)
        points = result['normalized']
        for name, target in [('rearHub', [0, 0]), ('frontHub', [1, 0]),
                             ('bottomBracket', [.4, -.05]), ('headTop', [.75, .5])]:
            with self.subTest(name=name):
                for measured, expected in zip(points[name], target):
                    self.assertAlmostEqual(measured, expected)

        with self.assertRaisesRegex(ValueError, 'right-facing'):
            pro.svg_landmarks(dict.fromkeys(points, [100, 50]))


if __name__ == '__main__':
    unittest.main()
