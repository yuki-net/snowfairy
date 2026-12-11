use super::*;

#[test]
fn frame_size_accepts_boundaries_and_rejects_invalid_values() {
    assert_eq!(
        MaxFrameSize::new(MaxFrameSize::MIN_BYTES).unwrap().bytes(),
        MaxFrameSize::MIN_BYTES
    );
    assert_eq!(
        MaxFrameSize::new(MaxFrameSize::MAX_BYTES).unwrap().bytes(),
        MaxFrameSize::MAX_BYTES
    );
    assert_eq!(
        MaxFrameSize::new(MaxFrameSize::MIN_BYTES - 1),
        Err(LimitError::FrameSizeOutOfRange)
    );
    assert_eq!(
        MaxFrameSize::new(MaxFrameSize::MAX_BYTES + 1),
        Err(LimitError::FrameSizeOutOfRange)
    );
}

#[test]
fn message_size_accepts_boundaries_and_rejects_invalid_values() {
    assert!(MaxMessageSize::new(MaxMessageSize::MIN_BYTES).is_ok());
    assert!(MaxMessageSize::new(MaxMessageSize::MAX_BYTES).is_ok());
    assert_eq!(
        MaxMessageSize::new(MaxMessageSize::MIN_BYTES - 1),
        Err(LimitError::MessageSizeOutOfRange)
    );
    assert_eq!(
        MaxMessageSize::new(MaxMessageSize::MAX_BYTES + 1),
        Err(LimitError::MessageSizeOutOfRange)
    );
}

#[test]
fn authentication_timeout_accepts_boundaries_and_rejects_invalid_values() {
    assert!(AuthenticationTimeout::new(AuthenticationTimeout::MIN).is_ok());
    assert!(AuthenticationTimeout::new(AuthenticationTimeout::MAX).is_ok());
    assert_eq!(
        AuthenticationTimeout::new(Duration::ZERO),
        Err(LimitError::AuthenticationTimeoutOutOfRange)
    );
    assert_eq!(
        AuthenticationTimeout::new(AuthenticationTimeout::MAX + Duration::from_nanos(1)),
        Err(LimitError::AuthenticationTimeoutOutOfRange)
    );
}

#[test]
fn concurrent_requests_accepts_boundaries_and_rejects_invalid_values() {
    assert_eq!(
        MaxConcurrentRequests::new(MaxConcurrentRequests::MIN)
            .unwrap()
            .get(),
        MaxConcurrentRequests::MIN
    );
    assert_eq!(
        MaxConcurrentRequests::new(MaxConcurrentRequests::MAX)
            .unwrap()
            .get(),
        MaxConcurrentRequests::MAX
    );
    assert_eq!(
        MaxConcurrentRequests::new(0),
        Err(LimitError::ConcurrentRequestsOutOfRange)
    );
    assert_eq!(
        MaxConcurrentRequests::new(MaxConcurrentRequests::MAX + 1),
        Err(LimitError::ConcurrentRequestsOutOfRange)
    );
}

#[test]
fn idle_and_request_timeouts_accept_boundaries_and_reject_invalid_values() {
    assert!(IdleTimeout::new(IdleTimeout::MIN).is_ok());
    assert!(IdleTimeout::new(IdleTimeout::MAX).is_ok());
    assert_eq!(
        IdleTimeout::new(IdleTimeout::MIN - Duration::from_nanos(1)),
        Err(LimitError::IdleTimeoutOutOfRange)
    );
    assert_eq!(
        IdleTimeout::new(IdleTimeout::MAX + Duration::from_nanos(1)),
        Err(LimitError::IdleTimeoutOutOfRange)
    );

    assert!(RequestTimeout::new(RequestTimeout::MIN).is_ok());
    assert!(RequestTimeout::new(RequestTimeout::MAX).is_ok());
    assert_eq!(
        RequestTimeout::new(RequestTimeout::MIN - Duration::from_nanos(1)),
        Err(LimitError::RequestTimeoutOutOfRange)
    );
    assert_eq!(
        RequestTimeout::new(RequestTimeout::MAX + Duration::from_nanos(1)),
        Err(LimitError::RequestTimeoutOutOfRange)
    );
}

#[test]
fn defaults_form_a_valid_remote_limit_set() {
    let limits = RemoteLimits::default();

    assert_eq!(limits.max_frame_size().bytes(), MaxFrameSize::DEFAULT_BYTES);
    assert_eq!(
        limits.max_message_size().bytes(),
        MaxMessageSize::DEFAULT_BYTES
    );
    assert_eq!(
        limits.authentication_timeout().duration(),
        AuthenticationTimeout::DEFAULT
    );
    assert_eq!(
        limits.max_concurrent_requests().get(),
        MaxConcurrentRequests::DEFAULT
    );
    assert_eq!(limits.idle_timeout().duration(), IdleTimeout::DEFAULT);
    assert_eq!(limits.request_timeout().duration(), RequestTimeout::DEFAULT);
    assert_eq!(
        limits.authentication_rate_limit(),
        AuthenticationRateLimit::default()
    );
}

#[test]
fn frame_must_not_exceed_complete_message_size() {
    assert_eq!(
        RemoteLimits::new(
            MaxFrameSize::new(2048).unwrap(),
            MaxMessageSize::new(1024).unwrap(),
            AuthenticationTimeout::default(),
            MaxConcurrentRequests::default(),
            IdleTimeout::default(),
            RequestTimeout::default(),
            AuthenticationRateLimit::default(),
        ),
        Err(LimitError::FrameExceedsMessage)
    );
}
