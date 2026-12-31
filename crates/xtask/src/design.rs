mod defining_modules;
pub mod folder_files;
mod module_address;
mod module_graph;
mod module_names;
mod session_names;
mod signatures;
mod type_shapes;
mod use_bindings;
mod use_paths;

use std::path::Path;

use folder_files::FolderFiles;
use module_address::Stage;
use module_graph::ModuleGraph;
use session_names::SessionNames;
use signatures::Signatures;
use type_shapes::TypeShapes;

use crate::census::Census;
use crate::failure::TaskFailure;
use crate::parsed_source::ParsedSource;
use crate::production_sources::ProductionSources;
use crate::ratchet::{Limit, Measurement, Unit};

pub struct DesignRules;

impl DesignRules {
    const MAXIMUM_METHODS_PER_TYPE: usize = 20;
    const MAXIMUM_NON_PRIVATE_METHODS_PER_TYPE: usize = 7;
    const MAXIMUM_FIELDS_PER_STRUCT: usize = 10;
    const MAXIMUM_FILES_WITH_INHERENT_IMPLS_PER_TYPE: usize = 1;
    const MAXIMUM_ARGUMENTS_PER_FUNCTION: usize = 3;
    const MAXIMUM_BOOL_PARAMETERS_PER_FUNCTION: usize = 0;
    const MAXIMUM_FREE_FUNCTIONS: usize = 0;
    const MAXIMUM_CYCLE_LINKS_PER_MODULE: usize = 0;
    const MAXIMUM_LATER_STAGE_DEPENDENCIES_PER_MODULE: usize = 0;
    const MAXIMUM_SESSION_NAMES_PER_FILE: usize = 0;
    const MAXIMUM_RUST_FILES_PER_FOLDER: usize = 15;
    const STAGE_ORDER: [Stage; 9] = [
        Stage::new("crates/expand/src", "reader"),
        Stage::new("crates/expand/src", "expand"),
        Stage::new("crates/semantics/src", "types"),
        Stage::new("crates/semantics/src", "ownership"),
        Stage::new("crates/semantics/src", "run"),
        Stage::new("crates/knave/src", "lint"),
        Stage::new("crates/knave/src", "emit"),
        Stage::new("crates/knave/src", "build"),
        Stage::new("crates/knave/src", "cli"),
    ];
    const EXTRACT_AN_OBJECT: &str = "Extract an object.";

