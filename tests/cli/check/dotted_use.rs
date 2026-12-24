use knave::language::Language;

use crate::support::projects::PROJECT;
use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

const DOTTED_LIBRARY_ROOT: &str =
    "(use ./square side)\n\n(use ../square)\n\n(export area)\n\n(defn area (side) (* side side))\n";

#[test]
fn library_dotted_use_is_told_its_path_within_the_library() {
    let sandbox = Sandbox::admitted("library_dotted_use")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (shapes :path \"../shapes\")))\n",
        )
        .with_file(
            "app/src/main.knv",
            "(use shapes area)\n\n(defn main () (println (area 2)))\n",
        )
        .with_file(
            &format!("shapes/{}", Language::project_file_name()),
            "(defproject shapes)\n",
        )
        .with_file("shapes/src/lib.knv", DOTTED_LIBRARY_ROOT)
        .with_file("shapes/src/square.knv", "(export side)\n\n(def side 4)\n")
        .with_file("app/square.knv", "(export side)\n\n(def side 4)\n");
    let check = sandbox.compiler_in("app", &["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn dotted_use_of_a_local_module_that_a_library_claims_names_the_file() {
    let sandbox = Sandbox::admitted("dotted_use_library_claims")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (shapes :path \"../shapes\")))\n",
        )
        .with_file(
            "app/src/main.knv",
            "(use ./shapes/square side)\n\n(defn main () (println side))\n",
        )
        .with_file(
            "app/src/shapes/square.knv",
            "(export side)\n\n(def side 4)\n",
        )
        .with_file(
            &format!("shapes/{}", Language::project_file_name()),
            "(defproject shapes)\n",
        )
        .with_file("shapes/src/lib.knv", "(def area 1)\n")
        .with_file("shapes/src/square.knv", "(export side)\n\n(def side 5)\n");
    let check = sandbox.compiler_in("app", &["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn dotted_use_of_a_local_module_that_the_prelude_claims_names_the_file() {
    let sandbox = Sandbox::admitted("dotted_use_prelude_claims")
        .with_file(
            "main.knv",
            "(use ./prelude/list)\n\n(defn main () (println 1))\n",
        )
        .with_file("prelude/list.knv", "(def kept 1)\n");
    let check = sandbox.compiler(&["check", "main.knv"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn dotted_use_of_the_reserved_project_path_names_the_file() {
    let sandbox = Sandbox::admitted("dotted_use_reserved_project")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file(
            "src/main.knv",
            "(use ./project)\n\n(defn main () (println 1))\n",
        )
        .with_file("src/project.knv", "(def kept 1)\n");
    let check = sandbox.compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn dotted_use_through_a_link_helps_with_the_file_the_link_leads_to() {
    let sandbox = Sandbox::admitted("dotted_use_through_link")
        .with_file(
            "main.knv",
            "(use .alias/../more)\n\n(defn main () (println 1))\n",
        )
        .with_file("more.knv", "(def kept 1)\n")
        .with_file("deep/more.knv", "(def kept 2)\n")
        .with_file("deep/inner/keep.knv", "(def kept 3)\n");
    std::os::unix::fs::symlink("deep/inner", sandbox.directory.join(".alias"))
        .expect("the sandbox can hold a symbolic link");
    let check = sandbox.compiler(&["check", "main.knv"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn dotted_use_that_leads_to_a_folder_names_no_file() {
    let sandbox = Sandbox::admitted("dotted_use_to_folder")
        .with_file(
            "main.knv",
            "(use .alias/../folder)\n\n(defn main () (println 1))\n",
        )
        .with_file("folder.knv", "(def kept 0)\n")
        .with_file("deep/folder.knv/keep.knv", "(def kept 1)\n")
        .with_file("deep/inner/keep.knv", "(def kept 2)\n");
    std::os::unix::fs::symlink("deep/inner", sandbox.directory.join(".alias"))
        .expect("the sandbox can hold a symbolic link");
    let check = sandbox.compiler(&["check", "main.knv"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn library_dotted_use_of_a_path_its_listed_library_takes_names_the_file() {
    let sandbox = Sandbox::admitted("library_dotted_use_listed")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (shapes :path \"../shapes\")))\n",
        )
        .with_file(
            "app/src/main.knv",
            "(use shapes area)\n\n(defn main () (println (area 2)))\n",
        )
        .with_file(
            &format!("shapes/{}", Language::project_file_name()),
            "(defproject shapes (libraries (text :path \"../text\")))\n",
        )
        .with_file(
            "shapes/src/lib.knv",
            "(use ./text/pad)\n\n(export area)\n\n(defn area (side) (* side side))\n",
        )
        .with_file("shapes/src/text/pad.knv", "(def kept 1)\n")
        .with_file(
            &format!("text/{}", Language::project_file_name()),
            "(defproject text)\n",
        )
        .with_file("text/src/lib.knv", "(def kept 2)\n")
        .with_file("text/src/pad.knv", "(def kept 3)\n");
    let check = sandbox.compiler_in("app", &["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn dotted_use_of_a_link_to_a_file_of_another_extension_helps_with_the_link() {
    let sandbox = Sandbox::admitted("dotted_use_link_other_extension")
        .with_file("main.knv", "(use ./alias)\n\n(defn main () (println 1))\n")
        .with_file("notes.txt", "(def kept 0)\n")
        .with_file("notes.knv", "(def kept 1)\n");
    std::os::unix::fs::symlink("notes.txt", sandbox.directory.join("alias.knv"))
        .expect("the sandbox can hold a symbolic link");
    let check = sandbox.compiler(&["check", "main.knv"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn dotted_use_through_a_folder_link_out_of_the_root_helps_with_the_path_in_place() {
    let sandbox = Sandbox::admitted("dotted_use_folder_link_out")
        .with_file(
            "app/main.knv",
            "(use ./ext/foo kept)\n\n(defn main () (println kept))\n",
        )
        .with_file("shared/foo.knv", "(export kept)\n\n(def kept 1)\n");
    std::os::unix::fs::symlink("../shared", sandbox.directory.join("app/ext"))
        .expect("the sandbox can hold a symbolic link");
    let check = sandbox.compiler(&["check", "app/main.knv"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn dotted_use_with_a_parent_part_to_a_link_of_another_extension_helps_with_the_link() {
    let sandbox = Sandbox::admitted("dotted_use_parent_link_other_extension")
        .with_file(
            "main.knv",
            "(use deep/../alias)\n\n(defn main () (println 1))\n",
        )
        .with_file("deep/keep.knv", "(def kept 0)\n")
        .with_file("notes.txt", "(def kept 1)\n")
        .with_file("notes.knv", "(def kept 2)\n");
    std::os::unix::fs::symlink("notes.txt", sandbox.directory.join("alias.knv"))
        .expect("the sandbox can hold a symbolic link");
    let check = sandbox.compiler(&["check", "main.knv"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn library_dotted_use_of_its_own_root_file_names_the_file() {
    let sandbox = Sandbox::admitted("library_dotted_use_root_file")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (shapes :path \"../shapes\")))\n",
        )
        .with_file(
            "app/src/main.knv",
            "(use shapes area)\n\n(defn main () (println (area 2)))\n",
        )
        .with_file(
            &format!("shapes/{}", Language::project_file_name()),
            "(defproject shapes)\n",
        )
        .with_file(
            "shapes/src/lib.knv",
            "(use ./lib)\n\n(export area)\n\n(defn area (side) (* side side))\n",
        );
    let check = sandbox.compiler_in("app", &["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn dotted_use_of_a_library_file_under_the_source_root_names_the_library() {
    let sandbox = Sandbox::admitted("dotted_use_library_under_source")
        .with_file(
            &Language::project_file_name(),
            "(defproject app (libraries (shapes :path \"src/vendor/shapes\")))\n",
        )
        .with_file(
            "src/main.knv",
            "(use shapes area)\n(use ./vendor/shapes/src/lib)\n(use vendor/shapes/src/lib/)\n(use ./vendor/shapes/src/geometry)\n\n(defn main () (println (area 2)))\n",
        )
        .with_file("src/vendor/shapes/project.knv", "(defproject shapes)\n")
        .with_file(
            "src/vendor/shapes/src/lib.knv",
            "(export area)\n\n(defn area (side) (* side side))\n",
        )
        .with_file("src/vendor/shapes/src/geometry.knv", "(def kept 1)\n");
    let check = sandbox.compiler(&["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn library_dotted_use_of_a_prelude_path_names_the_file() {
    let sandbox = Sandbox::admitted("library_dotted_use_prelude")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (shapes :path \"../shapes\")))\n",
        )
        .with_file(
            "app/src/main.knv",
            "(use shapes area)\n\n(defn main () (println (area 2)))\n",
        )
        .with_file(
            &format!("shapes/{}", Language::project_file_name()),
            "(defproject shapes)\n",
        )
        .with_file(
            "shapes/src/lib.knv",
            "(use ./prelude/list)\n\n(export area)\n\n(defn area (side) (* side side))\n",
        )
        .with_file("shapes/src/prelude/list.knv", "(def kept 1)\n");
    let check = sandbox.compiler_in("app", &["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn library_dotted_use_of_a_file_of_a_library_it_cannot_use_names_the_library() {
    let sandbox = Sandbox::admitted("library_dotted_use_unseen_library")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (shapes :path \"../shapes\") (dots :path \"../shapes/src/vendor/dots\")))\n",
        )
        .with_file(
            "app/src/main.knv",
            "(use shapes area)\n\n(defn main () (println (area 2)))\n",
        )
        .with_file(
            &format!("shapes/{}", Language::project_file_name()),
            "(defproject shapes)\n",
        )
        .with_file(
            "shapes/src/lib.knv",
            "(use ./vendor/dots/src/lib)\n\n(export area)\n\n(defn area (side) (* side side))\n",
        )
        .with_file("shapes/src/vendor/dots/project.knv", "(defproject dots)\n")
        .with_file("shapes/src/vendor/dots/src/lib.knv", "(def kept 1)\n");
    let check = sandbox.compiler_in("app", &["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn dotted_use_of_a_file_of_a_library_inside_another_names_the_inner_library() {
    let sandbox = Sandbox::admitted("dotted_use_nested_library")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (shapes :path \"../shapes\") (dots :path \"../shapes/src/vendor/dots\")))\n",
        )
        .with_file(
            "app/src/main.knv",
            "(use ../../shapes/src/vendor/dots/src/lib)\n\n(defn main () (println 1))\n",
        )
        .with_file(
            &format!("shapes/{}", Language::project_file_name()),
            "(defproject shapes)\n",
        )
        .with_file("shapes/src/lib.knv", "(def kept 0)\n")
        .with_file("shapes/src/vendor/dots/project.knv", "(defproject dots)\n")
        .with_file("shapes/src/vendor/dots/src/lib.knv", "(def kept 1)\n");
    let check = sandbox.compiler_in("app", &["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn library_dotted_use_of_its_own_project_module_is_told_its_path() {
    let sandbox = Sandbox::admitted("library_dotted_use_project_module")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (shapes :path \"../shapes\")))\n",
        )
        .with_file(
            "app/src/main.knv",
            "(use shapes area)\n\n(defn main () (println (area 2)))\n",
        )
        .with_file(
            &format!("shapes/{}", Language::project_file_name()),
            "(defproject shapes)\n",
        )
        .with_file(
            "shapes/src/lib.knv",
            "(use ./project)\n\n(export area)\n\n(defn area (side) (* side side))\n",
        )
        .with_file("shapes/src/project.knv", "(def kept 1)\n");
    let check = sandbox.compiler_in("app", &["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn dotted_use_in_an_example_project_inside_a_library_is_told_its_own_path() {
    let sandbox = Sandbox::admitted("dotted_use_example_inside_library")
        .with_file(
            &format!("shapes/{}", Language::project_file_name()),
            "(defproject shapes :lib \"shapes.knv\")\n",
        )
        .with_file("shapes/shapes.knv", "(def kept 0)\n")
        .with_file(
            &format!("shapes/examples/demo/{}", Language::project_file_name()),
            "(defproject demo (libraries (shapes :path \"../..\")))\n",
        )
        .with_file(
            "shapes/examples/demo/src/main.knv",
            "(use ./helper kept)\n\n(defn main () (println kept))\n",
        )
        .with_file(
            "shapes/examples/demo/src/helper.knv",
            "(export kept)\n\n(def kept 1)\n",
        );
    let check = sandbox.compiler_in("shapes/examples/demo", &["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn library_dotted_use_inside_a_library_nested_in_another_is_told_its_own_path() {
    let sandbox = Sandbox::admitted("library_dotted_use_nested_own")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (shapes :path \"../shapes\") (dots :path \"../shapes/src/vendor/dots\")))\n",
        )
        .with_file(
            "app/src/main.knv",
            "(use dots kept)\n\n(defn main () (println kept))\n",
        )
        .with_file(
            &format!("shapes/{}", Language::project_file_name()),
            "(defproject shapes)\n",
        )
        .with_file("shapes/src/lib.knv", "(def kept 0)\n")
        .with_file("shapes/src/vendor/dots/project.knv", "(defproject dots)\n")
        .with_file(
            "shapes/src/vendor/dots/src/lib.knv",
            "(use ./pad)\n\n(export kept)\n\n(def kept 1)\n",
        )
        .with_file("shapes/src/vendor/dots/src/pad.knv", "(def padded 2)\n");
    let check = sandbox.compiler_in("app", &["check"]);
    assert_snapshot!(check.assert_exit_code(1).stderr());
}
