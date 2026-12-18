# Independent review

Start fresh with the original requirements, base and candidate IDs, diff,
test evidence and [checklist](verification.md). Verify the actual tree.
Inspect changes to verification rules against the original instructions.
Never rely on the implementer's summary. Work in isolation and leave the
candidate unchanged. Never push or repair it.

Attempt to falsify each acceptance claim. Independently rerun applicable
checks, including the required continuous replay, and create extra probes
or counterexamples. Compare old and new tests. Look for weakened thresholds,
skips, hidden exceptions, canned outputs, fixture detection, held-out data
leakage and mocks replacing integration. Recompute metrics from raw events.
Check timing origins, excluded slow samples, missing turns and denominator
changes. A green suite alone is insufficient.

Record base and candidate IDs, reviewer identity, scope, environment,
commands, durations, observations, additional probes, evidence locations,
individual check outcomes, justified exclusions, offline and native results,
findings with reproduction steps and final verdict.

- FAIL for any demonstrated defect, manipulation or unmet requirement.
- BLOCKED when necessary evidence is missing or a required check cannot run.
- PASS only when all applicable checks succeed and all exclusions are justified.

Only PASS permits progress. A changed candidate needs a fresh reviewer.

Run the [formal gate](verification.md#formal-gate) in isolation on the
candidate. Compare the inventory with the base and the changed behavior.
Challenge assumptions, check at least one mutation independently and
record proof scope and gaps. Reject weakened properties, fake controls,
removed coverage or a claim that the model proves the executable.