    const METHODS: Limit = Limit {
        name: "methods_per_type",
        maximum: Self::MAXIMUM_METHODS_PER_TYPE,
        subjects: "types",
        unit: Unit::new("method", "methods"),
        advice: Self::EXTRACT_AN_OBJECT,
    };
    const NON_PRIVATE_METHODS: Limit = Limit {
        name: "non_private_methods_per_type",
        maximum: Self::MAXIMUM_NON_PRIVATE_METHODS_PER_TYPE,
        subjects: "types",
        unit: Unit::new("non-private method", "non-private methods"),
        advice: Self::EXTRACT_AN_OBJECT,
    };
    const FIELDS: Limit = Limit {
        name: "fields_per_struct",
        maximum: Self::MAXIMUM_FIELDS_PER_STRUCT,
        subjects: "structs",
        unit: Unit::new("field", "fields"),
        advice: Self::EXTRACT_AN_OBJECT,
    };
    const INHERENT_IMPL_FILES: Limit = Limit {
        name: "files_with_inherent_impls_per_type",
        maximum: Self::MAXIMUM_FILES_WITH_INHERENT_IMPLS_PER_TYPE,
        subjects: "types",
        unit: Unit::new("file with inherent impls", "files with inherent impls"),
        advice: Self::EXTRACT_AN_OBJECT,
    };
    const ARGUMENTS: Limit = Limit {
        name: "arguments_per_function",
        maximum: Self::MAXIMUM_ARGUMENTS_PER_FUNCTION,
        subjects: "functions",
        unit: Unit::new("argument besides self", "arguments besides self"),
        advice: Self::EXTRACT_AN_OBJECT,
    };
    const BOOL_PARAMETERS: Limit = Limit {
        name: "bool_parameters_per_function",
        maximum: Self::MAXIMUM_BOOL_PARAMETERS_PER_FUNCTION,
        subjects: "functions",
        unit: Unit::new("bool parameter", "bool parameters"),
        advice: Self::EXTRACT_AN_OBJECT,
    };
    const FREE_FUNCTIONS: Limit = Limit {
        name: "free_functions",
        maximum: Self::MAXIMUM_FREE_FUNCTIONS,
        subjects: "functions",
        unit: Unit::new("free function definition", "free function definitions"),
        advice: Self::EXTRACT_AN_OBJECT,
    };
    const CYCLE_LINKS: Limit = Limit {
        name: "cycle_links_per_module",
        maximum: Self::MAXIMUM_CYCLE_LINKS_PER_MODULE,
        subjects: "modules",
        unit: Unit::new(
            "link to another module of its cycle",
            "links to other modules of its cycle",
        ),
        advice: Self::EXTRACT_AN_OBJECT,
    };
    const LATER_STAGE_DEPENDENCIES: Limit = Limit {
        name: "later_stage_dependencies",
        maximum: Self::MAXIMUM_LATER_STAGE_DEPENDENCIES_PER_MODULE,
        subjects: "stage modules",
        unit: Unit::new(
            "dependency on a later stage",
            "dependencies on a later stage",
        ),
        advice: Self::EXTRACT_AN_OBJECT,
    };
    const SESSION_NAMES: Limit = Limit {
        name: "session_names_per_file",
        maximum: Self::MAXIMUM_SESSION_NAMES_PER_FILE,
        subjects: "files",
        unit: Unit::new(
            "use of the name `TypingSession`",
            "uses of the name `TypingSession`",
        ),
        advice: "Take the context as a type parameter bounded by the capabilities that the code needs.",
    };
    const FOLDER_FILES: Limit = Limit {
        name: "rust_files_per_folder",
        maximum: Self::MAXIMUM_RUST_FILES_PER_FOLDER,
        subjects: "folders",
        unit: Unit::new("Rust file directly inside", "Rust files directly inside"),
        advice: "Put the new file in a subfolder that fits its topic.",
    };

    fn measured(sources: &[ParsedSource]) -> [Measurement; 10] {
        let [methods, non_private_methods, fields, inherent_impl_files] =
            TypeShapes::measure(sources).into_counts();
        let [arguments, bool_parameters, free_functions] =
            Signatures::measure(sources).into_counts();
        let graph = ModuleGraph::build(sources);
        [
            Measurement {
                limit: Self::METHODS,
                counts: methods,
            },
            Measurement {
                limit: Self::NON_PRIVATE_METHODS,
                counts: non_private_methods,
            },
            Measurement {
                limit: Self::FIELDS,
                counts: fields,
            },
            Measurement {
                limit: Self::INHERENT_IMPL_FILES,
                counts: inherent_impl_files,
            },
            Measurement {
                limit: Self::ARGUMENTS,
                counts: arguments,
            },
            Measurement {
                limit: Self::BOOL_PARAMETERS,
                counts: bool_parameters,
            },
            Measurement {
                limit: Self::FREE_FUNCTIONS,
                counts: free_functions,
            },
            Measurement {
                limit: Self::CYCLE_LINKS,
                counts: graph.cycle_links(),
            },
            Measurement {
                limit: Self::LATER_STAGE_DEPENDENCIES,
                counts: graph.later_stage_dependencies(&Self::STAGE_ORDER),
            },
            Measurement {
                limit: Self::SESSION_NAMES,
                counts: SessionNames::measure(sources),
            },
        ]
    }
}

impl Census for DesignRules {
    fn measure(&self, root: &Path) -> Result<Vec<Measurement>, TaskFailure> {
        let sources = ProductionSources::new(root).parsed()?;
        let mut measurements = Vec::from(Self::measured(&sources));
        measurements.push(Measurement {
            limit: Self::FOLDER_FILES,
            counts: FolderFiles::count(root)?,
        });
        Ok(measurements)
    }
}

