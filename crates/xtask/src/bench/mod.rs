mod baseline_role;
#[cfg(test)]
mod bench_command_fixture;
mod benchmark_profile;
mod call_graph;
mod callgrind;
mod change;
mod collection_toggles;
mod compared_results;
mod comparison;
mod compiler;
mod compiler_variant;
mod corpus;
mod counted_run;
mod counter_comparison;
mod counter_run;
mod counters;
mod entry_point_check;
mod failure;
#[cfg(test)]
mod fixture;
mod gated_counters;
mod growth_change;
mod growth_finding;
mod growth_policy;
mod growth_tolerance;
mod header;
mod history;
mod measured_command;
mod measured_run;
mod measurement;
mod measuring_compilers;
mod method;
mod method_description;
mod missing_subject;
mod output_file;
mod placed_compilers;
mod profile;
mod profiled_run;
mod recall_options;
mod report_length;
mod result_paths;
mod results;
mod run_outcome;
mod stage_excess;
mod table;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Subcommand};

use crate::failure::TaskFailure;
use crate::git::Git;
use crate::language::LanguageSource;
use crate::workspace::CargoWorkspace;
use callgrind::Callgrind;
use compared_results::ComparedResults;
use compiler::{BuiltCompiler, CompilerBuild};
use counter_run::CounterRun;
use entry_point_check::EntryPointCheck;
use growth_policy::GrowthPolicy;
use header::ResultHeader;
use method::MeasurementMethod;
use recall_options::RecallOptions;
use report_length::ReportLength;
use result_paths::ResultPaths;
use results::ResultSet;

pub use corpus::Corpus;
pub use counted_run::CountedRun;
pub use counters::CounterReport;
pub use gated_counters::GatedCounters;
pub use measured_command::MeasuredCommand;
pub use measured_run::MeasuredRun;
pub use measurement::Measurement;
pub use measuring_compilers::MeasuringCompilers;
pub use placed_compilers::PlacedCompilers;
#[cfg(test)]
pub use profiled_run::ProfiledRun;
#[cfg(test)]
pub use results::Counters;
pub use run_outcome::RunOutcome;
pub use table::{GroupedCount, MarkdownTable};

#[derive(Subcommand)]
pub enum BenchTask {
    #[command(
        about = "Count the instructions the compiler's front end runs on each corpus program, under callgrind"
    )]
    Measure(MeasureOptions),
    #[command(about = "Print a Markdown table of the change between two saved results")]
    Compare {
        #[command(flatten)]
        results: ComparedResults,
        #[arg(long, value_enum, default_value_t = ReportLength::Full)]
        length: ReportLength,
    },
    #[command(
        about = "Print a Markdown table of the change since the accepted baseline, which no gate reads"
    )]
    CompareAccepted {
        #[command(flatten)]
        results: ResultPaths,
        #[arg(long, value_enum, default_value_t = ReportLength::Full)]
        length: ReportLength,
    },
    #[command(about = GrowthPolicy::COUNTERS.command_about())]
    CheckCounters(ComparedResults),
    #[command(about = GrowthPolicy::INSTRUCTIONS.command_about())]
    CheckInstructions(ComparedResults),
    #[command(
        about = "Print the key of what besides the compiler's code decides the counts: the toolchain lock, the dev shell, the benchmark code and the corpus"
    )]
    Method,
    #[command(
        about = "Write a commit's saved results from its git note, if this workspace measures by the same method"
    )]
    Recall(RecallOptions),
}

#[derive(Args)]
pub struct MeasureOptions {
    #[arg(
        long,
        help = "The checkout whose compiler to build and measure [default: this workspace]"
    )]
    workspace: Option<PathBuf>,
    #[arg(
        long,
        help = "The directory of programs to measure [default: tests/fixtures/corpus in the package folder of the measured checkout's compiler]"
    )]
    corpus: Option<PathBuf>,
    #[arg(long, help = "Write the results to this file for `compare`")]
    save: Option<PathBuf>,
}

impl BenchTask {
    pub fn run(self, root: &Path) -> ExitCode {
        match self.report(root) {
            Ok(report) => {
                print!("{report}");
                ExitCode::SUCCESS
            }
            Err(failure) => failure.report(),
        }
    }

    fn report(self, root: &Path) -> Result<String, TaskFailure> {
        match self {
            Self::Measure(options) => FrontEndBenchmark::new(root, options).measure(),
            Self::Compare { results, length } => results.compare(length),
            Self::CompareAccepted { results, length } => results.compare_with_accepted(length),
            Self::CheckCounters(results) => results.check_counters(),
            Self::CheckInstructions(results) => results.check_instructions(),
            Self::Method => MeasurementMethod::new(Git::new(root))
                .key()
                .map(|key| format!("{key}\n")),
            Self::Recall(options) => options.recall(root),
        }
    }
}

impl MeasureOptions {
    fn entry_point_check(&self) -> EntryPointCheck {
        match self.workspace {
            Some(_) => EntryPointCheck::Skipped,
            None => EntryPointCheck::Enforced,
        }
    }
}

type WorkspaceReader = fn(&Path) -> Result<CargoWorkspace, TaskFailure>;

struct FrontEndBenchmark<'a> {
    root: &'a Path,
    options: MeasureOptions,
    read_workspace: WorkspaceReader,
}

#[derive(Debug, PartialEq, Eq)]
struct MeasuredLanguage {
    extension: String,
    name: String,
}

impl<'a> FrontEndBenchmark<'a> {
    const PROFILES: &'static str = "target/bench";
    const TARGET_DIRECTORY: &'static str = "target";

