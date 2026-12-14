# 004 · When is a word safe to release?

14 December 2026 · GigaAM v4 INT8 · Exploratory replay

“Рас” survived every subsequent update because “Расскажите” starts with it.
Across [entry 003](003-runs.json), all 717 consecutive same-track updates
preserved the previous string as a prefix (737 events, 20 nonempty track
histories). The greedy adapter appends pieces. Character agreement alone
cannot tell us when to release a word.

## Four alignments of one call

We reran the [entry 002 fixture](002-cpu.md) using the same two-track Windows
Python harness, four intra-op threads, spinning disabled and 160 ms context.
Prepend 0, 40, 80 or 120 ms of zeros to both tracks. Shift all reference marks
by the same amount and extend replay by the padding duration. Keep the two
tracks in order and record the time when both results are available. No flush.
The same question produced these different endings.

| Padding | Second question, decoder output near the end |
| ---: | --- |
| 0 ms | до комитафсета |
| 40 ms | до комитафета |
| 80 ms | до комита |
| 120 ms | упадёт домитавсета |

This makes chunk alignment a benchmark variable. The four runs are correlated.
A stable output can still be wrong.

## What counts as a premature release?

At each decoder step lowercase and extract consecutive runs of Russian or
English letters, including ё. Identify a candidate by track, word position,
spelling and run. Count it once if released with a spelling that later grows.
Several partial spellings at one position count separately. The denominator
for coverage is 161 eventual word positions across both tracks, including
recognition errors. We compare to the last observed decoder text, not the
reference words. Never use later text to make a release decision.

All rules immediately accept words followed by another word or trailing
punctuation. The table varies the rule for an open last word. Added wait
starts at the first appearance of the eventual spelling. Percentiles use
linear interpolation across released eventual words. Q median uses the first
and third question endings only, measured from the reference audio ends
to release of “консьюмерами” and “потерялось” across four alignments.
The second ending varies across runs, so it remains in word counts but is
excluded from this matched timing probe.

| Open-word rule | Premature releases | Covered | Added wait p50 / p95, ms | Q median, ms |
| --- | ---: | ---: | ---: | ---: |
| Immediate | 142 | 161 | 0 / 0 | 215 |
| Agreement across two steps | 9 | 161 | 159 / 176 | 370 |
| Adaptive wait | 9 | 161 | 159 / 320 | 370 |
| Token score shortcut | 60 | 161 | 149 / 173 | 295 |
| Technical prefix hold | 9 | 161 | 159 / 178 | 370 |
| Quiet for 60 ms | 14 | 161 | 162 / 488 | 218 |
| Quiet for 120 ms | 6 | 161 | 163 / 488 | 245 |
| Quiet for 200 ms | 0 | 161 | 166 / 488 | 325 |
| Require punctuation or next word | 0 | 154 | 322 / 3994 | 2607 (5 of 8) |

- Agreement waits for one unchanged word-list update, including steps with
  no emissions. Adaptive waits two unchanged updates when the median of
  up to five recent gaps between changed word lists reaches two steps,
  otherwise one. Start with one.
- The score shortcut also allows immediate release when the last nonblank
  token's top-two score gap is at least 5. This joint network score is an
  uncalibrated proxy. In the first replay the token ending “Рас” had a gap
  above 8. The model was confident in a piece of a longer word.
- The prefix rule waits two unchanged steps for a proper prefix of any of
  кафка, кафке, партиций, консьюмер, консьюмерами, коммита, офсета.
  Otherwise it waits one. This small list does not cover “сообщ” growing
  into “сообщение”. It tests a dictionary heuristic only.
- Quiet rules check consecutive track-local 20 ms frames with RMS below
  0.004 ending at the packet submitted for that decode. Audio is never cut.

## What if we react before the decoder returns?

Simulate testing the 200 ms rule at every nominal packet arrival and every
decoder return using the latest available text. Process packet arrivals first
on exact ties. The result is **24 premature releases**. A silence timer can
expire while the decoder is still working through earlier samples.

We also required the latest completed step to reach beyond the last active
packet. For packet number p (one-based) of the latest completed decode,
use (p − 1) × 20 ms as a conservative progress estimate. Require it to be at
least the last nonquiet packet end plus the guard below. Use zero for the
initial active end. The same punctuation and next-word rules still apply.

~~~text
Premature releases, one # per release
No guard   ######################## 24
  0 ms     ###################      19
 40 ms     ###########              11
 80 ms     #######                   7
120 ms     ####                          4
160 ms     #                             1
200 ms                                   0
~~~

At 160 ms the matched question median was 301 ms. At 200 ms it rose to
357 ms. A simple check at decoder returns alone achieved 325 ms with zero
observed premature releases here. Keep that as a baseline. No rule here
establishes the 150 ms stable-text target. Retain immediate Partial output.

## Evidence and limits

[Decoder and silence traces](004-evidence.json) are keyed by padding in ms.
Marks and receipt times use seconds. Each log is one track, call first.
Rows contain packet number, receipt time, cumulative string and nonblank
emissions. Each emission contains frame index, token ID and top-two score
gap rounded to five decimals. Quiet packet numbers are one-based per track.
Record unchanged decoder steps too. The first step ends on packet 9 and
subsequent steps are eight packets apart.

These are post-hoc policy simulations over measured traces. Scheduling
costs of new policies are excluded. The confidence proxy, lexicon and
timing thresholds have no independent validation. No WER, endpoint accuracy
or Flux verdict follows. Next test unseen speakers, low-volume endings,
hesitations and technical terms with human boundaries. Report truncations
and missing releases alongside latency. The disposable harness remains local.
