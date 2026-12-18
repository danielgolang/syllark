# Syllark core design

Status: initial architecture selected on 14 December 2026. Transport replay in development.

[Plan](plan.md) · [Vocabulary](../../docs/glossary.md) · [Prior research](../../docs/research/conversation.md)

## Initial decision

Can a Windows x64 CPU keep up with two real-time files while preserving every
revision and a responsive call track during interruptions? The owner selected Rust for
the CLI and session logic, a shared recognizer with two independent streams
for the first experiment, and originally considered sherpa-onnx.
The comparison runner stays separate. There is no public binary API.

[Model screening](../../docs/journal/001-models.md) led to a
[Windows trial](../../docs/journal/002-cpu.md) where Nemotron fell behind.
The measured GigaAM path used a custom Python adapter. The owner approved
direct ONNX Runtime integration for GigaAM as the first Rust adapter,
arrangement A without initial batching and the experimental limits below. The first CLI slice covers packet transport only.

## Lessons from a different engine

The [FTS library](https://github.com/dariasmyr/fts-engine/blob/9776714baa97c43bcae939f738665d022b4fe3f5/pkg/fts/engine.go)
accepts different index implementations. Keep model handles inside one adapter.
The caller supplies timed samples and sees revisions. It never has to decide
when a decoder can run or when to reset its cache.

[Query diagnostics](https://github.com/dariasmyr/fts-engine/blob/9776714baa97c43bcae939f738665d022b4fe3f5/pkg/fts/diagnostics.go)
distinguish logical intent, chosen strategy and reasons to skip a strategy.
[Aggregated stats](https://github.com/dariasmyr/fts-engine/blob/9776714baa97c43bcae939f738665d022b4fe3f5/pkg/ftsstats/search_stats.go)
keep a bounded recent history. For Syllark, record the reason a boundary was
held or released, the age of queued audio, decoder time and revision count.
Keep recent diagnostics bounded and text-free by default. Stream full synthetic
test events to the evaluator so ring eviction cannot bias reported latency.

The [benchmark suite](https://github.com/dariasmyr/fts-engine/blob/9776714baa97c43bcae939f738665d022b4fe3f5/benchmarks/README.md)
uses common workloads across FTS, Bleve and Bluge, with a separate
[runner](https://github.com/dariasmyr/fts-engine/blob/9776714baa97c43bcae939f738665d022b4fe3f5/benchmarks/internal/harness/runner.go).
Apply that separation to replay and scoring. Throughput on a batch of ready
queries cannot predict the cost of waiting for another live speaker.

## Two arrangements

**A. Shared recognizer, one scheduling owner (first experiment).** The session owns
the timeline and two bounded input queues. One worker owns all native handles.
Decode the oldest ready track, combining both only if already ready. Alternate
equal deadlines. Never wait for a second track to form a batch. During a pause
and a listener acknowledgment, the listener gets its own transcript. Its
activity alone cannot finalize the first speaker. A slow native call can stall
both tracks. Measure queue age per track and publish overload from outside the
worker. A fatal native error ends the session explicitly.

**B. Independent workers.** Give each track its own recognizer and worker.
A coordinator merges timestamped events without waiting for the other track.
The same acknowledgment remains separate. A slow decode on one worker lets
the other advance if CPU capacity remains. Two instances may duplicate weights
and contend for CPU. Separating processes later adds transport and clock
coordination. Prefer B if A misses tail targets due to cross-track blocking and
B resolves it inside the same CPU and memory limits. Keep the event contract
identical for both. In-process workers cannot isolate a native process crash.

## Stack options

[Upstream platform and language matrix](https://github.com/k2-fsa/sherpa-onnx).
All three options can target the same [native streaming interface](https://github.com/k2-fsa/sherpa-onnx/blob/master/sherpa-onnx/c-api/c-api.h).
Language choice alone establishes no latency advantage.

| Host and runtime | Integration and cost | Decision trigger |
| --- | --- | --- |
| Rust CLI + [online binding](https://github.com/k2-fsa/sherpa-onnx/blob/master/sherpa-onnx/rust/sherpa-onnx/src/online_asr.rs) | Stream and recognizer cleanup through Drop. Confine native ownership to the worker. Validate MSVC linking and DLL packaging. | Original candidate, retained as an alternative. |
| Go CLI + [Go binding](https://github.com/k2-fsa/sherpa-onnx/blob/master/scripts/go/_internal/sherpa_onnx.go) | Multi-stream decode via cgo. Explicit native cleanup and Windows toolchain packaging. | Prefer if Go integration materially simplifies maintenance and meets the same limits. |
| C++ CLI + native API | Wrap native resources with RAII. Direct access to native changes at the cost of maintaining lifetime and build rules in C++. | Prefer if wrapper coverage or deployment blocks a required operation. |

**Selected first target.** Reproduce the community GigaAM v4 INT8 export
pinned in study 002 with ONNX Runtime 1.32.0 on CPU. Start with 160 ms
context, four intra-op threads, one inter-op thread and spinning disabled
([thread sweep](../../docs/journal/003-cpu.md)). This costs us feature
extraction, caches, greedy decoding and flush behavior. Test each against
the lab path. A native sherpa adapter remains preferable if it reproduces
the same outputs and timing with less code. No equivalent GigaAM path
through that binding has been established here.

## Proposed Rust workspace

One local CLI process. These are source boundaries. Only the evaluator
runs separately to observe delivery and isolate references.

~~~text
two files -> cli/replay -> core/session -> adapter worker
                               ^               |
                               +-- observations+
                               |
                           cli/writer -> JSON Lines -> eval
~~~

| Proposed location | Owns | Contract |
| --- | --- | --- |
| crates/core | Session clock, scheduling, release, revisions and counters | submit(frame), end(track), poll(now), cancel(). Own input on acceptance. Reject wrong offsets, duplicate EOF or data after EOF. |
| crates/giga | Native model, feature pipeline and two stream caches | Implement the core adapter port. Keep native types private. |
| crates/cli | File validation, pacing, writer, watchdog and exit status | Validate both files and local model before starting. Send transcript events only on stdout. |
| crates/eval | Client receipt times, fixture checksums, reference alignment and scoring | Read full events independently of the diagnostics ring. Never pass labels into core. Keep paid connectors out of the replay process. |

Within core, the coordinator alone assigns IDs, mutates fragment state
and publishes events. One worker takes commands in order. The port exposes
open(config) returning capabilities, advance(track, samples, first_sample)
returning zero or more observations, and finish(track) draining residual
audio once. Each response identifies track, command ID and consumed input
watermark even on an empty update. The coordinator checks these against
the sole outstanding command. Reject mismatches and worker errors. Each
hypothesis is a full raw snapshot since the last sealed boundary, with
optional token alignment. Report alignment quality explicitly. A packet
timestamp cannot supply word timing.

For a proposed cut, serialize seal(track, watermark) before the next
advance on that track. The adapter must drain pending text through that
consumed position and start a fresh segment without replaying samples.
Use only internal padding for drain. Never extend the input watermark.
Check word loss across reset and compare with continuous decoding.
Failure to provide a safe cut blocks this adapter. EOF uses finish
instead of another seal and leaves the other stream running.

## Timeline and pressure

Accept mono PCM16 at 16 kHz per track with nonnegative start offsets in
samples. Validate WAV or losslessly decode the [Smoke FLACs](../../benchmarks/smoke/v1/README.md)
before replay. Use contiguous half-open sample ranges on the session timeline.
Release each 320-sample frame at its exclusive end divided by 16,000 from
one monotonic origin. Preserve a short last frame and all silence. A late
reader catches up against the original clock. Report lateness independently.

Start with A, one frame per command, no batching. Pick the earliest due
head and rotate ties. Publish each response immediately. For example, a
call question pauses while the mic says “yes”. The mic advances on its
own and may finish first. Its EOF or speech cannot close the call.
Try batching only when both are already ready and the backend supports it.

Initial limits for fault injection, subject to Development measurements:

- Two queues of 25 pending frames each (500 ms per track, 32,000 bytes
  total PCM payload excluding the worker's one in-flight frame and caches).
  A separate coordinator checks every 20 ms, even during native calls.
  At 200 ms oldest outstanding age from due time, emit Pressure, suspend
  retries and coalesce unpublished Partial updates only. Restore after
  both tracks stay under 100 ms for one second. Announce both transitions.
- On overflow emit Gap with track and rejected interval, record unprocessed
  ranges including pending input, then fail both tracks. Never evict silently.
  A two-second unresponsive command fails the trial even without more input.
- Bound the writer queue to 256 records, each at most 64 KiB serialized.
  Oversized snapshots, a full queue or a blocked write exceeding two seconds
  fail the trial. Use an independent error path and nonzero exit. An external
  supervisor kills a stuck process after five seconds without heartbeat.
  Missing terminal records or abnormal exit invalidate the run even when
  no error can be delivered. No in-process crash recovery.

## Transcript protocol v1

Each JSON line carries schema version, session ID, gapless sequence from
one, monotonic emit_us relative to origin, kind and track when applicable.
Transcript records add fragment ID (per-track counter from one), revision
(from one, increment by one), start_sample, end_sample, raw, rendered,
stable_bytes, reason and correction_of (nullable previous revision).
Spans cover consumed segment audio including silence. Each record replaces
the entire fragment. stable_bytes counts a UTF-8 prefix of rendered at a
word boundary. Initially rendered equals raw. The client keys by session,
track and fragment. Reject missing revisions or sequence gaps.

- Partial has no stable prefix. Stable has a positive prefix and may carry
  a changing tail. Remain Stable once promoted until Final. Changing or
  shrinking the stable prefix requires correction_of and a reason, even
  during finalization. If no stable prefix survives, retain Stable with
  zero bytes **only** on an explicit retraction and subsequent revisions
  until a prefix is promoted again. Never drop the fragment silently.
- Final freezes all fields after drain, including an empty retraction.
  A fresh fragment may go directly to Final. Emit Boundary with fragment
  and cause after each Final. Silence alone creates no transcript.
  TrackEnded follows successful finish and all applicable boundaries.
  Completed follows both TrackEnded records. Failed terminates an error
  path. A successful run requires Completed and clean exit.
- Example for one call fragment, interleaved with independent mic records:
  revision 1 Partial “Рас”, 2 Stable “Расскажите как” with “Расскажите”
  stable, 3 Stable “Расскажите как работает” extending the prefix through
  “как”, 4 Final “Расскажите как работает”. A completion that changes
  “как” to “где” must instead cite revision 3. Reject revision 5.
  This example assumes intermediate unpublished observations satisfying
  the two-observation rule below, including a separator after “как”.

### Release and optional vocabulary

[Study 004](../../docs/journal/004-release.md) shows why repeating a
character prefix is insufficient. Start with identical complete words
across two distinct advances with decoder observations. Require a following
word separator in both. Keep the last unfinished word provisional.
Test a per-track energy baseline on 20 ms frames, RMS below −45 dBFS
for 300 ms. After activity (at least one frame at or above the threshold), hold a changing ending until unchanged for
200 ms or 600 ms of consecutive quiet, whichever comes first after the
300 ms minimum. Start the unchanged timer at the latest text change or activity onset if no text arrived. Resume speech cancels the hold. Evaluate in consumed
sample time and tag timeout separately. Never skip quiet input. These
are trial settings, not measured latency guarantees.

[Study 006](../../docs/journal/006-vocabulary.md) depended on exact
digital silence. Disable retries by default. An opt-in experiment can
use a separate worker with its own model, one outstanding job globally
and at most two seconds of copied audio. Reject additional work immediately.
Tag each job with session, track, fragment, source revision, dictionary
version and sample interval. Accept only a uniquely aligned acoustic
match on a still-current revision before seal and within 400 ms from
dispatch. Otherwise record RetryDropped with cause. Apply a valid patch
to rendered only, preserving raw and explicit correction history. On
the next raw update invalidate the patch and signal any stable revision.
Never hold Final for a retry. Disable the experiment if contention
violates the CPU, memory or tail budgets.

## Measurement and automation

Keep 1,024 recent text-free diagnostic records and cumulative counts.
Export JSON summaries and CSV time series with queue depth, oldest age,
stage durations, corrections, gaps, retry outcomes and boundary causes.
Sample process CPU time per elapsed second divided by logical capacity,
report whole-run average and maximum one-second window, peak working set
and cold launch to ready. Record hardware, binaries, model hashes and
configuration. Include worker costs. Measure the evaluator separately.

1. On every change test malformed audio, EOF, clock jumps in wall time,
   stalled worker, slow writer, duplicate and reordered records, partial
   words, stable corrections, stale retries and immutable finals. Verify
   the complete session from emitted records and compare against a
   continuous decoder control on the same samples.
2. Run offline Windows integration on two tracks. Check the original
   [Smoke transcripts](../../docs/journal/005-smoke.md) before introducing
   cuts. Compare identical packet deltas before flush, then quantify all
   differences from flush and resets. Include shifted speech and overlapping
   turns. Missing outputs remain in denominators. Apply the independent
   [verification gates](../../workflow/verification.md) after each task.
3. For each question reconstruct revisions at client receipt, find the
   first complete rendering unchanged through Final and separately score
   last word and confirmed boundary. Retain failures and report coverage.
   Compare A against B at equal total thread budget. Freeze scoring,
   dictionary access and matching on Development before Benchmark.
   Use the [plan](plan.md) for repeats and competitive criteria.

## Remaining validation

Verify offline Windows packaging, native binding,
asset terms, drain behavior and reference parity before relying on this path.
Resolve the topology comparison and freeze baseline versions, question
alignment, uncertainty method and resource accounting before formal trials.
Use Vosk Small and Whisper Base from study 005 as additional controls,
keeping offline and streaming conditions separate. Include the unmodified
base model and only run Flux on explicit instruction. Compare a fixed
300 ms silence baseline to the bounded hold on identical observations.
The threshold for switching to B remains the tail and capacity test above.
No production integration or paid comparison is authorized by this design.


A 300 ms minimum quiet period alone exceeds the 250 ms median confirmed-end
target when speech activity lasts through the reference endpoint. Compare
shorter minima on Development and report premature cuts alongside latency.
Treat the initial limits as test parameters.

## v0.1.0 delivery sequence

The owner accepted this breakdown. Each row has a visible outcome and a
counterexample to test. Dependencies refer to completed, independently
reviewed rows. A dash means no other slice is required. The order below
is a suggested sequence for one implementer.

| ID | Outcome | Requires | Acceptance probe |
| --- | --- | --- | --- |
| 01 | Replay two local tracks from the Rust CLI | — | Reconstruct the Smoke timeline from 15,000 packets per track at real-time pace. Exercise offsets, short tails, bad formats and unequal EOF. Label this transport-only mode explicitly. |
| 02 | Check the local model on Windows | — | Load pinned artifacts offline and decode a short known utterance through real inference. Verify provenance and licenses. Reject missing or corrupt artifacts without network access. |
| 03 | Transcribe two continuous streams | 01, 02 | Compare per-track Partial snapshots and sample positions with study 005 before drain. Investigate every difference. Flush each track once and verify no lost or repeated ending. |
| 04 | Publish stable prefixes and immutable finals | 03 | Reconstruct a monologue and a mid-word revision from JSON Lines. Check explicit corrections, retractions, sequence gaps and refusal of post-Final changes. |
| 05 | Close turns independently | 04 | Compare fixed and bounded silence policies across interruptions. A mic acknowledgment cannot seal the call. Verify reset against continuous decoding and account for every sample. |
| 06 | Make overload observable | 03 | Stall a worker and a writer separately. Check pressure, recovery, rejected ranges, watchdog termination and failed trial retention. Recheck with Stable events once 04 lands. |
| 07 | Export local diagnostics | 06 | Reconcile JSON and CSV against captured events and independent process samples. Check CPU, RAM, queues, revisions, gaps, startup and bounded text-free history. |
| 08 | Score a replay from the client | 05 | Validate last word, stable text and boundary times on hand-scored traces. Include omitted questions, early cuts, merges, corrections, per-track WER, exact terms and per-scenario counts. |
| 09 | Prepare Development and isolate Benchmark | — | Verify 60 minutes and five hours respectively, separate scripts and voices, provenance, annotations, hashes and scenario coverage. Keep held-out content inaccessible to tuning. |
| 10 | Compare local recognizers | 08 | Feed matched audio to the base model and open controls. Check client clocks, attribution and failure accounting. Report offline models separately. Validate adapters on Smoke only here. |
| 11 | Exercise the optional Flux runner offline | 08 | Use recorded-format synthetic protocol fixtures for two mono connections. Verify missing opt-in prevents connections and missing responses remain visible. Mark simulated timings ineligible for model comparisons. |
| 12 | Select settings on Development | 07, 08, 09, 10, 11 | Compare shared and independent workers under equal budgets, test shorter waits, document regressions and freeze scoring, uncertainty by dialogue, controls and configuration before opening Benchmark. |
| 13 | Publish an experimental evaluation | 12 | Verify the frozen candidate against the plan, publish scenario counts, resource history, repeat statistics, limitations and failures. Require explicit permission before any paid run. With no Flux evidence leave the competitive result open. |

Apply [verification](../../workflow/verification.md) to each row, including
the independent replay when applicable. Collect timing, memory and network
evidence externally from the first executable, even before 07. Agreed
feature groups are replay (01), recognition (02–03), transcript lifecycle
(04–05), operational diagnostics (06–07), evaluation (08–12) and release
(13). Run the one-hour gate at early feature completion and the four-hour
gate before release. Recheck cross-feature interactions on the combined tree.
Keep experimental vocabulary retries disabled and outside this critical path.

## 04 · Stream invariants

Keep the v1 CLI and the experiment separate. One closed Rust session owns
the two file readers, decoder streams and transcripts. Validate each scheduled
packet against the original sample ranges before reading. Abort on any
inconsistency and require complete coverage before Completed. Only the local
decoder may supply transcript text. A future speculative producer must stay
outside this boundary. Check the transition model by induction with Z3,
exercise the actual Rust decisions over finite domains and replay both tracks
for one continuous hour. Scope and assumptions are in the
[proof notes](../../verification/README.md).
