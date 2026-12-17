# Verification

Every task requires independent review. Run all applicable checks after
each task, including a continuous **15-minute** replay. For early development, the owner
set the feature gate to **one continuous hour** on 17 December 2026,
starting with task 03. Increase this duration when the owner revisits it.
Keep the **four-hour** replay before release and the long-term endurance
target in the [plan](../work/syllark-core/plan.md). A longer
run covers the short gate on the identical candidate with the same checks.
Use a full one-hour input for new early feature runs. Record elapsed time, input, environment and resource history. Restart the
run after a crash or revision change. Do not extrapolate a shorter run.

- Test functional requirements, negative inputs and boundary cases.
- Validate timestamps, track identity, event order, revisions and Final immutability.
- Score recognition accuracy and compare performance with a fixed baseline.
  Inspect tail latency, backlog, overload signals and missing data.
- Check memory growth and leaks during sustained replay.
- Exercise offline operation and independently observe unexpected outbound traffic.
- Audit tests and raw evidence for manipulation. Check adjacent behavior for regressions.

For each check give evidence or a specific reason it cannot apply. A
documentation-only repository with no executable has no runtime to soak.
Verify its links, scope, consistency and instructions instead. Missing tools,
time or data for an applicable check mean BLOCKED. Never silently skip a
check. Report offline and native Windows results separately. Cloud benchmarks
are separate from routine verification and require explicit authorization.

Follow the [review procedure](adversarial-reviewer.md). Preserve the verdict
outside the reviewed tree or as a separate review-only record.
