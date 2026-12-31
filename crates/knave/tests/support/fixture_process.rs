use std::io::Read;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::child_input::ChildInput;

pub struct FixtureProcess {
    child: Child,
}

impl FixtureProcess {
    const RUN_DEADLINE: Duration = Duration::from_secs(10);
    const EXIT_POLL_INTERVAL: Duration = Duration::from_millis(10);

    pub fn started(command: &mut Command) -> Self {
        let child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the compiled fixture runs");
        Self { child }
    }

    pub fn output_given(mut self, input: Vec<u8>) -> Output {
        let offer = Self::offer(ChildInput::taken_from(&mut self.child), input);
        let stdout = self
            .child
            .stdout
            .take()
            .expect("the fixture's stdout is piped");
        let stdout = Self::collect(stdout);
        let stderr = self
            .child
            .stderr
            .take()
            .expect("the fixture's stderr is piped");
        let stderr = Self::collect(stderr);
        let status = self.await_exit();
        offer.join().expect("the standard input offer ends");
        Output {
            status,
            stdout: stdout.join().expect("the fixture's stdout is collected"),
            stderr: stderr.join().expect("the fixture's stderr is collected"),
        }
    }

    fn offer(input: ChildInput, bytes: Vec<u8>) -> JoinHandle<()> {
        thread::spawn(move || input.offer(&bytes))
    }

    fn collect(mut stream: impl Read + Send + 'static) -> JoinHandle<Vec<u8>> {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            stream
                .read_to_end(&mut bytes)
                .expect("the fixture's output is readable");
            bytes
        })
    }

    fn await_exit(&mut self) -> ExitStatus {
        let deadline = Instant::now() + Self::RUN_DEADLINE;
        loop {
            if let Some(status) = self
                .child
                .try_wait()
                .expect("the compiled fixture's status is readable")
            {
                return status;
            }
            if Instant::now() >= deadline {
                self.stop_past_deadline();
            }
            thread::sleep(Self::EXIT_POLL_INTERVAL);
        }
    }

    fn stop_past_deadline(&mut self) -> ! {
        self.child.kill().expect("the compiled fixture stops");
        panic!("the compiled fixture ran past its deadline");
    }
}
