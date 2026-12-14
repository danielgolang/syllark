# Two-channel turn prediction

## What the audio can tell us

A listener can say “mm-hm” while the interviewer pauses mid-question. A silence timer may close the question early. A rule that closes it whenever the listener speaks can make the same mistake.

[Voice Activity Projection (VAP)](https://arxiv.org/abs/2205.09812) forecasts who will speak next. The [stereo model](https://www.isca-archive.org/interspeech_2023/ekstedt23b_interspeech.pdf) jointly predicts both speakers’ activity over the next two seconds from audio observed so far. The two seconds are a forecast horizon. Inference does not require waiting for that audio.

[Inoue et al.](https://arxiv.org/abs/2401.04868) report real-time CPU inference. Their [VAP-Realtime implementation](https://github.com/inokoj/VAP-Realtime) accepts separate participant channels and emits near-term and later activity probabilities. Its specialized backchannel model predicts only for channel one, so channel assignment matters. [Backchannel research](https://aclanthology.org/2025.naacl-long.367/) evaluates when and what kind of acknowledgment a listener might produce. That leaves open whether the interviewer has finished asking a question and whether the transcript will change.

## Hypothesis to test

Keep call audio and microphone audio on a shared timeline. Compare independent speech detectors against the same system with a joint activity forecast. Hold recognition and transcript stability rules fixed. Use the forecast to delay a tentative boundary when the interviewer is likely to resume. Never discard either channel on that prediction.

Count premature closures during acknowledgments and pauses separately from delays after genuine handovers. Include interruptions, clock drift and microphone echo. A call with multiple remote participants violates the one-speaker-per-channel assumption.

The [multilingual evaluation](https://aclanthology.org/2024.lrec-main.1036/) covers English, Mandarin and Japanese. Russian speech with English technical terms and Windows CPU cost alongside two recognizers remain unverified.


## Closest alternatives

- [Deepgram Flux](https://developers.deepgram.com/docs/models-languages-overview) supports Russian and English via flux-general-multi. The [migration guide](https://developers.deepgram.com/docs/flux/nova-3-migration) specifies mono input. Replay two simultaneous independent connections. Log [eager ends, resumptions and confirmed ends](https://developers.deepgram.com/docs/flux/voice-agent-eager-eot) separately.
- [DualTurn](https://huggingface.co/anyreach-ai/dualturn-endpointing) already uses both channels to estimate when the user has finished. Its model card describes user and agent roles. Treat transfer to two Russian-speaking humans as an empirical question.
- [X2-Turn](https://github.com/X-Square-Robot/X2-Turn) already combines streaming transcription with turn states including backchannel and uncertain. Joint prediction alone would be a weak novelty claim.

## Proposed experiment for Syllark

Can a local client release complete questions sooner by combining the risk of a continuation with the risk of a transcript revision? Restrict the first trial to one remote questioner and one local listener. A question may span several turns. A completed statement may contain no question.

Keep separate recognition state per track. Use recent changes to the questioner's trailing words, including technical terms, to estimate text stability. Estimate continuation separately from pause length, unfinished phrasing and, in the joint variant, both tracks' activity. Emit revisable text immediately. Release a question only when both estimates pass thresholds selected on development data. If a track is late, fall back to the single-track decision and log the degradation. Avoid waiting for a future listener reply.

First measure whether recognition keeps up with two live streams. [Alpha Cephei's small streaming Russian Zipformer2](https://huggingface.co/alphacep/vosk-model-small-streaming-ru) is a CPU baseline candidate. Check technical terms explicitly. [NVIDIA Nemotron 3.5 ASR](https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b) lists Russian and English and chunks down to 80 ms. Its documented OS targets are Linux variants. Neither chunk duration nor language coverage establishes end-to-end performance on Windows.

1. Replay identical timestamped partial transcripts and audio at real-time speed. Compare a tuned silence timer, a single-track decision with text stability, and the same decision with listener context. Give each variant only evidence available at decision time. Repeat live inference to measure compute contention.
2. Pair identical question prefixes with different endings. Vary silence, acknowledgment, real answer and interruption independently of continuation. Include rhetorical statements, long monologues and corrections. Hold out entire scripts and voices. Freeze normalization, term aliases, thresholds and matching rules before scoring.
3. For each annotated question, measure from its last spoken sound to the first complete displayed hypothesis that remains unchanged through finalization. Score accuracy separately. Also measure time to irreversible release. A premature release is a failure. Never treat it as negative latency. Count missing, duplicate, truncated and merged outputs across all questions.
4. Compare the joint and single-track variants on matched questions at equal premature-release rates. Report median and p95, counts and paired uncertainty by dialogue. Track word error rate per channel, term errors, CPU, GPU, peak RAM and backlog over time. Compare raw stable text with raw stable text for Flux. For question release, use the same question grouping rules and compare against confirmed ends. Report speculative events separately. Log network conditions.
5. Reject the extra channel logic if it fails to improve release latency at matched quality. If only release gets faster, claim only that. The original goal requires faster stable text versus Flux at both percentiles without worse recognition, term accuracy or question coverage. Synthetic evidence applies to this workload only.

No benchmarks have been run. These are candidate decisions, not a stack selection or a claim of market exclusivity.
