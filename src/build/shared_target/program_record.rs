use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use super::reported_units::ReportedUnits;
use crate::build::crate_lock::CrateLock;

pub struct ProgramRecord {
    program: String,
    directory: PathBuf,
    units: BTreeSet<String>,
}

impl ProgramRecord {
    pub fn new(program: String, directory: PathBuf, units: BTreeSet<String>) -> Self {
        Self {
            program,
            directory,
            units,
        }
    }

    pub fn program(&self) -> &str {
        &self.program
    }

    pub fn units(&self) -> &BTreeSet<String> {
        &self.units
    }

    pub fn note(&mut self, reported: ReportedUnits) {
        match reported {
            ReportedUnits::All(units) => self.units = units,
            ReportedUnits::Some(units) => self.units.extend(units),
        }
    }

    pub fn directory(&self) -> &Path {
        &self.directory
    }

    pub fn is_abandoned(&self) -> bool {
        !self.directory.is_dir()
    }

    pub fn is_building(&self) -> bool {
        CrateLock::is_held(&self.directory)
    }
}
