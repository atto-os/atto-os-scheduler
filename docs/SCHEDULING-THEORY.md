# Scheduling Theory in attos-scheduler

`attos-scheduler` encodes the classic results the Atto OS scheduler leans
on, as pure functions with explicit boundary tests. Everything here is a
**model check, not an implementation proof** — the real scheduler may make
different tradeoffs, but it should be able to cite these results.

## Tasks

A `Task` carries `wcet`, `period` and `deadline` (all in ticks).
`Task::rms(wcet, period)` builds the rate-monotonic form where
`deadline == period`.

## EDF utilization bound

Earliest-deadline-first is *optimal* on a single processor: a task set is
schedulable **iff** total utilization `U = sum(wcet/period) <= 1`. This is
an exact criterion, not a sufficient bound. `edf_schedulable` compares
`U <= 1` with a small epsilon (`UTIL_EPSILON`) so boundary cases like
`U == 1` behave deterministically.

## RMS / Liu–Layland bound

Rate-monotonic priority (shorter period = higher priority) is *not*
optimal, but has the classic sufficient bound:

```
U <= n * (2^(1/n) - 1)
```

The bound decreases with `n` (1.0 for n=1, ~0.828 for n=2) and converges
to `ln 2 ~= 0.693` from above. `rms_schedulable` returning `false` means
the bound does not *prove* schedulability — the task set may still be
schedulable; check with the exact analysis below.

## Exact response-time analysis

`response_time(tasks, index)` runs the fixed-point iteration for
rate-monotonic priority:

```
R_i^(k+1) = C_i + sum_{j: T_j <= T_i} ceil(R_i^(k) / T_j) * C_j
```

starting from `R_i^(0) = C_i`. When the iteration reaches a fixed point:

- `R_i <= deadline_i` -> `Some(R_i)` — the task meets its deadline.
- `R_i > deadline_i` -> `None` — a deadline miss under RMS.

All arithmetic is integer; there is no wrap and no epsilon here.

## Admission control

`AdmissionController` admits tasks one at a time. A candidate is
`Admitted` only when the admitted set *plus* the candidate satisfies the
RMS bound; otherwise `OverBudget`. Capacity is enforced independently:
a full controller answers `Full` regardless of budget. Rejection is
explicit — nothing is wrapped or silently dropped.

## Boundary discipline

Every classic boundary is a test: `U == 1` for EDF, the n=1 and n=2 RMS
bounds, a single-task response time equal to its own WCET, and the
deadline-miss `None` case. New scheduling rules should add their boundary
case before the rule.