use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::Duration;

pub struct BuildGate {
    builds: Mutex<Builds>,
    build_ended: Condvar,
}

impl BuildGate {
    const POISONED: &str = "no thread panics while holding the gate";

    pub fn open() -> Self {
        Self {
            builds: Mutex::new(Builds {
                running: 0,
                blocked: false,
            }),
            build_ended: Condvar::new(),
        }
    }

    pub fn admit<T>(&self, build: impl FnOnce() -> T) -> T {
        let _running = self.start_unless_blocked();
        build()
    }

    pub fn block_later_builds_and_await_running_ones(&self, limit: Duration) {
        let mut builds = self.lock();
        builds.blocked = true;
        let _ = self
            .build_ended
            .wait_timeout_while(builds, limit, |builds| builds.running > 0)
            .expect(Self::POISONED);
    }

    fn start_unless_blocked(&self) -> RunningBuild<'_> {
        let mut builds = self
            .build_ended
            .wait_while(self.lock(), |builds| builds.blocked)
            .expect(Self::POISONED);
        builds.running += 1;
        RunningBuild { gate: self }
    }

    fn end_build(&self) {
        self.lock().running -= 1;
        self.build_ended.notify_all();
    }

    fn lock(&self) -> MutexGuard<'_, Builds> {
        self.builds.lock().expect(Self::POISONED)
    }
}

struct Builds {
    running: usize,
    blocked: bool,
}

struct RunningBuild<'g> {
    gate: &'g BuildGate,
}

impl Drop for RunningBuild<'_> {
    fn drop(&mut self) {
        self.gate.end_build();
    }
}
