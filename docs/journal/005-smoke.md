# 005 · A five-minute test for two speech streams

14 December 2026 · Preliminary local transcription screen

[Smoke v1](../../benchmarks/smoke/v1/README.md) contains exactly five minutes
of synchronized synthetic audio. Two speakers interrupt each other, a question
continues after an acknowledgment and a third voice reads English technical
terms. The [manifest](../../benchmarks/smoke/v1/manifest.json) links the 55 clips
to tracks, question IDs and sample times.

## What came through?

| Model | Call WER | Mic WER | Exact terms |
| --- | ---: | ---: | ---: |
| GigaAM v4 | 9.14% (18/197) | 5.84% (16/274) | 1/5 |
| Vosk Small | 16.75% (33/197) | 12.77% (35/274) | 0/5 |
| Whisper Tiny | 52.28% (103/197) | 43.80% (120/274) | 0/5 |
| Whisper Base | 18.27% (36/197) | 20.44% (56/274) | 0/5 |

Word errors per 100 reference words on the call track. One # ≈ 2 errors.

~~~text
GigaAM v4      ##### 9.14%
Vosk Small     ######## 16.75%
Whisper Tiny   ########################## 52.28%
Whisper Base   ######### 18.27%
~~~

The five target phrases are Kafka, consumer, commit offset, load balancing
and circuit breaker. Score each once in its target scene on track 0. Require
the complete contiguous sequence of normalized words. Do not repair spelling.
The five cases are diagnostic examples. They cannot establish 97% accuracy.

## Results by scene

| Scene | Words | GigaAM | Vosk | Tiny | Base |
| --- | ---: | ---: | ---: | ---: | ---: |
| warmup | 46 | 0 | 2 | 14 | 3 |
| pause | 46 | 3 | 5 | 14 | 8 |
| overlap | 46 | 4 | 6 | 26 | 10 |
| mixed | 44 | 7 | 7 | 25 | 15 |
| correction | 50 | 2 | 13 | 26 | 6 |
| fast | 50 | 1 | 7 | 23 | 7 |
| slow | 41 | 1 | 4 | 15 | 6 |
| english | 44 | 4 | 9 | 25 | 16 |
| interruption | 47 | 4 | 5 | 24 | 7 |
| context | 57 | 8 | 10 | 31 | 14 |

Each cell gives the number of word edits across both tracks, with reference
word counts shown separately. See [recognizer output, term checks and track
scores](005-scores.json) for the actual transcripts.

## Timing probe

In the paced GigaAM run, 18 of 20 questions had an exact ending
match under this probe. Among those, the median was 151.8 ms and p95 was
218.5 ms (linear interpolation). These values exclude unmatched endings.
A last word can appear even when earlier words are wrong.

Starting after each question onset, look for the first call-track text
update whose last normalized word matches the final reference word and whose
normalized word list is a prefix of the observed end-of-run text. Limit the
search by submitted packet time to 1.5 s after the annotated end. Subtract
the end from the measured return time of the pair of tracks. Endpoints
come from trimming synthetic clips. This retrospective probe does not
measure confirmed turns or complete stable question latency.

## How to reproduce the scores

Use the [fixed audio](../../benchmarks/smoke/v1/README.md). Score track and
scene separately. Lowercase, map ё to е and extract maximal sequences of
Russian letters, ASCII letters or digits using the combined class
`[а-яa-z0-9]+`. Keep repetitions and self-corrections. Compare the ordered
clip scripts with the recognized words using unit-cost Levenshtein edits.
Sum edit distances over scenes, then divide by the total reference word
count for that track. Count a missing transcript as deletions.

We used Windows x64, Ryzen 7 H 255, Python 3.12.16 and CPU inference.
Each configuration ran once. Identical audio, different decoding conditions:

- [GigaAM v4 INT8](002-cpu.md) used the same local ONNX adapter, four
  intra-op threads, 160 ms context, Russian and English input, one state per
  track. We replayed packets at wall-clock speed.
- Vosk used sherpa-onnx 2.0.4 with the streaming Russian Zipformer Small
  INT8 package dated 2025-08-16, two threads, greedy decoding and all
  ready streams. We fed 20 ms frames without waits. This Russian
  [vocabulary](001-models.md) cannot emit ordinary Latin spellings directly.
- Whisper Tiny and Base used multilingual INT8 encoders and decoders via
  sherpa-onnx 2.0.4, four threads, Russian language prompt, greedy transcription.
  Each received one entire 30-second scene per track with a fresh decoder.
  These offline systems have future audio and known scene boundaries.
  [Package catalog](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models).

Streaming decoders ran continuously. Take the change in cumulative string
through each 1,500-packet boundary, with trailing silence and no extra flush.
For a row [packet, elapsed seconds, track, string, append] in the
[GigaAM](005-giga.json) and [Vosk](005-vosk.json) logs, append the string
when the flag is true, otherwise replace that track's transcript. Packet
numbers start at one. Only the paced run records packet lateness in ms.
Non-paced event times have no live latency interpretation.

Other model runs overlapped part of the paced trial. The local harness has
not been validated against each upstream reference implementation.
No throughput ranking, Flux comparison or production acceptance follows
from this screen. These are development inputs. Keep the final evaluation
on independent scripts and voices.
