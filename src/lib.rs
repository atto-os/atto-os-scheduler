//! `attos-scheduler` — scheduling-theory foundation for the Atto OS.
//!
//! Classic, testable results with zero external dependencies:
//!
//! - **EDF utilization bound** — earliest-deadline-first is optimal: a
//!   feasible task set is schedulable iff total utilization `U <= 1`.
//! - **RMS bound** — rate-monotonic static priority has the classic
//!   sufficient bound `U <= n * (2^(1/n) - 1)`.
//! - **Response-time analysis** — the exact fixed-point iteration
//!   `R_i = C_i + sum_{j prio} ceil(R / T_j) * C_j` for the worst-case
//!   response time of each task.
//! - **Admission control** — a task is admitted only while the task set
//!   (plus the candidate) stays within its bound.
//!
//! Utilization comparisons use `f64` with an explicit epsilon; response-time
//! analysis is pure integer arithmetic and never wraps.

/// A periodic real-time task.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Task {
    /// Worst-case execution time, in ticks.
    pub wcet: u64,
    /// Period, in ticks.
    pub period: u64,
    /// Relative deadline, in ticks after release.
    pub deadline: u64,
}

impl Task {
    /// A rate-monotonic task: deadline equals period.
    pub fn rms(wcet: u64, period: u64) -> Self {
        Self {
            wcet,
            period,
            deadline: period,
        }
    }

    /// Utilization `wcet / period` as a float.
    pub fn utilization(&self) -> f64 {
        self.wcet as f64 / self.period as f64
    }
}

/// Tolerance for float utilization comparisons at boundaries.
pub const UTIL_EPSILON: f64 = 1e-9;

/// Total utilization of a task set.
pub fn total_utilization(tasks: &[Task]) -> f64 {
    tasks.iter().map(Task::utilization).sum()
}

/// The classic Liu–Layland bound `n * (2^(1/n) - 1)`.
pub fn rms_bound(n: usize) -> f64 {
    if n == 0 {
        return 0.0;
    }
    let n = n as f64;
    n * (2.0f64.powf(1.0 / n) - 1.0)
}

/// EDF feasibility: optimal — schedulable iff `U <= 1`.
///
/// An empty set is trivially schedulable.
pub fn edf_schedulable(tasks: &[Task]) -> bool {
    total_utilization(tasks) <= 1.0 + UTIL_EPSILON
}

/// RMS feasibility by the sufficient Liu–Layland bound.
///
/// `true` means *provably* schedulable; `false` means the bound does not
/// prove it (the exact analysis is [`response_time`]).
pub fn rms_schedulable(tasks: &[Task]) -> bool {
    let u = total_utilization(tasks);
    u <= rms_bound(tasks.len()) + UTIL_EPSILON
}

/// Exact worst-case response time for the task at `index`, rate-monotonic
/// priority order (shorter period = higher priority).
///
/// Returns `None` when the iteration diverges past the task's deadline —
/// i.e. the task misses its deadline under RMS.
pub fn response_time(tasks: &[Task], index: usize) -> Option<u64> {
    let target = tasks.get(index)?;
    if target.period == 0 || target.wcet == 0 {
        return Some(0);
    }
    // Higher or equal priority: tasks with a shorter (or equal, earlier
    // index breaks ties) period than the target.
    let mut r = target.wcet;
    loop {
        let interference: u64 = tasks
            .iter()
            .enumerate()
            .filter(|(j, _)| *j != index)
            .filter(|(_, t)| t.period <= target.period)
            .map(|(_, t)| r.div_ceil(t.period) * t.wcet)
            .sum();
        let next = target.wcet + interference;
        if next <= r {
            // Fixed point reached.
            return if r <= target.deadline { Some(r) } else { None };
        }
        r = next;
    }
}

/// Fixed-capacity admission control gated on the RMS bound.
///
/// A candidate is admitted only if the admitted set *plus* the candidate
/// stays within `rms_bound(n + 1)`. Rejection is explicit, never wrapped.
#[derive(Debug)]
pub struct AdmissionController {
    admitted: Vec<Task>,
    max_tasks: usize,
}

/// Admission outcomes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Admission {
    /// The task joins the admitted set.
    Admitted,
    /// Adding it would break the RMS bound.
    OverBudget,
    /// The admitted set is full.
    Full,
}

impl AdmissionController {
    /// A controller that admits at most `max_tasks` tasks.
    pub fn new(max_tasks: usize) -> Self {
        Self {
            admitted: Vec::new(),
            max_tasks,
        }
    }

