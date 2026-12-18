# Syllark

Write project materials in English. Read the [plan](work/syllark-core/plan.md)
and [development workflow](workflow/development.md) before making changes.
Every task that changes repository content, including tests, documentation
and agent rules, requires [verification](workflow/verification.md).
After testing, spawn a fresh independent reviewer without implementation
chat history and give it the [review instructions](workflow/adversarial-reviewer.md).
Never self-approve or advance without recorded PASS for the exact revision.
Report BLOCKED if independent review or required evidence is unavailable.
Reviewers do not edit the implementation or push. Review records alone
do not trigger recursive review. Keep private recordings and credentials
out of the project. Paid comparisons require explicit user instruction.

Document substantive experiments in the [engineering journal](docs/journal/README.md), including unsuccessful attempts. Distinguish published claims from measured results. Include reproducible inputs, charts for measured comparisons and limitations. Exclude private material, keys and restricted assets.

## Mandatory formal verification

Every candidate, including documentation and workflow edits, must pass
the [formal gate](workflow/verification.md#formal-gate) on its exact tree
before delivery. Both implementer and independent reviewer run it.
