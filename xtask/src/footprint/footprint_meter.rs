use super::command_line::CommandLine;
use super::directory::Directory;
use super::footprint_files::FootprintFiles;
use super::footprint_measure::FootprintMeasure;
use super::footprint_row::FootprintRow;
use super::footprint_table::FootprintTable;
use super::front_ends::FrontEnds;
use super::lone_programs::LonePrograms;
use super::process_tree::ProcessTree;
use super::session_batch::SessionBatch;
use crate::bench::{CounterReport, GatedCounters};
use crate::failure::TaskFailure;

pub struct FootprintMeter<'a> {
    files: FootprintFiles<'a>,
    front_ends: FrontEnds,
    processes: ProcessTree,
}

impl<'a> FootprintMeter<'a> {
    const BATCH: usize = 10;
    const SESSIONS_TOGETHER: usize = 30;
    const BYTES_PER_KILOBYTE: f64 = 1_024.0;
    const BYTES_PER_MEGABYTE: f64 = 1_000_000.0;
    const CYCLE: [CommandLine<'static>; 2] = [&["check"], &["test"]];
    const EVERY_RUNNING_COMMAND: [CommandLine<'static>; 5] = [
        &["check"],
        &["test"],
        &["run"],
        &["eval", "src/main.knv", "(+ 1 2)"],
        &["task", "restock"],
    ];

    pub fn new(files: FootprintFiles<'a>, front_ends: FrontEnds, processes: ProcessTree) -> Self {
        Self {
            files,
            front_ends,
            processes,
        }
    }

    pub fn measure(&self) -> Result<FootprintTable, TaskFailure> {
        let programs = self.copy_programs()?;
        let compute = programs.compute()?;
        let rows = [
            self.batch_rows()?,
            vec![
                self.memory_together()?,
                self.disk()?,
                Self::start_up(&programs)?,
                FootprintRow::new(FootprintMeasure::WORK_RATIO, compute.work_ratio),
                self.private_heap()?,
            ],
        ];
        Ok(FootprintTable::new(
            rows.into_iter().flatten().collect(),
            compute.refused_programs,
        ))
    }

    fn batch_rows(&self) -> Result<Vec<FootprintRow>, TaskFailure> {
        let worktrees = self.files.worktrees("batch").create(Self::BATCH)?;
        let batch = self.batch().run(&Self::CYCLE, &worktrees)?;
        Ok(vec![
            FootprintRow::new(FootprintMeasure::CYCLE_CPU, batch.cpu_milliseconds()?),
            FootprintRow::new(
                FootprintMeasure::LARGEST_PROCESS,
                Self::megabytes(batch.largest_process_kilobytes()?),
            ),
            FootprintRow::new(
                FootprintMeasure::SESSION_MEMORY,
                Self::megabytes(batch.session_kilobytes()?),
            ),
        ])
    }

    fn memory_together(&self) -> Result<FootprintRow, TaskFailure> {
        let worktrees = self
            .files
            .worktrees("together")
            .create(Self::SESSIONS_TOGETHER)?;
        let batch = self.batch().run(&Self::CYCLE, &worktrees)?;
        Ok(FootprintRow::new(
            FootprintMeasure::MEMORY_TOGETHER,
            Self::megabytes(batch.kilobytes_together()?),
        ))
    }

    fn disk(&self) -> Result<FootprintRow, TaskFailure> {
        let worktree = self.files.worktrees("disk").create_named("worktree")?;
        let sources = Directory::new(&worktree).bytes()?;
        self.front_ends
            .plain
            .run_all(&Self::EVERY_RUNNING_COMMAND, &worktree)?;
        let written = Directory::new(&worktree).bytes()?.saturating_sub(sources);
        Ok(FootprintRow::new(FootprintMeasure::DISK, written as f64))
    }

    fn start_up(programs: &LonePrograms) -> Result<FootprintRow, TaskFailure> {
        let milliseconds = programs.start_up_milliseconds()?;
        Ok(FootprintRow::new(FootprintMeasure::START_UP, milliseconds))
    }

    fn private_heap(&self) -> Result<FootprintRow, TaskFailure> {
        let worktree = self.files.worktrees("heap").create_named("worktree")?;
        let stderr = self
            .front_ends
            .counting
            .finish(&[CounterReport::FLAG, "check"], &worktree)?
            .into_stderr()?;
        Ok(FootprintRow::new(
            FootprintMeasure::PRIVATE_HEAP,
            Self::peak_heap_bytes(&stderr)? as f64 / Self::BYTES_PER_MEGABYTE,
        ))
    }

    fn peak_heap_bytes(stderr: &str) -> Result<u64, TaskFailure> {
        CounterReport::read(stderr)
            .and_then(|counters| counters.get(GatedCounters::PEAK_LIVE_BYTES).copied())
            .ok_or_else(|| {
                TaskFailure::new(format!(
                    "the counters build of the compiler reported no `{}`\n{stderr}",
                    GatedCounters::PEAK_LIVE_BYTES
                ))
            })
    }

    fn batch(&self) -> SessionBatch<'_> {
        SessionBatch::new(&self.front_ends.plain, &self.processes)
    }

    fn copy_programs(&self) -> Result<LonePrograms<'_>, TaskFailure> {
        let programs = self.files.copy_programs()?;
        Ok(LonePrograms::new(&self.front_ends.plain, programs))
    }

    fn megabytes(kilobytes: f64) -> f64 {
        kilobytes * Self::BYTES_PER_KILOBYTE / Self::BYTES_PER_MEGABYTE
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::footprint::fake_front_end::FakeFrontEnd;
    use crate::footprint::process_files::ProcessFiles;
    use crate::workspace::WorkspaceFixture;

    #[test]
    fn measures_each_row_of_the_table_in_its_order() {
        let fake = FakeFrontEnd::new("footprint-meter");
        let processes = ProcessFiles::new("footprint-meter-processes");
        processes.write(1, 1, &[&[2, 3]]);
        processes.write(2, 10_000, &[]);
        processes.write(3, 10_000, &[]);
        let scratch = fake.directory().join("scratch");
        let front_ends = FrontEnds {
            plain: fake.front_end(),
            counting: fake.front_end(),
        };
        let meter = FootprintMeter::new(
            FootprintFiles::new(WorkspaceFixture::repository_root(), scratch),
            front_ends,
            processes.tree_of(1),
        );
        let table = meter.measure().unwrap().written();
        let mut measures = table.lines().skip(2);
        for expected in [
            "| CPU of `check` and `test` on `warehouse` | at a batch of 10 |",
            "| largest process of the same cycle | at a batch of 10 |",
            "| PSS per session | at a batch of 10 | 10.2 MB | 12.0 MB | met |",
            "| PSS of 30 sessions together | 30 at once | 20.5 MB | 400.0 MB | met |",
            "| disk per worktree beyond the sources | after `check`, `test`, `run`, `eval` and `task` | 5 bytes | 0 bytes | missed |",
            "| CPU of `interpret` on `hello` | alone |",
            "| work ratio of the compute-bound programs | alone |",
            "| private heap of `check` on `warehouse` | alone | 2.4 MB | 4.0 MB | met |",
        ] {
            let row = measures.next().unwrap();
            assert!(row.starts_with(expected), "{row}");
        }
    }

    #[test]
    fn names_the_counter_that_the_report_lacks() {
        let failure = FootprintMeter::peak_heap_bytes("{\"expand.lowered_forms\":3}").unwrap_err();
        let message = failure.to_string();
        assert!(
            message.contains("no `allocator.peak_live_bytes`"),
            "{message}"
        );
    }
}
