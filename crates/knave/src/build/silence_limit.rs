use std::io::{self, Read};
use std::process::{Child, ChildStderr, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::Duration;

use super::group_signal_relay::GroupSignalRelay;
use super::process_group::ProcessGroup;

pub struct SilenceLimit {
    patience: Duration,
}

pub enum WatchedRun {
    Finished { status: ExitStatus, stderr: String },
    Silent,
}

impl SilenceLimit {
    const CHUNK: usize = 4096;

    pub fn new(patience: Duration) -> Self {
        Self { patience }
    }

    pub fn run(&self, command: &mut Command) -> io::Result<WatchedRun> {
        let relay = GroupSignalRelay::install();
        let mut child = ProcessGroup::lead_new(command)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()?;
        let group = ProcessGroup::led_by(&child);
        relay.follow(group);
        let stderr = child.stderr.take().expect("the command's stderr is piped");
        let (sender, chunks) = mpsc::channel();
        thread::spawn(move || Self::forward(stderr, &sender));
        let Some(stderr) = self.collect(&chunks) else {
            Self::stop(group, &mut child);
            child.wait().ok();
            return Ok(WatchedRun::Silent);
        };
        let status = child.wait()?;
        Ok(WatchedRun::Finished { status, stderr })
    }

    #[cfg(unix)]
    fn stop(group: ProcessGroup, _child: &mut Child) {
        group.kill();
    }

    #[cfg(not(unix))]
    fn stop(_group: ProcessGroup, child: &mut Child) {
        child.kill().ok();
    }

    fn collect(&self, chunks: &Receiver<Vec<u8>>) -> Option<String> {
        let mut text = Vec::new();
        loop {
            match chunks.recv_timeout(self.patience) {
                Ok(chunk) => text.extend(chunk),
                Err(RecvTimeoutError::Disconnected) => {
                    return Some(String::from_utf8_lossy(&text).into_owned());
                }
                Err(RecvTimeoutError::Timeout) => return None,
            }
        }
    }

    fn forward(mut stderr: ChildStderr, sender: &Sender<Vec<u8>>) {
        let mut buffer = [0; Self::CHUNK];
        while let Ok(read @ 1..) = stderr.read(&mut buffer) {
            if sender.send(buffer[..read].to_vec()).is_err() {
                return;
            }
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use std::process::Command;
    use std::time::{Duration, Instant};

    use super::{SilenceLimit, WatchedRun};
    use crate::build::ending_process::EndingProcess;

    struct Shell;

    impl Shell {
        const PATIENCE: Duration = Duration::from_millis(500);

        fn run(script: &str) -> WatchedRun {
            SilenceLimit::new(Self::PATIENCE)
                .run(Command::new("sh").args(["-c", script]))
                .expect("sh starts")
        }
    }

    #[test]
    fn a_command_that_stays_silent_past_the_patience_stops() {
        let started = Instant::now();
        let run = Shell::run("sleep 30");
        assert!(matches!(run, WatchedRun::Silent));
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn a_silent_stop_ends_the_children_that_outlive_the_command() {
        let pid_file = std::env::temp_dir().join(format!("silence-limit-{}", std::process::id()));
        let script = format!("sleep 30 & echo $! > {}; wait", pid_file.display());
        assert!(matches!(Shell::run(&script), WatchedRun::Silent));
        let child: libc::pid_t = std::fs::read_to_string(&pid_file)
            .expect("the shell writes its child's id")
            .trim()
            .parse()
            .expect("the id is a number");
        std::fs::remove_file(&pid_file).ok();
        assert!(
            EndingProcess::with_id(child).ends_soon(),
            "the child {child} still runs"
        );
    }

    #[test]
    fn a_command_that_keeps_writing_runs_past_the_patience() {
        let run = Shell::run("for step in 1 2 3 4; do echo $step >&2; sleep 0.2; done; exit 3");
        let WatchedRun::Finished { status, stderr } = run else {
            panic!("the command finishes");
        };
        assert_eq!(status.code(), Some(3));
        assert_eq!(stderr, "1\n2\n3\n4\n");
    }
}
