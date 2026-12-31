#[cfg(unix)]
pub use unix::GroupSignalRelay;

#[cfg(not(unix))]
pub use other::GroupSignalRelay;

#[cfg(unix)]
mod unix {
    use std::cell::UnsafeCell;
    use std::mem::{self, MaybeUninit};
    use std::ptr;
    use std::sync::atomic::{AtomicI32, Ordering};
    use std::sync::{Mutex, MutexGuard, PoisonError};

    use super::super::process_group::ProcessGroup;

    const RELAYED: [libc::c_int; 4] = [libc::SIGINT, libc::SIGTERM, libc::SIGHUP, libc::SIGQUIT];
    const WAITING_FOR_GROUP: i32 = 0;
    const FINISHED: i32 = i32::MIN;

    static STATE: AtomicI32 = AtomicI32::new(FINISHED);
    static PREVIOUS_ACTIONS: PreviousActions = PreviousActions(UnsafeCell::new(
        [const { MaybeUninit::uninit() }; RELAYED.len()],
    ));
    static ONE_RELAY_AT_A_TIME: Mutex<()> = Mutex::new(());

    struct PreviousActions(UnsafeCell<[MaybeUninit<libc::sigaction>; RELAYED.len()]>);

    // `install_holding` writes these while it holds `ONE_RELAY_AT_A_TIME` and before it installs
    // any relay handler; handlers and `Drop` only read them.
    unsafe impl Sync for PreviousActions {}

    impl PreviousActions {
        fn of(&self, index: usize) -> *mut libc::sigaction {
            unsafe { self.0.get().cast::<libc::sigaction>().add(index) }
        }

        fn ignores(&self, index: usize) -> bool {
            unsafe { (*self.of(index)).sa_sigaction == libc::SIG_IGN }
        }
    }

    pub struct GroupSignalRelay {
        relayed: [bool; RELAYED.len()],
        _exclusive: MutexGuard<'static, ()>,
    }

    impl GroupSignalRelay {
        pub fn install() -> Self {
            Self::install_holding(
                ONE_RELAY_AT_A_TIME
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner),
            )
        }

        fn install_holding(exclusive: MutexGuard<'static, ()>) -> Self {
            for (index, signal) in RELAYED.into_iter().enumerate() {
                unsafe { libc::sigaction(signal, ptr::null(), PREVIOUS_ACTIONS.of(index)) };
            }
            STATE.store(WAITING_FOR_GROUP, Ordering::SeqCst);
            let relayed = std::array::from_fn(|index| !PREVIOUS_ACTIONS.ignores(index));
            let relay = Self::relaying_action();
            for (index, signal) in RELAYED.into_iter().enumerate() {
                if relayed[index] {
                    unsafe { libc::sigaction(signal, &relay, ptr::null_mut()) };
                }
            }
            Self {
                relayed,
                _exclusive: exclusive,
            }
        }

        pub fn follow(&self, group: ProcessGroup) {
            let followed = STATE.compare_exchange(
                WAITING_FOR_GROUP,
                group.leader(),
                Ordering::SeqCst,
                Ordering::SeqCst,
            );
            if let Err(pending) = followed {
                group.kill();
                Self::raise_with_previous_action(-pending);
                STATE.store(group.leader(), Ordering::SeqCst);
            }
        }

        fn relaying_action() -> libc::sigaction {
            unsafe {
                let mut action: libc::sigaction = mem::zeroed();
                action.sa_sigaction =
                    Self::relay as extern "C" fn(libc::c_int) as libc::sighandler_t;
                libc::sigemptyset(&mut action.sa_mask);
                action
            }
        }

        extern "C" fn relay(signal: libc::c_int) {
            let pending = -signal;
            match STATE.compare_exchange(
                WAITING_FOR_GROUP,
                pending,
                Ordering::SeqCst,
                Ordering::SeqCst,
            ) {
                Ok(_) => {}
                Err(FINISHED) => Self::raise_with_previous_action(signal),
                Err(leader) if leader > WAITING_FOR_GROUP => {
                    ProcessGroup::with_leader(leader).kill();
                    Self::raise_with_previous_action(signal);
                }
                Err(_) => {}
            }
        }

        fn raise_with_previous_action(signal: libc::c_int) {
            if let Some(index) = RELAYED.iter().position(|relayed| *relayed == signal) {
                unsafe {
                    libc::sigaction(signal, PREVIOUS_ACTIONS.of(index), ptr::null_mut());
                    libc::raise(signal);
                }
            }
        }

        fn pending_signal(state: i32) -> Option<libc::c_int> {
            (FINISHED < state && state < WAITING_FOR_GROUP).then(|| -state)
        }

