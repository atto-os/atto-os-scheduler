//! Integration: scheduler task ticks against atto-os-time's clock and
//! deadlines.
//!
//! Scheduler `Task` fields (`wcet`, `period`, `deadline`) are in ticks.
//! A task released at `Tick` `r` has deadline `r + deadline` ticks; the
//! response-time analysis must land on or before that `Deadline`, and
//! `TickClock` must reject moving backwards to a past release.

use attos_scheduler::{response_time, Task};
use attos_time::{Deadline, Tick, TickClock};

#[test]
fn response_time_lands_before_time_deadline() {
    let tasks = [Task::rms(2, 10), Task::rms(3, 20)];
    let release = Tick::new(100);
    let mut clock = TickClock::new();
    clock.advance_to(release).unwrap();

    for (i, task) in tasks.iter().enumerate() {
        let r = response_time(&tasks, i).expect("schedulable task set");
        assert!(r <= task.deadline, "response {r} exceeds deadline {}", task.deadline);
        let deadline = Deadline::at(release.checked_add(task.deadline).unwrap());
        assert!(deadline.is_pending(clock.now()));
        assert_eq!(
            deadline.remaining(clock.now()),
            Some(attos_time::Duration::from_ticks(task.deadline))
        );
        // Advancing by the response time leaves the deadline pending
        // (response <= deadline, and strictly before when r < deadline).
        let mut probe = clock;
        probe.advance(r).unwrap();
        assert!(deadline.is_pending(probe.now()) || r == task.deadline);
        assert!(deadline.is_reached(probe.now()) == (r == task.deadline));
    }
}

#[test]
fn clock_rejects_past_release() {
    let mut clock = TickClock::new();
    clock.advance(50).unwrap();
    assert!(clock.advance_to(Tick::new(49)).is_err());
    assert_eq!(clock.now(), Tick::new(50));
    // Equal target is a no-op, not an error.
    assert_eq!(clock.advance_to(Tick::new(50)).unwrap(), Tick::new(50));
}

#[test]
fn deadline_reached_exactly_at_release_plus_deadline() {
    let release = Tick::new(7);
    let deadline = Deadline::at(Tick::new(7 + 10));
    assert!(deadline.is_pending(Tick::new(16)));
    assert!(deadline.is_reached(Tick::new(17)));
    assert_eq!(deadline.remaining(Tick::new(17)), Some(attos_time::Duration::ZERO));
    assert_eq!(deadline.overdue_by(Tick::new(18)), Some(attos_time::Duration::from_ticks(1)));
}
