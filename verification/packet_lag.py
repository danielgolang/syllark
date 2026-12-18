"""Summarize one complete zero-offset Smoke stream from CLI JSON Lines."""
import json
from pathlib import Path
import sys


def percentile(values, p):
    data = sorted(values)
    i, r = divmod((len(data) - 1) * p, 100)
    return (data[i] * (100 - r) + data[min(i+1, len(data)-1)] * r) / 100_000


def analyze(path):
    lag, pairs, other = [], [], []
    windows = []
    opened = None
    prev = None
    clock = 0
    done = False
    ended = set()
    with Path(path).open(encoding="utf-8") as lines:
        for i, line in enumerate(lines, 1):
            e = json.loads(line)
            kind = e["kind"]
            if i == 1:
                session = e["session"]
                if not isinstance(session, str) or not session or kind != "Started":
                    raise ValueError("expected stream")
            if (done or e["session"] != session or e["mode"] != "stream"
                    or type(e["schema"]) is not int or e["schema"] != 1
                    or type(e["seq"]) is not int or e["seq"] != i
                    or type(e["emit_us"]) is not int or e["emit_us"] < clock):
                raise ValueError("broken event sequence")
            clock = e["emit_us"]
            if i == 1:
                continue
            if kind == "Completed":
                if ended != {0, 1}:
                    raise ValueError("missing track end")
                done = True
                continue
            if kind not in {"Packet", "Partial", "Stable", "Final", "Boundary", "TrackEnded"}:
                raise ValueError("unexpected event")
            t = e["track"]
            if type(t) is not int or t not in (0, 1) or t in ended:
                raise ValueError("invalid or closed track")
            if kind == "TrackEnded":
                ended.add(t)
            if kind in {"Partial", "Stable", "Final"}:
                if not isinstance(e["raw"], str):
                    raise ValueError("missing text")
                if opened is not None:
                    opened[1] = True
            if e["kind"] != "Packet":
                continue
            index = len(lag)
            tick = index // 2 + 1
            if (any(type(e[k]) is not int for k in ("start_sample", "end_sample", "due_ns"))
                    or clock < tick * 20_000
                    or e["track"] != (0, 1, 1, 0)[index % 4]
                    or e["start_sample"] != (tick - 1) * 320
                    or e["end_sample"] != tick * 320
                    or e["due_ns"] != tick * 20_000_000):
                raise ValueError("unexpected Smoke timeline")
            now = clock  # Integer microseconds until reporting.
            if index % 2 == 0:
                if opened is not None:
                    windows.append((now - opened[0], opened[1]))
                opened = [now, False] if tick >= 9 and tick % 8 == 1 else None
            lag.append(now - tick * 20_000)
            # Both Packet events share a deadline. Decode for the first
            # track happens between them, before the second Packet.
            if index % 2:
                target = pairs if tick >= 9 and tick % 8 == 1 else other
                target.append(now - prev)
            prev = now
    if not done or not lag or len(lag) % 30000:
        raise ValueError("expected complete five-minute cycles")
    return dict(packets=len(lag), p50=percentile(lag, 50), p95=percentile(lag, 95),
                p99=percentile(lag, 99), peak=max(lag) / 1000,
                window_p95=percentile([v for v, _ in windows], 95),
                long_windows=sum(v > 100_000 for v, _ in windows),
                long_without_text=sum(v > 100_000 and not text for v, text in windows),
                over100=sum(x > 100_000 for x in lag),
                decode_pair_p95=percentile(pairs, 95), other_pair_p95=percentile(other, 95))


if __name__ == "__main__":
    if len(sys.argv) < 2:
        raise SystemExit("Supply at least one Smoke JSON Lines file")
    for filename in sys.argv[1:]:
        print(filename, json.dumps(analyze(filename)))
