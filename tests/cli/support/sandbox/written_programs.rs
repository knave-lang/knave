use std::path::{Path, PathBuf};

use knave::language::Language;

use super::Sandbox;
use crate::support::projects::{DOCUMENTED_PROJECT, PROJECT_MARKS, TASK_MODULE, TASK_PROJECT};

const DOCUMENTED_MAIN: &str =
    "(module \"Prints a greeting.\")\n\n(export main)\n\n(defn main () (println \"hi\"))\n";
const DOCUMENTED_AREA: &str = "(export area)\n\n(defn area (width height)\n  \"Multiplies two sides, as [option] does not.\"\n  (* width height))\n";
const UNMATCHED_LINKS: &str = "(export parse tally)\n\n(module \"Parses text, unlike [zzqx].\")\n\n(defn parse (text)\n  \"Reads the [optoin] from `text`.\n\n  It keeps [parse] linked.\n    Indented [a(b], again.\n  Also [42], [)x] and [helpr].\"\n  text)\n\n(defn tally ()\n  \"\n  Counts like [parze].\"\n  1)\n\n(defn helper () 2)\n";
const PROJECT_ENTRY: &str =
    "(use text/shout shout)\n\n(defn main ()\n  (println (shout \"hi\")))\n";
const PROJECT_SHOUT: &str =
    "(use text/marks bang)\n\n(export shout)\n\n(defn shout (text) (str text bang))\n";
const TASKS: &str = "(use main greeting)

(deftask greet ((who string) :times u16 1 :loud false)
  \"Greets someone a few times.\"
  (println (greeting who) \" \" times \" \" loud))

(deftask where ()
  \"Prints the working directory.\"
  (println (working-directory)))

(deftask leave ((code i32))
  (exit code))

(deftask count (:limit u16)
  (println limit))

(deftask paint (:color :coats 2)
  (println (as-str color) \" \" (+ coats 1)))

(deftask clean-up2 (:label \"none\" :shown true)
  (println label \" \" shown))

(def working-directory
  (rust \"std::env::current_dir().unwrap().display().to_string()\"
    (fn () string)))
";
const TRAIT_MODULE: &str = "(export greet-text loud loud-text louder louden!)

(defn greet-text ((name (ref str))) (println name))

(deftrait loud (loud-text (fn ((ref self)) string)))

(impl loud string (loud-text (s) (str s \"!\")))

(deftrait louder (louden! (fn ((mut self)) unit)))

(impl louder string (louden! (s) (push! s \"!\")))

(defn main () (println \"main\"))
";
const ONE_TASK_CHOICES: &str = "(use main greet-text loud-text louden!)

(defn square (x) (* x x))

(deftask total ((xs (vec i64))) (println (len xs)))

(deftask hi (who) (greet-text who))

(deftask add ((a i64)) (+ a 1))

(deftask docless () \"only a docstring\")

(deftask d (:port u16 -1) (println port))

(deftask area (side) (println (square side)))

(deftask shout (who) (println (loud-text who)))

(deftask mixed (who :times 2) (println who \" \" (+ times 1)))

(deftask echo (who) (println who) (println who))

(deftask cheer (who) (louden! who) (println who))
";
const PARAMETER_TASKS: &str = "(defn double ((port u16)) (* port 2))

(deftask shown (who :times 2) (println who \" \" times))

(deftask doubled (who port) (println who \" \" (double port)))

(deftask build-2024 () (println \"built\"))

(deftask fails () (err \"boom\"))

(deftask told (who :times 1 :loud false)
  \"Says hello.

  Says it a few times.\"
  (println who \" \" times \" \" loud))
";

impl Sandbox {
    const PIPE_OVERFLOWING_GREETING_REPEATS: usize = 1 << 18;
    pub const PIPE_OVERFLOWING_INPUT_BYTES: usize = 1 << 20;

    pub fn with_library_example_check_over_modules(
        self,
        module_count: usize,
        step_limit: usize,
    ) -> Self {
        let uses: String = (0..module_count)
            .map(|index| format!("(use part{index} value{index})\n"))
            .collect();
        let main = format!(
            "(use prelude/test check-library-examples)\n{uses}(defn main ())\n\
             (with-macro-steps {step_limit} (check-library-examples))\n"
        );
        (0..module_count).fold(self.with_file("main.knv", &main), |sandbox, index| {
            sandbox.with_file(
                &format!("part{index}.knv"),
                &format!("(export value{index})\n(def value{index} {index})\n"),
            )
        })
    }

    pub fn with_documented_project(test_name: &str) -> Self {
        Self::admitted(test_name)
            .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
            .with_file("src/main.knv", DOCUMENTED_MAIN)
            .with_file("src/geometry/area.knv", DOCUMENTED_AREA)
    }

    pub fn with_unmatched_links(test_name: &str) -> Self {
        Self::admitted(test_name)
            .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
            .with_file("src/a.knv", UNMATCHED_LINKS)
    }

    pub fn with_unbound_names(self, name: &str, count: usize) -> Self {
        let body: String = (0..count)
            .map(|index| format!("    missing{index}\n"))
            .collect();
        self.with_file(name, &format!("(defn main ()\n  (do\n{body}    1))\n"))
    }

    pub fn pipe_overflowing_greeting() -> String {
        let greeting = "hello ".repeat(Self::PIPE_OVERFLOWING_GREETING_REPEATS);
        format!("(defn main () (println \"{greeting}\"))\n")
    }

    pub fn with_project(self, project: &str) -> Self {
        self.with_file(&Language::project_file_name(), project)
            .with_file("src/main.knv", PROJECT_ENTRY)
            .with_file("src/text/shout.knv", PROJECT_SHOUT)
            .with_file("src/text/marks.knv", PROJECT_MARKS)
    }

    pub fn project_program(name: &str) -> PathBuf {
        Path::new("target")
            .join(Language::NAME)
            .join(name)
            .join(name)
    }

    pub fn with_tasks(test_name: &str) -> Self {
        Self::admitted(test_name)
            .with_file(&Language::project_file_name(), TASK_PROJECT)
            .with_file("src/main.knv", TASK_MODULE)
            .with_file("tasks/chores.knv", TASKS)
    }

    pub fn with_one_task(test_name: &str, task: &str) -> Self {
        Self::admitted(test_name)
            .with_file(&Language::project_file_name(), TASK_PROJECT)
            .with_file("src/main.knv", TRAIT_MODULE)
            .with_file(&format!("tasks/{task}.knv"), &Self::only_task(task))
    }

    fn only_task(task: &str) -> String {
        let header = ONE_TASK_CHOICES
            .split("\n\n(deftask")
            .next()
            .expect("the tasks start with uses");
        let body = ONE_TASK_CHOICES
            .split("\n\n")
            .find(|block| block.starts_with(&format!("(deftask {task} ")))
            .expect("the task exists");
        format!("{header}\n\n{body}\n")
    }

    pub fn with_parameter_tasks(test_name: &str) -> Self {
        Self::admitted(test_name)
            .with_file(&Language::project_file_name(), TASK_PROJECT)
            .with_file("src/main.knv", TASK_MODULE)
            .with_file("tasks/round.knv", PARAMETER_TASKS)
    }
}
