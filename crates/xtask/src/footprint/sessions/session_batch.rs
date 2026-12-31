use std::path::PathBuf;
use std::thread::{self, ScopedJoinHandle};
use std::time::Duration;

use super::median::Median;
use super::memory_samples::MemorySamples;
use super::process_tree::ProcessTree;
use crate::failure::TaskFailure;
use crate::footprint::command_line::CommandLine;
use crate::footprint::front_end::FrontEnd;
use crate::footprint::process_usage::ProcessUsage;

type Session<'scope> = ScopedJoinHandle<'scope, Result<ProcessUsage, TaskFailure>>;

pub struct SessionBatch<'a> {
    front_end: &'a FrontEnd,
    processes: &'a ProcessTree,
}

pub struct BatchFootprint {
    usages: Vec<ProcessUsage>,
    memory: MemorySamples,
}

impl<'a> SessionBatch<'a> {
    const SAMPLING_INTERVAL: Duration = Duration::from_millis(20);

    pub fn new(front_end: &'a FrontEnd, processes: &'a ProcessTree) -> Self {
        Self {
            front_end,
            processes,
        }
    }

    pub fn run(
        &self,
        cycle: &[CommandLine],
        worktrees: &[PathBuf],
    ) -> Result<BatchFootprint, TaskFailure> {
        thread::scope(|scope| {
            let sessions: Vec<Session> = worktrees
                .iter()
                .map(|worktree| scope.spawn(move || self.front_end.run_all(cycle, worktree)))
                .collect();
            let memory = self.sample_until_finished(&sessions);
            let usages = sessions
                .into_iter()
                .map(Self::usage_of)
                .collect::<Result<_, _>>()?;
            Ok(BatchFootprint { usages, memory })
        })
    }

    fn sample_until_finished(&self, sessions: &[Session]) -> MemorySamples {
        let mut memory = MemorySamples::default();
        while !sessions.iter().all(ScopedJoinHandle::is_finished) {
            memory.record(self.processes.kilobytes_of_each_child());
            thread::sleep(Self::SAMPLING_INTERVAL);
        }
        memory
    }

    fn usage_of(session: Session) -> Result<ProcessUsage, TaskFailure> {
        session
            .join()
            .unwrap_or_else(|_| Err(TaskFailure::new("a measured session panicked".to_string())))
    }
}

impl BatchFootprint {
    pub fn cpu_milliseconds(&self) -> Result<f64, TaskFailure> {
        Self::measured(Median::of(
            self.usages.iter().map(|usage| usage.cpu_milliseconds()),
        ))
    }

    pub fn largest_process_kilobytes(&self) -> Result<f64, TaskFailure> {
        let largest = self
            .usages
            .iter()
            .map(|usage| usage.largest_process_kilobytes())
            .max();
        Self::measured(largest.map(|kilobytes| kilobytes as f64))
    }

    pub fn session_kilobytes(&self) -> Result<f64, TaskFailure> {
        Self::measured(self.memory.median_session())
    }

    pub fn kilobytes_together(&self) -> Result<f64, TaskFailure> {
        Self::measured(self.memory.peak_together())
    }

    fn measured(footprint: Option<f64>) -> Result<f64, TaskFailure> {
        footprint.ok_or_else(|| {
            TaskFailure::new("no sample caught a running session of the batch".to_string())
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::footprint::fake_front_end::FakeFrontEnd;
    use crate::footprint::sessions::ProcessFiles;

    struct BatchFixture {
        front_end: FakeFrontEnd,
        processes: ProcessFiles,
    }

    impl BatchFixture {
        fn new(name: &str) -> Self {
            Self {
                front_end: FakeFrontEnd::new(name),
                processes: ProcessFiles::new(&format!("{name}-processes")),
            }
        }

        fn run(&self, cycle: &[CommandLine]) -> Result<BatchFootprint, TaskFailure> {
            let front_end = self.front_end.front_end();
            let worktrees = vec![self.front_end.directory().to_path_buf(); 3];
            SessionBatch::new(&front_end, &self.processes.tree_of(1)).run(cycle, &worktrees)
        }
    }

    #[test]
    fn measures_every_session_and_samples_their_memory() {
        let fixture = BatchFixture::new("batch");
        fixture.processes.write(1, 1, &[&[2, 3]]);
        fixture.processes.write(2, 10_000, &[]);
        fixture.processes.write(3, 30_000, &[]);
        let batch = fixture.run(&[&["check"], &["test"]]).unwrap();
        assert_eq!(batch.usages.len(), 3);
        assert!(batch.cpu_milliseconds().unwrap() > 0.0);
        assert!(batch.largest_process_kilobytes().unwrap() > 0.0);
        assert_eq!(batch.session_kilobytes().unwrap(), 20_000.0);
        assert_eq!(batch.kilobytes_together().unwrap(), 40_000.0);
    }

    #[test]
    fn a_failed_session_fails_the_batch() {
        let failure = BatchFixture::new("failed-batch")
            .run(&[&["check"], &["unknown"]])
            .err()
            .unwrap();
        assert!(failure.to_string().contains("exit status: 2"), "{failure}");
    }

    #[test]
    fn a_batch_without_a_memory_sample_has_no_memory_footprint() {
        let batch = BatchFixture::new("unsampled-batch")
            .run(&[&["check"]])
            .unwrap();
        for memory in [batch.session_kilobytes(), batch.kilobytes_together()] {
            assert!(memory.unwrap_err().to_string().contains("no sample"));
        }
    }
}
