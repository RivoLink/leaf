use crate::runtime::frame_wait;
use std::time::Duration;

#[test]
fn first_frame_is_drawn_immediately() {
    assert_eq!(frame_wait(None), None);
}

#[test]
fn frame_waits_for_the_rest_of_the_interval() {
    assert_eq!(
        frame_wait(Some(Duration::from_millis(6))),
        Some(Duration::from_millis(10))
    );
}

#[test]
fn frame_is_due_once_the_interval_has_passed() {
    assert_eq!(frame_wait(Some(Duration::from_millis(16))), None);
    assert_eq!(frame_wait(Some(Duration::from_millis(500))), None);
}
