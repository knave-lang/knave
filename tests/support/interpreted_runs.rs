use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use knave_agree::{
    Backend, BackendVerdicts, CompiledDebug, FixtureList, Interpreted, InterpreterDisagrees,
    KnaveCompiler, Oracle, ProgramSource, SubjectProgram, Verdict,
};

pub struct InterpretedRuns {
    recorded: BTreeSet<String>,
    interpreted: Interpreted,
    compiled: CompiledDebug,
}

impl InterpretedRuns {
    pub const RECORD: &str = "tests/interpreted-run-fixtures.txt";
    pub const AGREES: &str = "agrees";
    pub const REFUSED: &str = "refused";
    const LIMIT: Duration = Duration::from_secs(120);

    pub fn recorded() -> Self {
        let record = Path::new(env!("CARGO_MANIFEST_DIR")).join(Self::RECORD);
        Self::of(&fs::read_to_string(record).expect("the record is readable"))
    }

    pub fn of(record: &str) -> Self {
        let compiler = KnaveCompiler::at(PathBuf::from(env!("CARGO_BIN_EXE_knave")));
        Self {
            recorded: record.lines().map(str::to_string).collect(),
            interpreted: Interpreted::new(compiler.clone()),
            compiled: CompiledDebug::new(compiler),
        }
    }

    pub fn report(&self, path: &Path) -> String {
        let program = FixtureList::new(vec![path.to_path_buf()])
            .programs()
            .next()
            .expect("the fixture list holds the fixture");
        let name = program.name.clone();
        let interpreted = self.interpreted.verdict(&program, Self::LIMIT);
        match (interpreted, self.recorded.contains(&name)) {
            (Verdict::Ran(_), _) => self.compared(program),
            (Verdict::Unsupported(_) | Verdict::Rejected(_), false) => Self::REFUSED.to_string(),
            (refusal, _) => format!(
                "{} names it, and the interpreter does not run it: {refusal}",
                Self::RECORD
            ),
        }
    }

    fn compared(&self, program: SubjectProgram) -> String {
        let backends: [&dyn Backend; 2] = [&self.interpreted, &self.compiled];
        let verdicts = BackendVerdicts::collect(program, &backends, Self::LIMIT);
        let compiled = verdicts.of(CompiledDebug::NAME);
        if !matches!(compiled, Some(Verdict::Ran(_))) {
            return format!("the compiled side gave {compiled:?}");
        }
        match InterpreterDisagrees.judge(&verdicts) {
            None => Self::AGREES.to_string(),
            Some(finding) => format!("{}: {:#?}", finding.summary(), verdicts.verdicts),
        }
    }
}
