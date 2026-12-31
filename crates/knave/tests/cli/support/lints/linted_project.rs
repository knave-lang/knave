use knave::language::Language;

use crate::support::outcome::Outcome;
use crate::support::sandbox::Sandbox;

pub struct LintedProject;

impl LintedProject {
    pub const SHAPES: &str = "src/shapes.knv";
    pub const LINT_CODES: [&str; 4] = ["L0802", "L0803", "L0804", "L0810"];
    const LINTS: [&str; 4] = [
        "unmatched-link",
        "unreachable-arm",
        "missing-bang",
        "test-outside-tests",
    ];
    const LEVELS: [&str; 3] = ["allow", "warn", "deny"];
    const LINTED_SHAPES: &str = "(use code warn)

(export clamp name-of)

(defmacro placeholder (page)
  (warn \"this link is a placeholder\" page (quote (:code unmatched-link)))
  page)

(defn name-of (n) (match n (1 \"one\") (1 (placeholder \"uno\")) (_ \"many\")))

(defn clamp (x) (if (> x 10) (set! x 10) (do)) (println x))

(deftest names-one (assert (= (name-of 1) \"one\")))
";
    const MAIN: &str = "(use shapes clamp name-of)

(defn main ()
  (let (total 12)
    (clamp total)
    (println (name-of 1))))
";
    const TEST: &str =
        "(use shapes name-of)\n\n(deftest names-many (assert (= (name-of 7) \"many\")))\n";
    const TASK: &str = "(use shapes name-of)\n\n(deftask show () (println (name-of 2)))\n";
    const MISTYPED_TASK: &str =
        "(use shapes name-of)\n\n(deftask show () (println (name-of \"one\")))\n";
    const TWICE_COVERED_NAMES: &str = "(export name-of)

(defn name-of (n) (match n (1 \"one\") (1 \"uno\") (_ \"many\")))
";
    const NAMING_MAIN: &str = "(use shapes name-of)\n\n(defn main () (println (name-of 1)))\n";

    pub fn assert_silent_at_every_level(command: &str, run: impl Fn(&Sandbox) -> Outcome) {
        Self::assert_no_lint(command, "", &run);
        for level in Self::LEVELS {
            let entries = Self::LINTS.map(|lint| format!("({lint} {level})"));
            let section = format!(" (lints {})", entries.join(" "));
            Self::assert_no_lint(&format!("{command}_{level}"), &section, &run);
        }
    }

    fn assert_no_lint(name: &str, section: &str, run: &impl Fn(&Sandbox) -> Outcome) {
        let sandbox = Self::with_every_reported_lint(name, section);
        run(&sandbox).assert_silent_success();
    }

    pub fn with_every_reported_lint(name: &str, section: &str) -> Sandbox {
        Self::of(name, section)
            .with_file(Self::SHAPES, Self::LINTED_SHAPES)
            .with_file("src/main.knv", Self::MAIN)
    }

    pub fn with_an_unreachable_arm(name: &str, section: &str) -> Sandbox {
        Self::of(name, section)
            .with_file(Self::SHAPES, Self::TWICE_COVERED_NAMES)
            .with_file("src/main.knv", Self::NAMING_MAIN)
    }

    pub fn with_a_failing_task(name: &str, section: &str) -> Sandbox {
        Self::with_an_unreachable_arm(name, section)
            .with_file("tasks/show.knv", Self::MISTYPED_TASK)
    }

    fn of(name: &str, section: &str) -> Sandbox {
        Sandbox::admitted(&format!("linted_{name}"))
            .with_file(
                &Language::project_file_name(),
                &format!("(defproject shapes{section})\n"),
            )
            .with_file("tests/naming.knv", Self::TEST)
            .with_file("tasks/show.knv", Self::TASK)
    }
}
