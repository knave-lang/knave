pub const DOCUMENTED_PROJECT: &str = "(defproject demo)\n";
pub const TASK_WITH_A_PLACEHOLDER_LINK: &str = "(use code warn)

(defmacro placeholder (page)
  (warn \"this link is a placeholder\" page (quote (:code unmatched-link)))
  page)

(deftask sweep () (println (placeholder \"home\")))
";
pub const PROJECT: &str = "(defproject greeter)\n";
pub const PROJECT_WITH_UNKNOWN_KEY: &str = "(defproject greeter :entyr \"src/main.knv\")\n";
pub const MISSING_COMMIT: &str = "0000000000000000000000000000000000000000";
pub const PROJECT_MARKS: &str = "(export bang)\n\n(def bang \"!\")\n";
pub const PROJECT_SCRIPT: &str = "(use helper twice)\n\n(defn main ()\n  (println (twice 2)))\n";
pub const PROJECT_HELPER: &str = "(export twice)\n\n(defn twice (n) (* 2 n))\n";
pub const PROJECT_TESTS: &str =
    "(use prelude/test assert deftest)\n\n(deftest adds (assert (= (+ 1 1) 2)))\n";
pub const TASK_PROJECT: &str = "(defproject chores)\n";
pub const ROOT_ENTRY_PROJECT: &str = "(defproject chores :entry \"main.knv\")\n";
pub const ROOT_ENTRY: &str = "(defn main () (println \"m\"))\n";
pub const HELPER_TASK: &str = "(export loud)\n\n(defn loud (text) (str text \"!\"))\n\n(deftask shout (who) (println (loud who)))\n";
pub const HELPER_TASK_TEST: &str = "(use prelude/test assert deftest)\n(use tasks/build loud)\n\n(deftest louder (assert (= (loud \"a\") \"a!\")))\n";
pub const TASK_MODULE: &str = "(export greeting)\n\n(defn greeting (name) (str \"hello \" name))\n\n(defn main () (println (greeting \"main\")))\n";
pub const MISTYPED_TASK: &str = "(deftask sum (:by u16) (println (+ by \"x\")))\n";
