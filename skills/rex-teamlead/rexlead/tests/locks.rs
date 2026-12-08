//! The task lock in one process. This binary starts no child process: a
//! child forked by another test would hold an inherited lock descriptor until
//! its `exec`, and delay a release this suite observes.

mod support;

use rexlead::store::Store;
use support::Scratch;

/// A lock is reentrant within a thread and excludes another holder until the last guard drops.
#[test]
fn a_lock_is_reentrant_in_its_thread_and_exclusive_across_holders() {
    let scratch = Scratch::new("reentrant");
    let store = Store::new(scratch.home());
    let other = Store::new(scratch.home());
    let outer = store.lock("t1", true).expect("lock");
    let inner = store
        .lock("t1", false)
        .expect("the same thread takes it again");
    assert!(matches!(
        other.lock("t1", false),
        Err(rexlead::store::LockError::Busy(_))
    ));
    drop(inner);
    assert!(matches!(
        other.lock("t1", false),
        Err(rexlead::store::LockError::Busy(_))
    ));
    drop(outer);
    assert!(other.lock("t1", false).is_ok());
}
