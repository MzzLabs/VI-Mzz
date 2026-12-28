import io
import unittest
from pacing import samples, report
from trial import environment, hitches

OFF = "present_queue: presents: frame_generation=false"
HOST = "host: 18.0 fps, 55.5 ms/frame (6 ms preparing: copies 0; 2 ms on the GPU), 3600 draws/frame; dropped per frame: 0 without a host pipeline"
P = "times between presents over 10 frames: 99th 85.5, longest 110"
T = 'driving telemetry {"tex_made":%d}'
HEADER = "present_id,gap_ms,pre_submit_ms,max_submit_ms,present_ms,pso_ms,tex_drain_ms,bink_ms,draws,fg\n"
FRAME = "1,70,20,1,2,0,0,0,4000,off\n"


class Tests(unittest.TestCase):
    def test_unknown(self):
        self.assertIn("unknown", report(list(samples([HOST], 0))))

    def test_transition(self):
        rows = list(samples([OFF, HOST, "FSR frame generation: on (2x)", HOST, HOST], 3000))
        self.assertEqual([x["mode"] for x in rows], ["off", "fsr2x"])

    def test_rates_and_reset(self):
        rows = list(samples([OFF, T % 12, P, HOST, T % 42, P, HOST, T % 1, P, HOST], 3000))
        self.assertNotIn("tex_made", rows[0])
        self.assertEqual(rows[1]["tex_made"], 3)
        self.assertNotIn("tex_made", rows[2])

    def test_missing(self):
        self.assertNotIn("p99", list(samples([P, HOST, HOST], 0))[1])

    def test_scope(self):
        parent = {"LARP_SENDPREP": "0"}
        self.assertEqual(environment(parent, True, "trace")["LARP_SENDPREP"], "1")
        self.assertEqual(parent, {"LARP_SENDPREP": "0"})

    def test_overlap(self):
        self.assertEqual(hitches(io.StringIO((HEADER + FRAME)*2))["above50_dense"], 1)

    def test_conflict(self):
        with self.assertRaises(ValueError):
            hitches(io.StringIO(HEADER + FRAME + FRAME.replace("70", "71")))

    def test_corrupt(self):
        with self.assertRaises(ValueError):
            hitches(io.StringIO(HEADER + "1,2"))
