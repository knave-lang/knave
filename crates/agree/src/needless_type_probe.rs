use std::time::Duration;

use crate::backend::Backend;
use crate::declared_program::DeclaredProgram;
use crate::knave_compiler::KnaveCompiler;
use crate::linted_project::LintedProject;
use crate::scratch_directory::ScratchDirectory;
use crate::subject_program::SubjectProgram;
use crate::verdict::Verdict;

pub struct NeedlessTypeProbe {
    compiler: KnaveCompiler,
}

impl NeedlessTypeProbe {
    pub const NAME: &str = "NeedlessTypeProbe";
    const UNCHECKED: &str = "check refuses the program with every signature declared";

    pub fn new(compiler: KnaveCompiler) -> Self {
        Self { compiler }
    }

    fn withheld_once_declared(
        &self,
        program: &SubjectProgram,
        directory: &ScratchDirectory,
        limit: Duration,
    ) -> Result<Verdict, Verdict> {
        let signatures = self.compiler.invocation(program, directory).types(limit)?;
        let declared = DeclaredProgram::new(program, &signatures).into_subject();
        let project = LintedProject::new(declared).into_subject();
        Ok(project.judged_in_scratch(|directory| {
            self.withheld(&project, directory, limit)
                .unwrap_or_else(Self::unlintable)
        }))
    }

    fn withheld(
        &self,
        project: &SubjectProgram,
        directory: &ScratchDirectory,
        limit: Duration,
    ) -> Result<Verdict, Verdict> {
        let invocation = self.compiler.invocation(project, directory);
        let probed = invocation.needless_types(limit)?;
        let given = invocation.needless_types_skipping_the_probe(limit)?;
        Ok(probed.verdict_on_withheld(&given, &project.entry))
    }

    fn unlintable(refused: Verdict) -> Verdict {
        match refused {
            Verdict::Rejected(_) => Verdict::Unsupported(Self::UNCHECKED.to_string()),
            other => other,
        }
    }
}

impl Backend for NeedlessTypeProbe {
    fn name(&self) -> &'static str {
        Self::NAME
    }

    fn verdict(&self, program: &SubjectProgram, limit: Duration) -> Verdict {
        program.judged_in_scratch(|directory| {
            self.withheld_once_declared(program, directory, limit)
                .unwrap_or_else(Self::unlintable)
        })
    }
}