        fn restore_previous_actions(&self) {
            for (index, signal) in RELAYED.into_iter().enumerate() {
                if self.relayed[index] {
                    unsafe { libc::sigaction(signal, PREVIOUS_ACTIONS.of(index), ptr::null_mut()) };
                }
            }
        }
    }

    impl Drop for GroupSignalRelay {
        fn drop(&mut self) {
            let last = STATE.swap(FINISHED, Ordering::SeqCst);
            self.restore_previous_actions();
            if let Some(pending) = Self::pending_signal(last) {
                unsafe { libc::raise(pending) };
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use std::mem;
        use std::process::{Command, Stdio};
        use std::ptr;
        use std::sync::atomic::{AtomicUsize, Ordering};
        use std::sync::{MutexGuard, PoisonError};

        use super::{FINISHED, GroupSignalRelay, ONE_RELAY_AT_A_TIME, ProcessGroup, STATE};
        use crate::build::ending_process::EndingProcess;

        static HANGUPS: AtomicUsize = AtomicUsize::new(0);

        struct RelayFixture {
            before: usize,
        }

        impl RelayFixture {
            fn exclusive() -> MutexGuard<'static, ()> {
                ONE_RELAY_AT_A_TIME
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
            }

            fn install(disposition: libc::sighandler_t) {
                unsafe {
                    let mut action: libc::sigaction = mem::zeroed();
                    action.sa_sigaction = disposition;
                    libc::sigemptyset(&mut action.sa_mask);
                    libc::sigaction(libc::SIGHUP, &action, ptr::null_mut());
                }
            }

            fn recording() -> Self {
                Self::install(Self::record as extern "C" fn(libc::c_int) as libc::sighandler_t);
                Self {
                    before: HANGUPS.load(Ordering::SeqCst),
                }
            }

            extern "C" fn record(_signal: libc::c_int) {
                HANGUPS.fetch_add(1, Ordering::SeqCst);
            }

            fn recorded_one(&self) -> bool {
                HANGUPS.load(Ordering::SeqCst) == self.before + 1
            }

            fn current_disposition() -> libc::sighandler_t {
                unsafe {
                    let mut current: libc::sigaction = mem::zeroed();
                    libc::sigaction(libc::SIGHUP, ptr::null(), &mut current);
                    current.sa_sigaction
                }
            }

            fn sleeper_in_own_group() -> EndingProcess {
                let mut sleeper = Command::new("sleep");
                ProcessGroup::lead_new(&mut sleeper)
                    .arg("30")
                    .stdin(Stdio::null());
                EndingProcess::spawned(sleeper.spawn().expect("sleep starts"))
            }

            fn group_of(process: &EndingProcess) -> ProcessGroup {
                ProcessGroup::with_leader(process.id())
            }

            fn hang_up() {
                unsafe { libc::raise(libc::SIGHUP) };
            }
        }

        #[test]
        fn a_relayed_signal_kills_the_followed_group_and_reaches_the_previous_handler() {
            let exclusive = RelayFixture::exclusive();
            let recorder = RelayFixture::recording();
            let relay = GroupSignalRelay::install_holding(exclusive);
            let sleeper = RelayFixture::sleeper_in_own_group();
            relay.follow(RelayFixture::group_of(&sleeper));
            RelayFixture::hang_up();
            assert!(sleeper.ends_soon());
            assert!(recorder.recorded_one());
        }

        #[test]
        fn a_signal_before_the_group_is_followed_kills_the_group_once_followed() {
            let exclusive = RelayFixture::exclusive();
            let recorder = RelayFixture::recording();
            let relay = GroupSignalRelay::install_holding(exclusive);
            let sleeper = RelayFixture::sleeper_in_own_group();
            RelayFixture::hang_up();
            assert!(!recorder.recorded_one());
            relay.follow(RelayFixture::group_of(&sleeper));
            assert!(sleeper.ends_soon());
            assert!(recorder.recorded_one());
            drop(relay);
            assert!(recorder.recorded_one());
        }

        #[test]
        fn a_signal_with_no_group_to_follow_reaches_the_previous_handler_when_the_relay_ends() {
            let exclusive = RelayFixture::exclusive();
            let recorder = RelayFixture::recording();
            let relay = GroupSignalRelay::install_holding(exclusive);
            RelayFixture::hang_up();
            drop(relay);
            assert!(recorder.recorded_one());
        }

        #[test]
        fn a_signal_while_the_relay_ends_reaches_the_previous_handler() {
            let exclusive = RelayFixture::exclusive();
            let recorder = RelayFixture::recording();
            let relay = GroupSignalRelay::install_holding(exclusive);
            STATE.store(FINISHED, Ordering::SeqCst);
            RelayFixture::hang_up();
            assert!(recorder.recorded_one());
            drop(relay);
            assert!(recorder.recorded_one());
        }

        #[test]
        fn the_previous_action_returns_when_the_relay_ends() {
            let exclusive = RelayFixture::exclusive();
            let _recorder = RelayFixture::recording();
            drop(GroupSignalRelay::install_holding(exclusive));
            assert_eq!(
                RelayFixture::current_disposition(),
                RelayFixture::record as extern "C" fn(libc::c_int) as libc::sighandler_t
            );
        }

        #[test]
        fn an_ignored_signal_stays_ignored() {
            let exclusive = RelayFixture::exclusive();
            RelayFixture::install(libc::SIG_IGN);
            let relay = GroupSignalRelay::install_holding(exclusive);
            assert_eq!(RelayFixture::current_disposition(), libc::SIG_IGN);
            drop(relay);
        }
    }
}

#[cfg(not(unix))]
mod other {
    use super::super::process_group::ProcessGroup;

    pub struct GroupSignalRelay;

    impl GroupSignalRelay {
        pub fn install() -> Self {
            Self
        }

        pub fn follow(&self, _group: ProcessGroup) {}
    }
}
