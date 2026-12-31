use std::fs;
use std::path::PathBuf;

use super::{Fixture, ScratchFolder};

pub struct NotingProgram {
    notes: ScratchFolder,
}

impl NotingProgram {
    const NOTE: &str = "folder";
    const NOTE_ITS_FOLDER: &str = "std::fs::write({0}, std::env::current_exe().unwrap().parent().unwrap().to_str().unwrap()).unwrap()";
    const FIND_ITS_FOLDER_LATER: &str = "(std::thread::sleep(std::time::Duration::from_millis(200)), std::env::current_exe().unwrap().is_file()).1";
    const PRINT_NO_TEXT: &str =
        "std::io::Write::write_all(&mut std::io::stdout(), &[0xff]).unwrap()";

    pub fn new() -> Self {
        Self {
            notes: ScratchFolder::named("notes"),
        }
    }

    pub fn report_of_finding_its_folder(&self) -> String {
        self.report(&format!(
            "(def finds-folder (rust {:?} (fn () bool)))\n(defn main () (note-folder {:?}) (println (finds-folder)))\n",
            Self::FIND_ITS_FOLDER_LATER,
            self.note(),
        ))
    }

    pub fn report_of_printing_no_text(&self) -> String {
        self.report(&format!(
            "(def print-no-text (rust {:?} (fn () unit)))\n(defn main () (note-folder {:?}) (print-no-text))\n",
            Self::PRINT_NO_TEXT,
            self.note(),
        ))
    }

    fn report(&self, main: &str) -> String {
        let text = format!(
            "(def note-folder (rust {:?} (fn ((ref str)) unit)))\n{main}",
            Self::NOTE_ITS_FOLDER
        );
        let fixture = || Fixture::of_text(&Fixture::path_of("run/noting.knv"), text.clone());
        fixture().run_report_of(&fixture().stage_outcome())
    }

    pub fn noted_folder(&self) -> PathBuf {
        PathBuf::from(fs::read_to_string(self.note()).expect("the program notes its folder"))
    }

    fn note(&self) -> PathBuf {
        self.notes.path().join(Self::NOTE)
    }
}
