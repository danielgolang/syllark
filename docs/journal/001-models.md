# 001 · Can the decoder spell Kafka?

14 December 2026 · Model selection · Static inspection

A speaker asks “Когда consumer делает commit offset в Kafka?” A transcription
of “кафка” can sound right and still lose the spelling a developer needs.
Before timing a single inference, we checked what two Russian streaming
decoders could actually write.

## One cheap test

We read the published [Vosk token list](https://huggingface.co/alphacep/vosk-model-small-streaming-ru/blob/e18123ee13f694036a1eea82eb43f9895387cb59/lang/tokens.txt)
and [T-one vocabulary](https://huggingface.co/t-tech/T-one/blob/106f3b0b32a9e107eb613312e4ebc61ff3d53926/vocab.json).
Here is the complete check in PowerShell 7.

```powershell
$hf = 'https://huggingface.co'
$ru = 'alphacep/vosk-model-small-streaming-ru/raw/e18123ee13f694036a1eea82eb43f9895387cb59/lang/tokens.txt'
$tel = 't-tech/T-one/raw/106f3b0b32a9e107eb613312e4ebc61ff3d53926/vocab.json'
$tokens = (Invoke-WebRequest "$hf/$ru").Content -split '\r?\n' |
  Where-Object { $_ -match '\S' } | ForEach-Object { ($_ -split '\s+')[0] }
$chars = (Invoke-RestMethod "$hf/$tel").PSObject.Properties.Name
foreach ($set in @($tokens, $chars)) {
  "$($set.Count) entries"
  $set | Where-Object { $_ -cmatch '[A-Za-z]' }
}
```

| Vocabulary | Entries | All entries containing ASCII letters |
| --- | ---: | --- |
| Vosk Small Streaming RU | 502 | `<blk>`, `<sos/eos>`, `<unk>` |
| T-one | 35 | `[PAD]` |

Only control symbols matched. Neither vocabulary can directly spell Kafka
using ordinary tokens. A dictionary could map a phonetic rendering back to a
brand, but it might also turn a reference to the writer into a software name.
Keep the original transcript and measure dictionary corrections separately.
Include both meanings in the development set.

## Four candidates for two live tracks

| Candidate | Published evidence | What it can tell us |
| --- | --- | --- |
| [Nemotron 3.5 ASR 0.6B](https://huggingface.co/nvidia/nemotron-3.5-asr-streaming-0.6b) · OpenMDW 1.1 | Russian and English. [sherpa-onnx export](https://github.com/k2-fsa/sherpa-onnx/tree/master/scripts/nemo/nemotron-3.5-asr-streaming-0.6b) includes INT8 and 80/160 ms chunks. | First proposed integration. Compare auto language with Russian prompting on the same mixed utterances. Check memory and CPU contention. |
| [GigaAM v4](https://huggingface.co/ai-sage/GigaAM-v4) · MIT | Russian and English evaluations, stateful ONNX streaming. [Config](https://huggingface.co/ai-sage/GigaAM-v4/blob/180301a192bb45bc2b2ca122e0d4aab24ffe7a96/config.json) lists 160/320/640 ms future context. | Alternative if term accuracy is weak. Verify adapter effort and how much lookahead delays final words. |
| [Vosk Small Streaming RU](https://huggingface.co/alphacep/vosk-model-small-streaming-ru) · Apache-2.0 | Russian Zipformer2. [Example](https://huggingface.co/alphacep/vosk-model-small-streaming-ru/blob/main/decode-8bit.py) uses streaming decoding. | Russian control for measuring scheduling and the cost of restoring Latin spelling. |
| [T-one](https://huggingface.co/t-tech/T-one) · Apache-2.0 | Russian telephony, 300 ms chunks. | Control for degraded call audio. Record any resampling and decoder changes. |

These are upstream license labels. Check the exact model and dependencies
before redistribution. The project MIT license covers our own code.

## Why start with 80 ms?

Our median target is 150 ms from the last sound to text that stops changing.
Input packet duration, inference chunk size and future context measure different
things. A word can end anywhere inside a chunk. Even an 80 ms chunk can miss
the target while waiting for CPU time, more context or another revision.

The [sherpa-onnx release catalog](https://github.com/k2-fsa/sherpa-onnx/releases/tag/asr-models)
lists the 80 ms package below. We inspected release metadata only.
The compressed size cannot predict resident memory.

- File `sherpa-onnx-nemotron-3.5-asr-streaming-0.6b-80ms-int8-2026-06-11.tar.bz2`
- Published size 475,274,007 bytes
- Published SHA-256 `fb170128c496db33a1fb9f5f9f823257f42f911224ee218bb429f3c2eaf90a8d`

## What would change our mind?

Replay the same two tracks on Windows x64 CPU. Compare 80 and 160 ms with
one recognizer and two stream states. Batch only streams already ready.
Inject an acknowledgment during a pause, then repeat with the listener silent.
Compare to independent workers under the same thread budget. Reject any setup
that builds a growing queue or loses audio. Report original term spelling,
false replacements, per-track WER, peak RAM, CPU and p50/p95 by scenario.
Retain misses and failures in the report. Use the [full protocol](../../work/syllark-core/plan.md)
before making any competitive claim.

This check tested vocabularies only. Windows packaging, mixed-language
recognition, speed and quality remain open. No audio was processed.
