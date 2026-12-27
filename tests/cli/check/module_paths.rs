use knave::language::Language;

use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn use_through_a_linked_folder_of_a_loaded_file_is_told_its_first_path() {
    let sandbox = Sandbox::admitted("use_linked_folder_loaded_file")
        .with_file(
            "main.knv",
            "(use shapes/box count)\n(use alias/box size)\n\n(defn main () (println (+ count (size))))\n",
        )
        .with_file(
            "shapes/box.knv",
            "(export count size)\n\n(def count 1)\n\n(defn size () 2)\n",
        );
    std::os::unix::fs::symlink("shapes", sandbox.directory.join("alias"))
        .expect("the sandbox can hold a symbolic link");
    let check = sandbox.compiler(&["check", "main.knv"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn use_of_a_library_file_by_a_local_path_is_told_the_library_path() {
    let sandbox = Sandbox::admitted("use_library_file_local_path")
        .with_file(
            &Language::project_file_name(),
            "(defproject app\n  (libraries (hints :path \"src/vendor/hints\")))\n",
        )
        .with_file(
            "src/main.knv",
            "(use vendor/hints/src/labels label)\n(use hints greet)\n\n(defn main () (println (greet label)))\n",
        )
        .with_file("src/vendor/hints/project.knv", "(defproject hints)\n")
        .with_file(
            "src/vendor/hints/src/lib.knv",
            "(use labels label)\n\n(export greet)\n\n(defn greet (name) (str label name))\n",
        )
        .with_file(
            "src/vendor/hints/src/labels.knv",
            "(export label)\n\n(def label \"x\")\n",
        );
    let check = sandbox.compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn import_cycle_closed_through_a_linked_folder_is_a_cycle() {
    let sandbox = Sandbox::admitted("cycle_through_linked_folder")
        .with_file(
            "main.knv",
            "(use shapes/box area)\n\n(defn main () (println (area 2)))\n",
        )
        .with_file(
            "shapes/box.knv",
            "(use util helper)\n\n(export area)\n\n(defn area (side) (helper side))\n",
        )
        .with_file(
            "util.knv",
            "(use alias/box area)\n\n(export helper)\n\n(defn helper (side) (* side side))\n",
        );
    std::os::unix::fs::symlink("shapes", sandbox.directory.join("alias"))
        .expect("the sandbox can hold a symbolic link");
    let check = sandbox.compiler(&["check", "main.knv"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn second_path_written_in_two_files_is_reported_in_each() {
    let sandbox = Sandbox::admitted("second_path_in_two_files")
        .with_file(
            "main.knv",
            "(use shapes/box count)\n(use util twice)\n(use alias/box size)\n\n(defn main () (println (+ count (twice (size)))))\n",
        )
        .with_file(
            "util.knv",
            "(use alias/box size)\n\n(export twice)\n\n(defn twice (n) (* 2 (+ n (size))))\n",
        )
        .with_file(
            "shapes/box.knv",
            "(export count size)\n\n(def count 1)\n\n(defn size () 2)\n",
        );
    std::os::unix::fs::symlink("shapes", sandbox.directory.join("alias"))
        .expect("the sandbox can hold a symbolic link");
    let check = sandbox.compiler(&["check", "main.knv"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}
