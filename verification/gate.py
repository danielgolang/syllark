"""Mandatory local proof and implementation checks for a frozen candidate."""
from pathlib import Path
import subprocess
import sys

import z3

ROOT = Path(__file__).resolve().parents[1]
EXPECTED = """initial coverage unsat
contiguous coverage and clock unsat
completion unsat
mutant without continuity sat
decoder projection and isolation unsat
mutant swapped channel sat
mutant speculative injection sat
size rotation conserves text unsat
absorbing final unsat
revision and timestamp unsat
mutant reopened final sat
correction iff promise lost unsat
mutant suppress corrections sat
evidence across rotations unsat
mutant missing evidence guard sat""".splitlines()
RUST = (
    "evidence::rejects_unobserved_words_and_missing_events",
    "evidence::rotate_then_drain",
    "session::tests::reject_corruption_without_consuming",
    "session::tests::coverage_matches_independent_partition",
    "exhaustive_replacements",
    "revisions_and_retractions",
    "rollover_keeps_drain_on_same_watermark",
    "shorter_prefix_and_empty_final",
)


def run(*cmd):
    result = subprocess.run(cmd, cwd=ROOT, stdout=subprocess.PIPE,
                            encoding="utf-8", errors="replace")
    print(result.stdout, end="", flush=True)
    result.check_returncode()
    return result.stdout.splitlines()


def main():
    print("Z3", z3.get_version_string(), flush=True)
    actual = run(sys.executable, "verification/prove.py")
    if sorted(actual) != sorted(EXPECTED):
        raise SystemExit("Proof inventory mismatch")
    tests = run("cargo", "test", "--workspace", "--locked", "--offline",
                "--", "--format", "pretty")
    for name in RUST:
        if tests.count(f"test {name} ... ok") != 1:
            raise SystemExit(f"Missing or duplicate implementation check {name}")
    run(sys.executable, "-B", "verification/test_packet_lag.py")
    print("Formal gate PASS")


if __name__ == "__main__":
    main()
