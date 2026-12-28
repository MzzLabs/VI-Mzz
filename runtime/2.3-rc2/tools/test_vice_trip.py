import tempfile
import unittest
from pathlib import Path
import vice_trip as trip


class TripTests(unittest.TestCase):
    def test_strict_and_disjoint(self):
        self.assertEqual(trip.stats([70000,70001])["over_70ms"],1)
        self.assertEqual(trip.stats([100,300,200])["p99"],300)
        self.assertEqual(sum(b-a for a,b in trip.DRIVE),159)
        with self.assertRaises(ValueError):
            trip.windows(0,[(1,3),(2,6)])
        rows = [dict(present_id=i,end_us=i*10,lost=0,gap_us=10) for i in [1,2,4]]
        self.assertEqual(len(list(trip.segment(rows,10,40))),2)
        with self.assertRaises(ValueError):
            list(trip.segment(rows,10,41))

    def test_events_do_not_link_across_cuts(self):
        with tempfile.TemporaryDirectory() as d:
            src = Path(d)/"flight.events.csv"
            src.write_text("t_us,kind,id,lane,a,b,c,d,lost\n"
                           "1,reserve,1,1,1,1,0,0,0\n"
                           "200000,chunk,1,1,0,0,0,180000,0\n"
                           "210000,dispatch,2,2,200000,1,0,0,0\n"
                           "250000,block,2,1,5,0,0,0,0\n"
                           "410000,tick,0,0,0,1000,0,0,0\n",encoding="utf-8")
            report=trip.details(src,[(10000,300000),(350000,400000)],[370000])
            self.assertTrue(report["events_span_selection"])
            self.assertEqual(report["late_with_half_wait_inside_prior_chunks"],1)
            self.assertIsNone(report["next_gap_over_70ms_within_5s_after_late_dispatch_us"])
            self.assertEqual(report["admission_causes_nonexclusive"],{"block_slots":1,"block_bytes":1})
            self.assertEqual(report["late_by_lane"],{"2":1})
            self.assertIsNone(trip.details(Path(d)/"missing.csv",[],[]))


if __name__=="__main__":
    unittest.main()
