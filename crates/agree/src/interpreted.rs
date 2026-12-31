use std::time::Duration;

use crate::backend::Backend;
use crate::knave_compiler::KnaveCompiler;
use crate::subject_program::SubjectProgram;
use crate::verdict::Verdict;

pub struct Interpreted {
    compiler: KnaveCompiler,
}

impl Interpreted {
    pub const NAME: &str = "Interpreted";

    pub fn new(compiler: KnaveCompiler) -> Self {
        Self { compiler }
    }
}

impl Backend for Interpreted {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn verdict(&self, program: &SubjectProgram, limit: Duration) -> Verdict {
        program.judged_in_scratch(|directory| {
            self.compiler
                .interpret_run(program, directory)
                .verdict(limit)
        })
    }
}
