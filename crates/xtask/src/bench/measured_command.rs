use std::path::{Path, PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MeasuredCommand {
    Emit,
    Lint,
}

impl MeasuredCommand {
    pub const ALL: [Self; 2] = [Self::Emit, Self::Lint];
    const EMIT_ENTRY_POINTS: [&'static str; 4] = [
        "expand::Expander::expand",
        "check::ProgramChecker::check",
        "emit::rust_emitter::RustEmitter::emit",
        "build::formatting::EmittedFormatting::apply",
    ];
    const LINT_ENTRY_POINTS: [&'static str; 3] = [
        "expand::Expander::expand",
        "check::ProgramChecker::check",
        "lint::linter::Linter::lint",
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Emit => "emit",
            Self::Lint => "lint",
        }
    }

    pub fn stage_entry_points(self) -> &'static [&'static str] {
        match self {
            Self::Emit => &Self::EMIT_ENTRY_POINTS,
            Self::Lint => &Self::LINT_ENTRY_POINTS,
        }
    }

    pub fn result_name(self, program: &str) -> String {
        match self {
            Self::Emit => program.to_string(),
            Self::Lint => format!("{program}:{}", self.name()),
        }
    }

    pub fn profiles_within(self, profiles: &Path) -> PathBuf {
        match self {
            Self::Emit => profiles.to_path_buf(),
            Self::Lint => profiles.join(self.name()),
        }
    }
}
