import unittest
from vice_frames import analyse, renderer_events

HEADER="present_id,end_us,gap_us,pre_us,fg,pso_us,ds_wait_us,mips_us,defer,draws,ram_free,commit_free,gpu_room,pool,step,extra,job_us,camera,mip_published,mip_failed,refused,queue_peak_us,gap_peak_us,gpu_pct,dispatch_us,device_us,retries,flush_us,overflow,lost"

def trace(drop=0,fg=0,lost=0):
    yield HEADER
    for i in range(1,201):
        if i!=drop:
            yield ",".join(map(str,[i, i*50000, 150000 if i==200 else 50000,0,fg]+[0]*24+[lost]))

class Coverage(unittest.TestCase):
    def test_slowest_percent_is_not_p99(self):
        r=analyse(trace(),1,200,True)
        self.assertEqual((r["native_low_1pct_fps"],r["frame_p99_ms"]),(10,50))
        self.assertEqual(r["pauses"]["100"]["count"],1)

    def test_never_infer_native_on_incomplete_data(self):
        for data in [trace(drop=3),trace(drop=1),trace(fg=29),trace(lost=2)]:
            self.assertIsNone(analyse(data,1,200,True)["native_low_1pct_fps"])
        self.assertIsNone(analyse(trace(),1,200)["native_low_1pct_fps"])
        self.assertIsNone(analyse(trace(),native=True)["native_low_1pct_fps"])
        with self.assertRaises(ValueError):
            analyse([HEADER,"1,2"])

    def test_switches(self):
        events=renderer_events(["time Streamline: DLSS Frame Generation switched on=true times=2 result=\"ok\"",
                                 "next Streamline: DLSS Super Resolution set up setup=x render=[1472, 832]"])
        self.assertEqual(events,[{"utc":"time","fg":"2x"},{"utc":"next","upscaler":"DLSS Super Resolution","pixels":[1472,832]}])

if __name__=="__main__":
    unittest.main()
