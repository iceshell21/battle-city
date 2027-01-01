use super::*;

#[test]
fn test_next_paused_by() {
    assert_eq!(next_paused_by(None, Role::Host, true), Some(Role::Host));
    assert_eq!(
        next_paused_by(Some(Role::Host), Role::Guest, true),
        Some(Role::Host)
    );
    assert_eq!(next_paused_by(Some(Role::Host), Role::Host, false), None);
    assert_eq!(
        next_paused_by(Some(Role::Host), Role::Guest, false),
        Some(Role::Host)
    );
    assert_eq!(next_paused_by(None, Role::Guest, false), None);
}

#[test]
fn test_resolves_pause_owner_by_requester() {
    assert_eq!(next_paused_by(None, Role::Guest, true), Some(Role::Guest));
    assert_eq!(
        next_paused_by(Some(Role::Guest), Role::Host, false),
        Some(Role::Guest)
    );
    assert_eq!(
        next_paused_by(Some(Role::Guest), Role::Host, true),
        Some(Role::Guest)
    );
    assert_eq!(next_paused_by(Some(Role::Guest), Role::Guest, false), None);
    assert_eq!(next_paused_by(None, Role::Host, false), None);
}

#[test]
fn test_host_pause_pipeline() {
    let mut host = HostPause::default();
    assert_eq!(host.request(PauseRequest::Toggle), Some(Some(Role::Host)));
    assert_eq!(host.request(PauseRequest::Toggle), Some(None));
    assert_eq!(
        host.request(PauseRequest::Guest(true)),
        Some(Some(Role::Guest))
    );
    assert_eq!(
        host.request(PauseRequest::Toggle),
        None,
        "the host cannot resume the guest's pause"
    );
    assert_eq!(host.request(PauseRequest::Guest(false)), Some(None));
    assert_eq!(host.request(PauseRequest::MenuResume), None);
    host.request(PauseRequest::Toggle);
    assert_eq!(host.request(PauseRequest::MenuResume), Some(None));
    host.set_ended(true);
    assert_eq!(host.request(PauseRequest::Background), None);
}

#[test]
fn test_background_requests() {
    let mut host = HostPause::default();
    assert_eq!(
        host.request(PauseRequest::Background),
        Some(Some(Role::Host))
    );
    let guest = GuestPause::default();
    assert!(guest.request_background());
}

#[test]
fn test_guest_pause() {
    let mut guest = GuestPause::default();
    assert_eq!(guest.owner(), None);
    assert!(guest.request_toggle());
    assert!(guest.sends_input());
    assert!(guest.notified(Some(Role::Host)));
    assert_eq!(guest.owner(), Some(Role::Host));
    assert!(!guest.request_toggle());
    assert!(!guest.sends_input());
    assert!(guest.notified(None));
    assert!(guest.sends_input());
    assert!(guest.request_toggle());
}
