# 007 · Where did the packet delay come from?

19 December 2026 · Windows CPU · [Smoke v1](../../benchmarks/smoke/v1/README.md)

After adding runtime checks, packet emission lag p95 went from 37.66 ms
(90,000 packets) to 80.39 ms (360,000). Those historical traces differ in
duration and machine load. This is the time of Packet minus its audio
deadline, measured inside the CLI. Stable text and client receipt have
different clocks.

## Matched trials

Each cell is one five-minute run, 30,000 packets across two tracks.
A is 573ae30, B is 3a5cd04. Both use the same release profile. The two
parallel trials each launch one A and one B process together, reversing
launch order. No other benchmark ran during the solo trials.

| Order | A p95 / p99 ms | B p95 / p99 ms |
| --- | ---: | ---: |
| 1 A then 2 B, solo | 37.16 / 47.55 | 40.85 / 51.72 |
| 3 A + B | 41.47 / 63.28 | 41.83 / 63.55 |
| 4 B + A | 34.02 / 45.04 | 42.42 / 50.57 |
| 5 B then 6 A, solo | 40.46 / 50.08 | 37.62 / 46.42 |

Packet p95 in milliseconds, one block per approximately 2 ms

~~~text
Solo 1 A  ###################     37.16
Solo 2 B  ####################    40.85
Dual 3 A  #####################   41.47
Dual 3 B  #####################   41.83
Dual 4 A  #################       34.02
Dual 4 B  #####################   42.42
Solo 5 B  ###################     37.62
Solo 6 A  ####################    40.46
~~~

The first attempt at the reverse solo pair was discarded as a pair.
A launcher mistook a zero in a resource sample for a success code and
started the timing probe while A was still running. Their traces overlapped
for 284 seconds. We repeated B, A and the probe in sequence, waiting for
each process to exit and checking the recorded times. Rows 5 and 6 and
the timing table use the replacements.

All eight runs and the timing probe emitted identical events after removing
session and emit_us. The solo difference changed sign with order. Two repeats
cannot establish the cause of that smaller difference. Parallel execution
alone did not reliably reproduce the historical spike.

## How a backlog forms

Both streams share one thread for packet publication and decoder dispatch.
At 16 kHz, the first 2,720-sample window becomes ready at packet 9 on
each track. Every eight packets thereafter, both tracks become ready
together. The first Packet is emitted, the first track is processed, then
the second Packet and the second track follow. Both have the same deadline.
The next deadline is just 20 ms later.

In the 80.39 ms trace, p95 of the gap between equal-deadline packets was
57.00 ms on decode ticks and 0.084 ms otherwise. From the first Packet
on a decode tick to the first Packet on the next tick, p95 rose from
76.12 ms in the older trace to 126.54 ms. Of 5,602 such intervals above
100 ms, 3,038 contained no text update. The interval includes both tracks,
I/O and OS scheduling. The first and last five minutes of the same hour
had packet p95 of 78.50 and 40.23 ms respectively.

In a separate solo B build, time each call with Instant immediately before
and elapsed().as_nanos() immediately after. Reserve 30,000 records up front,
retain track, sample end and delta length, and write after replay. Exclude
the two EOF drains. The short check times approach clock resolution.

| Call | Count | p95 ms | Total ms |
| --- | ---: | ---: | ---: |
| Coverage::accept | 30000 | 0.0003 | 2.78 |
| Evidence::check | 30000 | 0.0009 | 8.50 |
| Recognizer::advance on decode ticks | 3748 | 37.316 | 109344.52 |
| Other advance calls | 26252 | 0.0033 | 38.89 |

The direct cost of the guards was small in this probe. Z3 runs outside
the engine. Serial inference blocks dispatch, but the original traces lack
per-call timings, CPU frequency and scheduler traces. The reason those
specific calls took longer remains unresolved. Test a bounded queue between
packet delivery and decoding next. Measure client-visible text latency and
queue depth as well, since moving the Packet timestamp can hide a backlog.

## Repeat

Windows 11 x64, 16 logical processors, GigaAM v4, four intra-op threads,
one inter-op thread. Follow [model setup](../../README.md). Build each
revision separately with `cargo build --release --locked --offline`.
Convert both Smoke FLACs to mono 16 kHz PCM16 WAV without trimming.
For each process in the order above, stream both files with zero offsets.
Consume stdout continuously as JSON Lines, saving a separate file per process.
Run `python verification/packet_lag.py FILE.jsonl` from the current checkout.
The script uses linear interpolation, checks packet order and includes all
packets. It is a timing diagnostic for complete Smoke cycles. Use the
separate replay audit for PCM integrity and transcript correctness.
