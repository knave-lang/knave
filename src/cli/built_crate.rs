use crate::build::CargoTargetKind;

#[derive(Clone, Copy)]
pub enum BuiltCrate<'n> {
    Program(&'n str),
    Library,
}

impl<'n> BuiltCrate<'n> {
    pub fn kind(self) -> CargoTargetKind {
        match self {
            Self::Program(_) => CargoTargetKind::Bin,
            Self::Library => CargoTargetKind::Lib,
        }
    }

    pub fn name_stem<'s>(self, project_name: &'s str) -> &'s str
    where
        'n: 's,
    {
        match self {
            Self::Program(name_stem) => name_stem,
            Self::Library => project_name,
        }
    }
}
