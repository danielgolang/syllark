# Syllark core design

Status: draft, first experiment approved in principle on 14 December 2026

[Plan](plan.md) · [Vocabulary](../../docs/glossary.md) · [Prior research](../../docs/research/conversation.md)

## Decision under review

Can a Windows x64 CPU keep up with two real-time files while preserving every
revision and a responsive call track during interruptions? The owner selected Rust for
the CLI and session logic, with one in-process sherpa-onnx recognizer, two
online stream states and a separate comparison runner. No public binary API
yet. The backend remains replaceable. Compare B on the same model and hardware. No prototype, model download or timing experiment has run. See the [candidate screen](../../docs/journal/001-models.md). Nemotron 3.5 INT8 at 80 ms is proposed pending approval.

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
| Rust CLI + [online binding](https://github.com/k2-fsa/sherpa-onnx/blob/master/sherpa-onnx/rust/sherpa-onnx/src/online_asr.rs) | Stream and recognizer cleanup through Drop. Confine native ownership to the worker. Validate MSVC linking and DLL packaging. | First candidate for a standalone embeddable core. |
| Go CLI + [Go binding](https://github.com/k2-fsa/sherpa-onnx/blob/master/scripts/go/_internal/sherpa_onnx.go) | Multi-stream decode via cgo. Explicit native cleanup and Windows toolchain packaging. | Prefer if Go integration materially simplifies maintenance and meets the same limits. |
| C++ CLI + native API | Wrap native resources with RAII. Direct access to native changes at the cost of maintaining lifetime and build rules in C++. | Prefer if wrapper coverage or deployment blocks a required operation. |

Start with a streaming transducer through sherpa-onnx. Direct ONNX Runtime
integration would move feature extraction, model caches, decoding and reset
semantics into our adapter. Reconsider only for an unsupported model or a
measured bottleneck. Replacing the host rewrites the session and CLI. Keep
replay fixtures and the exported event format independent of the host.

## Proposed observable contract

- Replay two mono 16 kHz PCM16 WAV files with explicit start offsets. Feed
  20 ms frames against one monotonic origin. Track sample offsets separately
  from wall-clock receipt. Preserve a short last frame. Finishing one track
  flushes only that stream. Reject incompatible input before starting.
- The adapter reports raw hypotheses. Session logic owns fragment IDs,
  versions, stability and boundaries. Emit ordered JSON Lines with session
  sequence, track, fragment, revision, sample span, event kind and text for
  transcript events. Sequence orders delivery, sample spans describe overlap.
  Replace earlier text by ID. Increase revision on every update. Never mutate
  Final. A later clarification gets a new ID. Track completion follows flush.
- Start with a repeated common word prefix across distinct decoder updates
  as a Stable candidate. Log corrections explicitly. Compare a tuned silence
  baseline with a bounded hold for a changing ending. Mark timeout separately.
  Freeze update count and hold limit on Development. No semantic classifier
  required. A track boundary need not imply a complete question.
- Count buffered audio in milliseconds. Signal pressure before the hard
  limit. If ingestion cannot continue, mark the affected range and fail the
  replay explicitly. Never silently slow the reference clock. A failed trial
  stays in the report. Measure client receipt independently of internal timings.

## Evidence needed before commitment

1. Confirm binding availability, redistribution terms for each artifact,
   packaging and clean offline startup on Windows. Inspect model tokens and
   test mixed speech including Kafka, consumer and offset in context. A
   [small Russian model](https://huggingface.co/alphacep/vosk-model-small-streaming-ru)
   is a control candidate. Its label cannot establish mixed-language support.
2. On identical Smoke inputs compare single-ready decoding, opportunistic
   batching and independent workers with fixed model and total thread budget.
   At 20 ms per frame, two tracks deliver 100 frames per second. Measure
   backlog slope, oldest frame age, p95 during overlap, CPU time and peak RAM.
   Inject one stalled stream, asymmetric EOF and a slow event sink. Check
   attribution, explicit failure, immutable finals and bounded memory.
3. Isolate recognition from release policy by replaying identical revisions
   causally. Compare stable text and confirmed release separately. A faster
   release cannot prove improved recognition latency. Follow all [Plan](plan.md)
   gates for formal comparisons, including base model, additional open engines
   and explicitly authorized Flux. Record unsupported capabilities as such.
4. Before Build confirm the measured topology, model, runtime version, additional
   baselines, queue limits, scoring and uncertainty rules. Validate dictionary
   parity and resource accounting. Keep Benchmark isolated. No Build handoff yet.
