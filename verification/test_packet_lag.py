"""Exercise strict thresholds on both sides of an exact 100 ms interval."""
import json
from pathlib import Path
import tempfile
import unittest

from packet_lag import analyze


def fixture(path, offset):
    with path.open("w", encoding="utf-8") as out:
        seq = 0

        def emit(kind, stamp, **fields):
            nonlocal seq
            seq += 1
            print(json.dumps(dict(session="test", schema=1, mode="stream", seq=seq,
                                  emit_us=stamp, kind=kind, **fields)), file=out)

        emit("Started", 0)
        for i in range(30000):
            tick = i // 2 + 1
            stamp = tick * 20_000 + 4
            if 10 <= tick <= 14:
                stamp = 280_004 + offset
            emit("Packet", stamp, track=(0, 1, 1, 0)[i % 4],
                 start_sample=(tick - 1)*320, end_sample=tick*320,
                 due_ns=tick*20_000_000)
        for track in (0, 1):
            emit("TrackEnded", stamp, track=track)
        emit("Completed", stamp)


class Timing(unittest.TestCase):
    def test_strict_window_cutoff(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "events.jsonl"
            for offset in (-1, 0, 1):
                fixture(path, offset)
                result = analyze(path)
                self.assertEqual(result["long_windows"], int(offset > 0))
                self.assertEqual(result["long_without_text"], int(offset > 0))


if __name__ == "__main__":
    unittest.main()
