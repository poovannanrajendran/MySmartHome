import csv
import io
import json
import tempfile
import unittest
from pathlib import Path

from tools.tinytuya import stage

DEVICE = '00000000-0000-0000-0000-000000000001'


class StageTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.root = Path(self.temp.name)
        self.samples = self.root / 'samples'
        self.samples.mkdir()
        self.review = self.root / 'review.csv'

    def sample(self, name, timestamp):
        (self.samples / name).write_text(json.dumps({'timestamp_utc': timestamp, 'dps': {'1': True}}))

    def run_stage(self, rows, device=DEVICE, counters=False):
        with self.review.open('w', newline='') as stream:
            writer = csv.writer(stream)
            writer.writerow(['sample', 'state', 'power_w'] + (['counter_mwh', 'reset_verified'] if counters else []))
            writer.writerows(rows)
        out, err = io.StringIO(), io.StringIO()
        result = stage.run(['--samples-dir', str(self.samples), '--reviewed-csv', str(self.review), '--device-id', device], stdout=out, stderr=err)
        return result, out.getvalue(), err.getvalue()

    def test_sorted_deduplicated_and_stable_across_equivalent_timestamps(self):
        self.sample('sample-a.json', '2026-01-01T00:00:01.000Z')
        self.sample('sample-b.json', '2026-01-01T00:00:00Z')
        self.sample('sample-c.json', '2026-01-01T00:00:01Z')
        rows = [('sample-a.json', 'charging', '7000'), ('sample-b.json', 'waiting', ''), ('sample-c.json', 'charging', '7000')]
        code, output, _ = self.run_stage(rows)
        self.assertEqual(code, 0)
        lines = [line.split('\t') for line in output.splitlines()]
        self.assertEqual(len(lines), 2)
        self.assertEqual([row[3] for row in lines], ['2026-01-01T00:00:00.000000Z', '2026-01-01T00:00:01.000000Z'])
        self.assertEqual(lines[0][0:2], [DEVICE, 'tuya_local'])
        self.assertEqual(lines[0][4:], ['waiting', 'missing'])
        self.assertEqual(self.run_stage(rows[::-1])[1], output)

    def test_rejects_conflicts_and_emits_nothing(self):
        self.sample('sample-a.json', '2026-01-01T00:00:01Z')
        self.sample('sample-b.json', '2026-01-01T00:00:01.000Z')
        code, output, _ = self.run_stage([('sample-a.json', 'charging', '1'), ('sample-b.json', 'charging', '2')])
        self.assertNotEqual(code, 0)
        self.assertEqual(output, '')

    def test_optional_counter_columns_emit_eight_fields_and_deduplicate_exactly(self):
        self.sample('sample-a.json', '2026-01-01T00:00:01Z')
        self.sample('sample-b.json', '2026-01-01T00:00:01.000Z')
        rows = [('sample-a.json', 'completed', '0', '', 'false'), ('sample-b.json', 'completed', '0', '', 'false')]
        code, output, _ = self.run_stage(rows, counters=True)
        self.assertEqual(code, 0)
        self.assertEqual(len(output.splitlines()), 1)
        fields = output.splitlines()[0].split('\t')
        self.assertEqual(len(fields), 8)
        self.assertEqual(fields[4:], ['completed', '0', 'missing', 'false'])

    def test_optional_counter_accepts_known_counter_and_verified_reset(self):
        self.sample('sample-a.json', '2026-01-01T00:00:01Z')
        code, output, _ = self.run_stage([('sample-a.json', 'charging', '1', '12000', 'true')], counters=True)
        self.assertEqual(code, 0)
        self.assertEqual(output.splitlines()[0].split('\t')[6:], ['12000', 'true'])

    def test_completed_requires_zero_power_and_counter_fields_are_validated(self):
        self.sample('sample-a.json', '2026-01-01T00:00:01Z')
        for row in [
            ('sample-a.json', 'completed', '1', '', 'false'),
            ('sample-a.json', 'completed', '', '', 'false'),
            ('sample-a.json', 'waiting', '', '-1', 'false'),
            ('sample-a.json', 'waiting', '', '9223372036854775808', 'false'),
            ('sample-a.json', 'waiting', '', '', 'true'),
            ('sample-a.json', 'waiting', '', '', 'yes'),
        ]:
            with self.subTest(row=row):
                code, output, _ = self.run_stage([row], counters=True)
                self.assertNotEqual(code, 0)
                self.assertEqual(output, '')

    def test_counter_conflict_at_duplicate_timestamp_is_rejected(self):
        self.sample('sample-a.json', '2026-01-01T00:00:01Z')
        self.sample('sample-b.json', '2026-01-01T00:00:01.000Z')
        code, output, _ = self.run_stage([
            ('sample-a.json', 'charging', '1', '10', 'false'),
            ('sample-b.json', 'charging', '1', '11', 'false'),
        ], counters=True)
        self.assertNotEqual(code, 0)
        self.assertEqual(output, '')

    def test_invalid_inputs_are_atomic(self):
        self.sample('sample-a.json', '2026-01-01T00:00:01Z')
        self.sample('sample-b.json', 'not-a-timestamp')
        for bad in [('sample-a.json', 'offline', '0'), ('../outside.json', 'waiting', ''), ('sample-a.json', 'unknown', ''), ('sample-a.json', 'charging', '-1'), ('sample-a.json', 'charging', '2147483648'), ('sample-b.json', 'waiting', '')]:
            with self.subTest(bad=bad):
                code, output, _ = self.run_stage([('sample-a.json', 'waiting', ''), bad])
                self.assertNotEqual(code, 0)
                self.assertEqual(output, '')
        self.assertNotEqual(self.run_stage([('sample-a.json', 'waiting', '')], 'invalid')[0], 0)

    def test_symlink_escape_and_bad_header_rejected(self):
        outside = self.root / 'outside.json'
        outside.write_text('{"timestamp_utc":"2026-01-01T00:00:00Z"}')
        (self.samples / 'sample-link.json').symlink_to(outside)
        self.assertNotEqual(self.run_stage([('sample-link.json', 'waiting', '')])[0], 0)
        self.review.write_text('sample,state,incorrect\nsample-link.json,waiting,\n')
        out, err = io.StringIO(), io.StringIO()
        self.assertNotEqual(stage.run(['--samples-dir', str(self.samples), '--reviewed-csv', str(self.review), '--device-id', DEVICE], stdout=out, stderr=err), 0)
        self.assertEqual(out.getvalue(), '')


if __name__ == '__main__':
    unittest.main()
