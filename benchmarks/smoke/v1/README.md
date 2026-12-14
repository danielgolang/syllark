# Syllark Smoke v1

A five-minute synthetic technical interview for quick local checks. Use both
files at once. They share sample zero and each holds exactly 4,800,000 mono
samples of lossless PCM16 at 16 kHz. Keep them separate during scoring.

- [Call audio](call.flac) · track 0 · 20 questions and requests
- [Microphone audio](mic.flac) · track 1 · 20 replies and three acknowledgments
- [Reference text and timing](manifest.json) · UTF-8, SHA-256 for both FLAC files

## Replay

Verify both hashes. Send 320 samples per track every 20 ms, starting at
20 ms. Deliver silence as well as speech. Keep one monotonic origin. The
15,000th packet ends at 300 seconds. A slow client should report backlog.
Keep reference boundaries hidden from the recognizer. Use the same files
for repeated comparisons. New synthesis may change timing and pronunciation.

## Reading the manifest

Intervals use sample indices, inclusive start and exclusive end. Divide by
16,000 for seconds. A question spans all clips linked by its ID, including
internal pauses. The mic can overlap it. Individual clips carry a track,
voice, scene and the exact synthesis fragment. The question text joins
fragments and restores the terminal question mark where necessary.
The labels come from the script and amplitude trimming. They are approximate
acoustic endpoints. No human word alignment or speaker-identification labels
are implied. The English clips deliberately switch voices within track 0.

| Seconds | Scene | Purpose |
| --- | --- | --- |
| 0–30 | warmup | Ordinary exchange |
| 30–60 | pause | Mid-question acknowledgment |
| 60–90 | overlap | Two overlapping handovers |
| 90–120 | mixed | Kafka, consumer, commit offset |
| 120–150 | correction | The caller revises a request |
| 150–180 | fast | Faster delivery |
| 180–210 | slow | Slower delivery and a pause |
| 210–240 | english | load balancing, circuit breaker |
| 240–270 | interruption | Caller interrupts a reply |
| 270–300 | context | Scenario before a question, with an acknowledgment |

The first call clip starts 600, 640, 680 or 720 ms into each scene, cycling
in that order. The two overlap scenes start the first response 480 ms before
the question ends and the second question 480 ms before that response ends.
Acknowledgments start 150 ms into three internal pauses. These are clip
overlaps and can include short quiet edges.

## Provenance and constraints

Original synthetic scripts. No recordings from calls or live microphones.
Piper TTS 1.9.1 on CPU used the following medium voices at revision
`8906ee338f2b6ae9049217f711d93875525f4eb6`. The upstream voice cards
describe their source datasets as follows.

| Voice | Role | Source dataset label |
| --- | --- | --- |
| [Denis](https://huggingface.co/rhasspy/piper-voices/blob/8906ee338f2b6ae9049217f711d93875525f4eb6/ru/ru_RU/denis/medium/MODEL_CARD) | Russian call | CC0 |
| [Dmitri](https://huggingface.co/rhasspy/piper-voices/blob/8906ee338f2b6ae9049217f711d93875525f4eb6/ru/ru_RU/dmitri/medium/MODEL_CARD) | Russian microphone | CC0 |
| [Kristin](https://huggingface.co/rhasspy/piper-voices/blob/8906ee338f2b6ae9049217f711d93875525f4eb6/en/en_US/kristin/medium/MODEL_CARD) | English terms | Public domain |

No voice models or source recordings are included. Both synthesis noise
parameters were 0.4. Length scale was 1.20 except for slow (1.36), fast
(0.92), context (0.97), mixed (1.10) and interruption (1.12).
Resample 22,050 Hz to 16,000 Hz with soxr 1.2.0. Trim at absolute amplitude
above 0.008, retaining up to 25 ms before onset. The PCM check found 11
full-scale samples on the call and 16 on the mic, all isolated. Preserve this
limitation when comparing versions. The scripts can differ from what the TTS
actually pronounced. This small, clean synthetic set contains no simulated
packet loss, echo or long monologue. Keep it separate from held-out data.
