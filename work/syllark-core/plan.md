# Syllark core

Status: ready-for-design

## Problem Statement

A caller pauses before naming a technical constraint. The listener says “right”.
An application that treats either silence or the listener’s voice as a handover
can act on half a question. Waiting longer on every turn slows down ordinary calls.
Developers need a local engine that exposes revisions and keeps both voices intact.

## Solution

Build a general-purpose, MIT-licensed streaming speech engine. Winner is its first
consumer. Start with a reproducible Windows x64 experiment. Can two local tracks
deliver stable questions at least 30% sooner than Deepgram Flux at both median
and p95 without losing accuracy? This is a hypothesis. See the
[research note](../../docs/research/conversation.md) and [terms](../../docs/glossary.md).

## User Stories

The first five stories define experimental v0.1.0. The remaining stories guide later releases.

1. As a tester, I want one CLI to replay two synchronized synthetic files at wall-clock speed, so that the call and microphone can overlap without losing attribution.
2. As a listener, I want offline Russian and English recognition within one sentence, so that technical terms retain their original spelling. Start with one open model in Balanced mode on CPU.
3. As a client developer, I want timestamped, versioned Partial, Stable and Final events with basic turn boundaries, so that I can reconstruct every correction and see long speech before it ends.
4. As an operator, I want local diagnostics and explicit overload and gap events, so that I can detect backlog, degraded quality and missing audio.
5. As an evaluator, I want repeatable local measurements and a separate Flux comparison tool, so that cloud access is never required to run the engine.
6. As a caller, I want both sides of an interruption preserved and linked, so that a clarification stays attached to its question.
7. As a client, I want optional classification and cleanup alongside the original words, so that a self-correction does not erase the evidence.
8. As a specialist, I want to change vocabulary during a session without retraining or restarting, so that domain terms can change with the topic.
9. As an integrator, I want replaceable models and audio sources, so that I can reuse the engine across platforms and applications.
10. As a researcher, I want public methods, permitted audio and negative results, so that I can challenge performance claims.

## Implementation Decisions

**First prototype.** Keep recognition state separate on a shared timeline.
Each fragment has a stable ID and track. Partial may change freely, Stable
requires an explicit versioned correction and Final is immutable. Stream
stable fragments during monologues. Basic endpointing is sufficient initially.
Local diagnostics cover stage timings, per-track statistics, CPU, RAM, queue
depth, revisions and dropped audio. Support JSON and CSV export. No mandatory
keys, network or telemetry. Keep audio local. Allow offline model installation
and optional online downloads and updates.

**Product direction beyond the prototype.**

- Adapt waiting to prosody, syntax, meaning, pause duration and the other track.
  Bound the wait for unfinished thoughts. Learn pace, pauses, endings, interruptions
  and short responses per speaker during a session. Discard adaptation data at session end by default.
- Keep Raw for the session. Offer optional Normalized text with fillers and
  self-corrections resolved. Link turns and monologue segments to later questions.
  Optional semantic analysis reports confidence for Question, Request, Statement,
  Clarification, Acknowledgment, Interruption, Correction, Incomplete and Unknown.
  Interruption and incompleteness can also be independent flags.
- Start with existing models, then explore fine-tuning and custom predictors.
  Speculative words may prepare computation. Never expose them as recognized
  speech without acoustic evidence.
- Add Realtime and Accuracy alongside Balanced. Under pressure disable prediction,
  simplify semantics, reduce interim frequency, then use lighter processing if
  available. Skip absent capabilities. Signal each reduction and inability to
  sustain real time. Never conceal audio loss.
- Separate capture from the engine. Support microphone, system, per-app, file,
  raw and network input. Extend to multiple independent streams, then diarization
  within a track. Performance commitments cover two tracks.
- Offer a documented model interface and manager for installing, verifying,
  selecting versions, switching and removing models. Add a local server,
  embeddable library, SDKs, optional GPU acceleration and macOS support.
  Plan Syllark Studio separately after core stabilization for visual replay,
  revision inspection, tuning and comparisons.

## Testing Decisions

Use the CLI boundary for replay, event capture, diagnostics and scoring. There
is no existing executable test harness. Check both tracks against annotated
reference words, time spans and question boundaries. Preserve synthetic event
histories. Test overlap, mid-question acknowledgments and pauses, incomplete
phrases, ordinary exchanges, technical interviews, mixed languages, corrections,
3–10 minute monologues, varying pace, hesitations, noise, echo, microphone
variation, compression and missing audio. Report each scenario separately.

Use redistributable synthetic voices. Smoke covers 5 minutes, Development
60 minutes and Benchmark 5 hours. Isolate Benchmark scripts and voices from
tuning. Freeze versions, settings, scoring, term aliases and dictionary access
before evaluation. Record any differences in vocabulary support.

Compare Balanced with the base model alone, other open-source engines and
Flux from the first comparative experiment. Add previous releases when available.
Use identical real-time tracks, two parallel mono connections for Flux and at
least five repeats. Only run paid cloud comparisons on explicit instruction
with synthetic inputs. Report network timing separately and include it in
client-observed latency. Record hardware, local utilization and peak memory.

Measure from the annotated last sound to client receipt. Score the last word,
the earliest complete text that remains unchanged through finalization and
the confirmed boundary separately. Reconstruct stability from revisions across
systems. A Stable label alone proves nothing. Count early cuts, omissions,
duplicates and merges explicitly. Publish denominators and paired uncertainty
by dialogue. Replays of the same words do not add independent questions.

| Target on controlled synthetic speech | Median | p95 |
| --- | ---: | ---: |
| Last word visible | 80 ms | 150 ms |
| Stable question text | 150 ms | 300 ms |
| Confirmed end | 250 ms | 450 ms |

- Target per-track WER ≤5%, technical term accuracy ≥97%, premature closures
  ≤1%, missed questions ≤0.5% and erroneous merges ≤1%.
- On the reference Windows laptop with two streams, target engine CPU share
  ≤20% average and ≤40% peak of total capacity, RAM ≤2 GB, cold start ≤3 s
  and continuous operation for at least four hours without requiring a GPU.
- **Technical acceptance** requires the first five stories, reproducible
  measurements and [independent verification](../../workflow/verification.md).
  An experimental release may report a loss. Missing cloud evidence leaves
  the competitive verdict open.
- **Competitive success** requires stable text p50 and p95 each ≤70% of
  Flux, no regression in WER, term accuracy, premature closures or missed
  questions, and compliance with resource limits simultaneously. Report
  absolute targets separately. Inconclusive evidence cannot establish a win.
- Publish methodology, scenarios, permitted audio, configurations, latency
  charts, accuracy, release history and unsuccessful experiments.

## Out of Scope

No live capture, production integration, semantic model, word forecasting,
multi-speaker diarization, alternate modes, GUI or training from scratch in
v0.1.0. The plan does not authorize implementation or paid runs.

## Further Notes

Design should compare languages, inference runtimes, model licenses and
Windows CPU performance. Select additional open-source baselines. Specify
the event schema, wait cap, overload bounds, audio format and timing rules.
Before evaluation define matching, term scoring, uncertainty tests, CPU
sampling windows, memory accounting and the reference configuration.
