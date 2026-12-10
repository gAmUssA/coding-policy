//! [`rexlead::interrupt::Interrupts`] against the dispositions it found: one
//! test, as dispositions and the install count are process-wide state.

use rexlead::interrupt::Interrupts;

const SIGNALS: [libc::c_int; 3] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP];

/// The handler address `signal` has now.
fn disposition(signal: libc::c_int) -> libc::sighandler_t {
    // SAFETY: a null new action only reads the current one into a zeroed structure.
    unsafe {
        let mut old: libc::sigaction = std::mem::zeroed();
        assert_eq!(
            libc::sigaction(signal, std::ptr::null(), &raw mut old),
            0,
            "{signal}"
        );
        old.sa_sigaction
    }
}

fn set(signal: libc::c_int, handler: libc::sighandler_t) {
    // SAFETY: signal installs one of the two standard dispositions.
    assert_ne!(unsafe { libc::signal(signal, handler) }, libc::SIG_ERR);
}

/// raise delivers to the calling thread before it returns: a caught signal has set the flag by then.
fn raise(signal: libc::c_int) {
    // SAFETY: raise has no memory preconditions; every signal raised here is ignored or caught.
    assert_eq!(unsafe { libc::raise(signal) }, 0, "{signal}");
}

#[test]
fn an_ignored_signal_stays_ignored_and_a_default_one_is_caught_then_restored() {
    for ignored in SIGNALS {
        for signal in SIGNALS {
            set(
                signal,
                if signal == ignored {
                    libc::SIG_IGN
                } else {
                    libc::SIG_DFL
                },
            );
        }
        let outer = Interrupts::install();
        let inner = Interrupts::install();
        for signal in SIGNALS {
            let now = disposition(signal);
            if signal == ignored {
                assert_eq!(now, libc::SIG_IGN, "{ignored}: {signal} lost its SIG_IGN");
            } else {
                assert!(
                    now != libc::SIG_IGN && now != libc::SIG_DFL,
                    "{ignored}: {signal} is not caught"
                );
            }
        }
        raise(ignored);
        assert!(!Interrupts::fired(), "{ignored}: an ignored signal fired");
        drop(inner);
        assert_eq!(
            disposition(ignored),
            libc::SIG_IGN,
            "{ignored}: nested drop"
        );
        raise(ignored);
        assert!(!Interrupts::fired(), "{ignored}: an ignored signal fired");
        let caught = SIGNALS
            .into_iter()
            .find(|&s| s != ignored)
            .expect("another");
        raise(caught);
        assert!(Interrupts::fired(), "{ignored}: {caught} was not caught");
        assert_eq!(Interrupts::signal(), Some(caught), "{ignored}");
        drop(outer);
        for signal in SIGNALS {
            let want = if signal == ignored {
                libc::SIG_IGN
            } else {
                libc::SIG_DFL
            };
            assert_eq!(
                disposition(signal),
                want,
                "{ignored}: {signal} not restored"
            );
        }
    }
    for signal in SIGNALS {
        set(signal, libc::SIG_DFL);
    }
}
