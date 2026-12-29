use std::fs;
use std::path::PathBuf;

pub struct ProcessTree {
    processes: PathBuf,
    root: u32,
}

impl ProcessTree {
    const PROCESSES: &'static str = "/proc";
    const THREADS: &'static str = "task";
    const CHILDREN: &'static str = "children";
    const MEMORY: &'static str = "smaps_rollup";
    const PROPORTIONAL_SIZE: &'static str = "Pss:";

    pub fn of_this_process() -> Self {
        Self::new(PathBuf::from(Self::PROCESSES), std::process::id())
    }

    pub fn new(processes: PathBuf, root: u32) -> Self {
        Self { processes, root }
    }

    pub fn kilobytes_of_each_child(&self) -> Vec<u64> {
        self.children_of(self.root)
            .into_iter()
            .map(|child| self.kilobytes_below(child))
            .filter(|kilobytes| *kilobytes > 0)
            .collect()
    }

    fn kilobytes_below(&self, process: u32) -> u64 {
        let descendants: u64 = self
            .children_of(process)
            .into_iter()
            .map(|child| self.kilobytes_below(child))
            .sum();
        self.kilobytes_of(process).unwrap_or_default() + descendants
    }

    fn children_of(&self, process: u32) -> Vec<u32> {
        let threads = self.directory_of(process).join(Self::THREADS);
        fs::read_dir(threads)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|thread| fs::read_to_string(thread.path().join(Self::CHILDREN)).ok())
            .flat_map(|children| Self::listed_processes(&children))
            .collect()
    }

    fn listed_processes(children: &str) -> Vec<u32> {
        children
            .split_whitespace()
            .filter_map(|child| child.parse().ok())
            .collect()
    }

    fn kilobytes_of(&self, process: u32) -> Option<u64> {
        let memory = fs::read_to_string(self.directory_of(process).join(Self::MEMORY)).ok()?;
        memory
            .lines()
            .find_map(|line| line.strip_prefix(Self::PROPORTIONAL_SIZE))?
            .split_whitespace()
            .next()?
            .parse()
            .ok()
    }

    fn directory_of(&self, process: u32) -> PathBuf {
        self.processes.join(process.to_string())
    }
}

#[cfg(test)]
mod tests {
    use crate::footprint::process_files::ProcessFiles;

    #[test]
    fn adds_the_memory_of_each_descendant_to_the_child_it_runs_below() {
        let files = ProcessFiles::new("process-tree");
        files.write(1, 1_000, &[&[2], &[3]]);
        files.write(2, 16_000, &[&[], &[4]]);
        files.write(3, 9_000, &[&[]]);
        files.write(4, 200_000, &[&[]]);
        assert_eq!(files.tree_of(1).kilobytes_of_each_child(), [216_000, 9_000]);
    }

    #[test]
    fn leaves_out_a_child_that_ended() {
        let files = ProcessFiles::new("ended-process");
        files.write(1, 1_000, &[&[2, 3]]);
        files.write(3, 9_000, &[&[]]);
        assert_eq!(files.tree_of(1).kilobytes_of_each_child(), [9_000]);
    }
}
