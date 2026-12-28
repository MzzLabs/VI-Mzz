import unittest
from timeline import review, metrics

BASE = ['present_queue: presents: frame_generation=false',
        '2026-12-17T01:00:00Z driving telemetry {}',
        'mzz005 present first=0 us=[40000, 60000]',
        'times between presents over 2 frames:',
        'mzz005 storage queue_max_us=1 status_max_us=2 lane_depth_max=3 staging_refusals=0 completed=3 stored=1 failed=0']


class TimelineTests(unittest.TestCase):
    def test_tail(self):
        r = metrics([40000]*99 + [200000])
        self.assertEqual(r['low_1pct_host_fps'], 5)
        self.assertEqual(r['quantile_ms']['99'], 40)
        self.assertEqual(r['excess_over_50_ms'], 150)

    def test_stream(self):
        r = review(BASE)
        self.assertEqual(r['by_mode']['off']['host_fps'], 20)
        self.assertIsNone(r['by_mode']['off']['low_1pct_host_fps'])
        self.assertEqual(r['windows'][0]['storage']['stored'], 1)

    def test_changed(self):
        r = review(BASE[:1]+['FSR frame generation: on (2x)']+BASE[1:])
        self.assertFalse(r['by_mode'])

    def test_broken(self):
        for log in (BASE[:-1], BASE[:2]+BASE[3:], BASE+BASE, [],
                    ['frame meter: 1 reports dropped']+BASE):
            with self.assertRaises(ValueError):
                review(log)

    def test_invalid(self):
        for arr in ([], [0], [-1], [True]):
            with self.assertRaises(ValueError):
                metrics(arr)
