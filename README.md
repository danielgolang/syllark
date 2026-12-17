# Syllark

**Two audio streams. One conversation.**

Syllark is an open-source project to build a local streaming speech recognition engine for calls. Its first target is a conversation in Russian with English technical terms, running on Windows.

**Status** · Two-track CPU streaming with versioned transcripts. See the [core plan](work/syllark-core/plan.md), [design](work/syllark-core/design.md) and [contributing guide](CONTRIBUTING.md).

## Stream two local files on Windows x64

Prepare the pinned model and DLL as described below, and convert the two
Smoke files to WAV using the replay instructions. In PowerShell run

~~~powershell
cargo run --release --locked --offline -- stream "$env:SYLLARK_MODEL" "$env:SYLLARK_DLL" call.wav mic.wav
~~~

Optional trailing offsets use the same sample clock as replay. One shared
model advances two independent decoder states in deadline order. Started
marks the replay origin after loading. Packet marks input submission.
Partial, Stable and Final replace the entire snapshot for a (session,
track, fragment) key. Require consecutive seq globally and consecutive
revision per key, both from one. Concatenate the latest raw snapshots
in fragment order without adding spaces. Reject updates after Final.

- Partial has no stable prefix. Stable marks the UTF-8 byte length of
  the agreed prefix in stable_bytes. Two distinct observations must share
  the words and following whitespace. A changing tail remains provisional.
- A changed stable prefix cites the previous revision in correction_of.
  A retraction can leave Stable at zero bytes. The current greedy model
  only appends text. Replacement behavior is exercised in core tests.
- Final freezes the entire snapshot. Boundary follows immediately. Once
  a fragment reaches 1,024 bytes, the next suffix beginning with whitespace
  closes it before starting another. This size boundary leaves the decoder
  running. Automatic turn detection is future work.

end_sample is an input watermark including buffered context. At EOF
the final revision includes any decoded tail (reason drain) without
advancing the watermark for padding. Silent tracks can end without text.
Require TrackEnded on each track, Completed and clean exit. The CLI writes
synchronously. A slow reader or one track draining can delay both tracks.
Packet lateness and client receipt of text measure different stages.

## Recognize one file on Windows x64

This experimental CPU command emits one UTF-8 line at EOF. Use trusted
local files in a directory under your control. No microphone or API key
is required. The CLI verifies file sizes and SHA-256 values before inference.
See the [adapter](crates/giga/src/lib.rs) for the exact pins.

1. Extract `gigaam-v4-rnnt-stream-int8.tar` from the
   [community INT8 export](https://huggingface.co/Tdhdcd/gigaam-v4-rnnt-stream-int8-onnx/tree/8bfa195d60dac36259ad86d1a5ac0e2d9e1a0bad)
   into a local model directory. Archive SHA-256 is
   `819f8f3bf414c6316543119b3658c8d30d5eac038205f961d08c19518ade13a5`.
   Both the export and [base model](https://huggingface.co/ai-sage/GigaAM-v4)
   are labeled MIT.
2. Use the CPU onnxruntime.dll from the
   [ONNX Runtime 1.32.0](https://pypi.org/project/onnxruntime/1.32.0/#files)
   cp312-cp312-win_amd64 wheel, under onnxruntime/capi.
   Keep the [MIT license](https://github.com/microsoft/onnxruntime/blob/main/LICENSE)
   and third-party notices. No weights or runtime binaries are bundled.
3. Cache build dependencies once. For the native test set SYLLARK_MODEL,
   SYLLARK_DLL and SYLLARK_SHORT to absolute paths for the model directory,
   DLL and six-second Smoke clip respectively. Use the following PowerShell
   commands with the first two variables already set.

~~~powershell
cargo fetch --locked
ffmpeg -i benchmarks/smoke/v1/call.flac -t 6 -c:a pcm_s16le short.wav
$env:SYLLARK_SHORT = (Resolve-Path short.wav).Path
cargo test --release --workspace --locked --offline --all-features
cargo run --release --locked --offline -- recognize "$env:SYLLARK_MODEL" "$env:SYLLARK_DLL" short.wav
~~~

Append `--paced` to feed the decoder on the audio clock after initialization.
The probe uses a 20 ms Hann window, 10 ms hop, 64 log Mel bands, 160 ms
chunks and greedy RNN-T decoding. Five extra chunks of zeros approximate
end draining. Word timing and lossless boundary handling remain unverified.
The model-free test suite below excludes the native test.

## Replay two tracks

Use Rust 2024 edition tooling (tested with Rust 1.100.1). From the repository
root, prepare two local WAVs using a lossless decoder such as the example
below. Run `cargo fetch --locked` once to cache build dependencies. Replay needs no model or runtime DLL.

~~~text
ffmpeg -i benchmarks/smoke/v1/call.flac -c:a pcm_s16le call.wav
ffmpeg -i benchmarks/smoke/v1/mic.flac -c:a pcm_s16le mic.wav
cargo test --locked --offline
cargo run --locked --offline --release -- replay call.wav mic.wav > events.jsonl
~~~

Use a shell that redirects stdout as UTF-8. Both files must be nonempty
RIFF/WAVE with a standard 16-byte PCM format chunk and one mono PCM16
data chunk at 16 kHz. Optional trailing arguments give call and mic start
offsets in samples, for example `0 1600` delays the mic by 100 ms.

The CLI feeds packets to a checksum sink in real time. It does not play
sound or produce transcripts. JSON Lines in transport mode identify each
session and sequence. Packet records carry track (0 call, 1 mic), inclusive
start and exclusive end samples, scheduled nanoseconds and FNV-1a 32-bit
checksum of the little-endian PCM bytes. Compare emit_us against due_ns
from the same monotonic origin, allowing microsecond truncation. Output
can block on the reader. Later packets keep their original deadlines.
Require one TrackEnded per input, Completed and zero exit status. Discard
incomplete runs. Smoke yields 15,000 packets per track in five minutes.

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
