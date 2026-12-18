# Development

1. Confirm scope and observable acceptance criteria against the [plan](../work/syllark-core/plan.md).
   Record the agreed design before Build. Keep later product goals separate.
2. Define task and feature boundaries before work. Completing a feature in
   one task still triggers the feature gate.
3. Implement and test. Preserve baseline tests and explain every changed expectation.
4. Freeze the complete candidate as a commit or Git tree, including new files.
   Record the base, candidate ID, requirements and test evidence.
5. Apply [verification](verification.md). After any fix rerun checks and
   request a new independent review. Only a matching PASS closes the task.
6. Before delivery check for secrets, private data and unlicensed assets.
   Deliver only the reviewed content within the authorized scope.

At design time list the safety properties and any change to the trusted
boundary. At step 5 run the mandatory [formal gate](verification.md#formal-gate)
on the frozen tree and attach its evidence to the review request.
