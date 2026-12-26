use std::path::{Path, PathBuf};

use super::module_file::ModuleFile;
use super::program_files::ProgramFiles;
use super::values_by_size::ValuesBySize;
use crate::bench::RunOutcome;

pub struct ScaledProgram {
    name: &'static str,
    outcome: RunOutcome,
    smallest_size: usize,
    files_of_size: fn(usize) -> ProgramFiles,
}

impl ScaledProgram {
    pub const CALL_CHAIN: Self = Self {
        name: "call_chain",
        outcome: RunOutcome::Accepted,
        smallest_size: 250,
        files_of_size: Self::call_chain,
    };
    pub const VEC_ARGUMENTS: Self = Self {
        name: "vec_arguments",
        outcome: RunOutcome::Accepted,
        smallest_size: 500,
        files_of_size: Self::vec_arguments,
    };
    pub const ALL: [Self; 6] = [
        Self {
            name: "nested_do",
            outcome: RunOutcome::Accepted,
            smallest_size: 250,
            files_of_size: Self::nested_do,
        },
        Self {
            name: "sequential_locals",
            outcome: RunOutcome::Accepted,
            smallest_size: 1000,
            files_of_size: Self::sequential_locals,
        },
        Self::CALL_CHAIN,
        Self {
            name: "unbound_names",
            outcome: RunOutcome::Rejected,
            smallest_size: 250,
            files_of_size: Self::unbound_names,
        },
        Self {
            name: "module_chain",
            outcome: RunOutcome::Accepted,
            smallest_size: 250,
            files_of_size: Self::module_chain,
        },
        Self::VEC_ARGUMENTS,
    ];
    pub const QUADRATIC: Self = Self {
        name: "quadratic_source",
        outcome: RunOutcome::Accepted,
        smallest_size: 10,
        files_of_size: Self::quadratic_source,
    };

    pub const fn name(&self) -> &'static str {
        self.name
    }

    pub fn outcome(&self) -> RunOutcome {
        self.outcome
    }

    pub fn sizes(&self) -> ValuesBySize<usize> {
        [1, 2, 4].map(|factor| factor * self.smallest_size)
    }

    pub fn files(&self, size: usize) -> ProgramFiles {
        (self.files_of_size)(size)
    }

    pub fn entry_path(&self, programs: &Path, size: usize, extension: &str) -> PathBuf {
        let name = format!("{}_{size}", self.name);
        programs.join(&name).join(name).with_extension(extension)
    }

    fn nested_do(size: usize) -> ProgramFiles {
        let openings = "(do\n".repeat(size);
        let closings = ")".repeat(size);
        ProgramFiles::single(format!(
            "(defn main ()\n  {openings}(println 1){closings})\n"
        ))
    }

    fn sequential_locals(size: usize) -> ProgramFiles {
        let locals: String = (0..size)
            .map(|index| format!("  (local x{index} {index})\n"))
            .collect();
        ProgramFiles::single(format!("(defn main ()\n{locals}  (println 1))\n"))
    }

    fn call_chain(size: usize) -> ProgramFiles {
        let last = size - 1;
        let links: String = (0..last)
            .map(|callee| format!("(defn f{} (x) (f{callee} x))\n", callee + 1))
            .collect();
        ProgramFiles::single(format!(
            "(defn f0 (x) x)\n{links}(defn main () (println (f{last} 1)))\n"
        ))
    }

    fn unbound_names(size: usize) -> ProgramFiles {
        let names: String = (0..size)
            .map(|index| format!("    unbound{index}\n"))
            .collect();
        ProgramFiles::single(format!("(defn main ()\n  (do\n{names}    1))\n"))
    }

    fn module_chain(size: usize) -> ProgramFiles {
        let last = size - 1;
        let first = ModuleFile {
            name: "link_0".to_string(),
            text: "(export v0)\n(def v0 0)\n".to_string(),
        };
        let links = (0..last).map(|imported| {
            let index = imported + 1;
            ModuleFile {
                name: format!("link_{index}"),
                text: format!(
                    "(use link_{imported} v{imported})\n(export v{index})\n(def v{index} (+ v{imported} 1))\n"
                ),
            }
        });
        ProgramFiles::with_modules(
            format!("(use link_{last} v{last})\n(defn main () (println v{last}))\n"),
            [first].into_iter().chain(links).collect(),
        )
    }

    fn vec_arguments(size: usize) -> ProgramFiles {
        let arguments: String = (0..size).map(|index| format!(" {index}")).collect();
        ProgramFiles::single(format!(
            "(defn main ()\n  (let (items (vec{arguments}))\n    (println (len items))))\n"
        ))
    }

    fn quadratic_source(size: usize) -> ProgramFiles {
        let body = "  (println 1)\n".repeat(size);
        let functions: String = (0..size)
            .map(|index| format!("(defn f{index} ()\n{body}  {index})\n"))
            .collect();
        let calls: String = (0..size).map(|index| format!("  (f{index})\n")).collect();
        ProgramFiles::single(format!("{functions}(defn main ()\n{calls}  (println 1))\n"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_each_size_of_a_program_to_a_directory_of_its_own() {
        let paths = ScaledProgram::CALL_CHAIN
            .sizes()
            .map(|size| ScaledProgram::CALL_CHAIN.entry_path(Path::new("programs"), size, "knv"));
        assert_eq!(
            paths,
            [
                "programs/call_chain_250/call_chain_250.knv",
                "programs/call_chain_500/call_chain_500.knv",
                "programs/call_chain_1000/call_chain_1000.knv",
            ]
            .map(PathBuf::from)
        );
    }

    #[test]
    fn gives_every_program_its_own_name() {
        let mut names: Vec<&str> = ScaledProgram::ALL
            .iter()
            .chain([&ScaledProgram::QUADRATIC])
            .map(|program| program.name)
            .collect();
        names.sort_unstable();
        names.dedup();
        assert_eq!(names.len(), ScaledProgram::ALL.len() + 1);
    }
}
