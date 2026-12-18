# Stream invariants for the v1 file CLI

A successful run ends in Completed. A packet announces a file read, not
successful inference. Reject a truncated stream, an I/O failure or a failed
decoder even if the last packet arrived. Do not recover from a failed check
by reusing the session. Session::run consumes it.

## Reproduce

The [mandatory formal gate](../workflow/verification.md#formal-gate) runs
`python verification/gate.py` on every candidate. It checks the complete
proof inventory and requires named Rust checks to actually execute.
For individual diagnostics, run `cargo test --locked --offline --workspace` after fetching dependencies.
For the Windows model suite follow the [CLI setup](../README.md)
and enable all features. Separately run `python verification/prove.py`
with z3-solver (tested with 5.5.0.0). Z3 is a verification dependency only.
Every proof requires a satisfiable starting condition and an unsatisfiable
negated conclusion. Each deliberately broken rule must yield a counterexample.
Inconsistent premises, unknown results and timeouts fail the script.

## What connects the model to the code

[prove.py](prove.py) is a hand-written transition model. Its induction
steps range over symbolic integers and strings. Rust tests check the
implementation on finite domains. No automatic equivalence proof connects
Rust source or machine instructions to the model.

- **Coverage.** Start both counters at zero. Each accepted interval starts
  at its cursor and increments the corresponding counter by its length.
  The cursor equals offset plus count. The other cursor is unchanged.
  Requiring both stops therefore gives exact interval coverage. In
  [session.rs](../crates/cli/src/session.rs), acceptance precedes read_exact.
  Every later error propagates before Completed. This covers declared PCM
  ranges, excluding loss before capture, corrupt source content and downstream
  clients that discard events.
- **Isolation.** Two empty histories agree with their decoder projections.
  One step appends to just one projection. A single channel lookup selects
  reader, decoder state, evidence and transcript. The proof assumes a
  correct track label and independent model state. The native test swaps
  speech and silence and compares every text observation. Shared inference
  internals and the model runtime remain trusted.
- **Finality.** Starting open, a seal makes the fixed fragment absorbing.
  A size rotation advances the ID and starts a fresh fragment. The terminal
  decoder state is consumed. The proof concerns the emitted history, not
  a client's mutable copy.
- **Corrections.** An empty initial promise is always preserved. The
  [core](../crates/core/src/lib.rs) uses a UTF-8 byte extent of common
  whitespace-delimited fields. Losing promised bytes or a field boundary
  requires a pointer to the prior revision. Final may end exactly at the
  promise. The model assumes correct extraction of this extent. The
  [replacement tests](../crates/core/tests/invariants.rs) independently
  check the boundary against the old text over 6,750 short histories.
  The greedy CLI rejects any correction because this decoder only appends.
- **Time.** The global packet watermark starts at zero and cannot decrease.
  The sample cap keeps the nanosecond product and frame addition in range.
  Text end samples are monotone per track, with ties allowed on sealing.
  Fragment starts and historical boundary positions can precede packet time.
  The OS monotonic clock and event delivery are outside the symbolic proof.
- **Decoder provenance.** [Evidence](../crates/cli/src/evidence.rs) checks
  emitted bytes against the previous fragment plus the selected advance or
  drain output, including size rotation. Starting with empty histories, the
  concatenation of sealed fragments and the current view therefore stays
  equal to decoder output. No speculative text source exists in this path.
  Decoder output can itself be wrong, including during zero-padded drain.
  This check cannot prove human speech, word accuracy or acoustic confidence.

These checks concern safety on the finite file protocol. They do not prove
termination, bounded latency, correctness of the separate adaptive experiment,
or behavior of a future predictor. Revisit the model before enabling revisions
in a decoder, introducing normalized rendering or changing the clock.