    fn new(root: &'a Path, options: MeasureOptions) -> Self {
        Self {
            root,
            options,
            read_workspace: CargoWorkspace::read,
        }
    }

    #[cfg(test)]
    fn with_workspace_reader(self, read_workspace: WorkspaceReader) -> Self {
        Self {
            read_workspace,
            ..self
        }
    }

    fn measure(&self) -> Result<String, TaskFailure> {
        let saved_header = self.saved_header()?;
        let results = self.measure_corpus()?;
        let report = results.to_string();
        if let (Some(path), Some(header)) = (&self.options.save, saved_header) {
            results.with_header(header).save(path)?;
        }
        Ok(report)
    }

    fn saved_header(&self) -> Result<Option<ResultHeader>, TaskFailure> {
        let method = MeasurementMethod::new(Git::new(self.root));
        match (&self.options.save, &self.options.corpus) {
            (None, _) => Ok(None),
            (Some(_), None) => method.keyed_header().map(Some),
            (Some(_), Some(_)) => method.unkeyed_header().map(Some),
        }
    }

    fn measure_corpus(&self) -> Result<ResultSet, TaskFailure> {
        let language = self.measured_language()?;
        let programs = self.corpus(&language.extension)?.programs()?;
        let runs = MeasuredRun::all_of(&programs);
        let compilers =
            MeasuringCompilers::new(self.callgrind()?, self.counter_run(language.name)?);
        let results = compilers
            .measure_all(&runs)?
            .into_iter()
            .zip(&runs)
            .map(|(counted, run)| counted.into_result_of(run))
            .collect();
        Ok(ResultSet::new(results))
    }

    fn callgrind(&self) -> Result<Callgrind, TaskFailure> {
        let workspace = self.workspace()?;
        let target_directory = self.root.join(Self::TARGET_DIRECTORY);
        let build = CompilerBuild::new(&workspace, &target_directory).run()?;
        let compiler = BuiltCompiler {
            executable: PlacedCompilers::within(self.root).place_plain(&build.executable)?,
            ..build
        };
        Ok(Callgrind::new(
            compiler,
            self.options.entry_point_check(),
            self.root.join(Self::PROFILES),
        ))
    }

    fn counter_run(&self, language_name: String) -> Result<CounterRun, TaskFailure> {
        let workspace = self.workspace()?;
        let target_directory = self.root.join(Self::TARGET_DIRECTORY);
        let build = CompilerBuild::new(&workspace, &target_directory)
            .with_counters_over_plain_build(&(self.read_workspace)(&workspace)?)
            .run()?;
        let placed = PlacedCompilers::within(self.root).place_counting(&build.executable)?;
        Ok(CounterRun::new(placed, language_name))
    }

    fn workspace(&self) -> Result<PathBuf, TaskFailure> {
        match &self.options.workspace {
            Some(workspace) => Self::absolute(workspace),
            None => Self::absolute(self.root),
        }
    }

    fn measured_language(&self) -> Result<MeasuredLanguage, TaskFailure> {
        let source = LanguageSource::find(&(self.read_workspace)(&self.workspace()?)?)?;
        Ok(MeasuredLanguage {
            extension: source.extension()?,
            name: source.name()?,
        })
    }

    fn corpus(&self, extension: &str) -> Result<Corpus, TaskFailure> {
        let directory = match &self.options.corpus {
            Some(corpus) => Self::absolute(corpus)?,
            None => self.corpus_of_checkout()?,
        };
        Ok(Corpus::new(directory, extension.to_string()))
    }

    fn corpus_of_checkout(&self) -> Result<PathBuf, TaskFailure> {
        let workspace = self.workspace()?;
        let directory = Corpus::directory_in(&(self.read_workspace)(&workspace)?)
            .ok_or_else(|| TaskFailure::compiler_missing(&workspace))?;
        Ok(workspace.join(directory))
    }

    fn absolute(path: &Path) -> Result<PathBuf, TaskFailure> {
        path.canonicalize()
            .map_err(|error| TaskFailure::unreadable(path, error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::workspace::WorkspaceFixture;

    struct MeasuredCheckoutFixture;

    impl MeasuredCheckoutFixture {
        fn benchmark(root: &Path, measured: PathBuf) -> FrontEndBenchmark<'_> {
            let options = MeasureOptions {
                workspace: Some(measured),
                corpus: None,
                save: None,
            };
            FrontEndBenchmark::new(root, options).with_workspace_reader(Self::read_workspace)
        }

        fn read_workspace(path: &Path) -> Result<CargoWorkspace, TaskFailure> {
            let fixture = WorkspaceFixture::root().canonicalize().unwrap();
            if path == fixture {
                Ok(WorkspaceFixture::workspace())
            } else {
                CargoWorkspace::read(path)
            }
        }
    }

    #[test]
    fn a_measured_checkout_supplies_its_own_extension_and_name() {
        let repository = WorkspaceFixture::repository_root();
        let benchmark = MeasuredCheckoutFixture::benchmark(repository, WorkspaceFixture::root());
        assert_eq!(
            benchmark.measured_language().unwrap(),
            MeasuredLanguage {
                extension: "ldg".to_string(),
                name: "ledger".to_string(),
            }
        );
    }

    #[test]
    fn a_measured_checkout_runs_its_own_corpus() {
        let repository = WorkspaceFixture::repository_root();
        let measured = WorkspaceFixture::root();
        let benchmark = MeasuredCheckoutFixture::benchmark(repository, measured.clone());
        let corpus = benchmark.corpus("knv").unwrap();
        assert_eq!(
            corpus.directory(),
            measured
                .canonicalize()
                .unwrap()
                .join("tests/fixtures/corpus")
        );
    }
}
