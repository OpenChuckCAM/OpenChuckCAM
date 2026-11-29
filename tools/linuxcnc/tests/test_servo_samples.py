# SPDX-License-Identifier: AGPL-3.0-or-later
"""GC-10, OI-2030 (issue #771): every servo period's sample is read, and a
lost one is reported, never passed over."""
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from servo_samples import parse


class ServoSamples(unittest.TestCase):
    def test_req_gc_10_each_line_is_a_sample_at_its_servo_period(self):
        samples, lost = parse([
            "0 0.0 0.0 30.0 0.0 0\n",
            "1 0.1 0.0 30.0 0.36 12\n",
            "2 0.2 0.0 30.0 0.72 12\n",
        ])
        self.assertEqual(lost, 0)
        self.assertEqual(len(samples), 3)
        self.assertEqual(samples[1], (0.001, 12, [0.1, 0.0, 30.0, 0.36]))
        self.assertAlmostEqual(samples[2][0], 0.002)

    def test_req_gc_10_a_gap_in_the_numbers_is_counted_as_lost(self):
        # halsampler numbers every sample it takes from the FIFO: 3 and 4
        # are missing, so a corner there could not be seen.
        samples, lost = parse([
            "1 0 0 0 0 5\n", "2 0 0 0 1 5\n", "5 0 0 0 4 5\n", "6 0 0 0 5 5\n",
        ])
        self.assertEqual(lost, 2)
        self.assertEqual([s[0] for s in samples], [0.001, 0.002, 0.005, 0.006])

    def test_req_nfr_07_malformed_lines_are_skipped_not_fatal(self):
        samples, lost = parse([
            "", "overrun\n", "1 0 0 0\n", "2 a 0 0 0 3\n", "3 1 2 3 4 7\n",
        ])
        self.assertEqual(samples, [(0.003, 7, [1.0, 2.0, 3.0, 4.0])])
        self.assertEqual(lost, 0)

    def test_req_nfr_07_no_lines_give_no_samples(self):
        self.assertEqual(parse([]), ([], 0))


if __name__ == "__main__":
    unittest.main()
