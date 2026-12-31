pub use program_refusal::ProgramRefusal;

use super::program_file::ProgramFile;
use crate::expand::Program;

mod program_refusal;

pub struct ProjectProgram {
    pub file: ProgramFile,
    pub program: Program,
}
