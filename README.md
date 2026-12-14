# Syllark

**Two audio streams. One conversation.**

Syllark is an open-source project to build a local streaming speech recognition engine for calls. Its first target is a conversation in Russian with English technical terms, running on Windows.

**Status** · [Design](work/syllark-core/design.md) in progress against the [core plan](work/syllark-core/plan.md). See [Contributing](CONTRIBUTING.md). Preliminary CPU measurements are available. No runnable Syllark engine yet. macOS is a later target.

## Engineering journal

[Can a dictionary recover missing words?](docs/journal/006-vocabulary.md) · [All entries](docs/journal/README.md)

## The tricky part

Imagine someone asking “How does Kafka handle … retries when a consumer crashes?” During the pause, the other person says “right”. A transcript that ends the question at “handle” arrives quickly but leaves out the part that matters.

Syllark will keep the call audio and microphone audio on separate tracks with a shared clock. We want to use timing from both tracks to decide when a question is complete, while keeping each speaker’s words on the right track.

## First experiment

Can Syllark deliver stable questions sooner than Deepgram Flux without increasing transcription errors?

Replay the same two synthetic tracks in real time through both systems. Include interruptions, speech that overlaps, pauses inside questions and long monologues. Mark the end of each question in the audio before running either system.

| Measure | What to report |
| --- | --- |
| Stable text latency | Median and p95 from the annotated end of a question to the first point when its complete text is visible and stays unchanged |
| Recognition quality | Word error rate per track, errors on technical terms and missed questions |
| Turn boundaries | Questions cut short or merged with the next turn |
| Local resource use | CPU, GPU and peak memory on the same machine |

A fast partial transcript can still change. Keep timestamped revisions so we can replay what a listener actually saw. Report missed questions alongside latency so a system cannot look faster by skipping difficult cases.

## First milestone

- [x] Publish [Smoke v1](benchmarks/smoke/v1/README.md) with two synthetic tracks, reference text and timing.
- [ ] Build a real-time replay tool and record transcript revisions from each system.
- [ ] Publish the comparison with hardware, model settings and enough detail to repeat it.

## License

[MIT](LICENSE)
