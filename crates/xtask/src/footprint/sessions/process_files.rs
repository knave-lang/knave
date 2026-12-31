use super::process_tree::ProcessTree;
use crate::temporary_repository::TemporaryRepository;

pub struct ProcessFiles {
    directory: TemporaryRepository,
}

impl ProcessFiles {
    const MEMORY: &str = include_str!("../../../fixtures/footprint/smaps_rollup.txt");
    const RECORDED_SIZE: &str = "Pss:                 873 kB";

    pub fn new(name: &str) -> Self {
        Self {
            directory: TemporaryRepository::outside_git(name),
        }
    }

    pub fn write(&self, process: u32, kilobytes: u64, children_by_thread: &[&[u32]]) {
        let memory = Self::MEMORY.replace(Self::RECORDED_SIZE, &format!("Pss: {kilobytes} kB"));
        self.directory
            .write(&format!("{process}/smaps_rollup"), &memory);
        for (thread, children) in children_by_thread.iter().enumerate() {
            let listed: String = children.iter().map(|child| format!("{child} ")).collect();
            self.directory
                .write(&format!("{process}/task/{thread}/children"), &listed);
        }
    }

    pub fn tree_of(&self, process: u32) -> ProcessTree {
        ProcessTree::new(self.directory.root().to_path_buf(), process)
    }
}
