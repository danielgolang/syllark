"""Inductive protocol model. Run separately from the native test suite."""
from z3 import (And, Bool, If, Implies, Ints, Not, Or, Solver, String,
                sat, unsat)


def check(name, assumptions, property_, expected=unsat):
    solver = Solver()
    solver.set(timeout=10000)
    solver.add(assumptions)
    if solver.check() != sat:
        raise RuntimeError(f"{name}: inconsistent or unknown premises")
    solver.add(Not(property_))
    result = solver.check()
    if result != expected:
        detail = solver.model() if result == sat else solver.reason_unknown()
        raise RuntimeError(f"{name}: {result} {detail}")
    print(name, result)


# Two cursors. The ghost counts measure the sum of accepted interval lengths.
limit = (2**64 - 1) // 62500
a, b, x, y, stop_x, stop_y, dx, dy, clock = Ints("a b x y X Y dx dy clock")
domain = And(0 <= a, a < stop_x, stop_x <= limit,
             0 <= b, b < stop_y, stop_y <= limit)


def invariant(i, j, u, v, w):
    return And(i == a + u, j == b + v, u >= 0, v >= 0,
               i <= stop_x, j <= stop_y, w >= 0, w <= limit,
               Implies(u > 0, i <= w), Implies(v > 0, j <= w))


check("initial coverage", domain, invariant(a, b, 0, 0, 0))
valid = And(domain, invariant(x, y, dx, dy, clock))
mic = Bool("mic")
start, end, due = Ints("start end due")
last = Bool("last")
cursor, stop = If(mic, y, x), If(mic, stop_y, stop_x)
shape = And(start >= 0, start < stop, end == If(start + 320 < stop, start + 320, stop),
            end >= clock, due == end * 62500, last == (end == stop))
accept = And(valid, shape, start == cursor)
nx, ny = If(mic, x, end), If(mic, end, y)
length = end - start
step = invariant(nx, ny, dx + If(mic, 0, length), dy + If(mic, length, 0), end)
check("contiguous coverage and clock", accept,
      And(step, 0 < length, length <= 320, due <= 2**64 - 1,
          start + 320 < 2**64, due >= clock * 62500,
          If(mic, nx == x, ny == y), (nx - x) + (ny - y) == length))
check("completion", And(valid, x == stop_x, y == stop_y),
      And(dx == stop_x - a, dy == stop_y - b))
check("mutant without continuity", And(valid, shape), step, sat)

# Text ghost histories concatenate sealed fragments and the current snapshot.
# Each delta is supplied by the selected decoder. The other stream is opaque.
left, right, delta, guess = map(String, ["left", "right", "delta", "guess"])
call_raw, mic_raw = String("call_raw"), String("mic_raw")
aligned = And(call_raw == left, mic_raw == right)
next_call = If(mic, call_raw, call_raw + delta)
next_mic = If(mic, mic_raw + delta, mic_raw)
correct = And(next_call == If(mic, left, left + delta),
              next_mic == If(mic, right + delta, right))
check("decoder projection and isolation", aligned, correct)
check("mutant swapped channel", aligned, next_call == If(mic, left + delta, left), sat)
check("mutant speculative injection", aligned,
      next_call + guess == If(mic, left, left + delta), sat)
closed, active = String("closed"), String("active")
check("size rotation conserves text", call_raw == closed + active,
      (closed + active) + delta == call_raw + delta)

# Transcript::update for a fixed fragment. Empty initial observations emit
# nothing. An EOF may reuse a watermark. A rotation creates a new identity.
sealed, final = Bool("sealed"), Bool("final")
old, now, revision, common, promised, size = Ints("old now revision common promised size")
exact = Bool("raw_equals_old_promise")
state = And(old >= 0, revision >= 0, promised >= 0, common >= 0,
            common <= size, Implies(exact, size == promised),
            Implies(revision == 0, promised == 0))
advance = And(Not(sealed), Or(now > old, And(final, now == old)))
emit = And(advance, Or(revision > 0, size > 0))
next_revision = If(emit, revision + 1, revision)
next_sealed = Or(sealed, And(advance, final))
check("absorbing final", And(state, sealed),
      And(next_sealed, next_revision == revision, Not(advance)))
check("revision and timestamp", And(state, emit),
      And(now >= old, next_revision > revision, Implies(final, next_sealed)))
check("mutant reopened final", And(state, sealed), Not(now > old), sat)
# common is the byte extent of equal complete fields with a following
# separator in both views. Final may also end exactly at the old promise.
stable = If(final, size, common)
preserved = Or(common >= promised, And(final, exact))
correction = If(preserved, -1, revision)
boundary_lost = And(common < promised, Not(exact))
lost = Or(stable < promised, boundary_lost)
check("correction iff promise lost", And(state, emit),
      And((correction >= 0) == lost, Implies(lost, And(revision > 0, correction == revision))))
check("mutant suppress corrections", And(state, emit), Not(lost), sat)


# Evidence::check compares the candidate fragment with the decoded bytes
# before publication. Rotation freezes exactly the previous active bytes.
rotate = Bool("rotate")
candidate, frozen = String("candidate"), String("frozen")
prior = call_raw == closed + active
guard = And(candidate == If(rotate, delta, active + delta),
            Implies(rotate, frozen == active))
published = If(rotate, closed + frozen, closed) + candidate
check("evidence across rotations", And(prior, guard), published == call_raw + delta)
check("mutant missing evidence guard", And(prior, Not(rotate)),
      published == call_raw + delta, sat)
