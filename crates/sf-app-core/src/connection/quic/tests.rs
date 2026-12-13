use super::*;

/// Host が送れるのは `max_message_size` までなので、Client の受信上限もそれに合わせる。
/// `max_frame_size`（1 MiB）へ戻すと、大きい snapshot の応答が受信時に落ちる。
#[test]
fn codec_accepts_the_host_message_upper_bound() {
    let codec = codec(ClientLimits::default()).new_codec();
    assert_eq!(codec.max_frame_length(), 16 * 1024 * 1024);
}

#[test]
fn client_transport_uses_limits_idle_timeout_and_keepalive() {
    let cases = [
        ClientLimits::default(),
        ClientLimits {
            idle_timeout: Duration::from_secs(5),
            ..ClientLimits::default()
        },
        ClientLimits {
            idle_timeout: Duration::from_millis(500),
            ..ClientLimits::default()
        },
    ];
    for limits in cases {
        let config = client_idle_config(limits).unwrap();
        assert_eq!(config.idle, limits.idle_timeout.try_into().unwrap());
        assert!(!config.keepalive.is_zero(), "keep-alive must be non-zero");
        assert!(
            config.keepalive < limits.idle_timeout,
            "keep-alive ({:?}) must stay below the idle timeout ({:?})",
            config.keepalive,
            limits.idle_timeout
        );
        assert!(client_transport_config(limits).is_ok());
    }
    assert!(
        client_idle_config(ClientLimits {
            idle_timeout: Duration::ZERO,
            ..ClientLimits::default()
        })
        .is_err()
    );
    assert!(
        client_idle_config(ClientLimits {
            idle_timeout: Duration::from_micros(999),
            ..ClientLimits::default()
        })
        .is_err()
    );
    let one_ms = client_idle_config(ClientLimits {
        idle_timeout: Duration::from_millis(1),
        ..ClientLimits::default()
    })
    .expect("1ms is the minimum accepted idle timeout");
    assert!(!one_ms.keepalive.is_zero());
    assert!(one_ms.keepalive < Duration::from_millis(1));
}

#[test]
fn reconnect_delay_is_capped_and_grows() {
    let delays: Vec<_> = (0..8).map(reconnect_delay).collect();
    assert_eq!(delays[0], Duration::from_secs(1));
    assert_eq!(delays[1], Duration::from_secs(2));
    assert_eq!(delays[5], Duration::from_secs(30));
    assert_eq!(delays[7], Duration::from_secs(30));
}
