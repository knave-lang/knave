use std::path::Path;

use crate::core::{ModulePath, UnnamedPartPath};
use crate::diagnostic::{Diagnostic, DiagnosticCode, Label};
use crate::language::Language;
use crate::modules::{
    LibraryFileProblem, MissingRootModule, SearchScope, UnlistedLibrary, UnnamedPartTarget,
};
use crate::source::Span;

pub struct ModulePathProblems;

impl ModulePathProblems {
    pub fn file_of_another_module(
        written: &ModulePath,
        refused: &ModulePath,
        at: Span,
    ) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::FILE_OF_ANOTHER_MODULE,
            format!("module path `{refused}` loads the file of module `{written}`"),
            Label::new(at, format!("this file is module `{written}`")),
        )
        .with_help(format!("write `{written}`"))
    }

    pub fn unnamed_part(
        path: &UnnamedPartPath,
        target: UnnamedPartTarget,
        span: Span,
    ) -> Diagnostic {
        let diagnostic = Diagnostic::error(
            DiagnosticCode::UNNAMED_PART_IN_MODULE_PATH,
            format!("module path `{path}` has a part that is not a name"),
            Label::new(
                span,
                "each part of a module path names a directory or a file",
            ),
        );
        match target {
            UnnamedPartTarget::Reachable(written) => {
                diagnostic.with_help(format!("write `{written}`"))
            }
            UnnamedPartTarget::Unreachable(file) => diagnostic.with_note(format!(
                "`{}` exists, but no module path this module can use names it",
                file.display()
            )),
            UnnamedPartTarget::BeyondTaskReach(file) => {
                Self::with_task_reach_advice(diagnostic, &file)
            }
            UnnamedPartTarget::LibraryFile { file, unlisted } => {
                let diagnostic = diagnostic.with_note(format!(
                    "`{}` is a file of library `{}`",
                    file.display(),
                    unlisted.name
                ));
                Self::with_listing_advice(diagnostic, &unlisted)
            }
            UnnamedPartTarget::Absent => {
                diagnostic.with_note("this path names no file under the root directory")
            }
        }
    }

    pub fn library_file(
        problem: LibraryFileProblem<'_>,
        path: &ModulePath,
        span: Span,
    ) -> Diagnostic {
        match problem {
            LibraryFileProblem::MissingRootModule(missing) => {
                Self::library_without_root_module(&missing, span)
            }
            LibraryFileProblem::OutsideCheckout(file) => {
                Self::module_outside_checkout(path, &file, span)
            }
        }
    }

    fn library_without_root_module(missing: &MissingRootModule, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::LIBRARY_WITHOUT_ROOT_MODULE,
            format!(
                "library `{}` has no root module `{}`",
                missing.library,
                missing.root_file.display()
            ),
            Label::new(span, "this loads the library's root module"),
        )
        .with_help(format!(
            "fix `:lib` in `{}`, or add the file",
            missing.project_file.display()
        ))
    }

    fn module_outside_checkout(path: &ModulePath, file: &Path, span: Span) -> Diagnostic {
        Diagnostic::error(
            DiagnosticCode::MODULE_OUTSIDE_CHECKOUT,
            format!("module `{path}` resolves outside its library's checkout"),
            Label::new(span, "this module's file links outside the checkout"),
        )
        .with_note(format!(
            "`{}` is a symbolic link, and a library fetched from git may only read files inside its own checkout",
            file.display()
        ))
        .with_help("ask the library's authors to commit the module's file instead of a link")
    }

    pub fn with_listing_advice(diagnostic: Diagnostic, unlisted: &UnlistedLibrary) -> Diagnostic {
        diagnostic.with_help(format!(
            "add `{}` to the `{}` of `{}`",
            unlisted.name,
            unlisted.section,
            Language::project_file_name()
        ))
    }

    pub fn with_task_reach_advice(diagnostic: Diagnostic, file: &Path) -> Diagnostic {
        diagnostic
            .with_note(format!(
                "`{}` exists, under a directory a task cannot reach this way",
                file.display()
            ))
            .with_help(format!(
                "a task uses a module of `{tasks}/` by its path from `{tasks}/`, and cannot use a module under `{tests}/`",
                tasks = SearchScope::TASKS_DIRECTORY,
                tests = SearchScope::TESTS_DIRECTORY,
            ))
    }
}
