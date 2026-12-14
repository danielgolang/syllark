# 006 · Can a dictionary recover missing words?

14 December 2026 · Exploratory tuning on [Smoke v1](005-smoke.md)

A second pass recovered all five terms, including two that the first
pass skipped entirely. It depended on an accident of synthesis. Removing
nine 60 ms silences left **zero eligible call windows**.

## Four questions, 35 call words

Use the mixed and english scenes on track 0. One block per word edit.

~~~text
Original GigaAM             #########  9   25.71%   1/5 exact terms
Pronunciation aliases       ######     6   17.14%   3/5
Streaming vocabulary +2     ######     6   17.14%   2/5
Whisper Base English        ######     6   17.14%   3/5
GigaAM retry +0, 40 ms      ######     6   17.14%   3/5
GigaAM retry +2, 40 ms      ######     6   17.14%   3/5
GigaAM retry +4, 40 ms      ####       4   11.43%   4/5
GigaAM retry +6, 40 ms      #####      5   14.29%   3/5
GigaAM retry +4,  0 ms      ###        3    8.57%   5/5
~~~

We selected the last configuration after inspecting these examples.
It clears the 10% screen by a single edit. The remaining errors were
“попадёт” for “упадёт” and “цепочки” for “в цепочке”.
Call errors fell from 18 to 12 of 197 (6.09%). All eight other call
scenes and the entire mic transcript (16 errors in 274 words) stayed
unchanged. Four accepted changes, zero wrong changes by word comparison.
Punctuation remains broken, including a question mark before commit offset.

## How to reproduce the comparison

Use the [audio and script](../../benchmarks/smoke/v1/README.md), hardware,
models and scoring from [005](005-smoke.md). Replay both tracks without
pacing. The unbiased repeat reproduced every original packet, track and
text delta. Use the [original events](005-giga.json) for all repair arms.
The [experiment data](006-data.json) include the ten dictionary entries
(five distractors), five hand-written pronunciation aliases, biased stream
deltas [packet, track, suffix], retry outputs, timings and per-scene scores.

- For aliases, replace exact whole phrases in normalized text. This cannot
  restore an omitted phrase. A writer's surname Кафка also maps to kafka.
- For bias, add the indicated constant once to each eligible joint output
  score before greedy argmax. Lowercase vocabulary pieces and terms,
  prefix terms with ▁ and replace spaces with ▁. Allow pieces starting
  a term or continuing any nonempty term prefix at the end of the last
  24 emitted characters. Never reward blank. Streaming bias runs throughout.
- For retries, split each PCM track at runs of at least 800 zero samples.
  Keep spans from first through last nonzero sample, 6,000–24,800 samples
  inclusive. No script times enter detection. Use fresh GigaAM state with
  the indicated leading zeros and 800 ms trailing zeros, 20 ms packets,
  160 ms context, four threads. Alternatively use Whisper Base INT8 with
  English prompt and 500 ms zeros on each side.
- Accept only a whole normalized retry equal to a dictionary entry.
  Collect original suffixes whose packet end falls in (start, end] shifted
  forward by 320 ms, an empirical alignment allowance. Insert at the last
  packet through that shifted end if normalized text is empty, or replace
  the window if it contains exactly the corresponding alias. Otherwise
  abstain. Preserve raw output separately. This retrospective rule uses
  packet time, with no word alignment or online finalization guarantee.

In the JSON, grid rows contain bonus (or en), track, start sample, exclusive
end, text and elapsed ms. Solo and repeat rows use leading ms in column one
and bonus 4. Track 2 contains [extra controls](006-controls.flac), one
four-second slot per script in order. Same synthesis settings as Smoke
at 1.20, Kristin for English and Denis for Russian. Of 18 distractor
utterances, 16 passed the duration filter. None returned an exact dictionary
entry in the selected retry. This checks proposals only. The two excluded
slots were offer and offset. Eight non-term Smoke windows also yielded
no exact proposals at this setting.

## Cost and failure modes

Warm serial retry time, ms per selected Smoke window, 13 windows including
all misses, linear percentiles. One block represents about 25 ms.

~~~text
                  median                    p95
+4 zero lead      #########    236.4        ###########      285.4
+4 repeat         ###########  275.8        ###############  370.6
~~~

Time includes packet feeding and decoding with model and states already
loaded. The repeat overlapped other local inference. Both produced identical
retry strings at zero lead. A live implementation must also observe 50 ms
silence and the merge rule needs audio through end + 320 ms. Those waits can
overlap computation. Client latency and stable question time remain unmeasured.

With 40 ms lead Kafka became Hafker. At +6 the model repeated consumer and
produced “Producer cool.” on a Russian acknowledgment. Exact matching rejected
both. To stress the detector, delete only runs of exactly 960 zeros and
rerun selection. Counts went from 10 to 0 on call and stayed at 3 on mic.
Adding a constant half PCM step to every original float sample also disabled
all detection. These are detector checks only, with no new WER estimate.

Keep the retry as an experimental candidate. Before integration, test
speech without voice changes, a detector tolerant of background sound,
and client-visible correction time on unseen material. No Flux comparison
or engine acceptance follows from this tuning run.
