use std::fs;

use knave::language::Language;

use crate::support::sandbox::Sandbox;

pub struct WholeProject;

impl WholeProject {
    pub const UNUSED_FUNCTION: &str = "(defn spare () (let (unused 1) (println \"spare\")))\n";
    const UNUSED_AT: &str = "warning[L0801]: `unused` is never read\n --> ";

    pub fn lint_gaps(name: &str) -> Sandbox {
        Sandbox::admitted(name)
            .with_file(
                &Language::project_file_name(),
                "(defproject gaps (lints (needless-type deny)))\n",
            )
            .with_file(
                "src/moves.knv",
                "(export ->applied applied describe)\n\n(defstruct applied :move string :after string)\n\n(type describe (fn ((ref applied)) string))\n\n(defn describe (applied) (str (:move applied) \" then \" (:after applied)))\n",
            )
            .with_file(
                "src/main.knv",
                "(use moves ->applied describe)\n\n(defn main () (println (describe (ref (->applied :move (str \"claim\") :after (str \"open\"))))))\n",
            )
            .with_file(
                "tests/moves-test.knv",
                "(use moves ->applied)\n\n(export attempt)\n\n(defstruct attempt :move string :after string)\n\n(deftest builds-a-move\n  (let (unused 1)\n    (assert (= (:move (->applied :move (str \"a\") :after (str \"b\"))) \"a\"))))\n",
            )
            .with_file(
                "tasks/hello.knv",
                "(deftask hello ()\n  (let (unused 1) (println \"hello\")))\n",
            )
    }

    pub fn lint_gaps_linked_first(name: &str) -> Sandbox {
        let sandbox = Self::lint_gaps(name);
        let moves = sandbox.directory.join("src/moves.knv");
        let text = fs::read_to_string(&moves).expect("the sandbox reads a file");
        fs::remove_file(&moves).expect("the sandbox removes a file");
        std::os::unix::fs::symlink("moves.knv", sandbox.directory.join("src/a-moves.knv"))
            .expect("the sandbox links a file");
        fs::write(&moves, text).expect("the sandbox writes a file");
        sandbox
    }

    pub fn shared_module(name: &str) -> Sandbox {
        Sandbox::admitted(name)
            .with_file(&Language::project_file_name(), "(defproject shared)\n")
            .with_file(
                "src/shapes.knv",
                "(export area)\n\n(defn area (w h) (let (unused 1) (* w h)))\n",
            )
            .with_file(
                "src/main.knv",
                "(use shapes area)\n\n(defn main () (println (area 2 3)))\n",
            )
            .with_file(
                "tests/shapes-test.knv",
                "(use shapes area)\n\n(deftest area-multiplies\n  (assert (= (area 2 3) 6)))\n",
            )
    }

    pub fn unused_in(stderr: &str) -> Vec<String> {
        let mut files: Vec<String> = stderr
            .split(Self::UNUSED_AT)
            .skip(1)
            .filter_map(|rest| rest.split(':').next())
            .map(str::to_string)
            .collect();
        files.sort();
        files
    }
}
