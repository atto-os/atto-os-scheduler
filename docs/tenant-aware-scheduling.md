# Account for actor turns across TenantVM attachments

Draft for review · [AttoOS design proposal](https://github.com/atto-os/.github/pull/5)

AttoOS admits reservations and enforces CPU limits. Ores-scheduler chooses runnable actors within the admitted allocation. Each actor has at most one active guest turn. Other actors and supervisors can execute on other cores.

## Worked budget

A tenant has 10 ms of aggregate CPU per 50 ms window. Worker P reserves 6 ms and Q requests 6 ms. With partial reservations allowed, Q receives at most 4 ms. If P consumes 3 ms and returns its remaining 3 ms in the same window, Q may reserve that amount. A duplicate return adds zero. Two fully busy cores consume two milliseconds of CPU per millisecond elapsed.

Reserve atomically against tenant and VM balances before dispatch. Tag grants with window and generation. Enforce preemption or reject a hard bound. Charge background work to its originating tenant, track blocked time separately and reserve cleanup capacity so exhaustion cannot strand resources.

## Admission and tests

Evaluate EDF or rate-monotonic admission against declared periods, deadlines, blocking bounds and switching costs. Reject missing timing evidence for a hard real-time request. A quota alone cannot guarantee a deadline.

Race reservations on two cores, kill P before it returns unused time, replay its return next window and flood one VM with actors. Require no duplicate credit, preserved sibling reservations and an auditable total. Compare one-worker and multi-worker runs.
