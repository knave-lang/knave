use crate::cli::program_file::ProgramFile;

pub enum ProjectStart {
    Entry(Option<Box<ProgramFile>>),
    Library(Box<ProgramFile>),
    Tasks,
    Nothing,
}