#[cfg(test)]
mod tests {
    use std::ops::Range;

    use super::DesignRules;
    use crate::ratchet_gate::RatchetGateFixture;
    use crate::temporary_repository::TemporaryRepository;

    struct FolderBranch {
        repository: TemporaryRepository,
    }

    impl FolderBranch {
        fn forked_with(name: &str, file_count: usize) -> Self {
            let repository = TemporaryRepository::with_package(name);
            repository.write(".gitignore", "/target\n");
            let branch = Self { repository };
            branch.add_files(0..file_count);
            branch.repository.commit_all();
            branch
        }

        fn add_files(&self, numbers: Range<usize>) {
            for number in numbers {
                self.repository.write(&Self::file(number), "");
            }
        }

        fn remove_file(&self, number: usize) {
            self.repository.remove(&Self::file(number));
        }

        fn move_files(&self, numbers: Range<usize>, folder: &str) {
            for number in numbers {
                let old = Self::file(number);
                self.repository
                    .write(&format!("{folder}/file_{number}.rs"), "");
                self.repository.remove(&old);
            }
            self.repository.git(&["add", "."]);
        }

        fn file(number: usize) -> String {
            format!("tests/support/file_{number}.rs")
        }

        fn refusals(&self) -> String {
            RatchetGateFixture::refusals(self.repository.root(), &DesignRules)
        }
    }

    #[test]
    fn a_folder_may_grow_to_15_rust_files() {
        let branch = FolderBranch::forked_with("folder-to-limit", 14);
        branch.add_files(14..15);
        assert_eq!(branch.refusals(), "");
    }

    #[test]
    fn a_folder_may_not_pass_15_rust_files() {
        let branch = FolderBranch::forked_with("folder-past-limit", 15);
        branch.add_files(15..16);
        assert_eq!(
            branch.refusals(),
            "  tests/support has 16 Rust files directly inside, over the limit of 15, and 15 at the base. Put the new file in a subfolder that fits its topic. If the project owner approves the rise, add this trailer to a commit of the branch:\n    Rise-Accepted: rust_files_per_folder tests/support\n"
        );
    }

    #[test]
    fn a_new_folder_may_hold_15_rust_files() {
        let branch = FolderBranch::forked_with("folder-new-at-limit", 0);
        branch.add_files(0..15);
        assert_eq!(branch.refusals(), "");
    }

    #[test]
    fn a_new_folder_may_not_hold_16_rust_files() {
        let branch = FolderBranch::forked_with("folder-new-past-limit", 0);
        branch.add_files(0..16);
        assert!(branch.refusals().contains("and none at the base"));
    }

    #[test]
    fn a_folder_that_held_only_a_subfolder_is_refused_with_none_at_the_base() {
        let branch = FolderBranch::forked_with("folder-only-subfolder", 0);
        branch.repository.write("tests/support/shapes/area.rs", "");
        branch.repository.commit_all();
        branch.add_files(0..16);
        assert!(branch.refusals().contains(
            "tests/support has 16 Rust files directly inside, over the limit of 15, and none at the base."
        ));
    }

    #[test]
    fn a_folder_over_the_limit_may_not_gain_a_file() {
        let branch = FolderBranch::forked_with("folder-over-gains", 17);
        branch.add_files(17..18);
        assert!(branch.refusals().contains("and 17 at the base"));
    }

    #[test]
    fn a_folder_over_the_limit_may_keep_its_number() {
        let branch = FolderBranch::forked_with("folder-over-keeps", 17);
        branch.remove_file(0);
        branch.add_files(17..18);
        assert_eq!(branch.refusals(), "");
    }

    #[test]
    fn a_folder_over_the_limit_may_lower_its_number() {
        let branch = FolderBranch::forked_with("folder-over-lowers", 17);
        branch.remove_file(0);
        assert_eq!(branch.refusals(), "");
    }