    /// Currently admitted tasks, in admission order.
    pub fn admitted(&self) -> &[Task] {
        &self.admitted
    }

    /// Try to admit `task`.
    pub fn admit(&mut self, task: Task) -> Admission {
        if self.admitted.len() >= self.max_tasks {
            return Admission::Full;
        }
        let mut candidate = self.admitted.clone();
        candidate.push(task);
        if rms_schedulable(&candidate) {
            self.admitted.push(task);
            Admission::Admitted
        } else {
            Admission::OverBudget
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(wcet: u64, period: u64) -> Task {
        Task::rms(wcet, period)
    }

    #[test]
    fn edf_is_optimal_at_u_one() {
        // Classic schedulable case: U = 0.5 <= 1.
        let set = vec![task(5, 10)];
        assert!(edf_schedulable(&set));

        // Boundary: U == 1 exactly is still schedulable.
        let boundary = vec![task(10, 10)];
        assert!(edf_schedulable(&boundary));

        // Classic unschedulable case: U > 1.
        let over = vec![task(6, 10), task(6, 10)];
        assert!(!edf_schedulable(&over));

        // Empty set is trivially schedulable.
        assert!(edf_schedulable(&[]));
    }

    #[test]
    fn rms_bound_matches_classic_values() {
        // n = 1 -> 1.0; n = 2 -> 2*(sqrt(2)-1) ~ 0.8284; decreasing to ln 2.
        assert!((rms_bound(1) - 1.0).abs() < UTIL_EPSILON);
        assert!((rms_bound(2) - 0.828_427_1).abs() < 1e-6);
        assert!(rms_bound(3) < rms_bound(2));
        assert!(rms_bound(4) < rms_bound(3));
        assert!(rms_bound(0) == 0.0);
        // Converges toward ln(2) from above.
        assert!(rms_bound(64) > 0.693);
        assert!(rms_bound(64) < 0.7);
    }

    #[test]
    fn rms_boundary_utilization_cases() {
        // n = 2, bound ~ 0.8284. Just under: schedulable. Just over: not
        // provable. Two tasks at u=0.41 each -> total 0.82 < bound;
        // two at u=0.43 -> total 0.86 > bound.
        let under = vec![task(41, 100), task(41, 100)];
        assert!(rms_schedulable(&under));

        let over = vec![task(43, 100), task(43, 100)];
        assert!(!rms_schedulable(&over));

        // A single task at exactly its bound (U = 1) is admitted.
        let single = vec![task(100, 100)];
        assert!(rms_schedulable(&single));
    }

    #[test]
    fn response_time_fixed_point() {
        // High-priority task C=1, T=4 plus target C=2, T=10 (longer period =
        // lower priority). Iteration: R = 2 + ceil(R/4)*1 -> R=3, then
        // ceil(3/4)*1 = 1 -> fixed point R=3.
        let set = vec![task(1, 4), task(2, 10)];
        assert_eq!(response_time(&set, 1), Some(3));
        assert!(3 <= 10);

        // Same response time but a deadline of 2 -> the fixed point 3
        // misses the deadline -> None.
        let tight = vec![task(1, 4), Task { wcet: 2, period: 10, deadline: 2 }];
        assert_eq!(response_time(&tight, 1), None);

        // Single task: R == its own WCET.
        let solo = vec![task(7, 20)];
        assert_eq!(response_time(&solo, 0), Some(7));

        // Out of range index.
        assert_eq!(response_time(&solo, 1), None);
    }

    #[test]
    fn admission_control_gates_on_bound() {
        let mut ac = AdmissionController::new(4);

        // First task, U = 0.5 -> admitted (bound(1) = 1.0).
        assert_eq!(ac.admit(task(5, 10)), Admission::Admitted);

        // Second task pushing U to 1.0+ -> over budget.
        assert_eq!(ac.admit(task(6, 10)), Admission::OverBudget);
        assert_eq!(ac.admitted().len(), 1);

        // A light second task fits: 0.5 + 0.2 = 0.7 <= bound(2) ~ 0.828.
        assert_eq!(ac.admit(task(2, 10)), Admission::Admitted);
        assert_eq!(ac.admitted().len(), 2);

        // Capacity is enforced independently of the bound.
        let mut small = AdmissionController::new(1);
        assert_eq!(small.admit(task(1, 10)), Admission::Admitted);
        assert_eq!(small.admit(task(1, 10)), Admission::Full);
    }
}