    #[test]
    fn a_moved_folder_over_the_limit_keeps_its_count() {
        let branch = FolderBranch::forked_with("folder-moved", 17);
        branch.move_files(0..17, "crates/shapes/support");
        assert_eq!(branch.refusals(), "");
    }

    #[test]
    fn a_moved_folder_over_the_limit_may_not_gain_a_file() {
        let branch = FolderBranch::forked_with("folder-moved-gains", 17);
        branch.move_files(0..17, "crates/shapes/support");
        branch.repository.write("crates/shapes/support/new.rs", "");
        assert!(branch.refusals().starts_with(
            "  crates/shapes/support has 18 Rust files directly inside, over the limit of 15, and 17 at the base."
        ));
    }

    #[test]
    fn a_folder_that_keeps_some_files_carries_no_count_to_the_new_folder() {
        let branch = FolderBranch::forked_with("folder-partial-move", 17);
        branch.move_files(0..16, "crates/shapes/support");
        assert!(branch.refusals().starts_with(
            "  crates/shapes/support has 16 Rust files directly inside, over the limit of 15, and none at the base."
        ));
    }

    #[test]
    fn a_folder_that_keeps_some_files_may_not_pass_its_own_count() {
        let branch = FolderBranch::forked_with("folder-partial-move-regrows", 17);
        branch.move_files(0..1, "crates/shapes/support");
        branch.add_files(17..19);
        assert!(branch.refusals().starts_with(
            "  tests/support has 18 Rust files directly inside, over the limit of 15, and 17 at the base."
        ));
    }

    #[test]
    fn a_folder_split_between_two_new_folders_carries_no_count() {
        let branch = FolderBranch::forked_with("folder-split", 32);
        branch.move_files(0..16, "crates/first");
        branch.move_files(16..32, "crates/second");
        let refusals = branch.refusals();
        for folder in ["crates/first", "crates/second"] {
            assert!(
                refusals.contains(&format!(
                    "  {folder} has 16 Rust files directly inside, over the limit of 15, and none at the base."
                )),
                "{refusals}"
            );
        }
    }

    #[test]
    fn a_folder_moved_into_an_existing_folder_leaves_that_folder_its_own_count() {
        let branch = FolderBranch::forked_with("folder-moved-into-existing", 17);
        branch.repository.write("crates/shapes/area.rs", "");
        branch.repository.commit_all();
        branch.move_files(0..17, "crates/shapes");
        assert!(branch.refusals().starts_with(
            "  crates/shapes has 18 Rust files directly inside, over the limit of 15, and 1 at the base."
        ));
    }

    #[test]
    fn two_folders_moved_into_one_carry_the_larger_count_and_not_the_sum() {
        let branch = FolderBranch::forked_with("folder-merged", 17);
        branch.repository.write("tests/units/unit.rs", "");
        branch.repository.commit_all();
        branch.move_files(0..17, "crates/shapes");
        branch
            .repository
            .git(&["mv", "tests/units/unit.rs", "crates/shapes/unit.rs"]);
        assert!(branch.refusals().starts_with(
            "  crates/shapes has 18 Rust files directly inside, over the limit of 15, and 17 at the base."
        ));
    }

    #[test]
    fn a_file_of_another_kind_that_moves_elsewhere_leaves_the_folder_move_whole() {
        let branch = FolderBranch::forked_with("folder-moved-without-notes", 17);
        branch.repository.write("tests/support/notes.md", "Notes\n");
        branch.repository.commit_all();
        branch.move_files(0..17, "crates/shapes/support");
        branch.repository.write("docs/index.md", "");
        branch
            .repository
            .git(&["mv", "tests/support/notes.md", "docs/notes.md"]);
        assert_eq!(branch.refusals(), "");
    }

    #[test]
    fn subfolders_and_files_of_other_kinds_leave_a_full_folder_within_the_limit() {
        let branch = FolderBranch::forked_with("folder-other-files", 15);
        for file in ["notes.md", "first/a.rs", "second/b.rs"] {
            branch
                .repository
                .write(&format!("tests/support/{file}"), "");
        }
        assert_eq!(branch.refusals(), "");
    }
}
