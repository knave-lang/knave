#[path = "support/child_input.rs"]
mod child_input;
#[allow(dead_code)]
mod ending_process;
mod heavy_run;

use std::env;
use std::fs;
use std::io::{BufRead, BufReader};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use ending_process::EndingProcess;
use knave::build::EmittedFormatting;
use knave::cli::ReferencePages;
use knave::diagnostic::DiagnosticRenderer;
use knave::language::Language;
use knave::source::SourceMap;
use serde_json::{Map, Value, json};

use child_input::ChildInput;
use heavy_run::{HeavyTestRun, Narrowing, RunEnvironment, Selection, TestArguments};

const FAILING_GIT: &str = "#!/bin/sh\nexit 1\n";
const NEW_PROJECT_CHECKS: [&[&str]; 3] = [&["fmt", "--check"], &["lint"], &["test"]];
const VERSION_SLOT: &str = "{knave-version}";
const EVERY_NEW_FILE: [&str; 13] = [
    ".agents/skills/writing-knave/SKILL.md",
    ".claude/skills/writing-knave/SKILL.md",
    ".gitattributes",
    ".github/actions/setup-knave/action.yml",
    ".github/actions/setup-knave/read-version.sh",
    ".github/workflows/knave.yml",
    ".gitignore",
    "project.knv",
    "src/greeting.knv",
    "src/main.knv",
    STARTER_TASK_FILE,
    INTEGRATION_TESTS_KEEPER,
    STARTER_TEST_FILE,
];
const STARTER_TEST_FILE: &str = "tests/unit/greeting-tests.knv";
const INTEGRATION_TESTS_KEEPER: &str = "tests/integration/.gitkeep";
const STARTER_TASK_FILE: &str = "tasks/greet.knv";
const WORKFLOW_FILE: &str = ".github/workflows/knave.yml";
const GITATTRIBUTES_FILE: &str = "demo-app/.gitattributes";
const LINGUIST_LINE: &str = "*.knv linguist-language=Clojure linguist-detectable=false\n";
const SETUP_KNAVE_ACTION: &str = ".github/actions/setup-knave/action.yml";
const READ_VERSION_SCRIPT: &str = ".github/actions/setup-knave/read-version.sh";
const SETUP_KNAVE_FOLDER: &str = "demo-app/.github/actions/setup-knave";
const ACTIONS_FOLDER: &str = "demo-app/.github/actions";
const SETUP_KNAVE_SCRIPT_NAME: &str = "read-version.sh";
const SETUP_KNAVE_SCRIPT_RUN: &str = "bash \"$GITHUB_ACTION_PATH/read-version.sh\"";
const SETUP_KNAVE_INSTALL: &str = "cargo install knave --version \"$KNAVE_VERSION\" --locked";
const SETUP_KNAVE_CACHE_KEY: &str =
    "key: knave-${{ env.KNAVE_VERSION }}-${{ runner.os }}-${{ runner.arch }}";
const SETUP_KNAVE_STEP: &str = "      - uses: ./.github/actions/setup-knave\n";
const EVERY_OWNED_FILE: [&str; 5] = [
    ".agents/skills/writing-knave/SKILL.md",
    ".claude/skills/writing-knave/SKILL.md",
    ".github/actions/setup-knave/action.yml",
    ".github/actions/setup-knave/read-version.sh",
    ".github/workflows/knave.yml",
];
const FILLED_VERSION: &str = "0.0.1";
const NEWER_VERSION: &str = "999.0.0";
const HELLO_TASK: &str = "(deftask hello ()\n  (println \"hello\"))\n";
const VERSION_CHECKED_COMMANDS: [&[&str]; 4] =
    [&["fmt"], &["lint"], &["build"], &["task", "hello"]];
const COMPILER_TOO_OLD_ERROR: &str = "error[L0736]";
const NEWER_COMPILER_WARNING: &str = "warning[L0737]";
const EARLIER_VERSION: &str = "0.18.0";
const VERSION_MASK: &str = "<version>";
const MISSING_VERSION_ERROR: &str =
    "::error file=project.knv::project.knv records no :knave \"x.y.z\" on one line\n";
const NOT_UTF8: &[u8] = b"*.png binary\n\xff\xfe\n";
const OUTDATED_LINE: &str = "# a line an earlier Knave wrote\n";
const AGENT_SKILL_PATHS: [&str; 2] = [
    "demo-app/.agents/skills/writing-knave/SKILL.md",
    "demo-app/.claude/skills/writing-knave/SKILL.md",
];
const GREETING: &str = "(defn main ()\n  (println \"hello from the sandbox\"))\n";
const PRINTS_A: &str = "(defn main () (println \"A\"))\n";
const PRINTS_B: &str = "(defn main () (println \"B\"))\n";
const MARKED_PROGRAM: &str = "\u{feff}(defn main () (println 1))\n";
const FAILED_MAIN: &str = "(defn fails () (the (result i64 string) (err (str \"boom\"))))\n(defn main () (local value (try (fails))) (ok value))\n";
const REPORTING_MAIN: &str = "(defn works () (the (result i64 string) (ok 1)))\n(defn main ()\n  (eprintln \"working\")\n  (local value (try (works)))\n  (ok value))\n";
const ERROR_ONLY_MAIN: &str = "(defn main () (eprintln \"only\"))\n";
const UNWRAPPED_FAILURE: &str = "(defstruct failure :line i64)
(defn main ()
  (println (unwrap-ok (the (result i64 failure) (err (->failure 3))))))
";
const DIVISION_BY_ZERO: &str =
    "(defn half (number) (/ 10 number))\n\n(defn main ()\n  (println (half 0)))\n";
const UNBOUND_NAME: &str = "(defn main ()\n  (println greeting))\n";
const PROJECT_LINT_RULES: &str = "(use prelude/macros document)\n\n(export check-rule rule-names)\n\n(document (fake-rule table)\n  \"Reports nothing.\")\n\n(def rule-names (quote (fake-rule)))\n\n(def fake-rule (fn (table) table))\n\n(def check-rule (fn (rule table) table))\n";
const ECHO: &str = "(def first-argument (rust \"std::env::args().nth(1).unwrap_or_default()\" string))\n\n(defn main ()\n  (println first-argument))\n";
const EXIT_THREE: &str =
    "(def exit (rust \"std::process::exit({0})\" (fn (i32) unit)))\n\n(defn main ()\n  (exit 3))\n";
const MAIN_ERROR: &str =
    "(defn main ()\n  (let-try (text (slurp \"missing.txt\"))\n    (do (println text) (ok 0))))\n";
const RUSTC_SYNTAX_ERROR: &str = "(def doubled-sign (rust \"{0} + + 1\" (fn (i64) i64)))\n\n(defn main ()\n  (println (doubled-sign 1)))\n";
const CRASHING_RUSTC: &str =
    "#!/bin/sh\necho 'rustc crashed before reporting anything' >&2\nexit 101\n";
const SILENT_RUSTC: &str = "#!/bin/sh\nexit 0\n";
const INTERRUPTED_CARGO: &str = r#"#!/bin/sh
printf '{"reason":"compiler-artifact","package_id":"path+file:///work/answer#0.1.0","target":{"name":"answer"},"filenames":["%s/debug/deps/libanswer-aaaaaaaaaaaaaaaa.rlib"],"executable":null}\n' "$CARGO_TARGET_DIR"
kill -INT $$
"#;
const INTERRUPTED_RUSTC: &str = "#!/bin/sh\nkill -INT $$\n";
const WAITING_RUSTC: &str = "#!/bin/sh\necho compiling > /dev/tty\nexec sleep 30\n";
const WAITING_RUSTFMT: &str = "#!/bin/sh\necho formatting > /dev/tty\nexec sleep 30\n";
const SIGNAL_CATCHING_RUSTC: &str = "#!/bin/sh\nsleep 30 > /dev/null 2>&1 &\nsleeper=$!\ntrap 'kill $sleeper; echo \"error: compilation was interrupted\" >&2; exit 1' INT\necho compiling > /dev/tty\nwait\n";
const SIGNAL_CATCHING_RUSTFMT: &str = "#!/bin/sh\nsleep 30 > /dev/null 2>&1 &\nsleeper=$!\ntrap 'kill $sleeper; exit 1' INT\necho formatting > /dev/tty\nwait\n";
const INTERRUPTED_RUSTFMT: &str = "#!/bin/sh\nkill -INT $$\n";
const UNINTERRUPTED_RUSTFMT: &str =
    "#!/bin/sh\ntrap '' INT\necho formatting > /dev/tty\nsleep 1\nexec cat\n";
const PASSTHROUGH_RUSTFMT: &str =
    "#!/bin/sh\nwhile IFS= read -r line; do printf '%s\\n' \"$line\"; done\n";
const FAILING_RUSTFMT: &str = "#!/bin/sh\nprintf 'rustfmt failed in the sandbox\\n' >&2\nexit 1\n";
const USES_PRELUDE_DIRECTORY: &str =
    "(use prelude/extra good)\n\n(defn main ()\n  (println (good)))\n";
const BROKEN_PRELUDE_DIRECTORY_MODULE: &str =
    "(export good)\n\n(def good (rust \"1\" (fn () i64)))\n\n(def broken (fn () (if 1 2 3)))\n";
const MAIN_IN_PRELUDE: &str = "(def print-it (rust \"println!(\\\"hi\\\")\" (fn () unit)))\n\n(def main (fn () (print-it)))\n";
const BOUND_MODULE: &str = "(export person)\n\n(defstruct person :name string)\n";
const MILLION_LINES: &str = "(defn main ()\n  (for-each (range 0 1000000) (fn (i) (println i))))\n";
const THOUSAND_LINES: &str = "(defn main ()\n  (for-each (range 0 1000) (fn (i) (println i))))\n";
const ABORT: &str =
    "(def abort (rust \"std::process::abort()\" (fn () unit)))\n\n(defn main ()\n  (abort))\n";
const PROMPT_THEN_READ_LINE: &str = "(defn main ()\n  (print \"who? \")\n  (prn (read-line)))\n";
const PROMPT_THEN_SLURP: &str = "(defn main ()\n  (print \"who? \")\n  (prn (slurp stdin)))\n";
const PROMPT_THEN_SLURP_ANY_SOURCE: &str = "(type load (where ((s source)) (fn ((ref s)) (result string io-error))))\n(defn load (input) (slurp input))\n\n(defn main ()\n  (print \"who? \")\n  (prn (load stdin)))\n";
const COUNT_INPUT_LINES: &str = "(defn main ()\n  (println (count (take (line-seq stdin) 2))))\n";
const STRUCTS: &str = "(defstruct person :name string :age i64)\n(defstruct ticket :id u32)\n(derive ticket debug)\n\n(defn main () (do))\n";
const BOUND_ENTRY: &str = "(use other/person person)\n\n(deftrait same\n  (rust \"std::ops::Add\")\n  i64\n  (with i64 person))\n\n(type matches (where ((a (same person))) (fn (a) bool)))\n(defn matches (x) true)\n\n(defn main () (println (matches 1)))\n";

const MOVED_VECTOR: &str =
    "(defn main ()\n  (local v (vec 1 2))\n  (local w v)\n  (println (len v) (len w)))\n";
const HELD_ACROSS_PUSH: &str =
    "(defn main ()\n  (local v (vec 1 2))\n  (local r (at v 0))\n  (push! v 4)\n  (println r))\n";
const MISTYPED_SUM: &str = "(defn main () (println (+ 1 \"two\")))\n";
const LITERAL_NAMES: &str =
    "(defstruct user :name str)\n\n(defn main ()\n  (println (:name (->user :name \"Ana\"))))\n";

const TRAIT_SHARED_VECTOR: &str = "(struct odometer (offset i64))\n\n(trait mileage\n  (first-reading (fn ((ref self) (ref (vec i64))) i64)))\n\n(impl mileage odometer\n  (first-reading (o readings) (+ (field o offset) (at readings 0))))\n\n(defn main ()\n  (println (first-reading (new odometer (offset 10)) (vec 1200))))\n";
const DOCUMENTED_TWICE: &str = "(defn twice (x)\n  \"Doubles a number.\n\n  Handy for widgets.\"\n  (* 2 x))\n\n(defn main () (println (twice 2)))\n";
const DOCUMENTED_PROJECT: &str = "(defproject demo)\n";
const DOCUMENTED_MAIN: &str =
    "(module \"Prints a greeting.\")\n\n(export main)\n\n(defn main () (println \"hi\"))\n";
const DOCUMENTED_AREA: &str = "(export area)\n\n(defn area (width height)\n  \"Multiplies two sides, as [option] does not.\"\n  (* width height))\n";
const UNMATCHED_LINKS: &str = "(export parse tally)\n\n(module \"Parses text, unlike [zzqx].\")\n\n(defn parse (text)\n  \"Reads the [optoin] from `text`.\n\n  It keeps [parse] linked.\n    Indented [a(b], again.\n  Also [42], [)x] and [helpr].\"\n  text)\n\n(defn tally ()\n  \"\n  Counts like [parze].\"\n  1)\n\n(defn helper () 2)\n";
const AREA_SECTION: &str = "<a id=\"area\"></a>\n\n## `area`\n\n```knave\n(defn area (width height))\n\n(type area\n  (where ((a number)) (fn (a a) a)))\n```\n\nMultiplies two sides, as [option](https://knave-lang.org/docs/prelude/types/#option) does not.\n";
const UNTYPED_SHAPES: &str = "(export point twice)\n\n(defstruct point \"A point.\" :x i64)\n\n(defrule twice \"Writes a form twice.\" ((x) (do x x)))\n";
const UNTYPED_SHAPES_PAGE: &str = "# shapes\n\n<a id=\"point\"></a>\n\n## `point`\n\n```knave\n(defstruct point)\n```\n\nA point.\n\n<a id=\"twice\"></a>\n\n## `twice`\n\n```knave\n(defrule twice)\n```\n\nWrites a form twice.\n";
const PRELUDE_PAGES: [&str; 26] = [
    "assoc",
    "cases",
    "definers",
    "documentation",
    "function",
    "io",
    "iterator",
    "lint",
    "logic",
    "macros",
    "map",
    "number",
    "option",
    "ownership",
    "pair",
    "place",
    "project-file",
    "result",
    "sequence",
    "struct",
    "syntax",
    "task",
    "test",
    "text",
    "types",
    "vec",
];
const FOR_EACH_HEADER_BLOCK: &str = "```knave\n(for-each items function)\n\n(type for-each\n  (where (a)\n    (fn ((iterator a) (fn (a) unit)) unit)))\n```\n";
const UNWRAP_OR_SECTION: &str = "<a id=\"unwrap-or\"></a>\n\n## `unwrap-or`\n\n```knave\n(unwrap-or option default)\n\n(type unwrap-or\n  (where (a) (fn ((option a) a) a)))\n```\n";
const PRELUDE_REEXPORT: &str = "## Re-exported names\n\n- [`*`](prelude/number.md#%2A)\n";
const VEC_REEXPORT: &str = "- [`vec`](../prelude/types.md#vec)\n";
const GEOMETRY: &str = "(export area)\n\n(defn area (width height) \"Multiplies a width by a height.\" (* width height))\n";
const GEOMETRY_ENTRY: &str = "(use geometry area)\n\n(defn main () (println (area 3 4)))\n";
const DOCUMENTED_GEOMETRY: &str = "(module \"Shapes on a grid.\")\n\n(export area perimeter)\n\n(defn area (width height)\n  \"Multiplies two sides.\"\n  (* width height))\n\n(defn perimeter (width height)\n  (* 2 (+ width height)))\n\n(defn helper (x)\n  \"Not exported.\"\n  x)\n";
const GEOMETRY_PAGE: &str = "(module geometry)\n\nShapes on a grid.\n\n(defn area (width height))\n    Multiplies two sides.\n(defn perimeter (width height))\n";
const DOCUMENTED_ENTRY: &str =
    "(module \"Prints an area.\")\n\n(export main)\n\n(defn main ()\n  (println 6))\n";
const MODULE_BINDING_ENTRY: &str =
    "(use geometry area)\n\n(def module 1)\n\n(defn main ()\n  (println (area module 3)))\n";
const SHADOWING_GEOMETRY_ENTRY: &str =
    "(use geometry area)\n\n(def geometry 1)\n\n(defn main ()\n  (println (area geometry 3)))\n";
const UNDOCUMENTED_ENTRY: &str = "(defn twice (x) (* 2 x))\n\n(defn main () (println (twice 2)))\n";
const SHADOWING_PAGE_BODY: &str = "(defrule doc-body ((term) 0))\n\n(defn main () (do))\n";
const SHADOWING_HEADER: &str = "(defrule doc-header ((term) 0))\n\n(defn main () (do))\n";
const TRUE_PAGE: &str = "true\n\nIs the [bool] value true.\n\nIt is a kernel constant, so macro code and program code see the same\nbooleans.\n\n(if true 1 2)\n=> 1\n";
const IF_PAGE: &str = "(if test then else)\n\nEvaluates `then` when the test is true, and `else` otherwise.\n\nIt emits a Rust `if` with an `else`.\n\n(if (> 2 1) \"yes\" \"no\")\n=> \"yes\"\n";
#[cfg(target_os = "linux")]
const DEEP_NESTING: usize = 1000;
const MACRO_STRUCT_BESIDE_A_DEF: &str = "(defrule my-struct ((n) (do (defstruct n \"A documented struct.\" :x i64))))\n(my-struct point)\n(def point 1)\n(defn main () (do))\n";
const THREADING_HEADER: &str = "(-> value form ...)";
const THREAD_LAST_HEADER: &str = "(->> value form ...)";
const MINUS_HEADER: &str = "(- number more ...)";
const FLAG_NAMED_DEF: &str = "(def --verbose 1)\n\n(defn main () (println --verbose))\n";
const FLAG_NAMED_DEF_PAGE: &str = "(def --verbose)\n\nNo documentation.\n";
const DEFN_HEADER: &str = "(defmacro defn (name parameters body ...))";
const SEPARATOR_TIP: &str = "write `knave doc -- <term>`";
const UNKNOWN_FLAG_ERROR: &str = "error: unexpected argument '--typo' found";
const ARITHMETIC: &str = include_str!("fixtures/emit/arithmetic.knv");
const SECOND_TRAIT_PATH: &str = include_str!("fixtures/check/second_trait_path.knv");
const TASK_WITH_A_PLACEHOLDER_LINK: &str = "(use code warn)

(defmacro placeholder (page)
  (warn \"this link is a placeholder\" page (quote (:code unmatched-link)))
  page)

(deftask sweep () (println (placeholder \"home\")))
";
const EMPTY_MAIN: &str = "(def main (fn () (do)))\n";
const ONE_BRANCH: &str = "(def main (fn () (if true (do) (do))))\n";

const STAGE_WORK_KEYS: [&str; 4] = [
    "expand.lowered_forms",
    "check.inferred_expressions",
    "emit.emitted_expressions",
    "build.scanned_tokens",
];
const TYPED_PROGRAM: &str = "(defn twice (x) \"Doubles a number.\" (* 2 x))\n(defn same (x) x)\n(defstruct point :x i64 :y i64)\n(def limit 10)\n(defn area (:width i64 :height i64) (* width height))\n(defn main () (println (twice limit)))\n";
const DOCUMENTED_STRUCT_BESIDE_A_FUNCTION: &str = "(defstruct point \"A point on a grid.\" :x i64 :y i64)\n(defn point () (->point 1 2))\n(defn main () (do))\n";
const DOCUMENTED_FUNCTION_BESIDE_A_STRUCT: &str = "(defstruct point :x i64 :y i64)\n(defn point () \"Makes the origin.\" (->point 0 0))\n(defn main () (do))\n";
const UNDOCUMENTED_DEF_BESIDE_A_STRUCT: &str =
    "(defstruct point :x i64 :y i64)\n(def point 3)\n(defn main () (do))\n";
const UNDOCUMENTED_FUNCTION_BESIDE_A_STRUCT: &str =
    "(defstruct point :x i64 :y i64)\n(defn point () (->point 1 2))\n(defn main () (do))\n";
const OTHER_DEFINITION_FAILS: &str = "(defn twice (x) \"Doubles a number.\" (* 2 x))\n(defn bad () (+ 1 \"a\"))\n(defn main () (println (twice 2)))\n";
const OWN_DEFINITION_FAILS: &str =
    "(defn twice (x) \"Doubles a number.\" (+ x \"a\"))\n(defn main () (do))\n";
const PAGE_PROGRAM: &str = "(defn twice (x) \"Doubles a number.\" (* 2 x))\n(def page (doc-page twice))\n(defn main () (println page))\n";
const SHADOWING_SUM: &str =
    "(defn sum (left right) (+ left right))\n(defn main () (println (sum 1 2)))\n";
const NUMBERS: &str = "(export twice)\n\n(defn twice (x) \"Doubles a number.\" (* 2 x))\n";
const NUMBERS_ENTRY: &str = "(use lib/numbers twice)\n\n(defn main () (println (twice 21)))\n";
const TWICE_TYPE: &str = "(type twice (fn (int) int))";
const TWICE_PAGE: &str = "(defn twice (x))\n\nDoubles a number.\n";
const POINT_TYPE: &str = "(type point (fn () point))";

const SESSION: &str = "(defn square (n) (* n n))\n(defstruct point :x i64 :y i64)\n(defn main () (println \"written main\"))\n";
const EVALUATED_GEOMETRY: &str = "(defn area (w h) (* w h))\n(area 2 3)\n(defn report ()\n  (println (area 4 5)))\n(do (defn twice (n) (* 2 n)))\n";
const GEOMETRY_DEFINITIONS: &str = "(defn area (w h) (* w h))\n(defn report ()\n  (println (area 4 5)))\n(do (defn twice (n) (* 2 n)))\n";
const BARE_ARROW_AND_TILDE_FENCE: &str = "(export pick)\n\n(defn pick (x)\n  \"Picks a number.\n\n  (pick   1)\n  =>\n\n  ~~~\n  (pick   2)\n  => 9\n  ~~~\"\n  x)\n";
const BARE_ARROW_AND_TILDE_FENCE_LAID_OUT: &str = "(export pick)\n\n(defn pick (x)\n  \"Picks a number.\n\n  (pick   1)\n  =>\n\n  ~~~\n  (pick 2)\n  => 9\n  ~~~\"\n  x)\n";
const BARE_ARROW_AND_TILDE_FENCE_PAGE: &str = "# pick\n\n<a id=\"pick\"></a>\n\n## `pick`\n\n```knave\n(defn pick (x))\n\n(type pick (where (a) (fn (a) a)))\n```\n\nPicks a number.\n\n(pick   1)\n=>\n\n~~~knave\n(pick 2)\n=> 9\n~~~\n";
const UNREADABLE_PAGE_FENCE: &str =
    "(export pick)\n\n(defn pick (x)\n  \"Picks a number.\n\n  ```\n  (pick   1\n  ```\"\n  x)\n";
const MULTI_LINE_STRING_FENCE: &str = "(export count-lines)\n\n(defn count-lines (text)\n  \"Counts the lines of a text.\n\n  ```\n  (count-lines   \\\"first\n  second\\\")\n  ```\"\n  (len text))\n";
const MULTI_LINE_STRING_EXAMPLE: &str = "(export count-lines)\n\n(defn count-lines (text)\n  \"Counts the lines of a text.\n\n  (count-lines \\\"a\n    b\\\")\n  => 2\"\n  (len text))\n";
const QUOTES_OUTSIDE_CODE: &str = "(export wrap)\n\n(defn wrap (text)\n  \"Wraps a text in a \\\" mark.\n\n  Each wrapped \\\" line\n  starts at the margin.\n\n  ```rust\n  let quote = '\\\"';\n  let mark = 1;\n  ```\n\n  After the fence.\n\n  (wrap \\\"a\n    b\\\"\n        1)\n  => 1\n\n  The end.\"\n  text)\n";
const QUOTES_OUTSIDE_CODE_BODY: &str = "Wraps a text in a \" mark.\n\nEach wrapped \" line\nstarts at the margin.\n\n```rust\nlet quote = '\"';\nlet mark = 1;\n```\n\nAfter the fence.\n\n```knave\n(wrap \"a\n    b\"\n      1)\n=> 1\n```\n\nThe end.\n";
const LONG_TYPED_LENGTHS: &str = "(export combine-lengths)\n\n(defn combine-lengths (first-measured-length second-measured-length)\n  \"Adds two lengths.\n\n  ```\n  (combine-lengths   1   2)\n  ```\"\n  (+ first-measured-length second-measured-length))\n";
const LONG_TYPED_LENGTHS_PAGE: &str = "# lengths\n\n<a id=\"combine-lengths\"></a>\n\n## `combine-lengths`\n\n```knave\n(defn combine-lengths (first-measured-length second-measured-length))\n\n(type combine-lengths\n  (where ((a number)) (fn (a a) a)))\n```\n\nAdds two lengths.\n\n```knave\n(combine-lengths 1 2)\n```\n";
const UNREACHABLE_ARM_AND_UNUSED_BINDING: &str = "(defn pick (x) (match x (_ 1) (_ 2)))\n\n(defn main ()\n  (let (unused 1)\n    (println (pick 2))))\n";
const LIBRARY_WITH_UNUSED_BINDING: &str =
    "(export helper)\n\n(defn helper ()\n  (let (unread 1)\n    2))\n";
const LIBRARY_CALL_WITH_UNUSED_BINDING: &str =
    "(use helping helper)\n\n(defn main ()\n  (let (own 1)\n    (println (helper))))\n";
const MISSING_BANG: &str = "(defn clamp (x)\n  (if (> x 10) (set! x 10) (do))\n  (println x))\n\n(defn main ()\n  (local total 12)\n  (clamp total))\n";
const UNREACHABLE_DEFINITION: &str = "(defn helper (x) (* x 2))\n\n(defn main () (println 1))\n";
const UNUSED_IMPORT: &str =
    "(use format pad-left shout)\n\n(defn main () (println (pad-left \"a\")))\n";
const DEEP_NOTE: &str = "\
(use code add-module-note number-gt number-sub list)
(def bury (fn (form count)
  (if (number-gt count 0) (recur (list form) (number-sub count 1)) form)))
(def leave-note (macro (form)
  (do (add-module-note (quote stuff) (bury (quote x) 4094)) (quote (do)))))
(leave-note)
(defn main () (println 1))
";
const UNUSED_BINDING: &str = "(defn main ()\n  (let (unused 1)\n    (println 2)))\n";
const AREA_OF_A_STRING: &str = "(defn area (w h) (* w h))\n(defn report () (area 2 \"3\"))\n";
const TOP_LEVEL_AREA_OF_A_STRING: &str = "(defn area (w h) (* w h))\n(area 2 \"3\")\n";
const SCRATCH: &str = "(defn f (n) (* 2 n))\n\n(comment (f 1) (exit 3))\n";
const EXITS: &str = "(def exit (rust \"std::process::exit({0})\" (fn (i32) unit)))\n(def abort (rust \"std::process::abort()\" (fn () unit)))\n";
const TOP_LEVEL_DO_OF_EXPRESSIONS: &str = "(defn square (n) (* n n))\n(do (prn (square 3)))\n";
const UNREACHABLE_ARM_IN_A_BODY: &str =
    "(defn square (n) (* n n))\n(defn pick ()\n  (match 3 (_ 1) (_ 2)))\n";
const MIXED_TOP_LEVEL_DO: &str =
    "(defn square (n) (* n n))\n(do (defn cube (n) (* n (square n))) (prn 7))\n";
const UNREACHABLE_ARM: &str = "(defn pick (x) (match x (_ 1) (_ 2)))\n";
const SHAPES: &str = "(export circle)\n(defn circle (r) (* 3 r r))\n";
const SHAPES_USER: &str = "(use shapes circle)\n";
const SHAPES_OF_TWO: &str =
    "(export circle square)\n(defn circle (r) (* 3 r r))\n(defn square (s) (* s s))\n";
const POINTS: &str = "(defstruct point :x i64 :y i64)\n";
const PROMPT_DEFINITIONS: &str = "(defn square (n) (* n n))\n(defstruct point :x i64 :y i64)\n(->point (square 2) 3)\n(println \"side \" (square 3))\n";
const PROMPT_DOC: &str =
    "(defn twice (x) \"Doubles a number.\" (* 2 x))\n(doc twice)\n(doc-page twice)\n";
const DOCUMENTED_ONE: &str = "(use prelude/macros document)\n(defn f () 1)\n";
const PROMPT_DOCUMENTED_UNBOUND_NAME: &str =
    "(use prelude/macros document)\n(document (nope) \"Says nothing.\")\n(println 1)\n";
const PROMPT_DOCUMENT_ABOVE_ITS_DEFINITION: &str =
    "(use prelude/macros document)\n(document (h) \"Returns three.\")\n(defn h () 3)\n(h)\n";
const PROMPT_DOCUMENT_BELOW_ITS_DEFINITION: &str =
    "(use prelude/macros document)\n(defn g () 2)\n(document (g) \"Returns two.\")\n(doc g)\n";
const PROMPT_DOCUMENT_BESIDE_AN_EXPRESSION: &str =
    "(use prelude/macros document)\n(defn g () 2)\n(do (document (g) \"x\") (println 1))\n";
const PROMPT_DOCUMENT_ENTERED_AGAIN: &str = "(use prelude/macros document)\n(defn g () 2)\n(document (g) \"Returns two.\")\n(document (g) \"Returns seven.\")\n(doc g)\n";
const PROMPT_DOCUMENT_LEAVING_ANOTHER: &str = "(use prelude/macros document)\n(defn g () 2)\n(defn k () 3)\n(do (document (g) \"G\") (document (k) \"K\"))\n(document (g) \"G2\")\n(doc g)\n(doc k)\n";
const PROMPT_DOCUMENT_BESIDE_ITS_DEFINITION: &str = "(use prelude/macros document)\n(do (defn g () 2) (document (g) \"A\"))\n(document (g) \"B\")\n(doc g)\n";
const PROMPT_RUNAWAY_MACRO: &str =
    "(defmacro spin () ((fn () (recur))))\n(with-macro-steps 1000 (spin))\n(+ 1 2)\n";
const PROMPT_INFER: &str = "(defn identity (x) x)\n(infer (vec 1 2))\n(infer identity)\n(infer none)\n(infer 1.5)\n(def text (infer identity))\ntext\n";
const PROMPT_PRELUDE_REDEFINITION: &str =
    "(not true)\n(defn not (value) value)\n(not true)\n(defn not (value) false)\n(not true)\n";

const PROMPT_REDEFINITION: &str = "(defn square (n) (* n n))\n(defn cube (n) (* n (square n)))\n(cube 3)\n(defn square (n) (+ n n))\n(cube 3)\n";
const PROMPT_DROPPING_REPLACEMENT: &str = "(defstruct point :x i64 :y i64)
(defn ->point (x y) (vec x y))
(->point 1 2)
";
const PROMPT_REPLACEMENT_OF_TWO: &str = "(defn circle (r) r)\n(defn square (s) s)\n(do (defn circle (r) (+ r 1)) (defn square (s) (+ s 2)))\n(+ (circle 1) (square 1))\n";
const PROMPT_FAILING_DEFINITION: &str =
    "(defn twice (x) (* 2 x))\n(defn twice (x) (+ x \"a\"))\n(twice 4)\n";
const PROMPT_FORMS_ON_ONE_LINE: &str = "(defn twice (x) (* 2 x)) (twice 4) (twice 5)\n";
const PROMPT_MULTI_LINE: &str =
    "(defn greet (name)\n  (println \"hello, \"\n    name))\n(greet \"line\nbreak\")\n";
const PROMPT_USES: &str =
    "(use shapes circle square)\n(circle 2)\n(use shapes circle)\n(square 3)\n";
const PROMPT_PANIC: &str = "(defn twice (x) (* 2 x))\n(at (vec 1 2) 5)\n(twice 4)\n";
const PROMPT_ABORT: &str =
    "(def abort (rust \"std::process::abort()\" (fn () unit)))\n(abort)\n(+ 1 2)\n";
const PROMPT_EXIT: &str =
    "(def exit (rust \"std::process::exit({0})\" (fn (i32) unit)))\n(exit 3)\n(exit 0)\n";
const PROMPT_UNCLOSED_END: &str = "(+ 1 2)\n(defn twice (x)\n  (* 2 x)\n";
const PROMPT_NOT_UTF8: &[u8] = b"(+ 1 1)\n\xff\n";
const PROMPT_REDEFINED_STRUCT: &str = "(defstruct user :name str)\n(def karl (->user :name \"karl\"))\n(defstruct user :name str :email str)\n(karl)\n";
const PROMPT_FAILED_REDEFINED_STRUCT: &str = "(defstruct user :name str)\n(def karl (->user :name \"karl\"))\n(defstruct user (name str))\n(:name karl)\n";
const PROMPT_CASCADE: &str = "(defstruct user :name str)\n(def karl (->user :name \"karl\"))\n(defn greet () (str \"hi \" (:name karl)))\n(defstruct user :name str :email str)\n(greet)\n";
const PROMPT_BROKEN_MACRO_CALLED: &str =
    "(defmacro bad () (template (missing-helper 1)))\n(+ 1 2)\n(defn f () (bad))\n(f)\n";
const PROMPT_BROKEN_MACRO_REDEFINED: &str = "(defmacro bad () (template 1))\n(defn f () (bad))\n(defmacro bad () (template (missing-helpr 1)))\n(f)\n";
const PROMPT_STOPS_BINDING: &str = "(defn pick (a b) a)\n(defmacro mk (a b) (template (defn (unquote (pick a b)) () 1)))\n(mk foo bar)\n(defn pick (a b) b)\n(foo)\n(bar)\n";
const PROMPT_TWO_BINDERS: &str = "(defn pick (a b) a)\n(defmacro mk (a b) (template (defn (unquote (pick a b)) () 1)))\n(mk foo bar)\n(defn bar () 2)\n(defn pick (a b) b)\n(bar)\n";
const PROMPT_WOULD_SET_ASIDE: &str = "(defstruct user :name str)\n(def karl (->user :name \"karl\"))\n(do (defstruct user :name str :email str) (defn show () (:name karl)))\n(:name karl)\n";
const PROMPT_RE_ENTERED_TYPE: &str = "(defstruct point :x i64 :y i64)\n(defn ->point (x y) (vec x y))\n(defstruct point :x i64 :y i64)\n(use geo area)\n";
const GEO_WITHOUT_POINT: &str = "(export area)\n(defn area (:p point) 1)\n";
const PROMPT_EXPRESSION_CALLING_A_BROKEN_MACRO: &str =
    "(defmacro bad () (template (missing-helper 1)))\n(bad)\n";
const PROMPT_TWO_ERRORS_IN_ONE_INPUT: &str = "(defstruct user :name str)\n(def karl (->user :name \"karl\"))\n(defn greet () (str (:name karl) (:name karl)))\n(defstruct user :name str :email str)\n";
const SHAPES_WITH_A_TYPO: &str =
    "(write-file \"shapes.knv\" \"(export circle)\\n(defn circle (r) (nope r))\\n\")\n";
const WRITE_FILE: &str = "(def write-file (rust \"std::fs::write({0}, {1}).unwrap()\" (fn ((ref str) (ref str)) unit)))\n";
const SHAPES_WITHOUT_SQUARE: &str =
    "(write-file \"shapes.knv\" \"(export circle)\\n(defn circle (r) r)\\n\")\n";
const PROMPT_EXIT_ON_A_TERMINAL: &[Keys] = &[
    Keys::AtPrompt("(def exit (rust \"std::process::exit({0})\" (fn (i32) unit)))\r"),
    Keys::AtPrompt("(exit 3)\r"),
    Keys::AtPrompt(Keys::END_OF_INPUT),
];
const PROMPT_EXTRA_CLOSE: &str = "(+ 1 2))\n(+ 3 4)\n(+ 3 \"a\")\n";
const PROMPT_ENUM_REDEFINITION: &str = "(enum shape circle square)\n(enum shape circle square triangle)\n(match shape/triangle (triangle 3) (_ 0))\n";
const PROMPT_WARNING: &str = "(defn pick (x) (match x (_ 1) (_ 2)))\n(pick 1)\n(defn other () 1)\n(defn another () 2)\n(pick 2)\n";

const SHADOWED_PRINTLN: &str = "(defn println (x) x)\n(defn square (n) (* n n))\n";
const COUNT_THEN_FAIL: &str = "(def exit (rust \"std::process::exit({0})\" (fn (i32) unit)))\n(type count-up (fn (i64) unit))\n(defn count-up (i)\n  (println i)\n  (if (< i 1000000) (recur (+ i 1)) (exit 7)))\n";

const UNFORMATTED: &str = "(defn twice (x)\n      (* 2 x))   ; doubles\n(def limit 10)\n";
const FORMATTED: &str = "(defn twice (x) (* 2 x)) ; doubles\n\n(def limit 10)\n";
const UNCLOSED: &str = "(defn main ()\n  (println 1)\n";
const LOOP_SHAPE: &str = "(use prelude/macros header-shape)\n\n(export dotimes)\n\n(defrule dotimes ((binding body ...) (do body ...)))\n\n(header-shape (dotimes binding))\n";
const LOOP_CALL: &str = "(use shapes/loops dotimes)\n\n(dotimes (index 10) (println \"first line of the body\") (println index))\n";
const LOOP_CALL_SHAPED: &str = "(use shapes/loops dotimes)\n\n(dotimes (index 10)\n  (println \"first line of the body\")\n  (println index))\n";
const LOOP_CALL_AS_CALL: &str = "(use shapes/loops dotimes)\n\n(dotimes (index 10)\n         (println \"first line of the body\")\n         (println index))\n";
const HEADLESS_LOOP_SHAPE: &str = "(use prelude/macros header-shape)\n\n(export dotimes)\n\n(defrule dotimes ((binding body ...) (do body ...)))\n\n(header-shape (dotimes))\n";
const LOOPING_LIBRARY_ROOT: &str = "(use shapes/loops dotimes)\n\n(export dotimes)\n";
const LOOPING_CALL: &str = "(use looping dotimes)\n\n(dotimes (index 10) (println \"first line of the body\") (println index))\n";
const LOOPING_CALL_SHAPED: &str = "(use looping dotimes)\n\n(dotimes (index 10)\n  (println \"first line of the body\")\n  (println index))\n";

const MANY_UNBOUND_NAMES: usize = 25;

struct Sandbox {
    directory: PathBuf,
}

impl Sandbox {
    const COMPILER: &str = env!("CARGO_BIN_EXE_knave");
    const GIT_FOLDER: &str = ".git";
    const GIT_CEILING_VARIABLE: &str = "GIT_CEILING_DIRECTORIES";
    const BUILD_PARENT: &str = "target";

    fn admitted(test_name: &str) -> Self {
        HeavyTestRun::of(&ExactName::from_process()).enforce();
        let directory = std::env::temp_dir().join(format!(
            "{}-cli-{}-{test_name}",
            Language::NAME,
            std::process::id()
        ));
        fs::create_dir_all(&directory).expect("the sandbox directory is writable");
        Self { directory }
    }

    const EXECUTABLE: u32 = 0o755;
    const PIPE_OVERFLOWING_GREETING_REPEATS: usize = 1 << 18;
    const PIPE_OVERFLOWING_INPUT_BYTES: usize = 1 << 20;
    const READ_ONLY: u32 = 0o444;
    const PRIVATE_FILE: u32 = 0o600;
    const FIXTURES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures");
    const CACHE_HOME_VARIABLE: &str = "XDG_CACHE_HOME";
    const CACHE_DIRECTORY: &str = "cache";
    const CARGO_TARGET_VARIABLE: &str = "CARGO_TARGET_DIR";
    const CARGO_BUILD_TARGET_VARIABLE: &str = "CARGO_BUILD_TARGET_DIR";
    const INCREMENTAL_VARIABLE: &str = "CARGO_INCREMENTAL";
    const COMPILER_WRAPPER_VARIABLE: &str = "RUSTC_WRAPPER";
    const CARGO_LOCKS: [&str; 3] = [".cargo-lock", ".cargo-build-lock", ".cargo-artifact-lock"];
    const LOCK_IS_HELD: &str = "lock-is-held";
    const LOCK_IS_RELEASED: &str = "lock-is-released";
    const ONLY_A_C_LIBRARY: &str = r#"["cdylib"]"#;
    const PROFILES: [(&str, &[&str]); 2] =
        [("debug", &["build"]), ("release", &["build", "--release"])];
    const OLD_OUTPUT: [&str; 4] = [
        "app-00000000",
        "deps/app_00000000-0000000000000000",
        ".fingerprint/knave-program-0000000000000000",
        "incremental/app_00000000-3dw4fop5ncnls",
    ];
    const GIT_MESSAGE: &str = "git says:";
    const SANDBOX_MASK: &str = "<sandbox>";
    const TRANSLATING_CARGO: &str = r#"#!/bin/sh
printf '\n[dependencies]\nfake_json = "1.0.0"\n' >> Cargo.toml
"#;
    const VERSIONLESS_CARGO: &str = r#"#!/bin/sh
printf '\n[dependencies]\nfake-json = { path = "elsewhere" }\n' >> Cargo.toml
"#;
    const WAITING_CARGO: &str = r#"#!/bin/sh
echo "    Blocking waiting for file lock on build directory" >&2
exit 101
"#;
    const BIN_NAME_PREFIX: &str = "name = \"app-";
    const LINKED_LIBRARY: &str = "linked-lib";
    const LINKED_MODULE: &str = "linked-module";
    const OUTSIDE_FROM_STORE: &str = "../../../../../keymap/src/lib.knv";
    const FIXTURE_COMMIT_DATE: &str = "2026-01-01T00:00:00Z";
    const FAKE_GIT: &str = "#!/bin/sh\necho \"fatal: prompt=$GIT_TERMINAL_PROMPT schemes=$GIT_ALLOW_PROTOCOL ssh=$GIT_SSH_COMMAND\" >&2\nexit 1\n";
    const MASKED_GIT_MESSAGE: &str = "  = note: git says: <message>";
    const UNWRITABLE_DIRECTORY: u32 = 0o555;
    const NO_ACCESS: u32 = 0o000;
    const TERMINAL_RECORDER: &str = "script";
    const INPUT_PATIENCE: Duration = Duration::from_secs(10);
    const PROCESS_POLL: Duration = Duration::from_millis(50);
    const STATE_HOME_VARIABLE: &str = "XDG_STATE_HOME";
    const STATE_DIRECTORY: &str = "state";
    const COLOR_VARIABLES: [&str; 5] = ["NO_COLOR", "CLICOLOR_FORCE", "CLICOLOR", "TERM", "CI"];
    const TEMPORARY_DIRECTORY_VARIABLE: &str = "TMPDIR";
    #[cfg(target_os = "linux")]
    const FULL_DEVICE: &str = "/dev/full";

    fn with_file(self, name: &str, source: &str) -> Self {
        let path = self.directory.join(name);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("the sandbox accepts directories");
        }
        fs::write(path, source).expect("the sandbox accepts files");
        self
    }

    fn with_library_example_check_over_modules(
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

    fn without_file(self, name: &str) -> Self {
        fs::remove_file(self.directory.join(name)).expect("the sandbox removes files");
        self
    }

    fn without_directory(self, name: &str) -> Self {
        fs::remove_dir_all(self.directory.join(name)).expect("the sandbox removes directories");
        self
    }

    fn project_files(&self, directory: &str) -> Vec<String> {
        self.files_under(directory)
            .into_iter()
            .filter(|file| !Path::new(file).starts_with(Self::GIT_FOLDER))
            .collect()
    }

    fn has_git_repository(&self, directory: &str) -> bool {
        self.directory
            .join(directory)
            .join(Self::GIT_FOLDER)
            .is_dir()
    }

    fn files_under(&self, directory: &str) -> Vec<String> {
        let root = self.directory.join(directory);
        let mut pending = vec![root.clone()];
        let mut files = Vec::new();
        while let Some(folder) = pending.pop() {
            for entry in fs::read_dir(&folder).expect("the sandbox folder is readable") {
                let path = entry.expect("the sandbox folder lists").path();
                if path.is_dir() {
                    pending.push(path);
                } else {
                    let relative = path.strip_prefix(&root).expect("the file is inside");
                    files.push(relative.display().to_string());
                }
            }
        }
        files.sort();
        files
    }

    fn contents(&self, name: &str) -> String {
        fs::read_to_string(self.directory.join(name)).expect("the sandbox file is readable")
    }

    fn run_version_step(&self, project: &str) -> (bool, String, String) {
        let environment = self.directory.join("github-environment");
        fs::write(&environment, "").expect("the sandbox accepts files");
        let output = Command::new("bash")
            .arg(READ_VERSION_SCRIPT)
            .env("GITHUB_ENV", &environment)
            .current_dir(self.directory.join(project))
            .output()
            .expect("bash runs");
        let exported = fs::read_to_string(&environment).expect("the environment file is readable");
        let printed = String::from_utf8_lossy(&output.stdout).into_owned();
        (output.status.success(), exported, printed)
    }

    fn with_outdated_project(test_name: &str, skipped: &[&str]) -> Self {
        let sandbox = Self::admitted(test_name);
        let arguments = [&["new", "demo-app"], skipped].concat();
        sandbox.compiler(&arguments).assert_silent_success();
        let written_files: Vec<String> = EVERY_OWNED_FILE
            .into_iter()
            .map(|path| format!("demo-app/{path}"))
            .filter(|path| sandbox.directory.join(path).exists())
            .collect();
        written_files
            .into_iter()
            .fold(sandbox, |sandbox, path| {
                let outdated = format!("{}{OUTDATED_LINE}", sandbox.contents(&path));
                sandbox.with_file(&path, &outdated)
            })
            .with_file("demo-app/project.knv", "(defproject demo-app)\n")
            .committed("demo-app")
    }

    fn with_committed_project(test_name: &str) -> Self {
        let sandbox = Self::admitted(test_name);
        sandbox
            .compiler(&["new", "demo-app"])
            .assert_silent_success();
        sandbox.committed("demo-app")
    }

    fn committed(self, directory: &str) -> Self {
        self.git(directory, &["init", "--quiet"]);
        self.git(directory, &["add", "--all"]);
        self.git(directory, &["commit", "--quiet", "--message", "Fixture"]);
        self
    }

    fn with_recorded_version(test_name: &str, version: &str) -> Self {
        let sandbox = Self::admitted(test_name);
        sandbox
            .compiler(&["new", "demo-app"])
            .assert_silent_success();
        let project = format!("(defproject demo-app :knave \"{version}\")\n");
        sandbox
            .committed("demo-app")
            .with_file("demo-app/project.knv", &project)
    }

    fn with_library_project(test_name: &str, library_project: &str) -> Self {
        Self::admitted(test_name)
            .with_file(
                &format!("app/{}", Language::project_file_name()),
                "(defproject app (libraries (lib1 :path \"../lib1\")))\n",
            )
            .with_file(
                "app/src/main.knv",
                "(defn main ()\n  (println \"hello\"))\n",
            )
            .with_file(
                &format!("lib1/{}", Language::project_file_name()),
                library_project,
            )
            .with_file("lib1/src/lib.knv", "(export help)\n\n(defn help () 1)\n")
    }

    fn without_version(text: &str) -> String {
        [env!("CARGO_PKG_VERSION"), EARLIER_VERSION]
            .into_iter()
            .fold(text.to_string(), |text, version| {
                text.replace(version, VERSION_MASK)
            })
    }

    fn files_with_bytes(&self, directory: &str) -> Vec<(String, Vec<u8>)> {
        self.project_files(directory)
            .into_iter()
            .map(|file| {
                let bytes = fs::read(self.directory.join(directory).join(&file))
                    .expect("the sandbox file is readable");
                (file, bytes)
            })
            .collect()
    }

    fn files_with_contents(&self, directory: &str) -> Vec<(String, String)> {
        self.project_files(directory)
            .into_iter()
            .map(|file| {
                let text = self.contents(&format!("{directory}/{file}"));
                (file, text)
            })
            .collect()
    }

    fn with_documented_project(test_name: &str) -> Self {
        Self::admitted(test_name)
            .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
            .with_file("src/main.knv", DOCUMENTED_MAIN)
            .with_file("src/geometry/area.knv", DOCUMENTED_AREA)
    }

    fn with_unmatched_links(test_name: &str) -> Self {
        Self::admitted(test_name)
            .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
            .with_file("src/a.knv", UNMATCHED_LINKS)
    }

    fn with_unbound_names(self, name: &str, count: usize) -> Self {
        let body: String = (0..count)
            .map(|index| format!("    missing{index}\n"))
            .collect();
        self.with_file(name, &format!("(defn main ()\n  (do\n{body}    1))\n"))
    }

    fn pipe_overflowing_greeting() -> String {
        let greeting = "hello ".repeat(Self::PIPE_OVERFLOWING_GREETING_REPEATS);
        format!("(defn main () (println \"{greeting}\"))\n")
    }

    fn with_executable(self, name: &str, script: &str) -> Self {
        let sandbox = self.with_file(name, script);
        let permissions = fs::Permissions::from_mode(Self::EXECUTABLE);
        fs::set_permissions(sandbox.directory.join(name), permissions)
            .expect("the sandbox marks files executable");
        sandbox
    }

    fn compiler(&self, arguments: &[&str]) -> Outcome {
        Outcome::of(&mut self.command(Path::new(Self::COMPILER), arguments))
    }

    fn typed_page(&self, arguments: &[&str]) -> String {
        self.typed_lookup(arguments).assert_exit_code(0).stdout()
    }

    fn typed_lookup(&self, arguments: &[&str]) -> Outcome {
        let typed: Vec<&str> = ["doc", "--types"]
            .iter()
            .chain(arguments)
            .copied()
            .collect();
        self.compiler(&typed)
    }

    fn compiler_reading(&self, input: impl AsRef<[u8]>, arguments: &[&str]) -> Outcome {
        Self::reading(
            &mut self.command(Path::new(Self::COMPILER), arguments),
            input,
        )
    }

    fn compiler_on_a_terminal_reading(
        &self,
        typed: &[Keys],
        environment: &[(&str, &str)],
        arguments: &[&str],
    ) -> Outcome {
        let recorded = Self::recorded_arguments(arguments);
        let recorded: Vec<&str> = recorded.iter().map(String::as_str).collect();
        let state = self.directory.join(Self::STATE_DIRECTORY);
        let state = state.to_str().expect("the sandbox path is UTF-8");
        let environment: Vec<(&str, &str)> = [(Self::STATE_HOME_VARIABLE, state)]
            .into_iter()
            .chain(environment.iter().copied())
            .collect();
        let mut command =
            self.color_command(Path::new(Self::TERMINAL_RECORDER), &environment, &recorded);
        Self::typing_until_the_end(&mut command, typed)
    }

    fn typing_until_the_end(command: &mut Command, typed: &[Keys]) -> Outcome {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the terminal recorder starts");
        let mut keyboard = child.stdin.take().expect("stdin is piped");
        let mut stdout = child.stdout.take().expect("stdout is piped");
        let mut stderr = child.stderr.take().expect("stderr is piped");
        let (stdout, stderr, status) = std::thread::scope(|scope| {
            let (sender, updates) = mpsc::channel();
            let stdout = scope.spawn(move || TerminalScreen::forward(&mut stdout, &sender));
            let stderr = scope.spawn(move || Self::read_all(&mut stderr));
            let mut screen = TerminalScreen::new(updates);
            for keys in typed {
                if let Err(missing) = screen.type_keys(keys, &mut keyboard) {
                    child.kill().ok();
                    panic!("{missing}");
                }
            }
            let status = child.wait().expect("the terminal recorder finishes");
            (
                stdout.join().expect("stdout is read"),
                stderr.join().expect("stderr is read"),
                status,
            )
        });
        drop(keyboard);
        Outcome {
            output: Output {
                status,
                stdout,
                stderr,
            },
        }
    }

    fn read_all(stream: &mut impl std::io::Read) -> Vec<u8> {
        let mut bytes = Vec::new();
        stream
            .read_to_end(&mut bytes)
            .expect("the stream is readable");
        bytes
    }

    fn reading(command: &mut Command, input: impl AsRef<[u8]>) -> Outcome {
        let mut child = command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the compiler starts");
        ChildInput::taken_from(&mut child).offer(input.as_ref());
        Outcome {
            output: child.wait_with_output().expect("the compiler finishes"),
        }
    }

    fn compiler_writing_to_a_closed_pipe(&self, arguments: &[&str]) -> Outcome {
        self.compiler_writing_to(Self::closed_pipe(), arguments)
    }

    fn compiler_with_a_closed_standard_error(&self, arguments: &[&str]) -> Outcome {
        self.compiler_reporting_to(Self::closed_pipe(), arguments)
    }

    fn assert_exit_code_with_a_closed_error_pipe(&self, arguments: &[&str], expected: i32) {
        self.compiler(arguments).assert_exit_code(expected);
        self.compiler_with_a_closed_standard_error(arguments)
            .assert_exit_code(expected);
    }

    fn closed_pipe() -> Stdio {
        let (reader, writer) = std::io::pipe().expect("the test opens a pipe");
        drop(reader);
        Stdio::from(writer)
    }

    #[cfg(target_os = "linux")]
    fn compiler_writing_to_a_full_device(&self, arguments: &[&str]) -> Outcome {
        let full_device = fs::OpenOptions::new()
            .write(true)
            .open(Self::FULL_DEVICE)
            .expect("the full device opens");
        self.compiler_writing_to(Stdio::from(full_device), arguments)
    }

    fn compiler_writing_to(&self, standard_output: Stdio, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.stdout(standard_output);
        Outcome::of(&mut command)
    }

    fn compiler_blocking_sigabrt(&self, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        unsafe { command.pre_exec(Self::block_sigabrt) };
        Outcome::of(&mut command)
    }

    fn block_sigabrt() -> std::io::Result<()> {
        unsafe {
            let mut only_sigabrt: libc::sigset_t = std::mem::zeroed();
            libc::sigemptyset(&mut only_sigabrt);
            libc::sigaddset(&mut only_sigabrt, libc::SIGABRT);
            libc::pthread_sigmask(libc::SIG_BLOCK, &only_sigabrt, std::ptr::null_mut());
        }
        Ok(())
    }

    #[cfg(target_os = "linux")]
    fn compiler_on_a_short_stack(&self, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        unsafe { command.pre_exec(Self::shorten_the_stack) };
        Outcome::of(&mut command)
    }

    #[cfg(target_os = "linux")]
    fn shorten_the_stack() -> std::io::Result<()> {
        const SHORT_STACK_BYTES: libc::rlim_t = 1024 * 1024;
        let short = libc::rlimit {
            rlim_cur: SHORT_STACK_BYTES,
            rlim_max: SHORT_STACK_BYTES,
        };
        match unsafe { libc::setrlimit(libc::RLIMIT_STACK, &short) } {
            0 => Ok(()),
            _ => Err(std::io::Error::last_os_error()),
        }
    }

    fn compiler_reporting_to(&self, standard_error: Stdio, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.stderr(standard_error);
        Outcome::of(&mut command)
    }

    fn compiler_outside_git_in(&self, working_directory: &str, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command
            .current_dir(self.directory.join(working_directory))
            .env(
                Self::GIT_CEILING_VARIABLE,
                self.directory.parent().expect("the sandbox has a parent"),
            );
        Outcome::of(&mut command)
    }

    fn compiler_in(&self, working_directory: &str, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.current_dir(self.directory.join(working_directory));
        Outcome::of(&mut command)
    }

    fn compiler_without_programs(&self, working_directory: &str, arguments: &[&str]) -> Outcome {
        let empty = self.directory.join("empty-bin");
        fs::create_dir_all(&empty).expect("the sandbox accepts directories");
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command
            .current_dir(self.directory.join(working_directory))
            .env("PATH", empty);
        Outcome::of(&mut command)
    }

    fn compiler_reading_in(
        &self,
        working_directory: &str,
        input: impl AsRef<[u8]>,
        arguments: &[&str],
    ) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.current_dir(self.directory.join(working_directory));
        Self::reading(&mut command, input)
    }

    fn with_fixture_tree(self, name: &str) -> Self {
        Self::copy_tree(&Path::new(Self::FIXTURES).join(name), &self.directory);
        self
    }

    fn with_loose_crate_programs(test_name: &str) -> Self {
        let answer = "(def answer\n  (rust \"answer::answer()\" (fn () i64)))\n\n";
        Self::admitted(test_name)
            .with_fixture_tree("crates")
            .with_file(
                "app/scratch/answer.knv",
                &format!("{answer}(defn main () (println (answer)))\n"),
            )
            .with_file(
                "app/scratch/next.knv",
                &format!("{answer}(defn main () (println (+ (answer) 1)))\n"),
            )
            .with_file(
                "app/scratch/dangling.knv",
                "(defstruct person :name string)\n\n\
                 (def name-of (rust \"{0}.name.as_str()\" (fn ((ref person)) str)))\n\n\
                 (defn dangling-name ()\n  (let (someone (->person (str \"Ada\")))\n    (name-of someone)))\n\n\
                 (defn main () (println (dangling-name)))\n",
            )
    }

    fn shared_target(&self) -> PathBuf {
        self.directory
            .join(Self::CACHE_DIRECTORY)
            .join(Language::NAME)
            .join("target")
    }

    fn leave_old_output(target: &Path) -> Vec<PathBuf> {
        let a_month = Duration::from_secs(30 * 24 * 60 * 60);
        fs::create_dir_all(target.join("debug")).expect("the sandbox accepts directories");
        fs::write(target.join("debug/.cargo-lock"), "").expect("the sandbox accepts files");
        Self::OLD_OUTPUT
            .iter()
            .map(|name| {
                let path = target.join("debug").join(name);
                fs::create_dir_all(path.parent().expect("the output has a directory"))
                    .expect("the sandbox accepts directories");
                let file = fs::File::create(&path).expect("the sandbox accepts files");
                file.set_modified(std::time::SystemTime::now() - a_month)
                    .expect("the sandbox sets times");
                path
            })
            .collect()
    }

    fn age(path: &Path, days: u64) {
        if path.is_dir() {
            for entry in fs::read_dir(path).expect("the sandbox lists directories") {
                Self::age(&entry.expect("the sandbox lists its entries").path(), days);
            }
        }
        let time = std::time::SystemTime::now() - Duration::from_secs(days * 24 * 60 * 60);
        fs::File::open(path)
            .and_then(|file| file.set_modified(time))
            .expect("the sandbox sets times");
    }

    fn assert_a_user_build_dir_took_the_crates(&self, build_directory: &Path) {
        assert!(build_directory.join("debug/deps").is_dir());
        assert!(!self.shared_target().join("debug/deps").exists());
        let programs: Vec<String> = self
            .shared_names("debug")
            .into_iter()
            .filter(|name| name.starts_with("app-") && !name.ends_with(".d"))
            .collect();
        assert_eq!(programs.len(), 1, "{programs:?}");
    }

    fn assert_an_old_dependency_stays(self) {
        let build = || {
            self.compiler_in("app", &["build"]).assert_exit_code(0);
        };
        let fingerprints = || {
            let mut entries: Vec<_> = fs::read_dir(self.shared_target().join("debug/.fingerprint"))
                .expect("the shared target holds fingerprints")
                .map(|entry| {
                    let path = entry.expect("the sandbox lists its entries").path();
                    let written = fs::metadata(&path).and_then(|metadata| metadata.modified());
                    (path, written.expect("the sandbox reads times"))
                })
                .collect();
            entries.sort();
            entries
        };
        Self::age(&self.directory.join("answer"), 60);
        build();
        Self::age(&self.shared_target().join("debug"), 30);
        let built = fingerprints();
        build();
        assert_eq!(fingerprints(), built);
    }

    fn build_in_a_copy_of_app(&self, copy: &str) -> Outcome {
        Self::copy_tree(&self.directory.join("app"), &self.directory.join(copy));
        let mut command = self.command(Path::new(Self::COMPILER), &["build"]);
        command
            .current_dir(self.directory.join(copy))
            .env_remove(Self::INCREMENTAL_VARIABLE);
        Outcome::of(&mut command)
    }

    fn build_in_a_copy_of_the_crates(&self, copy: &str) -> Outcome {
        self.build_in_a_copy_of_the_crates_with(copy, &["build"], &[])
    }

    fn build_in_a_copy_of_the_crates_with(
        &self,
        copy: &str,
        arguments: &[&str],
        environment: &[(&str, &Path)],
    ) -> Outcome {
        Outcome::of(&mut self.build_of_a_copy_of_the_crates(copy, arguments, environment))
    }

    fn build_of_a_copy_of_the_crates(
        &self,
        copy: &str,
        arguments: &[&str],
        environment: &[(&str, &Path)],
    ) -> Command {
        let directory = self.directory.join(copy);
        if !directory.exists() {
            Self::copy_tree(&Path::new(Self::FIXTURES).join("crates"), &directory);
        }
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command
            .current_dir(directory.join("app"))
            .env_remove(Self::INCREMENTAL_VARIABLE)
            .env_remove(Self::COMPILER_WRAPPER_VARIABLE)
            .envs(environment.iter().copied());
        command
    }

    fn assert_a_build_that_waits_records_only_its_own_output(self, crate_types: &str) {
        for copy in ["other", "live"] {
            self.copy_the_crates_as(copy, crate_types);
        }
        let mut other = self.start_build_that_holds_the_lock("other");
        let mut live = self
            .build_of_a_copy_of_the_crates("live", &["build"], &[])
            .stderr(Stdio::piped())
            .spawn()
            .expect("the compiler starts");
        let stderr = live.stderr.take().expect("the standard error is piped");
        let mut stderr = BufReader::new(stderr);
        let mut note = String::new();
        stderr.read_line(&mut note).expect("the note is readable");
        assert!(note.contains("waiting for another build in"), "{note}");
        self.release_the_lock();
        for build in [&mut other, &mut live] {
            assert!(build.wait().expect("the build ends").success());
        }
        let recorded = self.recorded_output("live");
        fs::remove_dir_all(self.shared_target()).expect("the sandbox removes directories");
        self.build_in_a_copy_of_the_crates("live")
            .assert_exit_code(0);
        assert_eq!(recorded, self.recorded_output("live"), "{crate_types}");
    }

    fn start_build_that_holds_the_lock(&self, copy: &str) -> Child {
        let script = format!(
            "fn main() {{ std::fs::write({:?}, \"\").unwrap(); for _ in 0..12_000 {{ if std::path::Path::new({:?}).exists() {{ break; }} std::thread::sleep(std::time::Duration::from_millis(5)); }} }}",
            self.directory.join(Self::LOCK_IS_HELD),
            self.directory.join(Self::LOCK_IS_RELEASED),
        );
        fs::write(self.directory.join(copy).join("answer/build.rs"), script)
            .expect("the sandbox accepts files");
        let build = self
            .build_of_a_copy_of_the_crates(copy, &["build"], &[])
            .spawn()
            .expect("the compiler starts");
        let give_up = Instant::now() + Duration::from_secs(120);
        while !self.directory.join(Self::LOCK_IS_HELD).exists() {
            assert!(Instant::now() < give_up, "the build script never runs");
            thread::sleep(Duration::from_millis(5));
        }
        build
    }

    fn release_the_lock(&self) {
        fs::write(self.directory.join(Self::LOCK_IS_RELEASED), "")
            .expect("the sandbox accepts files");
    }

    fn recorded_output(&self, copy: &str) -> String {
        let records = format!("{}-programs", Language::NAME);
        let project = self.directory.join(copy);
        self.shared_names(&records)
            .iter()
            .map(|name| self.shared_target().join(&records).join(name))
            .filter_map(|path| fs::read_to_string(path).ok())
            .filter_map(|text| {
                let (output, directory) = text.split_once('\n')?;
                Path::new(directory)
                    .starts_with(&project)
                    .then(|| output.to_string())
            })
            .next()
            .expect("the build left a record")
    }

    fn assert_release_data_lives_as_long_as_its_project(self, environment: &[(&str, &Path)]) {
        let build = |copy| {
            self.build_in_a_copy_of_the_crates_with(copy, &["build", "--release"], environment)
                .assert_exit_code(0);
        };
        let program_data = || {
            let mut names = self.shared_names("release/incremental");
            names.retain(|name| name.starts_with("app_"));
            names
        };
        build("first-copy");
        let first_data = program_data();
        assert_eq!(first_data.len(), 1, "{first_data:?}");
        Self::age(&self.shared_target().join("release/incremental"), 1);
        build("first-copy");
        assert_eq!(program_data(), first_data);
        self.delete_directory("first-copy");
        build("second-copy");
        let second_data = program_data();
        assert_eq!(second_data.len(), 1, "{second_data:?}");
        assert_ne!(second_data, first_data);
    }

    fn copy_the_crates_as(&self, copy: &str, crate_types: &str) {
        let directory = self.directory.join(copy);
        Self::copy_tree(&Path::new(Self::FIXTURES).join("crates"), &directory);
        let manifest = directory.join("answer/Cargo.toml");
        let text = fs::read_to_string(&manifest).expect("the sandbox reads files");
        let library = format!("[lib]\ncrate-type = {crate_types}\n");
        fs::write(manifest, text.replace("[lib]\n", &library)).expect("the sandbox accepts files");
        if crate_types == Self::ONLY_A_C_LIBRARY {
            let main = directory.join("app/src").join(Language::file_name("main"));
            fs::write(main, "(defn main () (println 42))\n").expect("the sandbox accepts files");
        }
    }

    fn build_a_copy_with(&self, copy: &str, arguments: &[&str]) {
        let environment = [("CARGO_PROFILE_RELEASE_INCREMENTAL", Path::new("true"))];
        self.build_in_a_copy_of_the_crates_with(copy, arguments, &environment)
            .assert_exit_code(0);
    }

    fn crate_data_and_units(&self, profile: &str) -> [Vec<String>; 2] {
        ["incremental", ".fingerprint"].map(|directory| {
            let mut names = self.shared_names(&format!("{profile}/{directory}"));
            names.retain(|name| name.starts_with("answer-"));
            names.sort();
            names
        })
    }

    fn shared_directory_named(&self, parent: &str, prefix: &str) -> PathBuf {
        let mut names = self.shared_names(parent);
        names.retain(|name| name.starts_with(prefix));
        assert_eq!(names.len(), 1, "{names:?}");
        self.shared_target().join(parent).join(&names[0])
    }

    fn bytes_of(path: &Path) -> u64 {
        let metadata = fs::symlink_metadata(path).expect("the sandbox reads sizes");
        if !metadata.is_dir() {
            return metadata.len();
        }
        fs::read_dir(path)
            .expect("the sandbox lists directories")
            .map(|entry| Self::bytes_of(&entry.expect("the sandbox lists its entries").path()))
            .sum()
    }

    fn sweep_time(&self) -> std::time::SystemTime {
        let mark = format!("{}-programs/.swept", Language::NAME);
        fs::metadata(self.shared_target().join(mark))
            .and_then(|metadata| metadata.modified())
            .expect("the build marks its sweep")
    }

    fn assert_deleted_copies_leave_the_crates_of_a_live_project(crate_types: &str) {
        for (profile, arguments) in Self::PROFILES {
            let sandbox = Self::admitted(&format!("crate_types_{profile}_{}", crate_types.len()));
            sandbox.copy_the_crates_as("live", crate_types);
            sandbox.build_a_copy_with("live", arguments);
            let [data, units] = sandbox.crate_data_and_units(profile);
            assert_eq!([data.len(), units.len()], [1, 1], "{data:?} {units:?}");
            for copy in ["first-copy", "second-copy"] {
                sandbox.copy_the_crates_as(copy, crate_types);
                sandbox.build_a_copy_with(copy, arguments);
                sandbox.delete_directory(copy);
            }
            Self::age(&sandbox.shared_target(), 1);
            sandbox.build_a_copy_with("live", arguments);
            let [kept_data, kept_units] = sandbox.crate_data_and_units(profile);
            assert_eq!(kept_data, data, "{crate_types}");
            assert!(kept_units.contains(&units[0]), "{crate_types}");
            let swept = sandbox.sweep_time();
            let crates = sandbox.built_crates(profile);
            sandbox.build_a_copy_with("live", arguments);
            assert_eq!(sandbox.built_crates(profile), crates, "{crate_types}");
            assert_eq!(sandbox.sweep_time(), swept, "{crate_types}");
        }
    }

    fn built_crates(&self, profile: &str) -> Vec<(String, std::time::SystemTime)> {
        let fingerprints = format!("{profile}/.fingerprint");
        let mut starts: Vec<_> = self
            .shared_names(&fingerprints)
            .into_iter()
            .map(|name| {
                let mark = self.shared_target().join(&fingerprints).join(&name);
                let started = fs::metadata(mark.join("invoked.timestamp"))
                    .and_then(|metadata| metadata.modified());
                (name, started.expect("the sandbox reads times"))
            })
            .collect();
        starts.sort();
        starts
    }

    fn delete_directory(&self, name: &str) {
        fs::remove_dir_all(self.directory.join(name)).expect("the sandbox removes directories");
    }

    fn shared_names(&self, directory: &str) -> Vec<String> {
        fs::read_dir(self.shared_target().join(directory))
            .into_iter()
            .flatten()
            .map(|entry| entry.expect("the sandbox lists its entries").file_name())
            .map(|name| name.to_string_lossy().into_owned())
            .collect()
    }

    fn built_crate_files(&self) -> Vec<(PathBuf, std::time::SystemTime)> {
        let crates = self.shared_target().join("debug/deps");
        self.shared_names("debug/deps")
            .into_iter()
            .filter(|name| name.starts_with("libanswer-"))
            .map(|name| {
                let path = crates.join(name);
                let written = fs::metadata(&path).and_then(|metadata| metadata.modified());
                (path, written.expect("the sandbox reads times"))
            })
            .collect()
    }

    fn grow_the_program_of_newest_build(&self, bytes: u64) {
        let program = self
            .programs_in_the_shared_target()
            .into_iter()
            .map(|file| self.shared_target().join("debug/deps").join(file))
            .max_by_key(|path| {
                fs::metadata(path)
                    .and_then(|metadata| metadata.modified())
                    .expect("the sandbox reads times")
            })
            .expect("the shared target holds a program");
        let sparse =
            fs::File::create(program.with_extension("grown")).expect("the sandbox accepts files");
        sparse
            .set_len(bytes)
            .expect("the sandbox accepts sparse files");
    }

    fn programs_in_the_shared_target(&self) -> Vec<String> {
        self.files_under(&format!(
            "{}/{}/target/debug/deps",
            Self::CACHE_DIRECTORY,
            Language::NAME
        ))
        .into_iter()
        .filter(|file| {
            let name = Path::new(file).file_name().unwrap_or_default();
            name.to_string_lossy().starts_with("app_") && !file.ends_with(".d")
        })
        .collect()
    }

    fn assert_a_build_keeps_old_output_in(self, variable: &str) {
        let sandbox = self.with_fixture_tree("crates");
        let own_target = sandbox.directory.join("own-target");
        let old_output = Self::leave_old_output(&own_target);
        let mut command = sandbox.command(Path::new(Self::COMPILER), &["build"]);
        command
            .current_dir(sandbox.directory.join("app"))
            .env(variable, &own_target);
        Outcome::of(&mut command).assert_exit_code(0);
        assert!(own_target.join("debug/deps").is_dir());
        assert!(old_output.iter().all(|path| path.exists()));
    }

    fn built_libraries_of(&self, crate_name: &str) -> usize {
        let deps = self.shared_target().join("debug/deps");
        fs::read_dir(deps)
            .expect("the shared target holds the built crates")
            .filter_map(Result::ok)
            .filter(|entry| {
                let name = entry.file_name().to_string_lossy().into_owned();
                name.starts_with(&format!("lib{crate_name}-")) && name.ends_with(".rlib")
            })
            .count()
    }

    fn copy_tree(from: &Path, to: &Path) {
        fs::create_dir_all(to).expect("the sandbox accepts directories");
        for entry in fs::read_dir(from).expect("the fixture tree is readable") {
            let entry = entry.expect("the fixture tree lists its entries");
            let target = to.join(entry.file_name());
            if entry.path().is_dir() {
                Self::copy_tree(&entry.path(), &target);
            } else {
                fs::copy(entry.path(), target).expect("the sandbox accepts files");
            }
        }
    }

    fn compiler_in_fixture(directory: &str, arguments: &[&str]) -> Outcome {
        let mut command = Command::new(Self::COMPILER);
        command
            .args(arguments)
            .current_dir(Path::new(Self::FIXTURES).join(directory))
            .stdin(Stdio::null());
        Self::isolated(&mut command, &Self::unsandboxed_cache());
        Outcome::of(&mut command)
    }

    fn compared_run(
        &self,
        scenario: &str,
        profile: Option<&str>,
        with_crate: bool,
    ) -> (i32, String, String) {
        let dependencies = if with_crate {
            " (dependencies (answer :path \"../answer\"))"
        } else {
            ""
        };
        let project = format!("(defproject compare :entry \"src/{scenario}.knv\"{dependencies})\n");
        fs::write(
            self.directory
                .join("compare")
                .join(Language::project_file_name()),
            project,
        )
        .expect("the sandbox accepts files");
        let mut arguments = vec!["build", "-o", "program"];
        arguments.extend(profile);
        self.compiler_in("compare", &arguments).assert_exit_code(0);
        let output = Command::new(self.directory.join("compare/program"))
            .output()
            .expect("the built program starts");
        (
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stdout).into_owned(),
            String::from_utf8_lossy(&output.stderr).into_owned(),
        )
    }

    fn with_fake_registry(self) -> Self {
        Self::copy_tree(
            &Path::new(Self::FIXTURES).join("registry"),
            &self.directory.join("registry"),
        );
        let config = format!(
            "[source.crates-io]\nreplace-with = \"fixtures\"\n\n[source.fixtures]\ndirectory = \"{}\"\n",
            self.directory.join("registry").display()
        );
        self.with_file("cargo-home/config.toml", &config)
            .with_file(&Language::project_file_name(), "(defproject demo)\n")
            .with_file(
                &format!("src/main.{}", Language::EXTENSION),
                "(defn main ()\n  (println \"hi\"))\n",
            )
    }

    fn compiler_with_registry(&self, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.env("CARGO_HOME", self.directory.join("cargo-home"));
        Outcome::of(&mut command)
    }

    fn compiler_with_translating_cargo(&self, arguments: &[&str]) -> Outcome {
        self.compiler_with_fake_cargo(Self::TRANSLATING_CARGO, arguments)
    }

    fn compiler_with_fake_cargo(&self, script: &str, arguments: &[&str]) -> Outcome {
        let fake_cargo = self.directory.join("translating-bin/cargo");
        fs::create_dir_all(fake_cargo.parent().expect("the fake cargo has a directory"))
            .expect("the sandbox accepts directories");
        fs::write(&fake_cargo, script).expect("the sandbox accepts files");
        fs::set_permissions(&fake_cargo, fs::Permissions::from_mode(Self::EXECUTABLE))
            .expect("the sandbox sets permissions");
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.env("PATH", self.directory.join("translating-bin"));
        Outcome::of(&mut command)
    }

    fn project_file_text(&self) -> String {
        fs::read_to_string(self.directory.join(Language::project_file_name()))
            .expect("the project file is readable")
    }

    fn check_fixture(directory: &str) -> Outcome {
        let mut command = Command::new(Self::COMPILER);
        command
            .arg("check")
            .current_dir(Path::new(Self::FIXTURES).join(directory));
        Self::isolated(&mut command, &Self::unsandboxed_cache());
        Outcome::of(&mut command)
    }

    fn git(&self, working_directory: &str, arguments: &[&str]) -> String {
        let output = Command::new("git")
            .args(arguments)
            .current_dir(self.directory.join(working_directory))
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "Fixture Author")
            .env("GIT_AUTHOR_EMAIL", "author@example.com")
            .env("GIT_COMMITTER_NAME", "Fixture Author")
            .env("GIT_COMMITTER_EMAIL", "author@example.com")
            .env("GIT_AUTHOR_DATE", Self::FIXTURE_COMMIT_DATE)
            .env("GIT_COMMITTER_DATE", Self::FIXTURE_COMMIT_DATE)
            .output()
            .expect("git starts");
        assert!(
            output.status.success(),
            "git {arguments:?} fails: {output:?}"
        );
        String::from_utf8(output.stdout)
            .expect("git prints text")
            .trim()
            .to_string()
    }

    fn with_git_library(self, commit_override: Option<&str>) -> (Self, String) {
        let sandbox = self.with_fixture_tree("libraries");
        let commit = sandbox.git_repository("keymap");
        let project = format!(
            "(defproject app (libraries (keymap :git \"../keymap.git\" :rev \"{}\")))\n",
            commit_override.unwrap_or(&commit)
        );
        let sandbox = sandbox.with_file(
            &format!("git-app/{}", Language::project_file_name()),
            &project,
        );
        (sandbox, commit)
    }

    fn git_repository(&self, library: &str) -> String {
        let source = format!("{library}-source");
        Self::copy_tree(&self.directory.join(library), &self.directory.join(&source));
        if library == Self::LINKED_LIBRARY {
            std::os::unix::fs::symlink("..", self.directory.join(&source).join("outer"))
                .expect("the sandbox accepts symbolic links");
        }
        if library == Self::LINKED_MODULE {
            std::os::unix::fs::symlink(
                Self::OUTSIDE_FROM_STORE,
                self.directory.join(&source).join("src/other.knv"),
            )
            .expect("the sandbox accepts symbolic links");
        }
        self.git(&source, &["init", "--quiet"]);
        self.git(&source, &["add", "--all"]);
        self.git(
            &source,
            &["commit", "--quiet", "--message", "Add the library"],
        );
        let commit = self.git(&source, &["rev-parse", "HEAD"]);
        let bare = format!("{library}.git");
        self.git(".", &["clone", "--quiet", "--bare", &source, &bare]);
        commit
    }

    fn with_one_git_library(self, library: &str, url: &str) -> Self {
        self.with_fixture_tree("libraries")
            .with_one_git_library_from_tree(library, url)
    }

    fn with_one_git_library_from_tree(self, library: &str, url: &str) -> Self {
        let commit = self.git_repository(library);
        let project =
            format!("(defproject app (libraries ({library} :git \"{url}\" :rev \"{commit}\")))\n");
        self.with_file(
            &format!("git-app/{}", Language::project_file_name()),
            &project,
        )
    }

    fn with_looping_git_library(self) -> Self {
        self.with_file(
            &format!("looping/{}", Language::project_file_name()),
            "(defproject looping)\n",
        )
        .with_file("looping/src/lib.knv", LOOPING_LIBRARY_ROOT)
        .with_file("looping/src/shapes/loops.knv", LOOP_SHAPE)
        .with_one_git_library_from_tree("looping", "../looping.git")
    }

    fn without_git_messages(stderr: &str) -> String {
        stderr
            .lines()
            .map(|line| {
                if line.contains(Self::GIT_MESSAGE) {
                    Self::MASKED_GIT_MESSAGE
                } else {
                    line
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    fn git_store(&self) -> PathBuf {
        self.directory
            .join(Self::CACHE_DIRECTORY)
            .join(Language::NAME)
            .join("git")
    }

    fn masked(&self, text: &str) -> String {
        let canonical = fs::canonicalize(&self.directory).expect("the sandbox resolves");
        [canonical, self.directory.clone()]
            .iter()
            .fold(text.to_string(), |masked, spelling| {
                masked.replace(&spelling.display().to_string(), Self::SANDBOX_MASK)
            })
    }

    fn compiler_with_fake_git(&self, ssh_command: Option<&str>) -> Outcome {
        let mut command = self.compiler_with_git_script(Self::FAKE_GIT, &["check"]);
        if let Some(ssh_command) = ssh_command {
            command.env("GIT_SSH_COMMAND", ssh_command);
        }
        Outcome::of(&mut command)
    }

    fn compiler_with_silent_git(&self, arguments: &[&str]) -> Outcome {
        let script = format!("#!/bin/sh\nexec {} 30\n", Self::sleep_command().display());
        Outcome::of(&mut self.compiler_with_git_script(&script, arguments))
    }

    fn check_with_a_lingering_git_child(&self) -> (Child, PathBuf) {
        let pid_file = self.directory.join("lingering.pid");
        let script = format!(
            "#!/bin/sh\n{} 30 &\necho $! > {}\nwait\n",
            Self::sleep_command().display(),
            pid_file.display()
        );
        let compiler = self
            .compiler_with_git_script(&script, &["check"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("the compiler starts");
        (compiler, pid_file)
    }

    fn check_ignoring_hangups_from_its_git(&self) -> Outcome {
        let script = format!(
            "#!/bin/sh\nkill -HUP $PPID\nexec {} \"$@\"\n",
            Self::command_on_path("git").display()
        );
        let mut command = self.compiler_with_git_script(&script, &["check"]);
        unsafe {
            command.pre_exec(|| {
                libc::signal(libc::SIGHUP, libc::SIG_IGN);
                Ok(())
            })
        };
        Outcome::of(&mut command)
    }

    fn sleep_command() -> PathBuf {
        Self::command_on_path("sleep")
    }

    fn command_on_path(name: &str) -> PathBuf {
        env::split_paths(&env::var_os("PATH").expect("the tests have a PATH"))
            .map(|directory| directory.join(name))
            .find(|command| command.is_file())
            .unwrap_or_else(|| panic!("`{name}` is on the PATH"))
    }

    fn process_written_to(pid_file: &Path) -> libc::pid_t {
        let deadline = Instant::now() + Self::INPUT_PATIENCE;
        while Instant::now() < deadline {
            let written = fs::read_to_string(pid_file).unwrap_or_default();
            if let Ok(process) = written.trim().parse() {
                return process;
            }
            thread::sleep(Self::PROCESS_POLL);
        }
        panic!("the fake git writes its child's id");
    }

    fn terminate(process: &Child) {
        let process = libc::pid_t::try_from(process.id()).expect("a process id fits a `pid_t`");
        unsafe { libc::kill(process, libc::SIGTERM) };
    }

    fn compiler_with_git_script(&self, script: &str, arguments: &[&str]) -> Command {
        let fake_git = self.directory.join("fake-bin/git");
        fs::create_dir_all(fake_git.parent().expect("the fake git has a directory"))
            .expect("the sandbox accepts directories");
        fs::write(&fake_git, script).expect("the sandbox accepts files");
        fs::set_permissions(&fake_git, fs::Permissions::from_mode(Self::EXECUTABLE))
            .expect("the sandbox sets permissions");
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command
            .current_dir(self.directory.join("git-app"))
            .env("PATH", self.directory.join("fake-bin"))
            .env_remove("GIT_SSH_COMMAND");
        command
    }

    fn compiler_with_path(&self, path_directory: &str, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.env("PATH", self.directory.join(path_directory));
        Outcome::of(&mut command)
    }

    fn compiler_with_temporary_directory(&self, directory: &str, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.env(
            Self::TEMPORARY_DIRECTORY_VARIABLE,
            self.directory.join(directory),
        );
        Outcome::of(&mut command)
    }

    fn compiler_with_rustfmt_time_limit(
        &self,
        time_limit: Duration,
        arguments: &[&str],
    ) -> Outcome {
        self.compiler_with_rustfmt_time_limit_value(&time_limit.as_millis().to_string(), arguments)
    }

    fn compiler_with_rustfmt_time_limit_value(&self, value: &str, arguments: &[&str]) -> Outcome {
        let mut command = self.command(Path::new(Self::COMPILER), arguments);
        command.env(EmittedFormatting::time_limit_variable(), value);
        Outcome::of(&mut command)
    }

    fn built_path(program: &str) -> PathBuf {
        Self::build_directory().join(program)
    }

    fn build_directory() -> PathBuf {
        Path::new(Self::BUILD_PARENT).join(Language::NAME)
    }

    fn built_program(&self, relative_path: impl AsRef<Path>) -> Outcome {
        Outcome::of(&mut self.command(&self.directory.join(relative_path), &[]))
    }

    fn outside_build_path(&self, working_directory: &str, built_path: &str) -> PathBuf {
        let sandbox = fs::canonicalize(&self.directory).expect("the sandbox directory resolves");
        let sandbox_without_root: PathBuf = sandbox
            .components()
            .filter(|component| matches!(component, Component::Normal(_)))
            .collect();
        Path::new(working_directory)
            .join(Self::BUILD_PARENT)
            .join(format!("{}-outside", Language::NAME))
            .join(sandbox_without_root)
            .join(built_path)
    }

    fn built_program_read_for_one_line(&self, relative_path: impl AsRef<Path>) -> Outcome {
        let mut child = self
            .command(&self.directory.join(relative_path), &[])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the built program starts");
        let mut first_line = String::new();
        BufReader::new(child.stdout.take().expect("stdout is piped"))
            .read_line(&mut first_line)
            .expect("the program prints a line");
        let output = child
            .wait_with_output()
            .expect("the program finishes after its reader closes");
        Outcome {
            output: Output {
                stdout: first_line.into_bytes(),
                ..output
            },
        }
    }

    fn built_program_output_before_its_input(
        &self,
        relative_path: impl AsRef<Path>,
        input: &str,
    ) -> String {
        let mut child = self
            .command(&self.directory.join(relative_path), &[])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .expect("the built program starts");
        let mut stdout = child.stdout.take().expect("stdout is piped");
        let (sender, shown) = mpsc::channel();
        let reader = std::thread::spawn(move || TerminalScreen::forward(&mut stdout, &sender));
        let before_input = shown.recv_timeout(Self::INPUT_PATIENCE).unwrap_or_default();
        ChildInput::taken_from(&mut child).offer(input.as_bytes());
        child.wait().expect("the program finishes");
        reader.join().expect("stdout is read");
        String::from_utf8(before_input).expect("the program prints UTF-8")
    }

    fn built_program_reading_its_directory(&self, relative_path: impl AsRef<Path>) -> Outcome {
        let directory = fs::File::open(&self.directory).expect("the sandbox directory opens");
        Outcome::of(
            self.command(&self.directory.join(relative_path), &[])
                .stdin(Stdio::from(directory)),
        )
    }

    fn compiler_with_colors(&self, environment: &[(&str, &str)], arguments: &[&str]) -> Outcome {
        Outcome::of(&mut self.color_command(Path::new(Self::COMPILER), environment, arguments))
    }

    fn compiler_on_a_terminal(&self, environment: &[(&str, &str)], arguments: &[&str]) -> Outcome {
        let recorded = Self::recorded_arguments(arguments);
        let recorded: Vec<&str> = recorded.iter().map(String::as_str).collect();
        Outcome::of(&mut self.color_command(
            Path::new(Self::TERMINAL_RECORDER),
            environment,
            &recorded,
        ))
    }

    #[cfg(target_os = "linux")]
    fn recorded_arguments(arguments: &[&str]) -> Vec<String> {
        let command_line = Self::compiler_command_line(arguments);
        vec!["-qec".to_string(), command_line, "/dev/null".to_string()]
    }

    #[cfg(target_os = "macos")]
    fn recorded_arguments(arguments: &[&str]) -> Vec<String> {
        let command_line = Self::compiler_command_line(arguments);
        ["-q", "/dev/null", "sh", "-c", &command_line]
            .iter()
            .map(|argument| argument.to_string())
            .collect()
    }

    fn compiler_command_line(arguments: &[&str]) -> String {
        let words: Vec<&str> = [Self::COMPILER].iter().chain(arguments).copied().collect();
        words.join(" ")
    }

    fn written_file(&self, name: &str) -> String {
        fs::read_to_string(self.directory.join(name)).expect("the command wrote the file")
    }

    fn color_command(
        &self,
        program: &Path,
        environment: &[(&str, &str)],
        arguments: &[&str],
    ) -> Command {
        let mut command = self.command(program, arguments);
        for variable in Self::COLOR_VARIABLES {
            command.env_remove(variable);
        }
        command.envs(environment.iter().copied());
        command
    }

    fn command(&self, program: &Path, arguments: &[&str]) -> Command {
        let mut command = Command::new(program);
        command.args(arguments).current_dir(&self.directory);
        Self::isolated(&mut command, &self.directory.join(Self::CACHE_DIRECTORY));
        command
    }

    fn isolated(command: &mut Command, cache: &Path) {
        command
            .env(Self::CACHE_HOME_VARIABLE, cache)
            .env_remove(Self::CARGO_TARGET_VARIABLE)
            .env_remove(Self::CARGO_BUILD_TARGET_VARIABLE);
    }

    fn unsandboxed_cache() -> PathBuf {
        std::env::temp_dir().join(format!(
            "{}-cli-{}-unsandboxed-cache",
            Language::NAME,
            std::process::id()
        ))
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.directory).ok();
    }
}

struct Outcome {
    output: Output,
}

enum Keys<'a> {
    AtPrompt(&'a str),
    AtPromptAfter(&'a str, &'a str),
    AfterOutput(&'a str, &'a str),
    BytesAtPrompt(&'a [u8]),
}

impl Keys<'_> {
    const END_OF_INPUT: &'static str = "\u{4}";
    const INTERRUPT: &'static str = "\u{3}";
    const LEFT: &'static str = "\u{1b}[D";
    const PASTE_START: &'static str = "\u{1b}[200~";
    const PASTE_END: &'static str = "\u{1b}[201~";
}

struct RenderedScreen {
    rows: Vec<Vec<char>>,
    row: usize,
    column: usize,
}

impl RenderedScreen {
    const ESCAPE: char = '\u{1b}';

    fn of(session: &str) -> String {
        let mut screen = Self {
            rows: vec![Vec::new()],
            row: 0,
            column: 0,
        };
        let mut characters = session.chars();
        while let Some(character) = characters.next() {
            screen.apply(character, &mut characters);
        }
        screen.text()
    }

    fn apply(&mut self, character: char, rest: &mut std::str::Chars) {
        match character {
            Self::ESCAPE => self.apply_sequence(rest),
            '\r' => self.column = 0,
            '\n' => self.move_down(),
            _ => self.write(character),
        }
    }

    fn apply_sequence(&mut self, rest: &mut std::str::Chars) {
        rest.next();
        let mut parameters = String::new();
        for character in rest.by_ref() {
            if character.is_ascii_alphabetic() {
                return self.apply_final(character, parameters.parse().unwrap_or(1));
            }
            parameters.push(character);
        }
    }

    fn apply_final(&mut self, last: char, count: usize) {
        match last {
            'A' => self.row = self.row.saturating_sub(count),
            'C' => self.column += count,
            'D' => self.column = self.column.saturating_sub(count),
            'K' => self.rows[self.row].truncate(self.column),
            _ => {}
        }
    }

    fn move_down(&mut self) {
        self.row += 1;
        if self.row == self.rows.len() {
            self.rows.push(Vec::new());
        }
    }

    fn write(&mut self, character: char) {
        let row = &mut self.rows[self.row];
        if row.len() <= self.column {
            row.resize(self.column, ' ');
            row.push(character);
        } else {
            row[self.column] = character;
        }
        self.column += 1;
    }

    fn text(&self) -> String {
        let rows: Vec<String> = self.rows.iter().map(|row| row.iter().collect()).collect();
        rows.join("\n")
    }
}

struct TerminalScreen {
    updates: Receiver<Vec<u8>>,
    shown: Vec<u8>,
    seen: usize,
}

impl TerminalScreen {
    const PROMPT_READY: &str = "\u{1b}[?2004h";
    const PATIENCE: Duration = Duration::from_secs(60);
    const CHUNK: usize = 4096;

    fn new(updates: Receiver<Vec<u8>>) -> Self {
        Self {
            updates,
            shown: Vec::new(),
            seen: 0,
        }
    }

    fn forward(stream: &mut impl std::io::Read, sender: &Sender<Vec<u8>>) -> Vec<u8> {
        let mut everything = Vec::new();
        let mut chunk = [0; Self::CHUNK];
        while let Ok(read @ 1..) = stream.read(&mut chunk) {
            everything.extend_from_slice(&chunk[..read]);
            sender.send(chunk[..read].to_vec()).ok();
        }
        everything
    }

    fn type_keys(&mut self, keys: &Keys, keyboard: &mut impl std::io::Write) -> Result<(), String> {
        let keys = match keys {
            Keys::AtPrompt(keys) => keys.as_bytes(),
            Keys::AtPromptAfter(output, keys) => {
                self.wait_for(output)?;
                keys.as_bytes()
            }
            Keys::AfterOutput(output, keys) => {
                self.wait_for(output)?;
                Self::press(keys.as_bytes(), keyboard);
                return Ok(());
            }
            Keys::BytesAtPrompt(bytes) => bytes,
        };
        self.wait_for(Self::PROMPT_READY)?;
        Self::press(keys, keyboard);
        Ok(())
    }

    fn press(keys: &[u8], keyboard: &mut impl std::io::Write) {
        keyboard
            .write_all(keys)
            .and_then(|()| keyboard.flush())
            .expect("the terminal recorder reads its input");
    }

    fn wait_for(&mut self, awaited: &str) -> Result<(), String> {
        while self.end_of_next(awaited).is_none() {
            let update = self.updates.recv_timeout(Self::PATIENCE).map_err(|_| {
                format!(
                    "the terminal never showed {awaited:?}: {:?}",
                    String::from_utf8_lossy(&self.shown)
                )
            })?;
            self.shown.extend(update);
        }
        self.seen = self
            .end_of_next(awaited)
            .expect("the awaited text was shown");
        Ok(())
    }

    fn end_of_next(&self, awaited: &str) -> Option<usize> {
        let awaited = awaited.as_bytes();
        self.shown[self.seen..]
            .windows(awaited.len())
            .position(|window| window == awaited)
            .map(|start| self.seen + start + awaited.len())
    }
}

impl Outcome {
    const PANIC_EXIT_CODE: i32 = 101;
    const PANIC_TEXT: &str = "panicked";

    const SIGABRT: i32 = 6;
    const SIGPIPE: i32 = 13;
    const ESCAPE: &str = "\u{1b}[";

    fn of(command: &mut Command) -> Self {
        let output = command
            .output()
            .unwrap_or_else(|error| panic!("cannot start {command:?}: {error}"));
        Self { output }
    }

    fn assert_no_panic(&self) {
        assert_ne!(self.output.status.code(), Some(Self::PANIC_EXIT_CODE));
        assert!(!self.stderr().contains(Self::PANIC_TEXT));
    }

    fn assert_exit_code(&self, expected: i32) -> &Self {
        assert_eq!(
            self.output.status.code(),
            Some(expected),
            "stdout:\n{}\nstderr:\n{}",
            self.stdout(),
            self.stderr()
        );
        self
    }

    fn assert_killed_by(&self, signal: i32) -> &Self {
        assert_eq!(
            self.output.status.signal(),
            Some(signal),
            "status: {}\nstdout:\n{}\nstderr:\n{}",
            self.output.status,
            self.stdout(),
            self.stderr()
        );
        self
    }

    fn assert_quiet_stop(&self) -> &Self {
        let status = self.output.status;
        assert!(
            status.code() == Some(0) || status.signal() == Some(Self::SIGPIPE),
            "status: {status}\nstderr:\n{}",
            self.stderr()
        );
        assert!(!self.stderr().contains("panicked"), "{}", self.stderr());
        self
    }

    fn assert_silent_success(&self) -> &Self {
        self.assert_exit_code(0);
        assert_eq!(self.stderr(), "");
        self
    }

    fn transcript(&self) -> String {
        format!(
            "exit code: {:?}\n--- stdout\n{}--- stderr\n{}",
            self.output.status.code(),
            self.stdout(),
            self.stderr()
        )
    }

    fn stdout(&self) -> String {
        String::from_utf8_lossy(&self.output.stdout).into_owned()
    }

    fn stdout_is_colored(&self) -> bool {
        self.stdout().contains(Self::ESCAPE)
    }

    fn stderr_is_colored(&self) -> bool {
        self.stderr().contains(Self::ESCAPE)
    }

    fn stderr(&self) -> String {
        String::from_utf8_lossy(&self.output.stderr).into_owned()
    }

    fn counter_report(&self) -> Map<String, Value> {
        let stderr = self.stderr();
        let last_line = stderr
            .lines()
            .last()
            .expect("the counters follow the command");
        serde_json::from_str(last_line).expect("the last line is one JSON object")
    }

    fn json_replies(&self) -> Vec<Value> {
        self.stdout()
            .lines()
            .map(|line| serde_json::from_str(line).expect("each line is one JSON object"))
            .collect()
    }

    fn stage_work(&self) -> Map<String, Value> {
        self.counter_report()
            .into_iter()
            .filter(|(key, _)| !key.starts_with("allocator."))
            .collect()
    }

    fn work_beyond(&self, baseline: &Outcome) -> Value {
        let baseline = baseline.stage_work();
        self.stage_work()
            .into_iter()
            .map(|(key, count)| {
                let added = Self::count_of(&count) - Self::count_of(&baseline[key.as_str()]);
                (key, Value::from(added))
            })
            .collect()
    }

    fn count_of(count: &Value) -> i64 {
        count.as_i64().expect("each work count is a whole number")
    }
}

#[test]
fn help_lists_every_command() {
    let sandbox = Sandbox::admitted("help");
    let help = sandbox.compiler(&["--help"]);
    insta::assert_snapshot!(help.assert_exit_code(0).stdout());
}

#[test]
fn no_command_runs_piped_inputs_as_repl_does() {
    let sandbox = Sandbox::admitted("no_command");
    let bare = sandbox.compiler_reading(PROMPT_DEFINITIONS, &[]);
    let repl = sandbox.compiler_reading(PROMPT_DEFINITIONS, &["repl"]);
    assert_eq!(bare.transcript(), repl.transcript());
}

#[test]
fn no_command_takes_the_global_color_argument() {
    let sandbox = Sandbox::admitted("no_command_color");
    let bare = sandbox.compiler_reading(PROMPT_DEFINITIONS, &["--color", "never"]);
    let repl = sandbox.compiler_reading(PROMPT_DEFINITIONS, &["repl"]);
    assert_eq!(bare.transcript(), repl.transcript());
}

#[test]
fn counters_flag_prints_one_json_object_after_the_command() {
    let sandbox = Sandbox::admitted("counters").with_file("arithmetic.knv", ARITHMETIC);
    let plain = sandbox.compiler(&["emit", "arithmetic.knv"]);
    let counted = sandbox.compiler(&["--counters", "emit", "arithmetic.knv"]);
    assert_eq!(counted.assert_exit_code(0).stdout(), plain.stdout());
    let stderr = counted.stderr();
    let last_line = stderr
        .lines()
        .last()
        .expect("the counters follow the command");
    let report: serde_json::Value = serde_json::from_str(last_line).expect("the last line is JSON");
    assert!(report.is_object(), "{last_line}");
    #[cfg(not(feature = "counters"))]
    assert!(
        report
            .as_object()
            .is_some_and(|counters| !counters.keys().any(|key| key.starts_with("allocator."))),
        "{last_line}"
    );
}

#[test]
fn counters_flag_stays_out_of_the_help() {
    let sandbox = Sandbox::admitted("counters-help");
    let help = sandbox.compiler(&["--help"]);
    assert!(!help.assert_exit_code(0).stdout().contains("--counters"));
}

#[test]
fn counters_flag_counts_a_program_small_enough_to_count_by_hand() {
    let sandbox = Sandbox::admitted("counters-by-hand")
        .with_file("empty.knv", EMPTY_MAIN)
        .with_file("branch.knv", ONE_BRANCH);
    let empty = sandbox.compiler(&["--counters", "emit", "empty.knv"]);
    let branch = sandbox.compiler(&["--counters", "emit", "branch.knv"]);
    assert_eq!(
        branch
            .assert_exit_code(0)
            .work_beyond(empty.assert_exit_code(0)),
        json!({
            "expand.lowered_forms": 3,
            "check.inferred_expressions": 3,
            "emit.emitted_expressions": 2,
            "build.scanned_tokens": 8,
        })
    );
}

#[test]
fn counters_flag_prints_no_build_work_when_rustfmt_fails() {
    let sandbox = Sandbox::admitted("counters-unformatted")
        .with_file("branch.knv", ONE_BRANCH)
        .with_executable("tools/rustfmt", FAILING_RUSTFMT);
    let emit = sandbox.compiler_with_path("tools", &["--counters", "emit", "branch.knv"]);
    let work = emit.assert_exit_code(0).stage_work();
    assert_eq!(
        work.keys().map(String::as_str).collect::<Vec<_>>(),
        [
            "check.inferred_expressions",
            "emit.emitted_expressions",
            "expand.lowered_forms"
        ]
    );
}

#[test]
fn counters_flag_prints_the_work_of_each_stage_that_ran() {
    let sandbox = Sandbox::admitted("counters-stages").with_file("arithmetic.knv", ARITHMETIC);
    let emit = ["--counters", "emit", "arithmetic.knv"];
    let emitted = sandbox.compiler(&emit).assert_exit_code(0).stage_work();
    for key in STAGE_WORK_KEYS {
        assert!(
            emitted[key].as_u64().is_some_and(|count| count > 0),
            "{key} in {emitted:?}"
        );
    }
    let checked = sandbox
        .compiler(&["--counters", "check", "arithmetic.knv"])
        .assert_exit_code(0)
        .stage_work();
    assert_eq!(
        checked.keys().map(String::as_str).collect::<Vec<_>>(),
        ["check.inferred_expressions", "expand.lowered_forms"]
    );
    assert_eq!(sandbox.compiler(&emit).stage_work(), emitted);
}

#[test]
fn unknown_command_is_a_usage_error() {
    let sandbox = Sandbox::admitted("unknown_command");
    sandbox.compiler(&["compile"]).assert_exit_code(2);
}

#[test]
fn unreadable_file_is_a_usage_error() {
    let sandbox = Sandbox::admitted("unreadable_file");
    let check = sandbox.compiler(&["check", "missing.knv"]);
    assert!(
        check
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot read `missing.knv`")
    );
}

#[test]
fn fmt_rewrites_a_file_in_place_and_prints_nothing() {
    let sandbox = Sandbox::admitted("fmt_rewrites").with_file("twice.knv", UNFORMATTED);
    let formatted = sandbox.compiler(&["fmt", "twice.knv"]);
    formatted.assert_silent_success();
    assert_eq!(
        (formatted.stdout(), sandbox.contents("twice.knv")),
        (String::new(), FORMATTED.to_string())
    );
}

#[test]
fn fmt_check_prints_each_file_that_would_change_and_writes_nothing() {
    let sandbox = Sandbox::admitted("fmt_check_changes")
        .with_file("twice.knv", UNFORMATTED)
        .with_file("done.knv", FORMATTED);
    let check = sandbox.compiler(&["fmt", "--check", "twice.knv", "done.knv"]);
    check.assert_exit_code(1);
    assert_eq!(
        (check.stdout(), sandbox.contents("twice.knv")),
        ("twice.knv\n".to_string(), UNFORMATTED.to_string())
    );
}

#[test]
fn fmt_check_lists_a_file_whose_docstring_code_is_not_laid_out() {
    let sandbox = Sandbox::admitted("fmt_check_docstring_code").with_file(
        "twice.knv",
        "(defn twice (x)\n  \"Doubles.\n\n  (twice   3)\n  => 6\"\n  (* 2 x))\n",
    );
    let check = sandbox.compiler(&["fmt", "--check", "twice.knv"]);
    check.assert_exit_code(1);
    assert_eq!(check.stdout(), "twice.knv\n");
}

#[test]
fn fmt_check_warns_of_docstring_code_that_does_not_read_and_still_exits_0() {
    let sandbox = Sandbox::admitted("fmt_check_unreadable_docstring_code").with_file(
        "twice.knv",
        "(defn twice (x)\n  \"Doubles.\n\n  (twice   3\n  => 6\"\n  (* 2 x))\n",
    );
    let check = sandbox.compiler(&["fmt", "--check", "twice.knv"]);
    check.assert_exit_code(0);
    assert!(check.stderr().contains("warning[L0109]"));
}

#[test]
fn fmt_check_exits_0_when_every_file_is_formatted() {
    let sandbox = Sandbox::admitted("fmt_check_formatted").with_file("done.knv", FORMATTED);
    let check = sandbox.compiler(&["fmt", "--check", "done.knv"]);
    check.assert_silent_success();
    assert_eq!(check.stdout(), "");
}

#[test]
fn fmt_reads_standard_input_and_writes_the_formatted_text() {
    let sandbox = Sandbox::admitted("fmt_standard_input");
    let formatted = sandbox.compiler_reading(UNFORMATTED, &["fmt", "-"]);
    formatted.assert_silent_success();
    assert_eq!(formatted.stdout(), FORMATTED);
}

#[test]
fn fmt_of_standard_input_refuses_under_an_older_compiler() {
    let sandbox = Sandbox::with_recorded_version("fmt_standard_input_older", NEWER_VERSION)
        .with_file(
            "demo-app/project.knv",
            &format!("(defproject demo-app :knave \"{NEWER_VERSION}\" :newkey \"x\")\n"),
        );
    let formatted = sandbox.compiler_reading_in("demo-app", UNFORMATTED, &["fmt", "-"]);
    let stderr = formatted.assert_exit_code(1).stderr();
    assert_eq!(
        stderr.matches(COMPILER_TOO_OLD_ERROR).count(),
        1,
        "{stderr}"
    );
    assert!(!stderr.contains("cannot load the project"), "{stderr}");
    assert_eq!(formatted.stdout(), "");
}

#[test]
fn fmt_refuses_an_older_compiler_before_it_writes_another_project() {
    let unformatted_project = format!(
        "(defproject first :description \"{}\")\n",
        "a description long enough that fmt lays out one key per line"
    );
    let sandbox = Sandbox::admitted("fmt_older_second_project")
        .with_file("first/project.knv", &unformatted_project)
        .with_file(
            "second/project.knv",
            &format!("(defproject second :knave \"{NEWER_VERSION}\")\n"),
        );
    let stderr = sandbox
        .compiler(&["fmt", "first", "second"])
        .assert_exit_code(1)
        .stderr();
    assert_eq!(
        stderr.matches(COMPILER_TOO_OLD_ERROR).count(),
        1,
        "{stderr}"
    );
    assert_eq!(sandbox.contents("first/project.knv"), unformatted_project);
}

#[test]
fn fmt_of_standard_input_reads_shapes_from_modules_beside_its_stdin_path() {
    let sandbox =
        Sandbox::admitted("fmt_standard_input_shapes").with_file("shapes/loops.knv", LOOP_SHAPE);
    let formatted = sandbox.compiler_reading(
        LOOP_CALL,
        &["fmt", "--stdin-path", "programs/main.knv", "-"],
    );
    formatted.assert_silent_success();
    assert_eq!(formatted.stdout(), LOOP_CALL_SHAPED);
}

#[test]
fn fmt_lays_out_a_test_file_by_a_shape_in_the_project_source() {
    let sandbox = Sandbox::admitted("fmt_test_file_shapes")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/shapes/loops.knv", LOOP_SHAPE)
        .with_file("tests/loops-test.knv", LOOP_CALL);
    sandbox
        .compiler(&["fmt", "tests/loops-test.knv"])
        .assert_silent_success();
    assert_eq!(sandbox.contents("tests/loops-test.knv"), LOOP_CALL_SHAPED);
}

#[test]
fn fmt_lays_out_a_task_file_by_a_shape_in_the_project_source() {
    let sandbox = Sandbox::admitted("fmt_task_file_shapes")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/shapes/loops.knv", LOOP_SHAPE)
        .with_file("tasks/demo/loops.knv", LOOP_CALL);
    sandbox
        .compiler(&["fmt", "tasks/demo/loops.knv"])
        .assert_silent_success();
    assert_eq!(sandbox.contents("tasks/demo/loops.knv"), LOOP_CALL_SHAPED);
}

#[test]
fn fmt_lays_out_a_call_by_a_shape_in_a_library_of_the_project() {
    let sandbox = Sandbox::admitted("fmt_library_shapes")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (looping :path \"../looping\")))\n",
        )
        .with_file("app/src/main.knv", LOOPING_CALL)
        .with_file(
            &format!("looping/{}", Language::project_file_name()),
            "(defproject looping)\n",
        )
        .with_file("looping/src/lib.knv", LOOPING_LIBRARY_ROOT)
        .with_file("looping/src/shapes/loops.knv", LOOP_SHAPE);
    sandbox
        .compiler(&["fmt", "app/src/main.knv"])
        .assert_silent_success();
    assert_eq!(sandbox.contents("app/src/main.knv"), LOOPING_CALL_SHAPED);
}

#[test]
fn fmt_lays_out_a_call_by_a_shape_in_a_fetched_git_library() {
    let sandbox = Sandbox::admitted("fmt_git_library_shapes")
        .with_looping_git_library()
        .with_file("git-app/src/main.knv", LOOPING_CALL);
    sandbox
        .compiler_in("git-app", &["fmt", "src/main.knv"])
        .assert_silent_success();
    assert_eq!(
        sandbox.contents("git-app/src/main.knv"),
        LOOPING_CALL_SHAPED
    );
}

#[test]
fn fmt_check_lays_out_alike_by_a_git_library_with_an_empty_and_a_filled_git_store() {
    let sandbox = Sandbox::admitted("fmt_check_git_store")
        .with_looping_git_library()
        .with_file("git-app/src/main.knv", LOOPING_CALL_SHAPED);
    let store = sandbox.git_store();
    assert!(!store.exists());
    sandbox
        .compiler_in("git-app", &["fmt", "--check", "src/main.knv"])
        .assert_silent_success();
    assert_eq!(
        fs::read_dir(&store).expect("fmt fills the store").count(),
        1
    );
    sandbox
        .compiler_in("git-app", &["fmt", "--check", "src/main.knv"])
        .assert_silent_success();
}

#[test]
fn fmt_warns_once_and_lays_out_by_the_directory_search_when_a_git_library_cannot_be_fetched() {
    let project = format!(
        "(defproject app (libraries (grid :git \"../missing.git\" :rev \"{MISSING_COMMIT}\")))\n"
    );
    let sandbox = Sandbox::admitted("fmt_git_unfetchable")
        .with_file(&Language::project_file_name(), &project)
        .with_file("src/shapes/loops.knv", LOOP_SHAPE)
        .with_file("src/main.knv", LOOP_CALL)
        .with_file("src/other.knv", LOOP_CALL);
    let fmt = sandbox.compiler(&["fmt", "src/main.knv", "src/other.knv"]);
    let stderr = fmt.assert_exit_code(0).stderr();
    insta::assert_snapshot!(Sandbox::without_git_messages(&stderr));
    assert_eq!(sandbox.contents("src/main.knv"), LOOP_CALL_SHAPED);
    assert_eq!(sandbox.contents("src/other.knv"), LOOP_CALL_SHAPED);
}

#[test]
fn fmt_with_a_git_library_at_an_unreachable_host_finishes_at_once() {
    let project = format!(
        "(defproject app (libraries (grid :git \"{UNREACHABLE_REPOSITORY}\" :rev \"{MISSING_COMMIT}\")))\n"
    );
    let sandbox = Sandbox::admitted("fmt_git_unreachable")
        .with_file(&Language::project_file_name(), &project)
        .with_file("src/main.knv", LOOP_CALL);
    let started = Instant::now();
    let fmt = sandbox.compiler(&["fmt", "src/main.knv"]);
    assert!(started.elapsed() < Sandbox::INPUT_PATIENCE);
    assert!(fmt.assert_exit_code(0).stderr().starts_with("warning: "));
}

#[test]
fn fmt_in_a_project_warns_of_a_module_that_the_compiler_cannot_reach() {
    let sandbox = Sandbox::admitted("fmt_project_parent_shapes")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("shapes/loops.knv", LOOP_SHAPE)
        .with_file("scripts/loops.knv", LOOP_CALL);
    let fmt = sandbox.compiler(&["fmt", "scripts/loops.knv"]);
    fmt.assert_exit_code(0);
    assert!(fmt.stderr().contains("warning[L0263]"), "{}", fmt.stderr());
    assert_eq!(sandbox.contents("scripts/loops.knv"), LOOP_CALL_AS_CALL);
}

#[test]
fn fmt_lays_out_by_a_library_that_hides_a_local_module() {
    let sandbox = Sandbox::admitted("fmt_library_hides_local")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (looping :path \"../looping\")))\n",
        )
        .with_file("app/src/main.knv", LOOPING_CALL)
        .with_file("app/src/looping.knv", HEADLESS_LOOP_SHAPE)
        .with_file(
            &format!("looping/{}", Language::project_file_name()),
            "(defproject looping)\n",
        )
        .with_file("looping/src/lib.knv", LOOPING_LIBRARY_ROOT)
        .with_file("looping/src/shapes/loops.knv", LOOP_SHAPE);
    sandbox
        .compiler(&["fmt", "app/src/main.knv"])
        .assert_silent_success();
    assert_eq!(sandbox.contents("app/src/main.knv"), LOOPING_CALL_SHAPED);
}

#[test]
fn fmt_in_a_project_whose_libraries_cannot_load_warns_and_lays_out_by_the_directory_search() {
    let sandbox = Sandbox::admitted("fmt_unloadable_project")
        .with_file(
            &Language::project_file_name(),
            "(defproject app (libraries (missing :path \"../missing\")))\n",
        )
        .with_file("src/shapes/loops.knv", LOOP_SHAPE)
        .with_file("src/main.knv", LOOP_CALL)
        .with_file("src/other.knv", LOOP_CALL);
    let fmt = sandbox.compiler(&["fmt", "src/main.knv", "src/other.knv"]);
    insta::assert_snapshot!(sandbox.masked(&fmt.assert_exit_code(0).transcript()));
    assert_eq!(sandbox.contents("src/main.knv"), LOOP_CALL_SHAPED);
}

#[test]
fn fmt_warns_once_of_a_module_that_two_files_use_and_lays_out_its_macros_as_calls() {
    let sandbox = Sandbox::admitted("fmt_missing_shape_module")
        .with_file("main.knv", LOOP_CALL)
        .with_file("other.knv", LOOP_CALL);
    let fmt = sandbox.compiler(&["fmt", "main.knv", "other.knv"]);
    insta::assert_snapshot!(sandbox.masked(&fmt.assert_exit_code(0).transcript()));
    assert_eq!(
        (sandbox.contents("main.knv"), sandbox.contents("other.knv")),
        (LOOP_CALL_AS_CALL.to_string(), LOOP_CALL_AS_CALL.to_string())
    );
}

#[test]
fn fmt_warns_of_a_missing_module_once_for_each_directory_that_searches_for_it() {
    let sandbox = Sandbox::admitted("fmt_missing_shape_module_two_directories")
        .with_file("first/main.knv", LOOP_CALL)
        .with_file("second/main.knv", LOOP_CALL);
    let fmt = sandbox.compiler(&["fmt", "first/main.knv", "second/main.knv"]);
    insta::assert_snapshot!(sandbox.masked(&fmt.assert_exit_code(0).transcript()));
}

#[test]
fn fmt_warns_once_of_a_module_that_a_source_file_and_a_test_file_use() {
    let sandbox = Sandbox::admitted("fmt_missing_shape_module_source_and_test")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/main.knv", LOOP_CALL)
        .with_file("tests/loops.knv", LOOP_CALL);
    let fmt = sandbox.compiler(&["fmt", "src/main.knv", "tests/loops.knv"]);
    insta::assert_snapshot!(sandbox.masked(&fmt.assert_exit_code(0).transcript()));
}

#[test]
fn fmt_prints_an_unknown_project_key_as_a_warning() {
    let sandbox = Sandbox::admitted("fmt_unknown_project_key_warning")
        .with_file(&Language::project_file_name(), PROJECT_WITH_UNKNOWN_KEY)
        .with_file("src/main.knv", FORMATTED);
    let fmt = sandbox.compiler(&["fmt", "src/main.knv"]);
    let stderr = fmt.assert_exit_code(0).stderr();
    assert!(stderr.contains("warning[L0704]"), "{stderr}");
    assert!(!stderr.contains("error["), "{stderr}");
}

#[test]
fn fmt_reports_an_unclosed_project_file_it_formats_once() {
    let sandbox = Sandbox::admitted("fmt_unclosed_project_file_once")
        .with_file(&Language::project_file_name(), "(defproject app\n")
        .with_file("src/main.knv", FORMATTED);
    let fmt = sandbox.compiler(&["fmt", "."]);
    let stderr = fmt.assert_exit_code(1).stderr();
    assert_eq!(
        stderr.matches("this list is never closed").count(),
        1,
        "{stderr}"
    );
    assert!(!stderr.ends_with("\n\n"), "{stderr}");
    insta::assert_snapshot!(sandbox.masked(&fmt.transcript()));
}

#[test]
fn fmt_reports_why_a_project_does_not_load_before_the_load_warning() {
    let sandbox = Sandbox::admitted("fmt_project_reason_first")
        .with_file(&Language::project_file_name(), "(defproject app\n")
        .with_file("app.knv", FORMATTED);
    let fmt = sandbox.compiler(&["fmt", "--check", "."]);
    let stderr = fmt.assert_exit_code(1).stderr();
    let reason = stderr
        .find("this list is never closed")
        .expect("the reason prints");
    let warning = stderr
        .find("cannot load the project")
        .expect("the warning prints");
    assert!(reason < warning, "{stderr}");
}

#[test]
fn fmt_warns_once_of_an_unreadable_project_file_it_formats_and_exits_0() {
    let sandbox =
        Sandbox::admitted("fmt_unreadable_project_file_once").with_file("src/main.knv", FORMATTED);
    fs::write(
        sandbox.directory.join(Language::project_file_name()),
        b"(defproject app)\n\xff\n",
    )
    .expect("the sandbox accepts a project file");
    let fmt = sandbox.compiler(&["fmt", "."]);
    let stderr = fmt.assert_exit_code(0).stderr();
    let unreadable = format!("warning: cannot read `./{}`", Language::project_file_name());
    assert_eq!(stderr.matches("cannot read").count(), 1, "{stderr}");
    assert!(
        stderr.lines().any(|line| line.starts_with(&unreadable)),
        "{stderr}"
    );
    assert!(!stderr.contains("error:"), "{stderr}");
}

#[test]
fn fmt_reports_an_unclosed_library_project_file_it_formats_once() {
    let sandbox = Sandbox::admitted("fmt_unclosed_library_project_file_once")
        .with_file(
            &Language::project_file_name(),
            "(defproject app (libraries (shapes :path \"shapes\")))\n",
        )
        .with_file(
            &format!("shapes/{}", Language::project_file_name()),
            "(defproject shapes\n",
        )
        .with_file("src/main.knv", FORMATTED);
    let fmt = sandbox.compiler(&["fmt", "."]);
    let stderr = fmt.assert_exit_code(1).stderr();
    assert_eq!(
        stderr.matches("this list is never closed").count(),
        1,
        "{stderr}"
    );
}

#[test]
fn fmt_of_a_project_file_that_reads_keeps_its_load_warning() {
    let sandbox = Sandbox::admitted("fmt_formatted_project_file_load_warning")
        .with_file(&Language::project_file_name(), PROJECT_WITH_UNKNOWN_KEY)
        .with_file("src/main.knv", FORMATTED);
    let fmt = sandbox.compiler(&["fmt", "."]);
    let stderr = fmt.assert_exit_code(0).stderr();
    assert_eq!(stderr.matches("warning[L0704]").count(), 1, "{stderr}");
}

#[test]
fn fmt_formats_every_source_file_under_a_directory() {
    let sandbox = Sandbox::admitted("fmt_directory")
        .with_file("project/twice.knv", UNFORMATTED)
        .with_file("project/nested/limit.knv", UNFORMATTED)
        .with_file("project/notes.txt", UNFORMATTED);
    sandbox
        .compiler(&["fmt", "project"])
        .assert_silent_success();
    assert_eq!(
        [
            sandbox.contents("project/twice.knv"),
            sandbox.contents("project/nested/limit.knv"),
            sandbox.contents("project/notes.txt"),
        ],
        [FORMATTED, FORMATTED, UNFORMATTED].map(String::from)
    );
}

#[test]
fn fmt_check_of_standard_input_that_would_change_prints_its_name_and_exits_1() {
    let sandbox = Sandbox::admitted("fmt_check_standard_input_changes");
    let check = sandbox.compiler_reading(UNFORMATTED, &["fmt", "--check", "-"]);
    check.assert_exit_code(1);
    assert_eq!(check.stdout(), "<stdin>\n");
}

#[test]
fn fmt_check_of_formatted_standard_input_prints_nothing() {
    let sandbox = Sandbox::admitted("fmt_check_standard_input_formatted");
    let check = sandbox.compiler_reading(FORMATTED, &["fmt", "--check", "-"]);
    check.assert_silent_success();
    assert_eq!(check.stdout(), "");
}

#[test]
fn fmt_exits_2_when_an_unreadable_file_follows_a_reader_error() {
    let sandbox =
        Sandbox::admitted("fmt_unreadable_after_reader_error").with_file("unclosed.knv", UNCLOSED);
    sandbox
        .compiler(&["fmt", "unclosed.knv", "missing.knv"])
        .assert_exit_code(2);
}

#[test]
fn fmt_skips_a_symlinked_directory() {
    let sandbox = Sandbox::admitted("fmt_symlinked_directory")
        .with_file("project/twice.knv", UNFORMATTED)
        .with_file("elsewhere/limit.knv", UNFORMATTED);
    std::os::unix::fs::symlink(
        sandbox.directory.join("elsewhere"),
        sandbox.directory.join("project/linked"),
    )
    .expect("the sandbox accepts a symlink");
    sandbox
        .compiler(&["fmt", "project"])
        .assert_silent_success();
    assert_eq!(
        [
            sandbox.contents("project/twice.knv"),
            sandbox.contents("elsewhere/limit.knv"),
        ],
        [FORMATTED, UNFORMATTED].map(String::from)
    );
}

#[test]
fn fmt_skips_hidden_directories_and_the_project_build_directory() {
    let sandbox = Sandbox::admitted("fmt_skipped_directories")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("twice.knv", UNFORMATTED)
        .with_file(".direnv/limit.knv", UNFORMATTED)
        .with_file("target/limit.knv", UNFORMATTED)
        .with_file("src/target/limit.knv", UNFORMATTED)
        .with_file("tests/target/limit.knv", UNFORMATTED);
    sandbox.compiler(&["fmt", "."]).assert_silent_success();
    assert_eq!(
        [
            "twice.knv",
            ".direnv/limit.knv",
            "target/limit.knv",
            "src/target/limit.knv",
            "tests/target/limit.knv",
        ]
        .map(|file| sandbox.contents(file)),
        [FORMATTED, UNFORMATTED, UNFORMATTED, FORMATTED, FORMATTED].map(String::from)
    );
}

#[test]
fn fmt_in_a_project_walks_a_target_directory_below_the_root() {
    let sandbox = Sandbox::admitted("fmt_project_inner_target")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/target/limit.knv", UNFORMATTED);
    sandbox.compiler(&["fmt", "src"]).assert_silent_success();
    assert_eq!(sandbox.contents("src/target/limit.knv"), FORMATTED);
}

#[test]
fn fmt_outside_a_project_skips_only_the_target_directory_of_its_walk() {
    let sandbox = Sandbox::admitted("fmt_skipped_walk_target")
        .with_file("loose/target/limit.knv", UNFORMATTED)
        .with_file("loose/src/target/limit.knv", UNFORMATTED);
    sandbox.compiler(&["fmt", "loose"]).assert_silent_success();
    assert_eq!(
        [
            sandbox.contents("loose/target/limit.knv"),
            sandbox.contents("loose/src/target/limit.knv"),
        ],
        [UNFORMATTED, FORMATTED].map(String::from)
    );
}

#[test]
fn fmt_reports_a_reader_error_and_leaves_the_file_as_it_was() {
    let sandbox = Sandbox::admitted("fmt_reader_error")
        .with_file("unclosed.knv", UNCLOSED)
        .with_file("twice.knv", UNFORMATTED);
    let formatted = sandbox.compiler(&["fmt", "unclosed.knv", "twice.knv"]);
    formatted.assert_exit_code(1);
    assert!(
        formatted.stderr().contains("error[L0101]"),
        "{}",
        formatted.stderr()
    );
    assert_eq!(
        (
            sandbox.contents("unclosed.knv"),
            sandbox.contents("twice.knv")
        ),
        (UNCLOSED.to_string(), FORMATTED.to_string())
    );
}

#[test]
fn fmt_of_a_missing_file_is_a_usage_error() {
    let sandbox = Sandbox::admitted("fmt_missing_file");
    let formatted = sandbox.compiler(&["fmt", "missing.knv"]);
    assert!(
        formatted
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot read `missing.knv`")
    );
}

#[test]
fn fmt_without_a_path_outside_a_project_is_a_usage_error() {
    let fmt = Sandbox::admitted("fmt_without_path").compiler(&["fmt"]);
    insta::assert_snapshot!(fmt.assert_exit_code(2).stderr());
}

#[test]
fn fmt_of_standard_input_with_another_path_is_a_usage_error() {
    let sandbox = Sandbox::admitted("fmt_standard_input_and_path").with_file("done.knv", FORMATTED);
    let formatted = sandbox.compiler_reading(FORMATTED, &["fmt", "-", "done.knv"]);
    assert!(
        formatted
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: `-` reads standard input")
    );
}

#[test]
fn fmt_of_unread_standard_input_with_another_path_is_a_usage_error() {
    let sandbox = Sandbox::admitted("fmt_unread_standard_input").with_file("done.knv", FORMATTED);
    let unread = vec![b' '; Sandbox::PIPE_OVERFLOWING_INPUT_BYTES];
    let formatted = sandbox.compiler_reading(unread, &["fmt", "-", "done.knv"]);
    assert!(
        formatted
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: `-` reads standard input")
    );
}

#[test]
fn fmt_with_a_stdin_path_but_no_standard_input_is_a_usage_error() {
    let sandbox = Sandbox::admitted("fmt_stdin_path_alone").with_file("done.knv", FORMATTED);
    sandbox
        .compiler(&["fmt", "--stdin-path", "done.knv", "done.knv"])
        .assert_exit_code(2);
}

#[test]
fn check_prints_the_warnings_of_a_valid_program() {
    let sandbox = Sandbox::admitted("check_warns").with_file("pick.knv", UNREACHABLE_ARM);
    let check = sandbox.compiler(&["check", "pick.knv"]);
    let stderr = check.assert_exit_code(0).stderr();
    assert!(stderr.starts_with("warning[L0803]: "), "{stderr}");
}

#[test]
fn check_is_silent_on_a_valid_program() {
    let sandbox = Sandbox::admitted("check_valid").with_file("greeting.knv", GREETING);
    let check = sandbox.compiler(&["check", "greeting.knv"]);
    check.assert_exit_code(0);
    assert_eq!(
        (check.stdout(), check.stderr()),
        (String::new(), String::new())
    );
}

#[test]
fn lint_prints_an_unread_binding_and_exits_one() {
    let sandbox = Sandbox::admitted("lint_warning").with_file("unused.knv", UNUSED_BINDING);
    let lint = sandbox.compiler(&["lint", "unused.knv"]);
    lint.assert_exit_code(1);
    assert_eq!(lint.stdout(), "");
    assert!(
        lint.stderr()
            .starts_with("warning[L0801]: `unused` is never read\n --> unused.knv:2:9\n"),
        "{}",
        lint.stderr()
    );
}

#[test]
fn lint_shows_a_note_too_deep_for_a_rule_in_the_program() {
    let sandbox = Sandbox::admitted("lint_deep_note").with_file("deep.knv", DEEP_NOTE);
    let lint = sandbox.compiler(&["lint", "deep.knv"]);
    let stderr = lint.assert_exit_code(1).stderr();
    assert!(stderr.contains("error[L0325]: "), "{stderr}");
    assert!(stderr.contains("--> deep.knv:"), "{stderr}");
}

#[test]
fn lint_of_a_project_shows_a_note_too_deep_for_a_rule_in_the_program() {
    let sandbox =
        NeedlessTypeProject::with_project_file("lint_project_deep_note", "(defproject demo)\n")
            .with_file("src/main.knv", DEEP_NOTE);
    let stderr = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(stderr.contains("error[L0325]: "), "{stderr}");
    assert!(stderr.contains("--> src/main.knv:"), "{stderr}");
}

#[test]
fn lint_of_a_program_with_no_warning_exits_zero() {
    let sandbox = Sandbox::admitted("lint_clean").with_file("greeting.knv", GREETING);
    let lint = sandbox.compiler(&["lint", "greeting.knv"]);
    lint.assert_exit_code(0);
    assert_eq!(lint.stderr(), "");
}

#[test]
fn lint_of_a_program_whose_only_warning_is_no_lint_exits_zero() {
    let sandbox =
        Sandbox::admitted("lint_no_lint_warning").with_file("shows.knv", SECOND_TRAIT_PATH);
    let lint = sandbox.compiler(&["lint", "shows.knv"]);
    let stderr = lint.assert_exit_code(0).stderr();
    assert!(stderr.starts_with("warning[L0217]: "), "{stderr}");
    assert!(!stderr.contains("[L08"), "{stderr}");
}

#[test]
fn lint_exits_one_on_an_unreachable_definition() {
    let sandbox = Sandbox::admitted("lint_unreachable_definition")
        .with_file("helper.knv", UNREACHABLE_DEFINITION);
    let stderr = sandbox
        .compiler(&["lint", "helper.knv"])
        .assert_exit_code(1)
        .stderr();
    assert!(stderr.starts_with("warning[L0807]: "), "{stderr}");
}

#[test]
fn lint_exits_one_on_an_unused_import() {
    let sandbox = Sandbox::admitted("lint_unused_import")
        .with_file(
            "format.knv",
            "(export pad-left shout)\n\n(defn pad-left (s) s)\n\n(defn shout (s) s)\n",
        )
        .with_file("main.knv", UNUSED_IMPORT);
    let stderr = sandbox
        .compiler(&["lint", "main.knv"])
        .assert_exit_code(1)
        .stderr();
    assert!(stderr.starts_with("warning[L0808]: "), "{stderr}");
}

#[test]
fn lint_reports_each_export_of_a_program_that_only_tests_read() {
    let sandbox = ExportedForTestsFixture::sandbox("lint_exported_for_tests_shop");
    let lint = sandbox.compiler_in("shop", &["lint"]);
    insta::assert_snapshot!(lint.assert_exit_code(1).stderr());
}

#[test]
fn lint_reports_no_export_that_one_program_of_the_project_uses() {
    let sandbox = ExportedForTestsFixture::sandbox("lint_exported_for_tests_programs");
    let lint = sandbox.compiler_in("programs", &["lint"]);
    insta::assert_snapshot!(lint.assert_exit_code(1).stderr());
}

#[test]
fn lint_reports_each_library_export_that_its_root_leaves_out_and_only_tests_read() {
    let sandbox = ExportedForTestsFixture::sandbox("lint_exported_for_tests_shelf");
    let lint = sandbox.compiler_in("shelf", &["lint"]);
    insta::assert_snapshot!(lint.assert_exit_code(1).stderr());
}

#[test]
fn lint_keeps_silent_on_the_exports_of_a_written_library_root() {
    let sandbox = ExportedForTestsFixture::sandbox("lint_exported_for_tests_written_root")
        .with_file(
            "shelf/project.knv",
            "(defproject shelf :lib \"src/shelf.knv\")\n",
        )
        .with_file(
            "shelf/src/shelf.knv",
            "(use lib label)\n(use marks mark pad stamp)\n\n(export label mark pad stamp)\n",
        );
    let lint = sandbox.compiler_in("shelf", &["lint"]);
    assert_eq!(lint.assert_exit_code(0).stderr(), "");
}

#[cfg(unix)]
#[test]
fn lint_counts_a_reader_of_an_export_through_a_link_to_its_file() {
    let sandbox = ExportedForTestsFixture::sandbox("lint_exported_for_tests_link").with_file(
        "shelf/src/stamping.knv",
        "(use aliased stamp)\n\n(export stamped)\n\n(defn stamped (count) (stamp count))\n",
    );
    std::os::unix::fs::symlink("marks.knv", sandbox.directory.join("shelf/src/aliased.knv"))
        .expect("the sandbox links a file");
    let lint = sandbox.compiler_in("shelf", &["lint"]);
    let stderr = lint.assert_exit_code(1).stderr();
    assert!(stderr.contains("`pad` is exported"), "{stderr}");
    assert!(!stderr.contains("`stamp`"), "{stderr}");
}

#[test]
fn lint_reports_no_export_for_tests_while_a_program_of_the_project_fails() {
    let sandbox = ExportedForTestsFixture::sandbox("lint_exported_for_tests_failure")
        .with_file("shelf/src/broken.knv", "(defn broken () (missing))\n");
    let lint = sandbox.compiler_in("shelf", &["lint"]);
    let stderr = lint.assert_exit_code(1).stderr();
    assert!(stderr.contains("error[L0201]"), "{stderr}");
    assert!(!stderr.contains("L0812"), "{stderr}");
}

#[test]
fn lint_reports_no_export_for_tests_outside_a_project() {
    let sandbox = Sandbox::admitted("lint_exported_for_tests_loose")
        .with_file(
            "price.knv",
            "(export spare)\n\n(defn spare (cents) (+ cents 1))\n",
        )
        .with_file(
            "pricing.knv",
            "(use price spare)\n\n(deftest adds-a-cent\n  (assert (= (spare 1) 2)))\n",
        );
    let lint = sandbox.compiler(&["lint", "pricing.knv"]);
    assert_eq!(lint.assert_exit_code(0).stderr(), "");
}

#[test]
fn lint_of_a_file_outside_a_project_prints_the_warnings_of_its_modules() {
    let sandbox = Sandbox::admitted("lint_module_of_lone_file")
        .with_file(
            "shapes.knv",
            "(export area)\n\n(defn area (w h) (let (unused 1) (* w h)))\n",
        )
        .with_file(
            "main.knv",
            "(use shapes area)\n\n(defn main () (println (area 2 3)))\n",
        );
    let stderr = sandbox
        .compiler(&["lint", "main.knv"])
        .assert_exit_code(1)
        .stderr();
    assert_eq!(WholeProject::unused_in(&stderr), ["shapes.knv"]);
}

#[test]
fn lint_exits_one_on_a_denied_needless_type_that_check_does_not_print() {
    let sandbox = NeedlessTypeProject::at_level("lint_needless_type_deny", "deny");
    let lint_stderr = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(lint_stderr.starts_with("error[L0809]: "), "{lint_stderr}");
    let check = sandbox.compiler(&["check"]);
    check.assert_exit_code(0);
    assert_eq!(check.stderr(), "");
}

#[test]
fn lint_prints_a_warned_needless_type_and_exits_zero() {
    let sandbox = NeedlessTypeProject::at_level("lint_needless_type_warn", "warn");
    let stderr = sandbox.compiler(&["lint"]).assert_exit_code(0).stderr();
    assert!(stderr.starts_with("warning[L0809]: "), "{stderr}");
}

#[test]
fn lint_leaves_needless_type_off_unless_the_project_turns_it_on() {
    let sandbox =
        NeedlessTypeProject::with_project_file("lint_needless_type_off", "(defproject demo)\n");
    let lint = sandbox.compiler(&["lint"]);
    lint.assert_exit_code(0);
    assert_eq!(lint.stderr(), "");
}

#[test]
fn lint_tries_an_exported_type_in_its_own_module() {
    let sandbox = NeedlessTypeProject::at_level("lint_exported_needless_type", "deny")
        .with_file(
            "src/geometry.knv",
            "(export area double)\n\n(type area (fn (int int) int))\n\n(defn area (w h) (* w h))\n\n(type double (fn (int) int))\n\n(defn double (x) (* 2 x))\n",
        )
        .with_file(
            "src/main.knv",
            "(use geometry area double)\n\n(defn main () (println (double (area 2 3))))\n",
        );
    let stderr = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(stderr.contains("`double` does not need"), "{stderr}");
    assert!(!stderr.contains("`area`"), "{stderr}");
}

#[test]
fn lint_keeps_a_declaration_that_a_test_program_needs() {
    let sandbox = WholeProject::lint_gaps("lint_gaps");
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(!lint.contains("`describe`"), "{lint}");
    assert_eq!(
        WholeProject::unused_in(&lint),
        ["tasks/hello.knv", "tests/moves-test.knv"]
    );
}

#[test]
fn lint_warns_a_test_program_caller_of_a_declaration_the_entry_refuses() {
    let sandbox = NeedlessTypeProject::refused_by_the_entry("lint_refused_by_the_entry");
    let stderr = sandbox.compiler(&["lint"]).assert_exit_code(0).stderr();
    assert!(stderr.contains("`triple` does not need"), "{stderr}");
    assert!(!stderr.contains("`scale`"), "{stderr}");
}

#[test]
fn lint_resolves_source_modules_from_a_test_file() {
    let sandbox = WholeProject::lint_gaps("lint_gaps_test_file");
    let lint = sandbox
        .compiler(&["lint", "tests/moves-test.knv"])
        .assert_exit_code(1)
        .stderr();
    assert!(!lint.contains("L0204"), "{lint}");
    assert_eq!(WholeProject::unused_in(&lint), ["tests/moves-test.knv"]);
}

#[test]
fn lint_of_a_directory_prints_only_the_files_under_it() {
    let sandbox = WholeProject::lint_gaps("lint_gaps_directories")
        .with_file("src/tools/spare.knv", WholeProject::UNUSED_FUNCTION);
    let unused_under =
        |directory: &str| WholeProject::unused_in(&sandbox.compiler(&["lint", directory]).stderr());
    assert_eq!(unused_under("tests"), ["tests/moves-test.knv"]);
    assert_eq!(unused_under("tasks"), ["tasks/hello.knv"]);
    assert_eq!(unused_under("src/tools"), ["src/tools/spare.knv"]);
    assert_eq!(
        unused_under("."),
        [
            "src/tools/spare.knv",
            "tasks/hello.knv",
            "tests/moves-test.knv"
        ]
    );
    let from_inside = sandbox.compiler_in("src", &["lint", "tools"]).stderr();
    let found = WholeProject::unused_in(&from_inside);
    assert_eq!(found.len(), 1, "{from_inside}");
    assert!(found[0].ends_with("src/tools/spare.knv"), "{from_inside}");
}

#[test]
fn lint_prints_a_warning_on_a_module_that_a_test_shares_once() {
    let sandbox = WholeProject::shared_module("lint_shared_module");
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert_eq!(WholeProject::unused_in(&lint), ["src/shapes.knv"]);
}

#[test]
fn lint_checks_every_knv_file_the_project_holds() {
    let sandbox = WholeProject::shared_module("lint_every_file")
        .with_file("src/spare.knv", WholeProject::UNUSED_FUNCTION)
        .with_file("examples/demo.knv", WholeProject::UNUSED_FUNCTION)
        .with_file(".hidden/secret.knv", WholeProject::UNUSED_FUNCTION)
        .with_file("nested/project.knv", "(defproject nested)\n")
        .with_file("nested/src/main.knv", WholeProject::UNUSED_FUNCTION);
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert_eq!(
        WholeProject::unused_in(&lint),
        ["examples/demo.knv", "src/shapes.knv", "src/spare.knv"]
    );
}

#[test]
fn lint_of_a_task_file_lints_it_with_the_task_program() {
    let sandbox = WholeProject::lint_gaps("lint_gaps_task_file");
    let lint = sandbox
        .compiler(&["lint", "tasks/hello.knv"])
        .assert_exit_code(1)
        .stderr();
    assert_eq!(WholeProject::unused_in(&lint), ["tasks/hello.knv"]);
}

#[test]
fn lint_of_a_directory_outside_a_project_is_a_usage_error() {
    let sandbox =
        Sandbox::admitted("lint_directory_outside").with_file("loose/a.knv", "(def a 1)\n");
    let lint = sandbox
        .compiler(&["lint", "loose"])
        .assert_exit_code(2)
        .stderr();
    assert!(lint.contains("error: `loose` is in no project"), "{lint}");
}

#[test]
fn lint_of_a_starter_test_file_prints_nothing() {
    let sandbox = Sandbox::admitted("lint_starter_test_file");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let lint = sandbox.compiler_in("demo-app", &["lint", STARTER_TEST_FILE]);
    lint.assert_exit_code(0);
    assert_eq!(lint.stderr(), "");
}

#[test]
fn lint_of_a_named_file_keeps_a_declaration_another_program_needs() {
    let sandbox = WholeProject::lint_gaps("lint_gaps_named_files").with_file(
        "tests/plain-test.knv",
        "(use moves ->applied)\n\n(deftest plain\n  (assert (= (:after (->applied :move (str \"a\") :after (str \"b\"))) \"b\")))\n",
    );
    for file in ["tests/plain-test.knv", "src/main.knv", "src/moves.knv"] {
        let lint = sandbox.compiler(&["lint", file]);
        lint.assert_exit_code(0);
        assert_eq!(lint.stderr(), "", "{file}");
    }
}

#[test]
fn lint_names_a_folder_it_cannot_read_and_lints_the_rest() {
    let sandbox =
        WholeProject::lint_gaps("lint_gaps_unreadable").with_file("locked/a.knv", "(def a 1)\n");
    let locked = sandbox.directory.join("locked");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000))
        .expect("the sandbox locks a folder");
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(2).stderr();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755))
        .expect("the sandbox unlocks the folder");
    assert!(lint.contains("error: cannot read `"), "{lint}");
    assert!(lint.contains("locked`"), "{lint}");
    assert_eq!(
        WholeProject::unused_in(&lint),
        ["tasks/hello.knv", "tests/moves-test.knv"]
    );
}

#[test]
fn lint_reports_a_private_main_of_a_reached_module() {
    let sandbox = WholeProject::lint_gaps("lint_gaps_private_main").with_file(
        "src/moves.knv",
        "(export ->applied applied describe)\n\n(defstruct applied :move string :after string)\n\n(type describe (fn ((ref applied)) string))\n\n(defn describe (applied) (str (:move applied) \" then \" (:after applied)))\n\n(defn main () (println \"stray\"))\n",
    );
    let lint = sandbox.compiler(&["lint"]).stderr();
    assert!(
        lint.contains("warning[L0807]: `main` is never used\n --> src/moves.knv:9:7"),
        "{lint}"
    );
}

#[test]
fn lint_walks_a_folder_link_once() {
    let sandbox = WholeProject::shared_module("lint_folder_link")
        .with_file("src/extra.knv", WholeProject::UNUSED_FUNCTION);
    std::os::unix::fs::symlink(".", sandbox.directory.join("src/loop"))
        .expect("the sandbox links a folder");
    let lint = sandbox.compiler(&["lint"]).stderr();
    assert_eq!(
        WholeProject::unused_in(&lint),
        ["src/extra.knv", "src/shapes.knv"]
    );
}

#[test]
fn lint_lints_every_other_program_beside_one_that_fails() {
    let sandbox = WholeProject::lint_gaps("lint_gaps_failing_file").with_file(
        "examples/wip.knv",
        "(defn main () (println undefined-name))\n",
    );
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(lint.contains("error[L0201]"), "{lint}");
    assert_eq!(
        WholeProject::unused_in(&lint),
        ["tasks/hello.knv", "tests/moves-test.knv"]
    );
}

#[test]
fn lint_runs_no_needless_type_trial_beside_a_failing_program() {
    let sandbox = WholeProject::lint_gaps("lint_gaps_failing_test").with_file(
        "tests/extra-test.knv",
        "(deftest t (assert (= (nope) 1)))\n",
    );
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(lint.contains("error[L0201]"), "{lint}");
    assert!(!lint.contains("L0809"), "{lint}");
}

#[test]
fn lint_exits_one_on_a_failing_program_with_no_other_lint() {
    let sandbox = WholeProject::shared_module("lint_failing_without_lints")
        .with_file(
            "src/shapes.knv",
            "(export area)\n\n(defn area (w h) (* w h))\n",
        )
        .with_file(
            "examples/wip.knv",
            "(defn main () (println undefined-name))\n",
        );
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(lint.contains("error[L0201]"), "{lint}");
}

#[test]
fn lint_names_a_module_by_its_file_when_a_link_comes_first() {
    let sandbox = WholeProject::lint_gaps_linked_first("lint_gaps_link_first");
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(!lint.contains("L0809"), "{lint}");
    assert!(!lint.contains("a-moves"), "{lint}");
    assert_eq!(
        WholeProject::unused_in(&lint),
        ["tasks/hello.knv", "tests/moves-test.knv"]
    );
}

#[test]
fn doc_write_keeps_a_module_page_when_a_link_comes_first() {
    let sandbox = WholeProject::lint_gaps_linked_first("doc_write_link_first");
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(0);
    for page in ["a-moves.md", "main.md", "moves.md"] {
        assert!(sandbox.directory.join("doc").join(page).is_file(), "{page}");
    }
}

#[test]
fn lint_prints_a_linked_source_module_once() {
    let sandbox = WholeProject::shared_module("lint_linked_source_module");
    std::os::unix::fs::symlink("shapes.knv", sandbox.directory.join("src/a-shapes.knv"))
        .expect("the sandbox links a file");
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert_eq!(WholeProject::unused_in(&lint), ["src/shapes.knv"]);
}

#[test]
fn lint_names_an_unreached_file_by_its_real_path() {
    let sandbox = WholeProject::shared_module("lint_unreached_link_first");
    std::os::unix::fs::symlink("spare.knv", sandbox.directory.join("src/a-spare.knv"))
        .expect("the sandbox links a file");
    fs::write(
        sandbox.directory.join("src/spare.knv"),
        WholeProject::UNUSED_FUNCTION,
    )
    .expect("the sandbox writes a file");
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert_eq!(
        WholeProject::unused_in(&lint),
        ["src/shapes.knv", "src/spare.knv"]
    );
}

#[test]
fn lint_reads_a_file_link_inside_a_real_subfolder() {
    let sandbox = WholeProject::shared_module("lint_file_link_in_subfolder")
        .with_file("src/.hid/spare.knv", WholeProject::UNUSED_FUNCTION);
    let part = sandbox.directory.join("src/part");
    fs::create_dir(&part).expect("the sandbox makes a folder");
    std::os::unix::fs::symlink("../.hid/spare.knv", part.join("linked.knv"))
        .expect("the sandbox links a file");
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert_eq!(
        WholeProject::unused_in(&lint),
        ["src/part/linked.knv", "src/shapes.knv"]
    );
}

#[test]
fn lint_skips_a_link_to_no_file() {
    let sandbox = WholeProject::shared_module("lint_link_to_no_file");
    std::os::unix::fs::symlink("missing.knv", sandbox.directory.join("src/gone.knv"))
        .expect("the sandbox links a file");
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert!(!lint.contains("gone.knv"), "{lint}");
    assert_eq!(WholeProject::unused_in(&lint), ["src/shapes.knv"]);
}

#[test]
fn doc_write_walks_two_links_to_one_folder_once() {
    let sandbox = WholeProject::shared_module("doc_write_two_folder_links")
        .with_file("src/.shared/inner/spare.knv", WholeProject::UNUSED_FUNCTION);
    for link in ["src/first", "src/second"] {
        std::os::unix::fs::symlink(".shared/inner", sandbox.directory.join(link))
            .expect("the sandbox links a folder");
    }
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(0);
    let written = ["doc/first/spare.md", "doc/second/spare.md"]
        .iter()
        .filter(|page| sandbox.directory.join(page).is_file())
        .count();
    assert_eq!(written, 1);
}

#[test]
fn lint_prints_a_file_linked_into_tests_once() {
    let sandbox = WholeProject::lint_gaps("lint_gaps_link_into_tests");
    std::os::unix::fs::symlink(
        "../tests/moves-test.knv",
        sandbox.directory.join("src/alias.knv"),
    )
    .expect("the sandbox links a file");
    let lint = sandbox.compiler(&["lint"]).assert_exit_code(1).stderr();
    assert_eq!(
        WholeProject::unused_in(&lint),
        ["tasks/hello.knv", "tests/moves-test.knv"]
    );
}

#[test]
fn lint_refuses_a_test_file_that_cannot_be_a_module() {
    let sandbox = WholeProject::lint_gaps("lint_gaps_unnamable_test")
        .with_file("tests/bad name.knv", "(deftest t (assert true))\n");
    let lint = sandbox.compiler(&["lint"]).stderr();
    assert!(
        lint.contains("error: `tests/bad name.knv` cannot be a module"),
        "{lint}"
    );
    assert!(!lint.contains("<tests>"), "{lint}");
}

#[test]
fn lint_of_a_missing_path_cannot_read_it() {
    let sandbox = WholeProject::lint_gaps("lint_gaps_missing_path");
    let lint = sandbox
        .compiler(&["lint", "src/nope.knv"])
        .assert_exit_code(2)
        .stderr();
    assert!(
        lint.starts_with("error: cannot read `src/nope.knv`"),
        "{lint}"
    );
    assert_eq!(lint.lines().count(), 1, "{lint}");
}

#[test]
fn lint_of_a_file_no_program_loads_lints_it_alone() {
    let sandbox = WholeProject::lint_gaps("lint_gaps_hidden_file")
        .with_file(".hidden/f.knv", WholeProject::UNUSED_FUNCTION);
    let lint = sandbox
        .compiler(&["lint", ".hidden/f.knv"])
        .assert_exit_code(1)
        .stderr();
    assert_eq!(WholeProject::unused_in(&lint), [".hidden/f.knv"]);
}

#[test]
fn lint_of_an_unreadable_file_prints_its_error_once() {
    let sandbox = WholeProject::lint_gaps("lint_gaps_unreadable_file")
        .with_file("src/locked.knv", "(def locked 1)\n");
    let locked = sandbox.directory.join("src/locked.knv");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000))
        .expect("the sandbox locks a file");
    let lint = sandbox
        .compiler(&["lint", "src/locked.knv"])
        .assert_exit_code(2)
        .stderr();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o644))
        .expect("the sandbox unlocks the file");
    assert_eq!(lint.matches("cannot read").count(), 1, "{lint}");
}

#[test]
fn lint_warns_on_each_of_two_files_with_one_stem() {
    let helper = "(type helper (fn (int) int))\n\n(defn helper (x) (* 2 x))\n\n(defn main () (println (helper 4)))\n";
    let sandbox = Sandbox::admitted("lint_same_stem")
        .with_file(
            &Language::project_file_name(),
            "(defproject stems (lints (needless-type warn)))\n",
        )
        .with_file("src/main.knv", "(defn main () (println 1))\n")
        .with_file("examples/a/main.knv", helper)
        .with_file("examples/b/main.knv", helper);
    let lint = sandbox.compiler(&["lint"]).stderr();
    assert!(lint.contains("--> examples/a/main.knv:1:1"), "{lint}");
    assert!(lint.contains("--> examples/b/main.knv:1:1"), "{lint}");
}

#[test]
fn doc_write_writes_no_page_through_a_link_to_the_source_root() {
    let sandbox = WholeProject::shared_module("doc_write_root_link");
    std::os::unix::fs::symlink(".", sandbox.directory.join("src/loop"))
        .expect("the sandbox links a folder");
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(0);
    assert!(sandbox.directory.join("doc/shapes.md").is_file());
    assert!(!sandbox.directory.join("doc/loop").exists());
}

#[test]
fn lint_keys_a_declaration_by_its_file_in_every_program() {
    let sandbox = Sandbox::admitted("lint_one_key_per_file")
        .with_file(
            &Language::project_file_name(),
            "(defproject twofalse (lints (needless-type deny)))\n",
        )
        .with_file("src/main.knv", "(defn main () (println 1))\n")
        .with_file(
            "examples/a/b.knv",
            "(export ->applied applied describe)\n\n(defstruct applied :move string :after string)\n\n(type describe (fn ((ref applied)) string))\n\n(defn describe (applied) (str (:move applied) \" then \" (:after applied)))\n",
        )
        .with_file(
            "examples/z.knv",
            "(use a/b ->applied)\n\n(defstruct attempt :move string :after string)\n\n(defn main ()\n  (println (:move (->applied :move (str \"a\") :after (str \"b\")))))\n",
        );
    let lint = sandbox.compiler(&["lint"]).stderr();
    assert!(!lint.contains("L0809"), "{lint}");
}

struct WholeProject;

impl WholeProject {
    const UNUSED_FUNCTION: &str = "(defn spare () (let (unused 1) (println \"spare\")))\n";
    const UNUSED_AT: &str = "warning[L0801]: `unused` is never read\n --> ";

    fn lint_gaps(name: &str) -> Sandbox {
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
                "(use moves ->applied)\n\n(defstruct attempt :move string :after string)\n\n(deftest builds-a-move\n  (let (unused 1)\n    (assert (= (:move (->applied :move (str \"a\") :after (str \"b\"))) \"a\"))))\n",
            )
            .with_file(
                "tasks/hello.knv",
                "(deftask hello ()\n  (let (unused 1) (println \"hello\")))\n",
            )
    }

    fn lint_gaps_linked_first(name: &str) -> Sandbox {
        let sandbox = Self::lint_gaps(name);
        let moves = sandbox.directory.join("src/moves.knv");
        let text = fs::read_to_string(&moves).expect("the sandbox reads a file");
        fs::remove_file(&moves).expect("the sandbox removes a file");
        std::os::unix::fs::symlink("moves.knv", sandbox.directory.join("src/a-moves.knv"))
            .expect("the sandbox links a file");
        fs::write(&moves, text).expect("the sandbox writes a file");
        sandbox
    }

    fn shared_module(name: &str) -> Sandbox {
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

    fn unused_in(stderr: &str) -> Vec<String> {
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

struct ExportedForTestsFixture;

impl ExportedForTestsFixture {
    fn sandbox(name: &str) -> Sandbox {
        Sandbox::admitted(name).with_fixture_tree("lint/exported_for_tests")
    }
}

struct NeedlessTypeProject;

impl NeedlessTypeProject {
    const TWICE: &str = "(type twice (fn (int) int))\n\n(defn twice (x) (* 2 x))\n\n(defn main () (println (twice 4)))\n";

    fn at_level(name: &str, level: &str) -> Sandbox {
        let project_file = format!("(defproject demo (lints (needless-type {level})))\n");
        Self::with_project_file(name, &project_file)
    }

    fn with_project_file(name: &str, project_file: &str) -> Sandbox {
        Sandbox::admitted(name)
            .with_file(&Language::project_file_name(), project_file)
            .with_file("src/main.knv", Self::TWICE)
    }

    fn refused_by_the_entry(name: &str) -> Sandbox {
        let levels = "(needless-type warn) (exported-for-tests allow)";
        Self::with_project_file(name, &format!("(defproject demo (lints {levels}))\n"))
            .with_file(
                "src/scaling.knv",
                "(export scale)\n\n(type scale (fn (u16) u16))\n\n(defn scale (n) (* n 3))\n",
            )
            .with_file(
                "src/tripling.knv",
                "(use scaling scale)\n\n(export triple)\n\n(type triple (fn (u16) u16))\n\n(defn triple (n) (scale n))\n",
            )
            .with_file(
                "src/main.knv",
                "(use scaling scale)\n\n(defn main () (println (scale 2)))\n",
            )
            .with_file(
                "tests/tripling-test.knv",
                "(use tripling triple)\n\n(deftest triples\n  (assert (> (triple 2) 5)))\n",
            )
    }
}

#[test]
fn lint_prints_a_warned_needless_derive_and_exits_zero() {
    let sandbox = NeedlessDeriveProject::at_level("lint_needless_derive_warn", "warn");
    let stderr = sandbox.compiler(&["lint"]).assert_exit_code(0).stderr();
    assert!(stderr.starts_with("warning[L0811]: "), "{stderr}");
}

#[test]
fn lint_leaves_needless_derive_off_unless_the_project_turns_it_on() {
    let sandbox =
        NeedlessDeriveProject::with_project_file("lint_needless_derive_off", "(defproject demo)\n");
    let lint = sandbox.compiler(&["lint"]);
    lint.assert_exit_code(0);
    assert_eq!(lint.stderr(), "");
}

#[test]
fn lint_keeps_a_derive_form_on_a_type_that_a_test_changes_in_place() {
    let sandbox = NeedlessDeriveProject::at_level("lint_needless_derive_test_changes", "warn")
        .with_file(
            "tests/badges-test.knv",
            "(use badges ->badge badge-level)\n\n(defn promote! (badge)\n  (set! (:level badge) 3))\n\n(deftest promotes\n  (let (pin (->badge :name (str \"ana\") :level 2))\n    (promote! pin)\n    (assert (= (badge-level pin) 3))))\n",
        );
    let lint = sandbox.compiler(&["lint"]);
    lint.assert_exit_code(0);
    assert!(!lint.stderr().contains("L0811"), "{}", lint.stderr());
}

struct NeedlessDeriveProject;

impl NeedlessDeriveProject {
    const BADGES: &str = "(export ->badge badge-level)\n\n(defstruct badge\n  :name string\n  :level int)\n\n(derive badge clone partial-eq)\n\n(defn badge-level (badge) (:level badge))\n";
    const MAIN: &str = "(use badges ->badge badge-level)\n\n(defn main ()\n  (println (badge-level (->badge :name (str \"ana\") :level 2))))\n";

    fn at_level(name: &str, level: &str) -> Sandbox {
        let project_file = format!("(defproject demo (lints (needless-derive {level})))\n");
        Self::with_project_file(name, &project_file)
    }

    fn with_project_file(name: &str, project_file: &str) -> Sandbox {
        Sandbox::admitted(name)
            .with_file(&Language::project_file_name(), project_file)
            .with_file("src/badges.knv", Self::BADGES)
            .with_file("src/main.knv", Self::MAIN)
    }
}

#[test]
fn lint_exits_one_on_an_unreachable_arm() {
    let sandbox = Sandbox::admitted("lint_unreachable_arm").with_file("pick.knv", UNREACHABLE_ARM);
    let stderr = sandbox
        .compiler(&["lint", "pick.knv"])
        .assert_exit_code(1)
        .stderr();
    assert!(stderr.contains("warning[L0803]: "), "{stderr}");
}

#[test]
fn lint_exits_one_on_a_missing_bang() {
    let sandbox = Sandbox::admitted("lint_missing_bang").with_file("clamp.knv", MISSING_BANG);
    let stderr = sandbox
        .compiler(&["lint", "clamp.knv"])
        .assert_exit_code(1)
        .stderr();
    assert!(stderr.starts_with("warning[L0804]: "), "{stderr}");
}

#[test]
fn check_exits_zero_on_a_missing_bang() {
    let sandbox = Sandbox::admitted("check_missing_bang").with_file("clamp.knv", MISSING_BANG);
    let stderr = sandbox
        .compiler(&["check", "clamp.knv"])
        .assert_exit_code(0)
        .stderr();
    assert!(stderr.starts_with("warning[L0804]: "), "{stderr}");
}

#[test]
fn lint_exits_one_on_a_lint_that_the_task_tree_prints() {
    let sandbox = Sandbox::admitted("lint_task_lint")
        .with_file(&Language::project_file_name(), "(defproject chores)\n")
        .with_file("src/main.knv", "(defn main () (println 1))\n")
        .with_file("tasks/chores.knv", TASK_WITH_A_PLACEHOLDER_LINK);
    let lint = sandbox.compiler(&["lint"]);
    let stderr = lint.assert_exit_code(1).stderr();
    assert!(stderr.contains("warning[L0802]"), "{stderr}");
}

#[test]
fn check_exits_zero_on_a_lint_that_the_task_tree_prints() {
    let sandbox = Sandbox::admitted("check_task_lint")
        .with_file(&Language::project_file_name(), "(defproject chores)\n")
        .with_file("src/main.knv", "(defn main () (println 1))\n")
        .with_file("tasks/chores.knv", TASK_WITH_A_PLACEHOLDER_LINK);
    let check = sandbox.compiler(&["check"]);
    let stderr = check.assert_exit_code(0).stderr();
    assert!(stderr.contains("warning[L0802]"), "{stderr}");
}

struct LintsFixture;

impl LintsFixture {
    const PICKS: &str =
        "(defn pick (x) (match x (_ 1) (_ 2)))\n\n(defn main () (println (pick 2)))\n";

    fn project(name: &str, lint: &str, level: Option<&str>, main: &str) -> Sandbox {
        let project_file = match level {
            Some(level) => format!("(defproject demo (lints ({lint} {level})))\n"),
            None => DOCUMENTED_PROJECT.to_string(),
        };
        Sandbox::admitted(name)
            .with_file(&Language::project_file_name(), &project_file)
            .with_file("src/main.knv", main)
    }

    fn lint(level: Option<&str>) -> (Option<i32>, String) {
        let name = format!("lints_lint_{}", level.unwrap_or("default"));
        let sandbox = Self::project(&name, "unused-binding", level, UNUSED_BINDING);
        let lint = sandbox.compiler(&["lint"]);
        (lint.output.status.code(), lint.stderr())
    }

    fn check(level: Option<&str>) -> (Option<i32>, String) {
        let name = format!("lints_check_{}", level.unwrap_or("default"));
        let sandbox = Self::project(&name, "unreachable-arm", level, Self::PICKS);
        let check = sandbox.compiler(&["check"]);
        (check.output.status.code(), check.stderr())
    }

    const PICK_THEN_CALL: &str = "(defn pick (x) (match x (_ 41) (_ 2)))\n(pick 7)\n";

    const REPLACE_A_CALLED_FUNCTION: &str = "(defn f () 1)\n(defn g () (+ (f) 1))\n(defn f () (match 3 (_ \"s\") (_ \"t\")))\n(g)\n(f)\n";

    fn repl(level: Option<&str>) -> (String, String) {
        let name = format!("lints_repl_{}", level.unwrap_or("default"));
        Self::repl_reading(&name, level, Self::PICK_THEN_CALL)
    }

    fn repl_reading(name: &str, level: Option<&str>, input: &str) -> (String, String) {
        let main = "(defn main () (println 0))\n";
        let sandbox = Self::project(name, "unreachable-arm", level, main);
        let repl = sandbox.compiler_reading(input, &["repl"]);
        (repl.stdout(), repl.stderr())
    }

    fn doc_write(level: &str) -> (Option<i32>, String) {
        let sandbox = Sandbox::admitted(&format!("lints_doc_write_{level}"))
            .with_file(
                &Language::project_file_name(),
                &format!("(defproject demo (lints (unmatched-link {level})))\n"),
            )
            .with_file(
                "src/a.knv",
                "(export size)\n\n(defn size () \"x [zzz]\" 1)\n",
            );
        let doc = sandbox.compiler(&["doc", "--write"]);
        (doc.output.status.code(), doc.stderr())
    }
}

#[test]
fn repl_accepts_a_definition_with_a_lint_of_no_level_and_prints_it() {
    let (stdout, stderr) = LintsFixture::repl(None);
    assert!(stderr.contains("warning[L0803]"), "{stderr}");
    assert!(stdout.contains("41"), "{stdout}");
}

#[test]
fn repl_explains_a_literal_default_through_an_earlier_function_that_passes_its_parameter_on() {
    let sandbox = Sandbox::admitted("repl_literal_default_passed_on");
    let repl = sandbox.compiler_reading(
        "(defn bar (x) (+ 1 2 3 x))\n\
         (defn foo (x) (bar x))\n\
         (defn main () (prn (foo 5)) (prn (bar 55.5)))\n",
        &["repl"],
    );
    insta::assert_snapshot!(repl.stderr());
}

#[test]
fn repl_warns_at_a_macro_from_an_earlier_input_that_hides_a_kernel_type() {
    let sandbox = Sandbox::admitted("repl_kernel_type_macro");
    let repl = sandbox.compiler_reading(
        "(defmacro make-byte () (template (defstruct u8 :n bool)))\n(make-byte)\n",
        &["repl"],
    );
    insta::assert_snapshot!(repl.stderr());
}

#[test]
fn repl_warns_at_a_binder_passed_into_a_macro_from_an_earlier_input() {
    let sandbox = Sandbox::admitted("repl_kernel_type_passed_in");
    let repl = sandbox.compiler_reading(
        "(defmacro define-macro (name body) (template (defmacro (unquote name) () (unquote body))))\n\
         (define-macro make-byte (template (defstruct u8 :n bool)))\n\
         (make-byte)\n",
        &["repl"],
    );
    insta::assert_snapshot!(repl.stderr());
}

#[test]
fn repl_warns_at_a_binder_the_app_passes_to_a_library_generator_in_an_earlier_input() {
    let sandbox = Sandbox::admitted("repl_kernel_type_generator").with_fixture_tree("libraries");
    let repl = sandbox.compiler_reading_in(
        "money-generate-with-app",
        "(use money generate-with)\n(generate-with make-float float)\n(make-float)\n",
        &["repl"],
    );
    insta::assert_snapshot!(repl.stderr());
}

#[test]
fn repl_accepts_a_definition_with_a_warned_lint_and_prints_it() {
    let (stdout, stderr) = LintsFixture::repl(Some("warn"));
    assert!(stderr.contains("warning[L0803]"), "{stderr}");
    assert!(stdout.contains("41"), "{stdout}");
}

#[test]
fn repl_accepts_a_definition_with_an_allowed_lint_and_prints_nothing() {
    let (stdout, stderr) = LintsFixture::repl(Some("allow"));
    assert!(!stderr.contains("L0803"), "{stderr}");
    assert!(stdout.contains("41"), "{stdout}");
}

#[test]
fn repl_rejects_a_definition_with_a_denied_lint() {
    let (stdout, stderr) = LintsFixture::repl(Some("deny"));
    assert!(stderr.contains("error[L0803]"), "{stderr}");
    assert!(!stdout.contains("41"), "{stdout}");
}

#[test]
fn repl_keeps_the_buffer_and_sets_nothing_aside_on_a_denied_lint() {
    let (stdout, stderr) = LintsFixture::repl_reading(
        "lints_repl_deny_replacing",
        Some("deny"),
        LintsFixture::REPLACE_A_CALLED_FUNCTION,
    );
    assert!(stderr.contains("error[L0803]"), "{stderr}");
    assert!(!stderr.contains("L0249"), "{stderr}");
    assert_eq!(stdout, "2\n1\n", "{stderr}");
}

#[test]
fn doc_write_fails_on_a_denied_unmatched_link() {
    let (code, stderr) = LintsFixture::doc_write("deny");
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("error[L0802]"), "{stderr}");
}

#[test]
fn lint_fails_on_a_lint_with_no_level() {
    let (code, stderr) = LintsFixture::lint(None);
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("warning[L0801]"), "{stderr}");
}

#[test]
fn lint_passes_on_a_warned_lint_and_prints_it() {
    let (code, stderr) = LintsFixture::lint(Some("warn"));
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stderr.contains("warning[L0801]"), "{stderr}");
}

#[test]
fn lint_passes_on_an_allowed_lint_and_prints_nothing() {
    let (code, stderr) = LintsFixture::lint(Some("allow"));
    assert_eq!(code, Some(0), "{stderr}");
    assert!(!stderr.contains("L0801"), "{stderr}");
}

#[test]
fn lint_fails_on_a_denied_lint_and_prints_it_as_an_error() {
    let (code, stderr) = LintsFixture::lint(Some("deny"));
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("error[L0801]"), "{stderr}");
}

#[test]
fn check_passes_on_a_lint_with_no_level() {
    let (code, stderr) = LintsFixture::check(None);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stderr.contains("warning[L0803]"), "{stderr}");
}

#[test]
fn check_passes_on_a_warned_lint_and_prints_it() {
    let (code, stderr) = LintsFixture::check(Some("warn"));
    assert_eq!(code, Some(0), "{stderr}");
    assert!(stderr.contains("warning[L0803]"), "{stderr}");
}

#[test]
fn check_passes_on_an_allowed_lint_and_prints_nothing() {
    let (code, stderr) = LintsFixture::check(Some("allow"));
    assert_eq!(code, Some(0), "{stderr}");
    assert!(!stderr.contains("L0803"), "{stderr}");
}

#[test]
fn check_fails_on_a_denied_lint_and_prints_it_as_an_error() {
    let (code, stderr) = LintsFixture::check(Some("deny"));
    assert_eq!(code, Some(1), "{stderr}");
    assert!(stderr.contains("error[L0803]"), "{stderr}");
}

#[test]
fn doc_write_prints_no_allowed_unmatched_link() {
    let (code, stderr) = LintsFixture::doc_write("allow");
    assert_eq!(code, Some(0), "{stderr}");
    assert!(!stderr.contains("L0802"), "{stderr}");
}

#[test]
fn lint_ignores_the_lints_section_of_a_library() {
    let sandbox = Sandbox::admitted("lints_library_section")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (helping :path \"../helping\")))\n",
        )
        .with_file("app/src/main.knv", UNUSED_BINDING)
        .with_file(
            &format!("helping/{}", Language::project_file_name()),
            "(defproject helping (lints (unused-binding allow)))\n",
        )
        .with_file("helping/src/lib.knv", "(export help)\n\n(defn help () 1)\n");
    let lint = sandbox.compiler_in("app", &["lint"]);
    assert_eq!(lint.output.status.code(), Some(1), "{}", lint.stderr());
    assert!(
        lint.stderr().contains("warning[L0801]"),
        "{}",
        lint.stderr()
    );
}

#[test]
fn lint_exits_as_check_does_on_a_program_with_an_error() {
    let sandbox = Sandbox::admitted("lint_error").with_file("area.knv", AREA_OF_A_STRING);
    let lint = sandbox.compiler(&["lint", "area.knv"]);
    let check = sandbox.compiler(&["check", "area.knv"]);
    assert_eq!(
        (lint.output.status.code(), lint.stderr()),
        (check.output.status.code(), check.stderr())
    );
    assert!(!lint.stderr().contains("L0801"));
}

#[test]
fn lint_exits_as_check_does_on_a_project_whose_task_has_an_error() {
    let sandbox = Sandbox::admitted("lint_task_error")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/main.knv", UNUSED_BINDING)
        .with_file("tasks/serve.knv", "(deftask serve () (+ 1 \"2\"))\n");
    let lint = sandbox.compiler(&["lint"]);
    let check = sandbox.compiler(&["check"]);
    assert_eq!(lint.output.status.code(), check.output.status.code());
    assert_ne!(check.output.status.code(), Some(0));
}

#[test]
fn lint_keeps_its_rules_when_a_project_holds_a_prelude_directory() {
    let sandbox = Sandbox::admitted("lint_prelude_directory")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/main.knv", UNUSED_BINDING)
        .with_file("prelude/lint.knv", "(export rule-names check-rule)\n(def rule-names (quote ()))\n(def check-rule (fn (rule table) (do)))\n");
    let lint = sandbox.compiler(&["lint"]);
    lint.assert_exit_code(1);
    assert!(
        lint.stderr().contains("warning[L0801]"),
        "{}",
        lint.stderr()
    );
}

#[test]
fn lint_prints_the_check_warnings_and_the_lint_warnings_apart() {
    let sandbox = Sandbox::admitted("lint_check_warnings")
        .with_file("pick.knv", UNREACHABLE_ARM_AND_UNUSED_BINDING);
    let lint = sandbox.compiler(&["lint", "pick.knv"]);
    insta::assert_snapshot!(lint.transcript());
}

#[test]
fn lint_reports_no_binding_of_a_library() {
    let sandbox = Sandbox::admitted("lint_library")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (helping :path \"../helping\")))\n",
        )
        .with_file("app/src/main.knv", LIBRARY_CALL_WITH_UNUSED_BINDING)
        .with_file(
            &format!("helping/{}", Language::project_file_name()),
            "(defproject helping)\n",
        )
        .with_file("helping/src/lib.knv", LIBRARY_WITH_UNUSED_BINDING);
    let lint = sandbox.compiler_in("app", &["lint"]);
    lint.assert_exit_code(1);
    assert_eq!(
        lint.stderr().matches("warning[L0801]").count(),
        1,
        "{}",
        lint.stderr()
    );
    assert!(
        lint.stderr().contains("`own` is never read"),
        "{}",
        lint.stderr()
    );
}

#[test]
fn check_ignores_a_byte_order_mark() {
    let sandbox =
        Sandbox::admitted("check_byte_order_mark").with_file("marked.knv", MARKED_PROGRAM);
    sandbox
        .compiler(&["check", "marked.knv"])
        .assert_exit_code(0);
}

#[test]
fn types_prints_each_function() {
    let sandbox = Sandbox::admitted("types").with_file("greeting.knv", GREETING);
    let types = sandbox.compiler(&["types", "greeting.knv"]);
    insta::assert_snapshot!(types.assert_exit_code(0).stdout());
}

#[test]
fn types_prints_inferred_struct_derives() {
    let sandbox = Sandbox::admitted("types_structs").with_file("structs.knv", STRUCTS);
    let types = sandbox.compiler(&["types", "structs.knv"]);
    insta::assert_snapshot!(types.assert_exit_code(0).stdout());
}

#[test]
fn signatures_is_an_unknown_command() {
    let sandbox = Sandbox::admitted("signatures_unknown").with_file("greeting.knv", GREETING);
    let signatures = sandbox.compiler(&["signatures", "greeting.knv"]);
    let stderr = signatures.assert_exit_code(2).stderr();
    assert_eq!(
        stderr.lines().next(),
        Some("error: unrecognized subcommand 'signatures'")
    );
}

#[test]
fn doc_ends_quietly_when_its_reader_closes() {
    let sandbox = Sandbox::admitted("doc_closed_pipe");
    sandbox
        .compiler_writing_to_a_closed_pipe(&["doc", "if"])
        .assert_silent_success();
}

#[test]
#[cfg(target_os = "linux")]
fn doc_reports_a_standard_output_it_cannot_write() {
    let sandbox = Sandbox::admitted("doc_unwritable");
    let doc = sandbox.compiler_writing_to_a_full_device(&["doc", "if"]);
    assert!(
        doc.assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot write standard output: "),
        "{}",
        doc.stderr()
    );
}

#[test]
fn doc_keeps_its_exit_code_when_its_error_reader_closes() {
    let sandbox = Sandbox::admitted("doc_closed_error_pipe").with_file("unbound.knv", UNBOUND_NAME);
    let arguments = ["doc", "--file", "unbound.knv", "main"];
    sandbox.assert_exit_code_with_a_closed_error_pipe(&arguments, 1);
}

#[test]
fn check_keeps_its_exit_code_when_its_error_reader_closes() {
    let sandbox =
        Sandbox::admitted("check_closed_error_pipe").with_file("unbound.knv", UNBOUND_NAME);
    let arguments = ["check", "unbound.knv"];
    sandbox.assert_exit_code_with_a_closed_error_pipe(&arguments, 1);
}

#[test]
fn run_keeps_its_exit_code_when_its_error_reader_closes() {
    let sandbox = Sandbox::admitted("run_closed_error_pipe").with_file("unbound.knv", UNBOUND_NAME);
    let arguments = ["run", "unbound.knv"];
    sandbox.assert_exit_code_with_a_closed_error_pipe(&arguments, 1);
}

#[test]
fn emit_ends_quietly_when_its_reader_closes() {
    let sandbox = Sandbox::admitted("emit_closed_pipe").with_file("greeting.knv", GREETING);
    sandbox
        .compiler_writing_to_a_closed_pipe(&["emit", "greeting.knv"])
        .assert_silent_success();
}

#[test]
fn expand_ends_quietly_when_its_reader_closes() {
    let sandbox = Sandbox::admitted("expand_closed_pipe").with_file("greeting.knv", GREETING);
    sandbox
        .compiler_writing_to_a_closed_pipe(&["expand", "greeting.knv"])
        .assert_silent_success();
}

#[test]
fn types_ends_quietly_when_its_reader_closes() {
    let sandbox = Sandbox::admitted("types_closed_pipe").with_file("greeting.knv", GREETING);
    sandbox
        .compiler_writing_to_a_closed_pipe(&["types", "greeting.knv"])
        .assert_silent_success();
}

#[test]
fn doc_prints_the_page_of_a_prelude_term() {
    let sandbox = Sandbox::admitted("doc_prelude");
    let doc = sandbox.compiler(&["doc", "defn"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(defmacro defn (name parameters body ...))\n\nDefines a function: (defn name (parameter ...) body ...).\n\nA string before at least one more body form is the docstring.\n\n```\n(defn twice (x)\n  \"Doubles a number.\"\n  (* 2 x))\n\n(twice 4)\n=> 8\n```\n"
    );
}

#[test]
fn doc_prints_the_header_that_documents_a_prelude_term() {
    let sandbox = Sandbox::admitted("doc_document_header");
    let doc = sandbox.compiler(&["doc", "str"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(str part ...)\n\nBuilds a [string] from its parts.\n\nA string literal part is literal text, a `duration` part prints with Rust's\n`Debug`, as `250ms`, and any other part prints with [display]. `(str x)`\nemits `x.to_string()`, and `str` as a value is that one-part function, so\n`(map (iter years) str)` turns each year into a `string`.\n\n(str \"year \" 2026)\n=> \"year 2026\"\n\n(-> (vec 1 2) iter (map str) collect)\n=> (vec (str 1) (str 2))\n"
    );
}

#[test]
fn doc_prints_the_page_of_a_kernel_form() {
    let sandbox = Sandbox::admitted("doc_kernel_form");
    let doc = sandbox.compiler(&["doc", "match"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(match value (pattern body ...) ...)\n\nEvaluates the body of the first arm whose pattern matches the value.\n\nAn arm's body is a [do], so its last form is the arm's value.\n\nA pattern is [_], a literal, a bare name, `(case pattern ...)`,\n`(case :field pattern ...)`, `(type-name pattern ...)` or\n`(type-name :field pattern ...)`. It emits a Rust `match`.\n\n(match 3 (0 \"zero\") (_ \"other\"))\n=> \"other\"\n\n(match (pair 1 2) ((pair left _) left))\n=> 1\n"
    );
}

#[test]
fn doc_prints_the_page_of_a_kernel_type() {
    let sandbox = Sandbox::admitted("doc_kernel_type");
    let doc = sandbox.compiler(&["doc", "int"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "int\n\nHolds an integer, Knave's default: a signed 64-bit integer, as Rust's\n`i64` is.\n\n`i64` is another name for this type. Write it where the width is the\npoint, as in a Rust template. A large collection of small numbers can\nuse [u8], [u16] or [i32] to save memory.\n\nAn integer literal whose type stays open defaults to `int`.\n\n(the int 3)\n=> 3\n\n(infer 1)\n=> \"int\"\n"
    );
}

#[test]
fn doc_of_f64_prints_the_page_of_float() {
    let sandbox = Sandbox::admitted("doc_float_other_name");
    let other = sandbox.compiler(&["doc", "f64"]);
    let shown = sandbox.compiler(&["doc", "float"]);
    assert_eq!(
        other.assert_exit_code(0).stdout(),
        shown.assert_exit_code(0).stdout()
    );
    assert!(shown.assert_exit_code(0).stdout().starts_with("float\n\n"));
}

#[test]
fn types_prints_a_written_f64_as_float() {
    let sandbox = Sandbox::admitted("types_float_name").with_file(
        "rates.knv",
        "(type adjust (fn (f64) float))\n(defn adjust (value) value)\n(defn main () (do))\n",
    );
    let types = sandbox.compiler(&["types", "rates.knv"]);
    assert_eq!(
        types.assert_exit_code(0).stdout(),
        "(type adjust (fn (float) float))\n(type main (fn () unit))\n"
    );
}

#[test]
fn doc_of_another_name_of_a_kernel_type_prints_its_page() {
    let sandbox = Sandbox::admitted("doc_kernel_type_other_name");
    let other = sandbox.compiler(&["doc", "i64"]);
    let shown = sandbox.compiler(&["doc", "int"]);
    assert_eq!(
        other.assert_exit_code(0).stdout(),
        shown.assert_exit_code(0).stdout()
    );
}

#[test]
fn doc_prints_the_page_of_a_kernel_constant() {
    let sandbox = Sandbox::admitted("doc_kernel_constant");
    let doc = sandbox.compiler(&["doc", "true"]);
    assert_eq!(doc.assert_exit_code(0).stdout(), TRUE_PAGE);
}

#[test]
fn doc_prints_the_call_form_of_template() {
    let sandbox = Sandbox::admitted("doc_template");
    let doc = sandbox.compiler(&["doc", "template"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(template form)\n\nBuilds a form from a quoted form with holes in it.\n\n`(unquote x)` puts the value of `x` in place, and `(splice xs)` puts each\nform of the list `xs` in place, as in\n`(template (def (unquote name) (splice body)))`.\n\n```\n(defmacro twice (x)\n  (template (* 2 (unquote x))))\n\n(twice 4)\n=> 8\n```\n"
    );
}

#[test]
fn doc_prints_the_explanation_of_a_diagnostic_code() {
    let sandbox = Sandbox::admitted("doc_code_explanation");
    let doc = sandbox.compiler(&["doc", "L0501"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some("L0501: use after move"));
    assert!(page.contains("## Erroneous example"));
}

#[test]
fn doc_looks_up_a_code_name_as_a_term() {
    let sandbox = Sandbox::admitted("doc_code_name");
    let doc = sandbox.compiler(&["doc", "--color", "never", "use-after-move"]);
    assert!(
        doc.assert_exit_code(1)
            .stderr()
            .starts_with("error[L0201]: cannot find `use-after-move` in this scope")
    );
}

#[test]
fn doc_looks_up_an_unknown_code_as_a_term() {
    let sandbox = Sandbox::admitted("doc_unknown_code");
    let doc = sandbox.compiler(&["doc", "--color", "never", "L0999"]);
    assert!(
        doc.assert_exit_code(1)
            .stderr()
            .starts_with("error[L0201]: cannot find `L0999` in this scope")
    );
}

#[test]
fn doc_explains_the_code_of_a_lint_rule_by_the_rule_s_docstring() {
    let sandbox = Sandbox::admitted("doc_rule_code");
    let doc = sandbox.compiler(&["doc", "--color", "never", "L0801"]);
    let page = doc.assert_exit_code(0).stdout();
    assert!(
        page.starts_with("L0801: unused binding\n\nReports a local binding that nothing reads")
    );
    assert!(page.contains("## Erroneous example\n\n```knave\n"));
}

#[test]
fn doc_explains_a_lint_code_by_the_docstring_where_its_wording_lives() {
    let sandbox = Sandbox::admitted("doc_link_code");
    let doc = sandbox.compiler(&["doc", "--color", "never", "L0802"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some("L0802: unmatched link"));
    assert!(page.contains("## Erroneous example"));
}

#[test]
fn doc_explains_a_lint_of_the_compiler_by_its_code_page() {
    let sandbox = Sandbox::admitted("doc_compiler_lint_code");
    let doc = sandbox.compiler(&["doc", "L0803"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some("L0803: unreachable arm"));
    assert!(page.contains("## Erroneous example"));
}

#[test]
fn doc_finds_a_lint_rule_by_its_name() {
    let sandbox = Sandbox::admitted("doc_rule_name");
    let doc = sandbox.compiler(&["doc", "--color", "never", "unused-binding"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some("(unused-binding table)"));
}

#[test]
fn doc_explains_each_lint_rule_s_code_and_finds_it_by_its_name() {
    let sandbox = Sandbox::admitted("doc_parameter_rule");
    let code_page = sandbox.compiler(&["doc", "--color", "never", "L0806"]);
    let page = code_page.assert_exit_code(0).stdout();
    assert!(page.starts_with("L0806: unused parameter\n\nReports a function parameter"));
    let name_page = sandbox.compiler(&["doc", "--color", "never", "unused-parameter"]);
    let page = name_page.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some("(unused-parameter table)"));
}

#[test]
fn doc_types_finds_a_lint_rule_by_its_name() {
    let sandbox = Sandbox::admitted("doc_types_rule_name");
    let doc = sandbox.compiler(&["doc", "--color", "never", "--types", "unused-binding"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some("(unused-binding table)"));
}

#[test]
fn doc_looks_up_the_name_of_a_lint_of_the_compiler_as_a_term() {
    let sandbox = Sandbox::admitted("doc_compiler_lint_name");
    let doc = sandbox.compiler(&["doc", "--color", "never", "unreachable-arm"]);
    assert!(
        doc.assert_exit_code(1)
            .stderr()
            .starts_with("error[L0201]: cannot find `unreachable-arm` in this scope")
    );
}

#[test]
fn doc_prefers_a_program_s_own_name_to_a_lint_rule() {
    let sandbox = Sandbox::admitted("doc_rule_name_taken").with_file(
        "shelf.knv",
        "(defn unused-binding ()\n  \"Counts the shelves.\"\n  3)\n",
    );
    let doc = sandbox.compiler(&[
        "doc",
        "--color",
        "never",
        "--file",
        "shelf.knv",
        "unused-binding",
    ]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(defn unused-binding ())\n\nCounts the shelves.\n"
    );
}

#[test]
fn doc_reads_the_lint_rules_of_the_compiler_s_own_prelude() {
    let sandbox = Sandbox::admitted("doc_rule_of_project_prelude")
        .with_file(&Language::project_file_name(), "(defproject shelf)\n")
        .with_file("src/main.knv", "(defn main () (println 1))\n")
        .with_file("prelude/lint.knv", PROJECT_LINT_RULES);
    let doc_of = |term: &str| {
        let arguments = ["doc", "--color", "never", "--file", "src/main.knv", term];
        sandbox.compiler(&arguments)
    };
    assert!(
        doc_of("fake-rule")
            .assert_exit_code(1)
            .stderr()
            .starts_with("error[L0201]: cannot find `fake-rule` in this scope")
    );
    let page = doc_of("unused-binding").assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some("(unused-binding table)"));
}

#[test]
fn doc_takes_a_term_that_starts_with_a_hyphen() {
    let sandbox = Sandbox::admitted("doc_hyphen");
    let doc = sandbox.compiler(&["doc", "->"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some(THREADING_HEADER));
}

#[test]
fn doc_apropos_lists_the_prelude_names_that_hold_the_text() {
    let sandbox = Sandbox::admitted("doc_apropos");
    let doc = sandbox.compiler(&["doc", "(apropos sort)"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(apropos sort)\n\ninto-sorted-map sort! sort-by! sorted-map\n"
    );
}

#[test]
fn doc_apropos_ignores_case() {
    let sandbox = Sandbox::admitted("doc_apropos_case");
    let doc = sandbox.compiler(&["doc", "(apropos SORT)"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(apropos SORT)\n\ninto-sorted-map sort! sort-by! sorted-map\n"
    );
}

#[test]
fn doc_apropos_without_a_match_points_to_find_doc() {
    let sandbox = Sandbox::admitted("doc_apropos_none");
    let doc = sandbox.compiler(&["doc", "(apropos zzqx)"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(apropos zzqx)\n\nNo matches. Try (find-doc zzqx) to search docstrings.\n"
    );
}

#[test]
fn doc_find_doc_without_a_match_succeeds() {
    let sandbox = Sandbox::admitted("doc_find_doc_none");
    let doc = sandbox.compiler(&["doc", "(find-doc zzqx)"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(find-doc zzqx)\n\nNo matches.\n"
    );
}

#[test]
fn doc_finds_the_page_of_assert_imported_from_prelude_test() {
    let sandbox = Sandbox::admitted("doc_imported_assert").with_file("main.knv", PADDING_TESTS);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "assert"]);
    let page = doc.assert_exit_code(0).stdout();
    assert!(
        page.starts_with("(assert form)\n\nEnds the test with a failure unless `form` is true.")
    );
}

#[test]
fn doc_find_doc_finds_a_term_through_the_body_of_its_docstring() {
    let sandbox = Sandbox::admitted("doc_find_doc_body").with_file("main.knv", DOCUMENTED_TWICE);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "(find-doc widgets)"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(find-doc widgets)\n\n(defn twice (x))\n    Doubles a number.\n"
    );
}

#[test]
fn doc_takes_a_search_text_that_starts_with_hyphens() {
    let sandbox = Sandbox::admitted("doc_search_hyphens");
    let doc = sandbox.compiler(&["doc", "(find-doc --zzqx)"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(find-doc --zzqx)\n\nNo matches.\n"
    );
}

#[test]
fn doc_dir_lists_the_exports_of_a_module() {
    let sandbox = Sandbox::admitted("doc_dir_module")
        .with_file("geometry.knv", GEOMETRY)
        .with_file("main.knv", GEOMETRY_ENTRY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "(dir geometry)"]);
    assert_eq!(doc.assert_exit_code(0).stdout(), "(dir geometry)\n\narea\n");
}

#[test]
fn doc_dir_lists_the_names_of_the_entry_module() {
    let sandbox = Sandbox::admitted("doc_dir_entry").with_file("main.knv", DOCUMENTED_TWICE);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "(dir)"]);
    assert_eq!(doc.assert_exit_code(0).stdout(), "(dir)\n\nmain twice\n");
}

#[test]
fn doc_write_writes_a_page_per_module_and_the_marker() {
    let sandbox = Sandbox::with_documented_project("doc_write_pages");
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(
        sandbox.files_under("doc"),
        [".knave-doc", "geometry/area.md", "main.md"]
    );
    assert_eq!(
        sandbox.contents("doc/geometry/area.md"),
        format!("# geometry/area\n\n{AREA_SECTION}")
    );
}

#[test]
fn doc_write_removes_the_page_of_a_deleted_module() {
    let sandbox = Sandbox::with_documented_project("doc_write_deleted");
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    let sandbox = sandbox.without_file("src/geometry/area.knv");
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(sandbox.files_under("doc"), [".knave-doc", "main.md"]);
}

#[test]
fn doc_write_refuses_a_folder_that_holds_other_files() {
    let sandbox = Sandbox::with_documented_project("doc_write_foreign")
        .with_file("site/content/install.md", "kept\n");
    let write = sandbox.compiler(&["doc", "--write", "--output", "site/content"]);
    assert_eq!(
        write.assert_exit_code(2).stderr(),
        "error: `site/content` holds files that `knave doc --write` did not write\nhelp: name an empty folder with `--output`, or empty `site/content`\n"
    );
    assert_eq!(sandbox.files_under("site/content"), ["install.md"]);
    assert_eq!(sandbox.contents("site/content/install.md"), "kept\n");
}

#[test]
fn doc_write_writes_into_an_empty_output_folder() {
    let sandbox = Sandbox::with_documented_project("doc_write_empty_output");
    fs::create_dir_all(sandbox.directory.join("pages")).expect("the sandbox makes folders");
    sandbox
        .compiler(&["doc", "--write", "--output", "pages"])
        .assert_silent_success();
    assert_eq!(
        sandbox.files_under("pages"),
        [".knave-doc", "geometry/area.md", "main.md"]
    );
}

#[test]
fn doc_write_reports_an_output_that_is_a_file() {
    let sandbox = Sandbox::with_documented_project("doc_write_file_output");
    let write = sandbox.compiler(&["doc", "--write", "--output", "project.knv"]);
    assert!(
        write
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot write the pages into `project.knv`: "),
        "{}",
        write.stderr()
    );
}

#[test]
fn doc_write_reports_a_folder_it_cannot_write() {
    let sandbox = Sandbox::with_documented_project("doc_write_read_only");
    let folder = sandbox.directory.join("pages");
    fs::create_dir_all(&folder).expect("the sandbox makes folders");
    fs::set_permissions(&folder, fs::Permissions::from_mode(Sandbox::READ_ONLY))
        .expect("the sandbox marks folders read-only");
    let write = sandbox.compiler(&["doc", "--write", "--output", "pages"]);
    fs::set_permissions(&folder, fs::Permissions::from_mode(Sandbox::EXECUTABLE))
        .expect("the sandbox restores the folder");
    assert!(
        write
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot write the pages into `pages`: "),
        "{}",
        write.stderr()
    );
}

#[test]
fn doc_write_lays_out_the_code_blocks_of_a_page() {
    let sandbox = Sandbox::with_documented_project("doc_write_code_layout")
        .with_file("src/lengths.knv", LONG_TYPED_LENGTHS);
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(sandbox.contents("doc/lengths.md"), LONG_TYPED_LENGTHS_PAGE);
}

#[test]
fn fmt_reads_a_bare_arrow_as_prose_and_a_tilde_block_as_a_fence() {
    let sandbox = Sandbox::admitted("fmt_bare_arrow_tilde_fence")
        .with_file("pick.knv", BARE_ARROW_AND_TILDE_FENCE);
    sandbox.compiler(&["fmt", "pick.knv"]).assert_exit_code(0);
    assert_eq!(
        sandbox.contents("pick.knv"),
        BARE_ARROW_AND_TILDE_FENCE_LAID_OUT
    );
}

#[test]
fn test_reads_a_bare_arrow_as_prose_and_a_tilde_block_as_a_fence() {
    let sandbox = Sandbox::admitted("test_bare_arrow_tilde_fence")
        .with_file("pick.knv", BARE_ARROW_AND_TILDE_FENCE);
    sandbox.compiler(&["test", "pick.knv"]).assert_exit_code(0);
}

#[test]
fn doc_write_reads_a_bare_arrow_as_prose_and_a_tilde_block_as_a_fence() {
    let sandbox = Sandbox::with_documented_project("doc_write_bare_arrow_tilde_fence")
        .with_file("src/pick.knv", BARE_ARROW_AND_TILDE_FENCE);
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(
        sandbox.contents("doc/pick.md"),
        BARE_ARROW_AND_TILDE_FENCE_PAGE
    );
}

#[test]
fn doc_write_warns_of_page_code_that_does_not_read_and_keeps_it() {
    let sandbox = Sandbox::with_documented_project("doc_write_unreadable_page_code")
        .with_file("src/pick.knv", UNREADABLE_PAGE_FENCE);
    let write = sandbox.compiler(&["doc", "--write"]);
    write.assert_exit_code(0);
    assert!(write.stderr().contains("warning[L0109]"));
    assert!(
        sandbox
            .contents("doc/pick.md")
            .contains("```knave\n(pick   1\n```")
    );
}

#[test]
fn doc_write_keeps_a_fence_that_holds_a_multi_line_string() {
    let sandbox = Sandbox::with_documented_project("doc_write_multi_line_string")
        .with_file("src/lines.knv", MULTI_LINE_STRING_FENCE);
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert!(
        sandbox
            .contents("doc/lines.md")
            .contains("```knave\n(count-lines   \"first\n  second\")\n```")
    );
}

#[test]
fn doc_write_keeps_the_text_of_a_multi_line_string_in_an_example() {
    let sandbox = Sandbox::with_documented_project("doc_write_multi_line_string_example")
        .with_file("src/lines.knv", MULTI_LINE_STRING_EXAMPLE);
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert!(
        sandbox
            .contents("doc/lines.md")
            .contains("```knave\n(count-lines \"a\n    b\")\n=> 2\n```")
    );
}

#[test]
fn doc_write_tracks_strings_only_in_docstring_code() {
    let sandbox = Sandbox::with_documented_project("doc_write_quotes_outside_code")
        .with_file("src/wrap.knv", QUOTES_OUTSIDE_CODE);
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert!(
        sandbox
            .contents("doc/wrap.md")
            .ends_with(QUOTES_OUTSIDE_CODE_BODY)
    );
}

#[test]
fn doc_write_shows_no_type_for_a_macro_or_a_struct() {
    let sandbox = Sandbox::with_documented_project("doc_write_untyped")
        .with_file("src/shapes.knv", UNTYPED_SHAPES);
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(sandbox.contents("doc/shapes.md"), UNTYPED_SHAPES_PAGE);
}

#[test]
fn doc_write_prelude_gives_two_names_of_one_type_one_section() {
    let sandbox = Sandbox::admitted("doc_write_prelude_int");
    sandbox
        .compiler(&["doc", "--write", "--prelude"])
        .assert_silent_success();
    let page = sandbox.contents("doc/prelude.md");
    assert!(page.contains("<a id=\"int\"></a>\n<a id=\"i64\"></a>\n\n## `int`\n"));
    assert!(page.contains("```\n\nAlso written `i64`.\n\n"));
    assert!(page.contains("<a id=\"float\"></a>\n<a id=\"f64\"></a>\n\n## `float`\n"));
    assert!(page.contains("```\n\nAlso written `f64`.\n\n"));
    assert!(!page.contains("## `f64`"));
    assert!(!page.contains("## `i64`"));
}

#[test]
fn doc_write_prelude_gives_a_term_of_two_modules_to_the_first_embedded_one() {
    let sandbox = Sandbox::admitted("doc_write_prelude_owner");
    sandbox
        .compiler(&["doc", "--write", "--prelude"])
        .assert_silent_success();
    let section = "## `hash-map`\n";
    assert!(sandbox.contents("doc/prelude/types.md").contains(section));
    assert!(!sandbox.contents("doc/prelude/map.md").contains(section));
}

#[test]
fn doc_write_prelude_writes_a_page_per_public_prelude_module() {
    let sandbox = Sandbox::admitted("doc_write_prelude");
    sandbox
        .compiler(&["doc", "--write", "--prelude"])
        .assert_silent_success();
    let pages: Vec<String> = PRELUDE_PAGES
        .iter()
        .map(|page| format!("prelude/{page}.md"))
        .collect();
    let mut expected = [
        vec![".knave-doc".to_string(), "prelude.md".to_string()],
        pages,
    ]
    .concat();
    expected.sort();
    assert_eq!(sandbox.files_under("doc"), expected);
    assert!(
        sandbox
            .contents("doc/prelude/option.md")
            .contains(UNWRAP_OR_SECTION)
    );
    assert!(
        sandbox
            .contents("doc/prelude/iterator.md")
            .contains(FOR_EACH_HEADER_BLOCK)
    );
    assert!(
        sandbox
            .contents("doc/prelude.md")
            .contains(PRELUDE_REEXPORT)
    );
    assert!(
        sandbox
            .contents("doc/prelude/vec.md")
            .contains(VEC_REEXPORT)
    );
}

#[test]
fn doc_write_links_a_reexport_to_the_module_that_defines_it() {
    let sandbox = Sandbox::admitted("doc_write_reexport_home")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/a.knv", "(use b size)\n\n(export size)\n")
        .with_file(
            "src/b.knv",
            "(export size)\n\n(defn size () \"Counts.\" 1)\n",
        );
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(
        sandbox.contents("doc/a.md"),
        "# a\n\n\n## Re-exported names\n\n- [`size`](b.md#size)\n"
    );
}

#[test]
fn doc_write_keeps_the_defining_module_of_a_name_a_later_module_reexports() {
    let sandbox = Sandbox::admitted("doc_write_first_defining_home")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/a.knv", "(use c size)\n\n(export size)\n")
        .with_file(
            "src/c.knv",
            "(export size)\n\n(defn size () \"Counts.\" 1)\n",
        )
        .with_file("src/d.knv", "(use c size)\n\n(export size)\n");
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert!(sandbox.contents("doc/c.md").contains("## `size`"));
    assert!(sandbox.contents("doc/a.md").contains("[`size`](c.md#size)"));
    assert!(sandbox.contents("doc/d.md").contains("[`size`](c.md#size)"));
}

#[test]
fn doc_write_links_a_bracketed_name_that_ends_a_line() {
    let sandbox = Sandbox::admitted("doc_write_line_end_link")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file(
            "src/a.knv",
            "(export size tally)\n\n(defn size () \"x [zzz]\" 1)\n\n(defn tally () \"see [size]\" 2)\n",
        );
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(0);
    let page = sandbox.contents("doc/a.md");
    assert!(page.contains("\n\nx [zzz]\n"));
    assert!(page.contains("\n\nsee [size](#size)\n"));
}

#[test]
fn doc_write_keeps_a_bracketed_name_that_matches_no_term_as_written() {
    let sandbox = Sandbox::with_unmatched_links("doc_write_unmatched_page");
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(0);
    let page = sandbox.contents("doc/a.md");
    assert!(page.contains("\n\nReads the [optoin] from `text`.\n"));
}

#[test]
fn doc_write_warns_at_a_bracketed_name_that_matches_no_term() {
    let sandbox = Sandbox::with_unmatched_links("doc_write_unmatched_warning");
    let doc = sandbox.compiler(&["doc", "--write"]);
    insta::assert_snapshot!(doc.assert_exit_code(0).stderr());
}

#[test]
fn doc_write_reads_a_project_whose_entry_sits_at_its_root() {
    let sandbox = Sandbox::admitted("doc_write_root_entry")
        .with_file(&Language::project_file_name(), ROOT_ENTRY_PROJECT)
        .with_file("main.knv", ROOT_ENTRY);
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(sandbox.files_under("doc"), [".knave-doc", "main.md"]);
}

#[test]
fn doc_write_leaves_out_the_tasks_and_tests_folders() {
    let sandbox = Sandbox::admitted("doc_write_tasks_and_tests")
        .with_file(&Language::project_file_name(), ROOT_ENTRY_PROJECT)
        .with_file("main.knv", ROOT_ENTRY)
        .with_file("tasks/build.knv", HELPER_TASK)
        .with_file("tests/build.knv", HELPER_TASK_TEST);
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(sandbox.files_under("doc"), [".knave-doc", "main.md"]);
}

#[test]
fn doc_write_leaves_out_a_library_inside_the_project() {
    let sandbox = Sandbox::admitted("doc_write_inner_library")
        .with_file(&Language::project_file_name(), ROOT_ENTRY_PROJECT)
        .with_file("main.knv", ROOT_ENTRY)
        .with_file("vendor/hints/project.knv", "(defproject hints)\n")
        .with_file(
            "vendor/hints/src/lib.knv",
            "(use labels label)\n\n(export hint)\n\n(def hint label)\n",
        )
        .with_file(
            "vendor/hints/src/labels.knv",
            "(export label)\n\n(def label 1)\n",
        );
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(sandbox.files_under("doc"), [".knave-doc", "main.md"]);
}

#[test]
fn doc_write_stays_inside_the_source_root() {
    let sandbox = Sandbox::with_documented_project("doc_write_outside_link")
        .with_file("elsewhere/far.knv", "(export far)\n\n(def far 1)\n");
    std::os::unix::fs::symlink(
        sandbox.directory.join("elsewhere"),
        sandbox.directory.join("src/linked"),
    )
    .expect("the sandbox makes links");
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(
        sandbox.files_under("doc"),
        [".knave-doc", "geometry/area.md", "main.md"]
    );
}

#[test]
fn doc_write_reads_only_source_files_outside_hidden_folders() {
    let sandbox = Sandbox::with_documented_project("doc_write_hidden")
        .with_file("src/.cache/old.knv", "(export old)\n\n(def old 1)\n")
        .with_file("src/notes.txt", "(export notes)\n");
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert_eq!(
        sandbox.files_under("doc"),
        [".knave-doc", "geometry/area.md", "main.md"]
    );
}

#[test]
fn doc_write_refuses_a_file_that_cannot_be_a_module() {
    let sandbox =
        Sandbox::with_documented_project("doc_write_unnamable").with_file("src/odd name.knv", "");
    let write = sandbox.compiler(&["doc", "--write"]);
    assert_eq!(
        write.assert_exit_code(2).stderr(),
        "error: `src/odd name.knv` cannot be a module, because a module path cannot hold a space, a parenthesis, a quote or a semicolon\nhelp: rename the file\n"
    );
}

#[test]
fn doc_write_refuses_a_file_that_takes_a_library_module() {
    let sandbox = Sandbox::admitted("doc_write_library_module")
        .with_fixture_tree("libraries")
        .with_file(
            "tested-app/src/hints.knv",
            "(export shadowed)\n(defn shadowed () 1)\n",
        );
    let write = sandbox.compiler_in("tested-app", &["doc", "--write"]);
    insta::assert_snapshot!(write.assert_exit_code(1).stderr());
    assert!(!sandbox.directory.join("tested-app/doc").exists());
}

#[test]
fn doc_write_refuses_a_file_that_takes_a_compiler_module() {
    let sandbox = Sandbox::with_documented_project("doc_write_compiler_module")
        .with_file("src/prelude/extra.knv", "");
    let write = sandbox.compiler(&["doc", "--write"]);
    assert!(
        write.assert_exit_code(1).stderr().contains("error[L0257]"),
        "{}",
        write.stderr()
    );
    assert!(!sandbox.directory.join("doc").exists());
}

#[test]
fn doc_write_gives_each_page_the_type_of_its_own_name() {
    let sandbox = Sandbox::admitted("doc_write_same_name")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file(
            "src/a.knv",
            "(export size)\n\n(defn size () \"Counts.\" 1)\n",
        )
        .with_file(
            "src/b.knv",
            "(export size)\n\n(defn size () \"Names.\" \"big\")\n",
        );
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert!(
        sandbox
            .contents("doc/a.md")
            .contains("\n\n(type size (fn () int))\n```")
    );
    assert!(
        sandbox
            .contents("doc/b.md")
            .contains("\n\n(type size (fn () str))\n```")
    );
}

#[test]
fn doc_write_shows_the_type_a_module_gives_its_own_name() {
    let sandbox = Sandbox::admitted("doc_write_own_type")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file(
            "src/main.knv",
            "(use geometry/area square-area)\n\n(defn main () (println (square-area 2)))\n",
        )
        .with_file(
            "src/geometry/area.knv",
            "(export square-area)\n\n(defn square-area (side) \"Squares a side.\" (* side side))\n",
        );
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert!(
        sandbox
            .contents("doc/geometry/area.md")
            .contains("\n\n(type square-area\n  (where ((a number)) (fn (a) a)))\n```")
    );
}

#[test]
fn doc_write_errors_writes_the_index_and_a_page_per_code() {
    let sandbox = Sandbox::admitted("doc_write_errors");
    sandbox
        .compiler(&["doc", "--write", "--errors"])
        .assert_silent_success();
    let files = sandbox.files_under("doc");
    assert!(files.contains(&"errors.md".to_string()));
    assert!(files.contains(&"errors/L0501.md".to_string()));
    assert!(files.contains(&"errors/L0108.md".to_string()));
    assert!(!files.contains(&"prelude.md".to_string()));
    let index = sandbox.contents("doc/errors.md");
    assert!(index.contains("| [L0501](errors/L0501.md) | use after move |\n"));
    assert!(index.contains("| [L0108](errors/L0108.md) | list too deep |\n"));
    let page = sandbox.contents("doc/errors/L0501.md");
    assert!(page.starts_with("# L0501: use after move\n\n"));
}

#[test]
fn doc_write_errors_writes_a_lint_rule_s_docstring_as_its_code_page() {
    let sandbox = Sandbox::admitted("doc_write_errors_rule");
    sandbox
        .compiler(&["doc", "--write", "--errors"])
        .assert_silent_success();
    let index = sandbox.contents("doc/errors.md");
    assert!(index.contains("| [L0801](errors/L0801.md) | unused binding |\n"));
    let page = sandbox.contents("doc/errors/L0801.md");
    assert!(
        page.starts_with("# L0801: unused binding\n\nReports a local binding that nothing reads")
    );
    assert!(page.contains("## Erroneous example\n\n```knave\n"));
}

#[test]
fn doc_write_errors_beside_the_prelude_writes_both() {
    let sandbox = Sandbox::admitted("doc_write_errors_prelude");
    sandbox
        .compiler(&["doc", "--write", "--prelude", "--errors"])
        .assert_silent_success();
    let files = sandbox.files_under("doc");
    assert!(files.contains(&"prelude.md".to_string()));
    assert!(files.contains(&"errors.md".to_string()));
}

#[test]
fn doc_write_reference_writes_the_index_and_each_page() {
    let sandbox = Sandbox::admitted("doc_write_reference");
    sandbox
        .compiler(&["doc", "--write", "--reference", "--output", "pages"])
        .assert_silent_success();
    let reference = ReferenceSources::written();
    let written: Vec<String> = sandbox
        .files_under("pages")
        .into_iter()
        .filter(|file| !file.starts_with('.'))
        .collect();
    assert_eq!(
        written,
        reference.written_files(),
        "list each page of {} in `ReferencePages::PAGES` in src/cli/reference_pages.rs",
        ReferencePages::FOLDER
    );
    for (written_file, source) in reference.sources() {
        assert_eq!(&sandbox.contents(&format!("pages/{written_file}")), source);
    }
}

#[test]
fn doc_write_reference_writes_the_index_as_reference_md() {
    let sandbox = Sandbox::admitted("doc_write_reference_index");
    sandbox
        .compiler(&["doc", "--write", "--reference", "--output", "pages"])
        .assert_silent_success();
    let files = sandbox.files_under("pages");
    assert!(files.contains(&"reference.md".to_string()), "{files:?}");
    assert!(
        sandbox
            .contents("pages/reference.md")
            .starts_with("# Language reference\n")
    );
}

#[test]
fn doc_write_reference_beside_the_prelude_and_errors_writes_all_three() {
    let sandbox = Sandbox::admitted("doc_write_reference_prelude_errors");
    sandbox
        .compiler(&[
            "doc",
            "--write",
            "--prelude",
            "--errors",
            "--reference",
            "--output",
            "pages",
        ])
        .assert_silent_success();
    let files = sandbox.files_under("pages");
    for written in [
        "prelude.md",
        "prelude/syntax.md",
        "errors.md",
        "errors/L0501.md",
    ] {
        assert!(files.contains(&written.to_string()), "{written} is missing");
    }
    for written in ReferenceSources::written().written_files() {
        assert!(files.contains(&written), "{written} is missing");
    }
}

#[test]
fn doc_write_prelude_ignores_a_broken_project_file() {
    let sandbox = Sandbox::admitted("doc_write_prelude_broken_project")
        .with_file(&Language::project_file_name(), "(defproject\n")
        .with_file("src/notes.knv", "");
    sandbox
        .compiler_in("src", &["doc", "--write", "--prelude"])
        .assert_silent_success();
    assert!(sandbox.directory.join("doc/prelude/option.md").is_file());
}

#[test]
fn doc_write_types_a_module_from_the_whole_program_when_its_own_check_fails() {
    let sandbox = Sandbox::admitted("doc_write_whole_program_type")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/lib.knv", "(export nothing)\n\n(def nothing none)\n")
        .with_file("src/other.knv", "(export nobody)\n\n(def nobody none)\n")
        .with_file(
            "src/main.knv",
            "(use lib nothing)\n(use other nobody)\n\n(defn main ()\n  (println (unwrap-or nothing 3))\n  (println (unwrap-or nobody \"x\")))\n",
        );
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert!(
        sandbox
            .contents("doc/lib.md")
            .contains("\n(def nothing)\n\n(type nothing (option int))\n```")
    );
    assert!(
        sandbox
            .contents("doc/other.md")
            .contains("\n(def nobody)\n\n(type nobody (option str))\n```")
    );
}

#[test]
fn doc_write_refuses_a_fallback_type_that_only_a_module_outside_the_entry_program_fixes() {
    let sandbox = Sandbox::admitted("doc_write_fallback_outside_entry")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/lib.knv", "(export nothing)\n(def nothing none)\n")
        .with_file(
            "src/main.knv",
            "(use lib nothing)\n(defn main () (println \"hi\"))\n",
        )
        .with_file(
            "src/extra.knv",
            "(use lib nothing)\n(export three)\n(defn three () (unwrap-or nothing 3))\n",
        );
    let write = sandbox.compiler(&["doc", "--write"]);
    let error = write.assert_exit_code(1).stderr();
    assert!(error.contains("error[L0407]"), "{error}");
    assert!(error.contains("src/lib.knv:2:14"), "{error}");
    assert!(!sandbox.directory.join("doc").exists());
}

#[test]
fn doc_write_refuses_a_module_the_entry_program_does_not_load() {
    let sandbox = Sandbox::admitted("doc_write_unloaded_fallback")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/unused.knv", "(export nothing)\n(def nothing none)\n")
        .with_file("src/main.knv", "(defn main () (println \"hi\"))\n");
    let write = sandbox.compiler(&["doc", "--write"]);
    let error = write.assert_exit_code(1).stderr();
    assert!(error.contains("error[L0407]"), "{error}");
    assert!(error.contains("src/unused.knv:2:14"), "{error}");
    assert!(!sandbox.directory.join("doc").exists());
}

#[test]
fn doc_write_falls_back_for_a_module_whose_exports_have_no_type() {
    let sandbox = Sandbox::admitted("doc_write_untyped_fallback")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file(
            "src/lib.knv",
            "(export get-nothing)\n(def nothing none)\n(defmacro get-nothing () (template nothing))\n",
        )
        .with_file(
            "src/main.knv",
            "(use lib get-nothing)\n(defn main () (println (unwrap-or (get-nothing) 3)))\n",
        );
    sandbox
        .compiler(&["doc", "--write"])
        .assert_silent_success();
    assert!(
        sandbox
            .contents("doc/lib.md")
            .contains("(defmacro get-nothing ())")
    );
}

#[test]
fn doc_write_reports_the_error_that_fails_the_entry_program() {
    let sandbox = Sandbox::admitted("doc_write_failing_entry_program")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/lib.knv", "(export nothing)\n(def nothing none)\n")
        .with_file(
            "src/main.knv",
            "(use lib nothing)\n\n(defn main ()\n  (println (+ 1 \"x\"))\n  (println (unwrap-or nothing 3)))\n",
        );
    let write = sandbox.compiler(&["doc", "--write"]);
    let error = write.assert_exit_code(1).stderr();
    assert!(error.contains("error[L0401]"), "{error}");
    assert!(error.contains("src/main.knv:4:17"), "{error}");
    assert!(!error.contains("L0407"), "{error}");
}

#[test]
fn doc_write_reports_an_entry_it_cannot_read() {
    let sandbox = Sandbox::admitted("doc_write_unreadable_entry")
        .with_file(&Language::project_file_name(), DOCUMENTED_PROJECT)
        .with_file("src/lib.knv", "(export nothing)\n(def nothing none)\n")
        .with_file("src/main.knv/notes.txt", "");
    let write = sandbox.compiler(&["doc", "--write"]);
    let error = write.assert_exit_code(2).stderr();
    assert!(error.starts_with("error: cannot read `"), "{error}");
    assert!(error.contains("main.knv`"), "{error}");
    assert!(!error.contains("L0407"), "{error}");
}

#[test]
fn doc_write_outside_a_project_is_a_usage_error() {
    let sandbox = Sandbox::admitted("doc_write_no_project");
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(2);
}

#[test]
fn doc_write_takes_no_term() {
    let sandbox = Sandbox::admitted("doc_write_term");
    let write = sandbox.compiler(&["doc", "--write", "defn"]);
    assert_eq!(
        write.assert_exit_code(2).stderr().lines().next(),
        Some("error: the argument '--write' cannot be used with '[TERM]'")
    );
}

#[test]
fn doc_takes_the_thread_last_term() {
    let sandbox = Sandbox::admitted("doc_thread_last");
    let doc = sandbox.compiler(&["doc", "->>"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some(THREAD_LAST_HEADER));
}

#[test]
fn doc_takes_the_minus_term() {
    let sandbox = Sandbox::admitted("doc_minus");
    let doc = sandbox.compiler(&["doc", "-"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some(MINUS_HEADER));
}

#[test]
fn doc_takes_a_program_term_that_starts_with_two_hyphens_after_the_separator() {
    let sandbox =
        Sandbox::admitted("doc_separated_program_term").with_file("main.knv", FLAG_NAMED_DEF);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "--", "--verbose"]);
    assert_eq!(doc.assert_exit_code(0).stdout(), FLAG_NAMED_DEF_PAGE);
}

#[test]
fn doc_takes_a_prelude_term_after_the_separator() {
    let sandbox = Sandbox::admitted("doc_separated_prelude_term");
    let doc = sandbox.compiler(&["doc", "--", "defn"]);
    let page = doc.assert_exit_code(0).stdout();
    assert_eq!(page.lines().next(), Some(DEFN_HEADER));
}

#[test]
fn doc_reports_a_term_before_and_after_the_separator() {
    let sandbox = Sandbox::admitted("doc_term_on_both_sides");
    sandbox
        .compiler(&["doc", "defn", "--", "if"])
        .assert_exit_code(2);
}

#[test]
fn doc_reports_an_unknown_flag_before_the_term() {
    let sandbox = Sandbox::admitted("doc_unknown_flag_before_term");
    let doc = sandbox.compiler(&["doc", "--typo", "twice"]);
    let stderr = doc.assert_exit_code(2).stderr();
    assert_eq!(stderr.lines().next(), Some(UNKNOWN_FLAG_ERROR));
    assert!(stderr.contains(SEPARATOR_TIP), "{stderr}");
}

#[test]
fn doc_reports_an_unknown_flag_in_place_of_the_term() {
    let sandbox = Sandbox::admitted("doc_unknown_flag_as_term");
    let doc = sandbox.compiler(&["doc", "--typo"]);
    let stderr = doc.assert_exit_code(2).stderr();
    assert_eq!(stderr.lines().next(), Some(UNKNOWN_FLAG_ERROR));
}

#[test]
fn doc_reports_a_second_term() {
    let sandbox = Sandbox::admitted("doc_second_term");
    let doc = sandbox.compiler(&["doc", "defn", "defmacro"]);
    let stderr = doc.assert_exit_code(2).stderr();
    assert_eq!(
        stderr.lines().next(),
        Some("error: unexpected argument 'defmacro' found")
    );
}

#[test]
fn doc_prints_the_page_of_an_imported_term() {
    let sandbox = Sandbox::admitted("doc_imported")
        .with_file("geometry.knv", GEOMETRY)
        .with_file("main.knv", GEOMETRY_ENTRY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "area"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(defn area (width height))\n\nMultiplies a width by a height.\n"
    );
}

#[test]
fn doc_prints_the_page_of_an_imported_module() {
    let sandbox = Sandbox::admitted("doc_module")
        .with_file("geometry.knv", DOCUMENTED_GEOMETRY)
        .with_file("main.knv", GEOMETRY_ENTRY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "(module geometry)"]);
    assert_eq!(doc.assert_exit_code(0).stdout(), GEOMETRY_PAGE);
}

#[test]
fn doc_prints_the_page_of_a_prelude_module() {
    let sandbox = Sandbox::admitted("doc_prelude_module");
    let doc = sandbox.compiler(&["doc", "(module prelude/vec)"]);
    let page = doc.assert_exit_code(0).stdout();
    let lines: Vec<&str> = page.lines().take(6).collect();
    assert_eq!(
        lines,
        [
            "(module prelude/vec)",
            "",
            "Builds, reads and reorders vectors.",
            "",
            "(at items index)",
            "    Returns a borrow of the item at an index."
        ]
    );
}

#[test]
fn doc_prints_a_module_page_without_a_type_line() {
    let sandbox = Sandbox::admitted("doc_module_types")
        .with_file("geometry.knv", DOCUMENTED_GEOMETRY)
        .with_file("main.knv", GEOMETRY_ENTRY);
    let doc = sandbox.compiler(&["doc", "--types", "--file", "main.knv", "(module geometry)"]);
    assert_eq!(doc.assert_exit_code(0).stdout(), GEOMETRY_PAGE);
}

#[test]
fn doc_lists_the_exports_of_the_entry_module() {
    let sandbox = Sandbox::admitted("doc_entry_module").with_file("main.knv", DOCUMENTED_ENTRY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "(module main)"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(module main)\n\nPrints an area.\n\n(defn main ())\n"
    );
}

#[test]
fn doc_keeps_the_page_of_a_binding_named_like_a_module() {
    let sandbox = Sandbox::admitted("doc_module_binding")
        .with_file("geometry.knv", DOCUMENTED_GEOMETRY)
        .with_file("main.knv", SHADOWING_GEOMETRY_ENTRY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "geometry"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(def geometry)\n\nNo documentation.\n"
    );
}

#[test]
fn doc_reports_an_unknown_module_at_its_path_in_the_term() {
    let sandbox = Sandbox::admitted("doc_unknown_module");
    let doc = sandbox.compiler(&["doc", "(module nowhere)"]);
    assert!(
        doc.assert_exit_code(1)
            .stderr()
            .starts_with("error[L0204]: cannot find module `nowhere`\n --> <term>:1:9\n")
    );
}

#[test]
fn doc_finds_a_module_when_the_program_binds_the_name_module() {
    let sandbox = Sandbox::admitted("doc_module_bound_head")
        .with_file("geometry.knv", DOCUMENTED_GEOMETRY)
        .with_file("main.knv", MODULE_BINDING_ENTRY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "(module geometry)"]);
    assert_eq!(doc.assert_exit_code(0).stdout(), GEOMETRY_PAGE);
}

#[test]
fn doc_reports_a_term_that_is_no_name_or_module_as_a_program_error() {
    for term in ["(f x)", "5"] {
        let sandbox = Sandbox::admitted("doc_malformed_term");
        let doc = sandbox.compiler(&["doc", term]);
        assert!(
            doc.assert_exit_code(1).stderr().starts_with(
                "error[L0301]: a documentation lookup takes a name, a module or a listing\n"
            ),
            "{term}"
        );
    }
}

#[test]
fn doc_prints_the_page_of_an_undocumented_term() {
    let sandbox = Sandbox::admitted("doc_undocumented").with_file("main.knv", UNDOCUMENTED_ENTRY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "twice"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        "(defn twice (x))\n\nNo documentation.\n"
    );
}

#[test]
fn doc_suggests_a_close_name_for_an_unknown_term() {
    let sandbox = Sandbox::admitted("doc_unknown");
    let doc = sandbox.compiler(&["doc", "defm"]);
    insta::assert_snapshot!(doc.assert_exit_code(1).stderr());
}

#[test]
fn doc_rejects_a_term_that_is_not_one_term() {
    let sandbox = Sandbox::admitted("doc_not_one_name");
    let doc = sandbox.compiler(&["doc", "x y"]);
    assert_eq!(
        doc.assert_exit_code(2).stderr(),
        "error: `x y` is not one term\n"
    );
}

#[test]
fn doc_rejects_a_term_that_does_not_read() {
    let sandbox = Sandbox::admitted("doc_unreadable_term");
    let doc = sandbox.compiler(&["doc", "("]);
    assert!(doc.assert_exit_code(2).stderr().starts_with("error[L0101]"));
}

#[test]
fn doc_reports_an_unreadable_file_as_a_usage_error() {
    let sandbox = Sandbox::admitted("doc_unreadable_file");
    let doc = sandbox.compiler(&["doc", "--file", "missing.knv", "defn"]);
    assert!(
        doc.assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot read `missing.knv`")
    );
}

#[test]
fn doc_rejects_a_term_that_is_not_one_term_before_reading_the_file() {
    let sandbox = Sandbox::admitted("doc_term_before_file");
    let doc = sandbox.compiler(&["doc", "--file", "missing.knv", "x y"]);
    assert_eq!(
        doc.assert_exit_code(2).stderr(),
        "error: `x y` is not one term\n"
    );
}

#[test]
fn doc_rejects_a_shadowing_page_body_that_returns_no_string() {
    let sandbox = Sandbox::admitted("doc_shadowed").with_file("main.knv", SHADOWING_PAGE_BODY);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "main"]);
    assert_eq!(
        doc.assert_exit_code(1).stderr(),
        "error: `doc-body` did not expand to a string\n"
    );
}

#[test]
fn doc_rejects_a_shadowing_header_that_returns_no_string() {
    let sandbox = Sandbox::admitted("doc_shadowed_header").with_file("main.knv", SHADOWING_HEADER);
    let doc = sandbox.compiler(&["doc", "--file", "main.knv", "main"]);
    assert_eq!(
        doc.assert_exit_code(1).stderr(),
        "error: `doc-header` did not expand to a string\n"
    );
}

#[test]
fn doc_types_prints_the_inferred_type_above_the_page() {
    let sandbox = Sandbox::admitted("doc_types").with_file("prog.knv", TYPED_PROGRAM);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "twice"]),
        format!("{TWICE_TYPE}\n\n{TWICE_PAGE}")
    );
}

#[test]
fn doc_types_takes_the_flag_after_the_term() {
    let sandbox = Sandbox::admitted("doc_types_after_term").with_file("prog.knv", TYPED_PROGRAM);
    let doc = sandbox.compiler(&["doc", "twice", "--file", "prog.knv", "--types"]);
    assert_eq!(
        doc.assert_exit_code(0).stdout(),
        format!("{TWICE_TYPE}\n\n{TWICE_PAGE}")
    );
}

#[test]
fn doc_types_prints_the_generic_type_of_an_uncalled_function() {
    let sandbox = Sandbox::admitted("doc_types_generic").with_file("prog.knv", TYPED_PROGRAM);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "same"]),
        "(type same (where (a) (fn (a) a)))\n\n(defn same (x))\n\nNo documentation.\n"
    );
}

#[test]
fn doc_types_prints_no_type_for_a_macro() {
    let sandbox = Sandbox::admitted("doc_types_macro");
    assert_eq!(
        sandbox.typed_page(&["when"]),
        "(when test body ...)\n\nRuns the body when the test is true.\n\nIt returns unit when the test is false. The body must return unit, and so\ndoes the call.\n\n(let (total 0)\n  (when (> 2 1) (set! total 5))\n  (= total 5))\n=> true\n\n(let (total 0)\n  (when (> 1 2) (set! total 9))\n  (= total 0))\n=> true\n"
    );
}

#[test]
fn doc_types_prints_no_type_for_a_kernel_form() {
    let sandbox = Sandbox::admitted("doc_types_kernel_form");
    assert_eq!(sandbox.typed_page(&["if"]), IF_PAGE);
}

#[test]
fn doc_types_prints_the_type_of_a_prelude_function() {
    let sandbox = Sandbox::admitted("doc_types_prelude");
    assert_eq!(
        sandbox.typed_page(&["sum"]),
        "(type sum (where ((n number)) (fn ((iterator n)) n)))\n\n(defn sum (values))\n\nAdds the items of an iterator from left to right.\n\nAn empty iterator gives 0. An overflow panics in a debug build, as `+`\ndoes. A vector passes and yields copies of its numbers. `(iter items)` is an\nerror, as its items are borrows, and so is a map.\n\n(sum (vec 1 2 3))\n=> 6\n\n(-> (range 0 0) sum)\n=> 0\n"
    );
}

#[test]
fn check_reports_an_unused_broken_definition_in_a_user_prelude_directory() {
    let sandbox = Sandbox::admitted("user_prelude_directory")
        .with_file("prog.knv", USES_PRELUDE_DIRECTORY)
        .with_file("prelude/extra.knv", BROKEN_PRELUDE_DIRECTORY_MODULE);
    let check = sandbox.compiler(&["check", "prog.knv"]);
    check.assert_exit_code(1);
    assert!(check.stderr().contains("L0401"), "{}", check.stderr());
}

#[test]
fn run_finds_main_in_an_entry_named_prelude() {
    let sandbox =
        Sandbox::admitted("entry_named_prelude").with_file("prelude.knv", MAIN_IN_PRELUDE);
    let run = sandbox.compiler(&["run", "prelude.knv"]);
    run.assert_exit_code(0);
    assert_eq!(run.stdout(), "hi\n");
}

#[test]
fn doc_types_prints_no_type_for_a_struct() {
    let sandbox = Sandbox::admitted("doc_types_struct").with_file("prog.knv", TYPED_PROGRAM);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "point"]),
        "(defstruct point)\n\nNo documentation.\n"
    );
}

#[test]
fn doc_types_prints_the_type_of_a_struct_constructor() {
    let sandbox = Sandbox::admitted("doc_types_constructor").with_file("prog.knv", TYPED_PROGRAM);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "->point"]),
        "(type ->point (fn (int int) point))\n\n(defstruct point)\n\nNo documentation.\n"
    );
}

#[test]
fn doc_types_prints_the_type_of_a_function_with_keyword_parameters() {
    let sandbox = Sandbox::admitted("doc_types_keyword").with_file("prog.knv", TYPED_PROGRAM);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "area"]),
        "(type area (fn (int int) int))\n\n(defn area (:width i64 :height i64))\n\nNo documentation.\n"
    );
}

#[test]
fn doc_types_prints_the_type_of_a_plain_definition() {
    let sandbox = Sandbox::admitted("doc_types_plain").with_file("prog.knv", TYPED_PROGRAM);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "limit"]),
        "(type limit int)\n\n(def limit)\n\nNo documentation.\n"
    );
}

#[test]
fn doc_types_prints_no_type_for_a_value_that_no_definition_binds() {
    let sandbox = Sandbox::admitted("doc_types_literal");
    assert_eq!(sandbox.typed_page(&["true"]), TRUE_PAGE);
}

#[test]
fn doc_types_prints_no_type_above_a_grouped_struct_page_beside_a_value() {
    let sandbox =
        Sandbox::admitted("doc_types_same_header").with_file("prog.knv", MACRO_STRUCT_BESIDE_A_DEF);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "point"]),
        "(defstruct point)\n\nA documented struct.\n"
    );
}

#[test]
fn doc_types_prints_no_type_above_a_documented_struct_beside_a_function() {
    let sandbox = Sandbox::admitted("doc_types_documented_struct")
        .with_file("prog.knv", DOCUMENTED_STRUCT_BESIDE_A_FUNCTION);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "point"]),
        "(defstruct point)\n\nA point on a grid.\n"
    );
}

#[test]
fn doc_types_prints_the_type_of_a_documented_function_beside_a_struct() {
    let sandbox = Sandbox::admitted("doc_types_documented_function")
        .with_file("prog.knv", DOCUMENTED_FUNCTION_BESIDE_A_STRUCT);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "point"]),
        format!("{POINT_TYPE}\n\n(defn point ())\n\nMakes the origin.\n")
    );
}

#[test]
fn doc_types_prints_the_type_of_an_undocumented_function_beside_a_struct() {
    let sandbox = Sandbox::admitted("doc_types_undocumented_function")
        .with_file("prog.knv", UNDOCUMENTED_FUNCTION_BESIDE_A_STRUCT);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "point"]),
        format!("{POINT_TYPE}\n\n(defn point ())\n\nNo documentation.\n")
    );
}

#[test]
fn doc_types_prints_the_type_of_an_undocumented_def_beside_a_struct() {
    let sandbox = Sandbox::admitted("doc_types_undocumented_def")
        .with_file("prog.knv", UNDOCUMENTED_DEF_BESIDE_A_STRUCT);
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "point"]),
        "(type point int)\n\n(def point)\n\nNo documentation.\n"
    );
}

#[test]
fn doc_types_prints_the_page_alone_when_another_definition_fails_to_type_check() {
    let sandbox =
        Sandbox::admitted("doc_types_other_fails").with_file("prog.knv", OTHER_DEFINITION_FAILS);
    let doc = sandbox.typed_lookup(&["--file", "prog.knv", "twice"]);
    assert!(doc.assert_exit_code(1).stderr().starts_with("error[L0401]"));
    assert_eq!(doc.stdout(), TWICE_PAGE);
}

#[test]
fn doc_types_prints_the_page_alone_when_its_own_definition_fails_to_type_check() {
    let sandbox =
        Sandbox::admitted("doc_types_own_fails").with_file("prog.knv", OWN_DEFINITION_FAILS);
    let doc = sandbox.typed_lookup(&["--file", "prog.knv", "twice"]);
    assert!(doc.assert_exit_code(1).stderr().starts_with("error[L0404]"));
    assert_eq!(doc.stdout(), TWICE_PAGE);
}

#[test]
fn doc_types_prints_the_type_of_an_imported_term() {
    let sandbox = Sandbox::admitted("doc_types_imported")
        .with_file("lib/numbers.knv", NUMBERS)
        .with_file("main.knv", NUMBERS_ENTRY);
    assert_eq!(
        sandbox.typed_page(&["--file", "main.knv", "twice"]),
        format!("{TWICE_TYPE}\n\n{TWICE_PAGE}")
    );
}

#[test]
fn doc_types_prints_the_type_of_the_definition_that_shadows_a_prelude_name() {
    let sandbox = Sandbox::admitted("doc_types_shadowing").with_file("main.knv", SHADOWING_SUM);
    assert_eq!(
        sandbox.typed_page(&["--file", "main.knv", "sum"]),
        "(type sum (fn (int int) int))\n\n(defn sum (left right))\n\nNo documentation.\n"
    );
}

#[test]
fn doc_types_leaves_a_page_in_the_program_untyped() {
    let sandbox = Sandbox::admitted("doc_types_in_program").with_file("prog.knv", PAGE_PROGRAM);
    let expanded = sandbox.compiler(&["expand", "prog.knv"]);
    assert!(
        expanded
            .assert_exit_code(0)
            .stdout()
            .contains(r#"(def page "(defn twice (x))\n\nDoubles a number.")"#)
    );
    assert_eq!(
        sandbox.typed_page(&["--file", "prog.knv", "page"]),
        "(type page str)\n\n(def page)\n\nNo documentation.\n"
    );
}

#[test]
fn emit_qualifies_a_struct_named_in_a_bound() {
    let sandbox = Sandbox::admitted("bound_import")
        .with_file("bound.knv", BOUND_ENTRY)
        .with_file("other/person.knv", BOUND_MODULE);
    let emitted = sandbox.compiler(&["emit", "bound.knv"]);
    let stdout = emitted.assert_exit_code(0).stdout();
    assert!(stdout.contains("std::ops::Add<crate::other::person::Person>"));
    assert!(stdout.contains("struct Person"));
}

#[test]
fn emit_waiving_ownership_refusals_writes_the_rust_of_a_refused_move() {
    let sandbox = Sandbox::admitted("emit_unowned_move").with_file("moved.knv", MOVED_VECTOR);
    sandbox
        .compiler(&["check", "moved.knv"])
        .assert_exit_code(1);
    sandbox.compiler(&["emit", "moved.knv"]).assert_exit_code(1);
    let emitted = sandbox.compiler(&["emit", "--waive-ownership-refusals", "moved.knv"]);
    let stdout = emitted.assert_exit_code(0).stdout();
    assert!(stdout.contains("let w: Vec<i64> = v;"));
}

#[test]
fn emit_waiving_ownership_refusals_still_reports_a_type_error() {
    let sandbox = Sandbox::admitted("emit_unowned_mistyped").with_file("sum.knv", MISTYPED_SUM);
    let emitted = sandbox.compiler(&["emit", "--waive-ownership-refusals", "sum.knv"]);
    assert!(emitted.assert_exit_code(1).stdout().is_empty());
}

#[test]
fn emit_help_hides_the_flag_that_waives_ownership_refusals() {
    let help = Sandbox::admitted("emit_help_hidden").compiler(&["emit", "--help"]);
    assert!(!help.assert_exit_code(0).stdout().contains("ownership"));
}

#[test]
fn check_printing_loans_lists_the_loans_live_at_each_change() {
    let sandbox = Sandbox::admitted("check_loans").with_file("held.knv", HELD_ACROSS_PUSH);
    let checked = sandbox.compiler(&["check", "--print-loans", "held.knv"]);
    assert_eq!(
        checked.assert_exit_code(0).stdout(),
        "main\n  3:16 borrow `v`: no live loan\n  4:10 change `v`: `v` lent at 3:16, held by `r`\n"
    );
}

#[test]
fn check_printing_loans_still_reports_a_type_error() {
    let sandbox = Sandbox::admitted("check_loans_mistyped").with_file("sum.knv", MISTYPED_SUM);
    let checked = sandbox.compiler(&["check", "--print-loans", "sum.knv"]);
    assert!(checked.assert_exit_code(1).stdout().is_empty());
}

#[test]
fn check_printing_text_lists_each_text_slot_decision() {
    let sandbox = Sandbox::admitted("check_text").with_file("names.knv", LITERAL_NAMES);
    let checked = sandbox.compiler(&["check", "--print-text", "names.knv"]);
    assert_eq!(
        checked.assert_exit_code(0).stdout(),
        "struct user\n  name: a 'static view, written a view\n"
    );
}

#[test]
fn check_printing_text_still_reports_a_type_error() {
    let sandbox = Sandbox::admitted("check_text_mistyped").with_file("sum.knv", MISTYPED_SUM);
    let checked = sandbox.compiler(&["check", "--print-text", "sum.knv"]);
    assert!(checked.assert_exit_code(1).stdout().is_empty());
}

#[test]
fn check_refuses_printing_text_and_loans_together() {
    let sandbox = Sandbox::admitted("check_text_and_loans").with_file("names.knv", LITERAL_NAMES);
    sandbox
        .compiler(&["check", "--print-text", "--print-loans", "names.knv"])
        .assert_exit_code(2);
}

#[test]
fn check_help_hides_the_flag_that_prints_text() {
    let help = Sandbox::admitted("check_help_hides_text").compiler(&["check", "--help"]);
    assert!(!help.assert_exit_code(0).stdout().contains("text"));
}

#[test]
fn check_help_hides_the_flag_that_prints_loans() {
    let help = Sandbox::admitted("check_help_hidden").compiler(&["check", "--help"]);
    assert!(!help.assert_exit_code(0).stdout().contains("loans"));
}

#[test]
fn run_keeps_a_trait_method_vector_parameter_as_written() {
    let sandbox = Sandbox::admitted("trait_vector").with_file("mileage.knv", TRAIT_SHARED_VECTOR);
    let run = sandbox.compiler(&["run", "mileage.knv"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "1210\n");
}

#[test]
fn a_failed_main_stops_without_a_panic_when_standard_error_is_a_dead_pipe() {
    let sandbox = Sandbox::admitted("dead_pipe_main_error").with_file("failure.knv", FAILED_MAIN);
    sandbox
        .compiler_with_a_closed_standard_error(&["run", "failure.knv"])
        .assert_no_panic();
}

#[test]
fn eprintln_in_a_result_main_stops_without_a_panic_when_standard_error_is_a_dead_pipe() {
    let sandbox = Sandbox::admitted("dead_pipe_eprintln").with_file("report.knv", REPORTING_MAIN);
    sandbox
        .compiler_with_a_closed_standard_error(&["run", "report.knv"])
        .assert_no_panic();
}

#[test]
fn eprintln_alone_stops_without_a_panic_when_standard_error_is_a_dead_pipe() {
    let sandbox =
        Sandbox::admitted("dead_pipe_error_only").with_file("report.knv", ERROR_ONLY_MAIN);
    sandbox
        .compiler_with_a_closed_standard_error(&["run", "report.knv"])
        .assert_no_panic();
}

#[test]
fn run_panics_with_the_printed_form_of_an_unwrapped_error() {
    let sandbox =
        Sandbox::admitted("unwrapped_failure").with_file("failure.knv", UNWRAPPED_FAILURE);
    let run = sandbox.compiler(&["run", "failure.knv"]);
    assert!(
        run.assert_exit_code(101)
            .stderr()
            .contains("called unwrap-ok on (err (->failure :line 3))")
    );
}

struct PanickingProgram {
    sandbox: Sandbox,
}

impl PanickingProgram {
    const REPORT: &str = "thread 'main' panicked at halves.knv:1:21:\nattempt to divide by zero\n";
    const BACKTRACE_VARIABLE: &str = "RUST_BACKTRACE";
    const BACKTRACE_HEADER: &str = "stack backtrace:\n";

    fn new(test_name: &str) -> Self {
        Self {
            sandbox: Sandbox::admitted(test_name).with_file("halves.knv", DIVISION_BY_ZERO),
        }
    }

    fn stderr_with_backtrace(&self, value: &str) -> String {
        self.stderr_of(self.run_command().env(Self::BACKTRACE_VARIABLE, value))
    }

    fn stderr_without_backtrace_variable(&self) -> String {
        self.stderr_of(self.run_command().env_remove(Self::BACKTRACE_VARIABLE))
    }

    fn run_command(&self) -> Command {
        self.sandbox
            .command(Path::new(Sandbox::COMPILER), &["run", "halves.knv"])
    }

    fn stderr_of(&self, command: &mut Command) -> String {
        Outcome::of(command).assert_exit_code(101).stderr()
    }
}

#[test]
fn a_panic_prints_its_source_location_and_no_backtrace_hint() {
    let program = PanickingProgram::new("panic_location");
    assert_eq!(
        program.stderr_without_backtrace_variable(),
        PanickingProgram::REPORT
    );
    assert_eq!(program.stderr_with_backtrace("0"), PanickingProgram::REPORT);
}

#[test]
fn a_panic_prints_the_backtrace_that_the_environment_asks_for() {
    let stderr = PanickingProgram::new("panic_backtrace").stderr_with_backtrace("1");
    let backtrace = stderr
        .strip_prefix(PanickingProgram::REPORT)
        .and_then(|rest| rest.strip_prefix(PanickingProgram::BACKTRACE_HEADER))
        .unwrap_or_else(|| panic!("{stderr}"));
    assert!(backtrace.contains("halves::main"), "{stderr}");
}

#[test]
fn emitted_rust_compiles_alone_and_panics_at_the_source_location() {
    let program = PanickingProgram::new("emitted_panic_location");
    let emit = program.sandbox.compiler(&["emit", "halves.knv"]);
    let emitted = emit.assert_exit_code(0).stdout();
    let sandbox = program.sandbox.with_file("emitted.rs", &emitted);
    let rustc = ["--edition", "2024", "--cap-lints", "allow", "emitted.rs"];
    Outcome::of(&mut sandbox.command(Path::new("rustc"), &rustc)).assert_exit_code(0);
    let binary = sandbox.directory.join("emitted");
    let run = Outcome::of(
        sandbox
            .command(&binary, &[])
            .env_remove(PanickingProgram::BACKTRACE_VARIABLE),
    );
    assert_eq!(run.assert_exit_code(101).stderr(), PanickingProgram::REPORT);
    let table = emitted.lines().last().expect("the emitted Rust has lines");
    assert!(
        table.starts_with("impl crate::rt::PanicReport {"),
        "{table}"
    );
}

#[test]
fn a_release_build_panics_at_the_source_location() {
    let sandbox = PanickingProgram::new("release_panic_location").sandbox;
    sandbox
        .compiler(&["build", "--release", "halves.knv", "-o", "halves"])
        .assert_exit_code(0);
    let run = Outcome::of(
        sandbox
            .command(&sandbox.directory.join("halves"), &[])
            .env_remove(PanickingProgram::BACKTRACE_VARIABLE),
    );
    assert_eq!(run.assert_exit_code(101).stderr(), PanickingProgram::REPORT);
}

#[test]
fn a_panic_prints_its_source_location_when_rustfmt_writes_windows_line_ends() {
    let mut program = PanickingProgram::new("windows_line_ends");
    program.sandbox = program
        .sandbox
        .with_file("rustfmt.toml", "newline_style = \"Windows\"\n");
    assert_eq!(
        program.stderr_without_backtrace_variable(),
        PanickingProgram::REPORT
    );
}

#[test]
fn a_module_may_have_the_name_of_the_runtime() {
    let sandbox = Sandbox::admitted("module_named_rt")
        .with_file(
            "rt.knv",
            "(export half)\n\n(defn half (number) (/ number 2))\n",
        )
        .with_file(
            "main.knv",
            "(use rt half)\n\n(defn main () (println (half 6)))\n",
        );
    let run = sandbox.compiler(&["run", "main.knv"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "3\n");
}

#[test]
fn check_reports_errors_without_terminal_styling() {
    let sandbox = Sandbox::admitted("check_errors").with_file("unbound.knv", UNBOUND_NAME);
    let check = sandbox.compiler(&["check", "unbound.knv"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn check_prints_every_diagnostic() {
    let sandbox = Sandbox::admitted("check_every_diagnostic")
        .with_unbound_names("flood.knv", MANY_UNBOUND_NAMES);
    let check = sandbox.compiler(&["check", "flood.knv"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn expand_prints_kernel_forms() {
    let sandbox = Sandbox::admitted("expand").with_file("greeting.knv", GREETING);
    let expand = sandbox.compiler(&["expand", "greeting.knv"]);
    assert_eq!(
        expand.assert_exit_code(0).stdout(),
        "(def main (fn () ((rust \"println!(\\\"hello from the sandbox\\\")\" (where () (fn () unit))))))\n"
    );
}

#[test]
fn emit_prints_the_generated_rust() {
    let sandbox = Sandbox::admitted("emit").with_file("greeting.knv", GREETING);
    let emit = sandbox.compiler(&["emit", "greeting.knv"]);
    assert!(emit.assert_exit_code(0).stdout().contains("fn main() {"));
}

#[test]
fn build_writes_the_program_under_the_build_directory() {
    let sandbox = Sandbox::admitted("build_default").with_file("greeting.knv", GREETING);
    sandbox
        .compiler(&["build", "greeting.knv"])
        .assert_exit_code(0);
    let greeting = sandbox.built_program(Sandbox::built_path("greeting.knv/greeting"));
    assert_eq!(
        greeting.assert_exit_code(0).stdout(),
        "hello from the sandbox\n"
    );
}

#[test]
fn build_keeps_entries_with_the_same_stem_apart() {
    let sandbox = Sandbox::admitted("build_same_stem")
        .with_file("a/program.knv", PRINTS_A)
        .with_file("b/program.knv", PRINTS_B);
    sandbox
        .compiler(&["build", "a/program.knv"])
        .assert_exit_code(0);
    sandbox
        .compiler(&["build", "b/program.knv"])
        .assert_exit_code(0);
    let first = sandbox.built_program(Sandbox::built_path("a/program.knv/program"));
    let second = sandbox.built_program(Sandbox::built_path("b/program.knv/program"));
    assert_eq!(first.assert_exit_code(0).stdout(), "A\n");
    assert_eq!(second.assert_exit_code(0).stdout(), "B\n");
}

#[test]
fn build_keeps_an_entry_apart_from_a_directory_of_its_stem_in_either_order() {
    for (first, second) in [
        ("x/program.knv", "x/program/program.knv"),
        ("x/program/program.knv", "x/program.knv"),
    ] {
        let sandbox = Sandbox::admitted("build_stem_directory")
            .with_file("x/program.knv", PRINTS_A)
            .with_file("x/program/program.knv", PRINTS_B);
        sandbox.compiler(&["build", first]).assert_exit_code(0);
        sandbox.compiler(&["build", second]).assert_exit_code(0);
        let entry = sandbox.built_program(Sandbox::built_path("x/program.knv/program"));
        let nested = sandbox.built_program(Sandbox::built_path("x/program/program.knv/program"));
        assert_eq!(entry.assert_exit_code(0).stdout(), "A\n");
        assert_eq!(nested.assert_exit_code(0).stdout(), "B\n");
    }
}

#[test]
fn build_mirrors_an_entry_outside_the_working_directory() {
    let sandbox = Sandbox::admitted("build_outside")
        .with_file("shared/program.knv", PRINTS_A)
        .with_file("work/empty", "");
    sandbox
        .compiler_in("work", &["build", "../shared/program.knv"])
        .assert_exit_code(0);
    let program =
        sandbox.built_program(sandbox.outside_build_path("work", "shared/program.knv/program"));
    assert_eq!(program.assert_exit_code(0).stdout(), "A\n");
}

#[test]
fn built_program_stops_quietly_when_its_reader_closes_stdout() {
    let sandbox = Sandbox::admitted("closed_stdout").with_file("count.knv", MILLION_LINES);
    sandbox
        .compiler(&["build", "count.knv"])
        .assert_exit_code(0);
    let count = sandbox.built_program_read_for_one_line(Sandbox::built_path("count.knv/count"));
    assert_eq!(count.assert_quiet_stop().stdout(), "0\n");
}

#[test]
fn built_program_shows_a_prompt_before_it_reads_a_line() {
    let sandbox =
        Sandbox::admitted("prompt_before_read").with_file("who.knv", PROMPT_THEN_READ_LINE);
    sandbox.compiler(&["build", "who.knv"]).assert_exit_code(0);
    let shown =
        sandbox.built_program_output_before_its_input(Sandbox::built_path("who.knv/who"), "Ada\n");
    assert_eq!(shown, "who? ");
}

#[test]
fn built_program_shows_a_prompt_before_it_slurps_its_input() {
    let sandbox = Sandbox::admitted("prompt_before_slurp").with_file("who.knv", PROMPT_THEN_SLURP);
    sandbox.compiler(&["build", "who.knv"]).assert_exit_code(0);
    let shown =
        sandbox.built_program_output_before_its_input(Sandbox::built_path("who.knv/who"), "Ada\n");
    assert_eq!(shown, "who? ");
}

#[test]
fn built_program_shows_a_prompt_before_it_slurps_any_source() {
    let sandbox = Sandbox::admitted("prompt_before_source")
        .with_file("who.knv", PROMPT_THEN_SLURP_ANY_SOURCE);
    sandbox.compiler(&["build", "who.knv"]).assert_exit_code(0);
    let shown =
        sandbox.built_program_output_before_its_input(Sandbox::built_path("who.knv/who"), "Ada\n");
    assert_eq!(shown, "who? ");
}

#[test]
fn built_program_ends_its_input_lines_after_a_failed_read() {
    let sandbox = Sandbox::admitted("failed_read").with_file("lines.knv", COUNT_INPUT_LINES);
    sandbox
        .compiler(&["build", "lines.knv"])
        .assert_exit_code(0);
    let lines = sandbox.built_program_reading_its_directory(Sandbox::built_path("lines.knv/lines"));
    assert_eq!(lines.assert_exit_code(0).stdout(), "1\n");
}

#[test]
fn build_writes_the_program_to_the_output_path() {
    let sandbox = Sandbox::admitted("build_output").with_file("greeting.knv", GREETING);
    sandbox
        .compiler(&["build", "greeting.knv", "-o", "bin/hello"])
        .assert_exit_code(0);
    let greeting = sandbox.built_program("bin/hello");
    assert_eq!(
        greeting.assert_exit_code(0).stdout(),
        "hello from the sandbox\n"
    );
}

#[test]
fn emit_without_rustfmt_prints_one_note_and_writes_unformatted_rust() {
    let sandbox = Sandbox::admitted("emit_without_rustfmt").with_file("greeting.knv", GREETING);
    let emit = sandbox.compiler_with_path("no-tools", &["emit", "greeting.knv"]);
    let emit = emit.assert_exit_code(0);
    assert!(emit.stdout().contains("fn main() {"));
    assert_eq!(emit.stderr().matches("note:").count(), 1);
    assert!(emit.stderr().contains("rustfmt"));
    assert!(emit.stderr().contains("unformatted"));
}

#[test]
fn emit_with_a_failing_rustfmt_prints_one_note_and_writes_unformatted_rust() {
    let sandbox = Sandbox::admitted("emit_failing_rustfmt")
        .with_file("greeting.knv", GREETING)
        .with_executable("tools/rustfmt", FAILING_RUSTFMT);
    let emit = sandbox.compiler_with_path("tools", &["emit", "greeting.knv"]);
    let emit = emit.assert_exit_code(0);
    assert!(emit.stdout().contains("fn main() {"));
    assert_eq!(emit.stderr().matches("note:").count(), 1);
    assert!(
        emit.stderr().contains("rustfmt failed"),
        "stderr: {}",
        emit.stderr()
    );
}

struct NestedIfProgram;

impl NestedIfProgram {
    const DEPTH: usize = 25;

    fn source() -> String {
        let opening = "(if true ".repeat(Self::DEPTH);
        let closing = " 0)".repeat(Self::DEPTH);
        format!("(defn main ()\n  (println {opening}1{closing}))\n")
    }
}

#[test]
fn emit_stops_rustfmt_past_its_time_limit_and_writes_unformatted_rust() {
    let time_limit = Duration::from_millis(500);
    let sandbox = Sandbox::admitted("emit_rustfmt_time_limit")
        .with_file("nested.knv", &NestedIfProgram::source());
    let started = Instant::now();
    let emit = sandbox.compiler_with_rustfmt_time_limit(time_limit, &["emit", "nested.knv"]);
    assert!(started.elapsed() < time_limit + Duration::from_secs(5));
    let emit = emit.assert_exit_code(0);
    assert_eq!(emit.stderr().matches("note:").count(), 1);
    assert!(
        emit.stderr()
            .contains("rustfmt did not finish within 500ms"),
        "stderr: {}",
        emit.stderr()
    );
    assert_eq!(
        emit.stdout().matches("if true").count(),
        NestedIfProgram::DEPTH
    );
}

#[test]
fn emit_reports_an_entry_without_main() {
    let sandbox =
        Sandbox::admitted("emit_without_main").with_file("helper.knv", "(defn helper () 1)\n");
    let emit = sandbox.compiler(&["emit", "helper.knv"]);
    let stderr = emit.assert_exit_code(1).stderr();
    assert!(stderr.starts_with("error[L0601]: "), "{stderr}");
}

#[test]
fn emit_reads_the_rustfmt_time_limit_before_checking() {
    let sandbox = Sandbox::admitted("emit_limit_before_check")
        .with_file("mistyped.knv", OTHER_DEFINITION_FAILS);
    let emit = sandbox.compiler_with_rustfmt_time_limit_value("soon", &["emit", "mistyped.knv"]);
    let stderr = emit.assert_exit_code(2).stderr();
    assert!(
        stderr.contains(&EmittedFormatting::time_limit_variable()),
        "{stderr}"
    );
}

#[test]
fn emit_rejects_a_malformed_rustfmt_time_limit_as_a_usage_error() {
    let sandbox =
        Sandbox::admitted("emit_malformed_rustfmt_time_limit").with_file("greeting.knv", GREETING);
    let emit = sandbox.compiler_with_rustfmt_time_limit_value("soon", &["emit", "greeting.knv"]);
    let emit = emit.assert_exit_code(2);
    assert!(
        emit.stderr()
            .contains(&EmittedFormatting::time_limit_variable()),
        "stderr: {}",
        emit.stderr()
    );
}

#[test]
fn build_reports_rustc_errors_as_program_errors() {
    let sandbox = Sandbox::admitted("build_rustc_error").with_file("sign.knv", RUSTC_SYNTAX_ERROR);
    let build = sandbox.compiler(&["build", "sign.knv"]);
    assert!(
        build
            .assert_exit_code(1)
            .stderr()
            .contains("note: reported by rustc")
    );
}

#[test]
fn run_prints_the_program_output() {
    let sandbox = Sandbox::admitted("run").with_file("greeting.knv", GREETING);
    let run = sandbox.compiler(&["run", "--release", "greeting.knv"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "hello from the sandbox\n");
}

#[test]
fn run_passes_the_arguments_after_the_separator() {
    let sandbox = Sandbox::admitted("run_arguments").with_file("echo.knv", ECHO);
    let run = sandbox.compiler(&["run", "echo.knv", "--", "fake-argument"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "fake-argument\n");
}

#[test]
fn run_exits_with_the_program_exit_code() {
    let sandbox = Sandbox::admitted("run_exit_code").with_file("exit.knv", EXIT_THREE);
    sandbox.compiler(&["run", "exit.knv"]).assert_exit_code(3);
}

#[test]
fn run_dies_by_sigpipe_when_its_reader_closes() {
    let sandbox = Sandbox::admitted("run_closed_pipe").with_file("lines.knv", THOUSAND_LINES);
    let run = sandbox.compiler_writing_to_a_closed_pipe(&["run", "lines.knv"]);
    assert_eq!(run.assert_killed_by(Outcome::SIGPIPE).stderr(), "");
}

#[test]
fn run_dies_by_the_signal_that_kills_the_program() {
    let sandbox = Sandbox::admitted("run_abort").with_file("abort.knv", ABORT);
    let run = sandbox.compiler(&["run", "abort.knv"]);
    assert_eq!(run.assert_killed_by(Outcome::SIGABRT).stderr(), "");
}

#[test]
fn run_dies_by_the_program_signal_that_it_inherits_blocked() {
    let sandbox = Sandbox::admitted("run_abort_blocked").with_file("abort.knv", ABORT);
    sandbox
        .compiler_blocking_sigabrt(&["run", "abort.knv"])
        .assert_killed_by(Outcome::SIGABRT);
}

#[test]
fn run_prints_a_main_error_with_display_and_exits_one() {
    let sandbox = Sandbox::admitted("run_main_error").with_file("main_error.knv", MAIN_ERROR);
    let run = sandbox.compiler(&["run", "main_error.knv"]);
    run.assert_exit_code(1);
    let stderr = run.stderr();
    assert!(
        stderr.contains("No such file or directory"),
        "stderr: {stderr}"
    );
    assert!(!stderr.contains("Os {"), "stderr: {stderr}");
}

#[test]
fn every_command_reports_program_errors() {
    let sandbox = Sandbox::admitted("program_errors").with_file("unbound.knv", UNBOUND_NAME);
    for command in ["expand", "emit", "build", "run"] {
        sandbox
            .compiler(&[command, "unbound.knv"])
            .assert_exit_code(1);
    }
}

#[test]
fn build_without_rustc_is_a_usage_error() {
    let sandbox = Sandbox::admitted("build_without_rustc")
        .with_file("greeting.knv", GREETING)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let build = sandbox.compiler_with_path("tools", &["build", "greeting.knv"]);
    assert!(
        build
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot run rustc")
    );
}

#[test]
fn build_cannot_write_under_a_file() {
    let sandbox = Sandbox::admitted("build_under_file")
        .with_file("greeting.knv", GREETING)
        .with_file("blocker", "");
    let build = sandbox.compiler(&["build", "greeting.knv", "-o", "blocker/program"]);
    assert!(
        build
            .assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot create `blocker`")
    );
}

#[test]
fn build_reports_a_rustc_failure_without_diagnostics() {
    let sandbox = Sandbox::admitted("build_rustc_crash")
        .with_file("greeting.knv", GREETING)
        .with_executable("tools/rustc", CRASHING_RUSTC)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let build = sandbox.compiler_with_path("tools", &["build", "greeting.knv"]);
    insta::assert_snapshot!(build.assert_exit_code(1).stderr());
}

#[test]
fn run_reports_a_program_that_cannot_start() {
    let sandbox = Sandbox::admitted("run_missing_program")
        .with_file("greeting.knv", GREETING)
        .with_executable("tools/rustc", SILENT_RUSTC)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let run = sandbox.compiler_with_path("tools", &["run", "greeting.knv"]);
    assert!(run.assert_exit_code(2).stderr().starts_with(&format!(
        "error: cannot run `{}`",
        Sandbox::built_path("greeting.knv/greeting").display()
    )));
}

#[test]
fn eval_prints_a_value_as_prn_prints_it() {
    let sandbox = Sandbox::admitted("eval_value").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(->point (square 2) 3)"]);
    assert_eq!(
        eval.assert_silent_success().stdout(),
        "(->point :x 4 :y 3)\n"
    );
}

#[test]
fn eval_prints_through_the_prelude_prn_beside_a_module_prn() {
    let sandbox =
        Sandbox::admitted("eval_shadowed_prn").with_file("session.knv", "(defmacro prn (x) x)\n");
    let eval = sandbox.compiler(&["eval", "session.knv", "(str \"a\") 1"]);
    assert_eq!(eval.assert_silent_success().stdout(), "\"a\"\n1\n");
}

#[test]
fn eval_json_prints_through_the_prelude_pr_str_beside_a_module_pr_str() {
    let sandbox = Sandbox::admitted("eval_shadowed_pr_str")
        .with_file("session.knv", "(defn pr-str (x) (str \"mine\"))\n");
    let eval = sandbox.compiler(&["eval", "--json", "session.knv", "(fn () 1) 2"]);
    let replies = eval.assert_exit_code(0).json_replies();
    assert!(
        replies.contains(&json!({"value": "2", "form": 2})),
        "{replies:?}"
    );
}

#[test]
fn eval_prints_nothing_for_a_unit_result() {
    let sandbox = Sandbox::admitted("eval_unit").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(println \"side \" (square 3))"]);
    assert_eq!(eval.assert_silent_success().stdout(), "side 9\n");
}

#[test]
fn eval_runs_every_form_once_in_order_as_one_body() {
    let sandbox = Sandbox::admitted("eval_body").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&[
        "eval",
        "session.knv",
        "(local x 5) (println \"x\") (* x 2) (main)",
    ]);
    assert_eq!(
        eval.assert_silent_success().stdout(),
        "x\n10\nwritten main\n"
    );
}

#[test]
fn eval_notes_a_value_whose_type_does_not_implement_show() {
    let sandbox = Sandbox::admitted("eval_no_show").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(square 2) (fn ((x i64)) x)"]);
    insta::assert_snapshot!(eval.assert_exit_code(0).stderr());
    assert_eq!(eval.stdout(), "4\n");
}

#[test]
fn eval_reports_an_open_type_on_the_form() {
    let sandbox = Sandbox::admitted("eval_open_type").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(println \"never\") none"]);
    insta::assert_snapshot!(eval.assert_exit_code(1).stderr());
    assert_eq!(eval.stdout(), "");
}

#[test]
fn eval_wraps_a_lone_open_form() {
    let sandbox = Sandbox::admitted("eval_lone_open_form").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(vec)"]);
    insta::assert_snapshot!(eval.assert_exit_code(1).stderr());
    assert_eq!(eval.stdout(), "");
}

#[test]
fn eval_wraps_the_innermost_open_value_of_a_form() {
    let sandbox = Sandbox::admitted("eval_inner_open_type").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(some none)"]);
    insta::assert_snapshot!(eval.assert_exit_code(1).stderr());
    assert_eq!(eval.stdout(), "");
}

#[test]
fn eval_reports_a_diagnostic_of_the_module_and_runs_nothing() {
    let sandbox =
        Sandbox::admitted("eval_module_error").with_file("geometry.knv", AREA_OF_A_STRING);
    let eval = sandbox.compiler(&["eval", "geometry.knv", "(println \"never\")"]);
    insta::assert_snapshot!(eval.assert_exit_code(1).stderr());
    assert_eq!(eval.stdout(), "");
}

#[test]
fn eval_reports_a_recur_outside_a_function() {
    let sandbox = Sandbox::admitted("eval_recur_outside_function").with_file("empty.knv", "");
    let eval = sandbox.compiler(&["eval", "empty.knv", "(recur 1)"]);
    insta::assert_snapshot!(eval.assert_exit_code(1).stderr());
}

#[test]
fn eval_reports_a_try_outside_a_function() {
    let sandbox = Sandbox::admitted("eval_try_outside_function").with_file("empty.knv", "");
    let eval = sandbox.compiler(&["eval", "empty.knv", "(try (ok 1))"]);
    insta::assert_snapshot!(eval.assert_exit_code(1).stderr());
}

#[test]
fn eval_reports_a_diagnostic_of_a_form_at_its_own_line() {
    let sandbox =
        Sandbox::admitted("eval_form_error").with_file("geometry.knv", TOP_LEVEL_AREA_OF_A_STRING);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "2",
        "--column",
        "1",
        "geometry.knv",
        "(area 2 \"3\")",
    ]);
    insta::assert_snapshot!(eval.assert_exit_code(1).stderr());
}

#[test]
fn eval_reports_a_diagnostic_inside_a_definition_once() {
    let sandbox = Sandbox::admitted("eval_form_in_definition_error")
        .with_file("geometry.knv", AREA_OF_A_STRING);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "2",
        "--column",
        "17",
        "geometry.knv",
        "(area 2 \"3\")",
    ]);
    insta::assert_snapshot!(eval.assert_exit_code(1).stderr());
}

#[test]
fn eval_runs_a_top_level_form_that_the_module_check_leaves_out() {
    let sandbox = Sandbox::admitted("eval_top_level").with_file("geometry.knv", EVALUATED_GEOMETRY);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "2",
        "--column",
        "1",
        "geometry.knv",
        "(area 2 3)",
    ]);
    assert_eq!(eval.assert_silent_success().stdout(), "6\n");
}

#[test]
fn eval_notes_a_definition_form_and_runs_nothing() {
    let sandbox =
        Sandbox::admitted("eval_definition").with_file("geometry.knv", GEOMETRY_DEFINITIONS);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "1",
        "--column",
        "1",
        "geometry.knv",
        "(defn area (w h) (* w h))",
    ]);
    insta::assert_snapshot!(eval.assert_exit_code(0).stderr());
    assert_eq!(eval.stdout(), "");
}

#[test]
fn eval_notes_a_definition_inside_a_top_level_do() {
    let sandbox =
        Sandbox::admitted("eval_definition_in_do").with_file("geometry.knv", GEOMETRY_DEFINITIONS);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "4",
        "--column",
        "5",
        "geometry.knv",
        "(defn twice (n) (* 2 n))",
    ]);
    insta::assert_snapshot!(eval.assert_exit_code(0).stderr());
}

#[test]
fn eval_runs_a_form_inside_a_definition() {
    let sandbox = Sandbox::admitted("eval_inside").with_file("geometry.knv", GEOMETRY_DEFINITIONS);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "3",
        "--column",
        "12",
        "geometry.knv",
        "(area 4 5)",
    ]);
    assert_eq!(eval.assert_silent_success().stdout(), "20\n");
}

#[test]
fn eval_rejects_forms_that_are_not_the_text_at_their_position() {
    let sandbox = Sandbox::admitted("eval_misplaced").with_file("geometry.knv", EVALUATED_GEOMETRY);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "2",
        "--column",
        "2",
        "geometry.knv",
        "(area 2 3)",
    ]);
    assert_eq!(
        eval.assert_exit_code(2).stderr(),
        "error: the forms are not the text of `geometry.knv` at 2:2\n"
    );
}

#[test]
fn eval_rejects_a_line_without_a_column() {
    let sandbox = Sandbox::admitted("eval_line_only").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "--line", "2", "session.knv", "1"]);
    assert!(
        eval.assert_exit_code(2)
            .stderr()
            .contains("--column <COLUMN>")
    );
}

#[test]
fn eval_reads_the_module_from_standard_input() {
    let sandbox = Sandbox::admitted("eval_stdin");
    let eval = sandbox.compiler_reading(SESSION, &["eval", "--stdin", "unsaved.knv", "(square 7)"]);
    assert_eq!(eval.assert_silent_success().stdout(), "49\n");
}

#[test]
fn eval_resolves_use_from_the_root() {
    let sandbox = Sandbox::admitted("eval_root")
        .with_file("shapes.knv", SHAPES)
        .with_file("src/user.knv", SHAPES_USER);
    let eval = sandbox.compiler(&["eval", "--root", ".", "src/user.knv", "(circle 2)"]);
    assert_eq!(eval.assert_silent_success().stdout(), "12\n");
}

#[test]
fn eval_exits_with_the_program_exit_code() {
    let sandbox = Sandbox::admitted("eval_exit").with_file("exits.knv", EXITS);
    sandbox
        .compiler(&["eval", "exits.knv", "(exit 3)"])
        .assert_exit_code(3);
}

#[test]
fn eval_exits_with_the_code_of_a_panic() {
    let sandbox = Sandbox::admitted("eval_panic").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(at (vec 1) 5)"]);
    assert!(
        eval.assert_exit_code(101)
            .stderr()
            .contains("index out of bounds")
    );
}

#[test]
fn eval_dies_by_the_signal_that_kills_the_program() {
    let sandbox = Sandbox::admitted("eval_signal").with_file("exits.knv", EXITS);
    sandbox
        .compiler(&["eval", "exits.knv", "(abort)"])
        .assert_killed_by(Outcome::SIGABRT);
}

#[test]
fn eval_dies_by_sigpipe_when_its_output_closes() {
    let sandbox = Sandbox::admitted("eval_closed_output").with_file("session.knv", SESSION);
    let forms = "(for-each (range 0 1000000) (fn (i) (println i)))";
    sandbox
        .compiler_writing_to_a_closed_pipe(&["eval", "session.knv", forms])
        .assert_killed_by(Outcome::SIGPIPE);
}

#[test]
fn eval_leaves_no_build_directory_beside_the_module() {
    let sandbox = Sandbox::admitted("eval_no_target").with_file("session.knv", SESSION);
    sandbox
        .compiler(&["eval", "session.knv", "(square 2)"])
        .assert_exit_code(0);
    assert!(!sandbox.directory.join("target").exists());
}

#[test]
fn eval_prints_a_warning_of_the_module_once_beside_a_warning_of_a_form() {
    let sandbox = Sandbox::admitted("eval_warnings").with_file("pick.knv", UNREACHABLE_ARM);
    let eval = sandbox.compiler(&["eval", "pick.knv", "(match 3 (_ 1) (_ 2))"]);
    let stderr = eval.assert_exit_code(0).stderr();
    assert_eq!(stderr.matches("--> pick.knv").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("--> <eval>").count(), 1, "{stderr}");
    assert_eq!(eval.stdout(), "1\n");
}

#[test]
fn eval_rejects_a_malformed_rustfmt_time_limit_as_a_usage_error() {
    let sandbox =
        Sandbox::admitted("eval_malformed_rustfmt_time_limit").with_file("session.knv", SESSION);
    let eval =
        sandbox.compiler_with_rustfmt_time_limit_value("soon", &["eval", "session.knv", "(* 2 3)"]);
    let stderr = eval.assert_exit_code(2).stderr();
    assert!(
        stderr.contains(&EmittedFormatting::time_limit_variable()),
        "{stderr}"
    );
}

#[test]
fn eval_prints_a_borrowed_value() {
    let sandbox = Sandbox::admitted("eval_borrowed").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(as-str (str \"ab\"))"]);
    assert_eq!(eval.assert_silent_success().stdout(), "\"ab\"\n");
}

#[test]
fn eval_notes_a_top_level_do_of_definitions() {
    let sandbox =
        Sandbox::admitted("eval_do_of_definitions").with_file("geometry.knv", GEOMETRY_DEFINITIONS);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "4",
        "--column",
        "1",
        "geometry.knv",
        "(do (defn twice (n) (* 2 n)))",
    ]);
    insta::assert_snapshot!(eval.assert_exit_code(0).stderr());
}

#[test]
fn eval_runs_a_top_level_do_of_expressions() {
    let sandbox = Sandbox::admitted("eval_do_of_expressions")
        .with_file("square.knv", TOP_LEVEL_DO_OF_EXPRESSIONS);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "2",
        "--column",
        "1",
        "square.knv",
        "(do (prn (square 3)))",
    ]);
    assert_eq!(eval.assert_silent_success().stdout(), "9\n");
}

#[test]
fn eval_prints_a_warning_of_the_module_once_beside_a_failing_form() {
    let sandbox = Sandbox::admitted("eval_warning_beside_error")
        .with_file("pick.knv", UNREACHABLE_ARM_IN_A_BODY);
    let eval = sandbox.compiler(&["eval", "pick.knv", "(square \"a\")"]);
    let stderr = eval.assert_exit_code(1).stderr();
    assert_eq!(
        stderr.matches("unreachable `match` arm").count(),
        1,
        "{stderr}"
    );
}

#[test]
fn eval_prints_a_warning_of_a_form_inside_a_definition_once() {
    let sandbox =
        Sandbox::admitted("eval_warning_inside").with_file("pick.knv", UNREACHABLE_ARM_IN_A_BODY);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "3",
        "--column",
        "3",
        "pick.knv",
        "(match 3 (_ 1) (_ 2))",
    ]);
    let stderr = eval.assert_exit_code(0).stderr();
    assert_eq!(
        stderr.matches("unreachable `match` arm").count(),
        1,
        "{stderr}"
    );
    assert_eq!(eval.stdout(), "1\n");
}

#[test]
fn eval_prints_a_value_behind_a_mutable_borrow() {
    let sandbox = Sandbox::admitted("eval_mutable").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "session.knv", "(local v (vec 1)) (mut v)"]);
    assert_eq!(eval.assert_silent_success().stdout(), "(vec 1)\n");
}

#[test]
fn eval_reports_an_expression_beside_a_definition_in_a_top_level_do() {
    let sandbox = Sandbox::admitted("eval_mixed_do").with_file("mixed.knv", MIXED_TOP_LEVEL_DO);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "2",
        "--column",
        "1",
        "mixed.knv",
        "(do (defn cube (n) (* n (square n))) (prn 7))",
    ]);
    insta::assert_snapshot!(eval.assert_exit_code(1).stderr());
    assert_eq!(eval.stdout(), "");
}

#[test]
fn eval_prints_a_warning_of_a_form_at_the_range_of_a_module_warning() {
    let sandbox =
        Sandbox::admitted("eval_warning_same_range").with_file("pick.knv", UNREACHABLE_ARM);
    let indented = format!("{}(match 3 (_ 1) (_ 2))", " ".repeat(15));
    let eval = sandbox.compiler(&["eval", "pick.knv", &indented]);
    let stderr = eval.assert_exit_code(0).stderr();
    assert_eq!(stderr.matches("--> pick.knv").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("--> <eval>").count(), 1, "{stderr}");
}

#[test]
fn eval_json_streams_output_and_values_in_order() {
    let sandbox = Sandbox::admitted("eval_json_streams").with_file("session.knv", SESSION);
    let forms = "(do (print \"x\") 6) (println \"hi\") (square 3)";
    let eval = sandbox.compiler(&["eval", "--json", "session.knv", forms]);
    assert_eq!(
        eval.assert_silent_success().json_replies(),
        [
            json!({"out": "x"}),
            json!({"value": "6", "form": 1}),
            json!({"out": "hi\n"}),
            json!({"value": "9", "form": 3}),
            json!({"status": "done", "exit": 0}),
        ]
    );
}

#[test]
fn eval_json_echoes_the_id_on_every_object() {
    let sandbox = Sandbox::admitted("eval_json_id").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&[
        "eval",
        "--json",
        "--id",
        "7",
        "session.knv",
        "(println \"a\") (square 2)",
    ]);
    let replies = eval.assert_silent_success().json_replies();
    assert_eq!(replies.len(), 3);
    assert!(
        replies.iter().all(|reply| reply["id"] == "7"),
        "{replies:?}"
    );
}

#[test]
fn eval_json_numbers_a_value_by_its_form_among_definitions() {
    let sandbox =
        Sandbox::admitted("eval_json_numbers").with_file("geometry.knv", EVALUATED_GEOMETRY);
    let eval = sandbox.compiler(&[
        "eval",
        "--json",
        "--line",
        "1",
        "--column",
        "1",
        "geometry.knv",
        "(defn area (w h) (* w h))\n(area 2 3)",
    ]);
    let replies = eval.assert_exit_code(0).json_replies();
    assert_eq!(replies[1], json!({"value": "6", "form": 2}));
}

#[test]
fn eval_json_prints_nothing_for_a_comment_form() {
    let sandbox = Sandbox::admitted("eval_json_comment").with_file("scratch.knv", SCRATCH);
    let eval = sandbox.compiler(&[
        "eval",
        "--json",
        "--line",
        "3",
        "--column",
        "1",
        "scratch.knv",
        "(comment (f 1) (exit 3))",
    ]);
    assert_eq!(
        eval.assert_silent_success().json_replies(),
        [json!({"status": "done", "exit": 0})]
    );
}

#[test]
fn eval_json_runs_a_form_sent_from_inside_a_comment() {
    let sandbox = Sandbox::admitted("eval_json_inside_comment").with_file("scratch.knv", SCRATCH);
    let eval = sandbox.compiler(&[
        "eval",
        "--json",
        "--line",
        "3",
        "--column",
        "10",
        "scratch.knv",
        "(f 1)",
    ]);
    assert_eq!(
        eval.assert_silent_success().json_replies(),
        [
            json!({"value": "2", "form": 1}),
            json!({"status": "done", "exit": 0})
        ]
    );
}

#[test]
fn eval_json_prints_a_value_that_borrows_a_temporary() {
    let sandbox = Sandbox::admitted("eval_json_temporary").with_file("session.knv", SESSION);
    let forms = "(trim (as-str (str \" a\" \"b \")))";
    let eval = sandbox.compiler(&["eval", "--json", "session.knv", forms]);
    assert_eq!(
        eval.assert_silent_success().json_replies()[0],
        json!({"value": "\"ab\"", "form": 1})
    );
}

#[test]
fn eval_json_carries_an_inferred_type_as_a_string_value() {
    let sandbox = Sandbox::admitted("eval_json_infer").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "--json", "session.knv", "(infer (vec 1 2))"]);
    assert_eq!(
        eval.assert_silent_success().json_replies()[0],
        json!({"value": "\"(vec int)\"", "form": 1})
    );
}

#[test]
fn eval_json_streams_a_doc_page_as_out() {
    let sandbox = Sandbox::admitted("eval_json_doc").with_file("page.knv", PAGE_PROGRAM);
    let eval = sandbox.compiler(&["eval", "--json", "page.knv", "(doc twice)"]);
    assert_eq!(
        eval.assert_silent_success().json_replies(),
        [
            json!({"out": TWICE_PAGE}),
            json!({"status": "done", "exit": 0})
        ]
    );
}

#[test]
fn eval_json_streams_standard_error_as_err() {
    let sandbox = Sandbox::admitted("eval_json_err").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "--json", "session.knv", "(eprintln \"oops\")"]);
    assert_eq!(
        eval.assert_silent_success().json_replies(),
        [
            json!({"err": "oops\n"}),
            json!({"status": "done", "exit": 0})
        ]
    );
}

#[test]
fn eval_json_reports_a_note_as_a_diagnostic_without_a_code() {
    let sandbox = Sandbox::admitted("eval_json_note").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "--json", "session.knv", "(fn ((x i64)) x)"]);
    let replies = eval.assert_silent_success().json_replies();
    let note = &replies[0]["diagnostics"][0];
    assert_eq!(note["severity"], "note");
    assert!(note.get("code").is_none(), "{note}");
    assert_eq!(
        (
            &note["file"],
            &note["line"],
            &note["column"],
            &note["end_column"]
        ),
        (&json!("<eval>"), &json!(1), &json!(1), &json!(17))
    );
    assert!(
        note["rendered"]
            .as_str()
            .is_some_and(|rendered| rendered.starts_with("note: the value has type"))
    );
    assert_eq!(replies[1], json!({"status": "done", "exit": 0}));
}

#[test]
fn eval_json_places_an_error_in_the_module_text_in_bytes() {
    let sandbox = Sandbox::admitted("eval_json_error").with_file(
        "geometry.knv",
        "(defn area (w h) (* w h))\n(do \"☃\" (area 2 \"3\"))\n",
    );
    let eval = sandbox.compiler(&[
        "eval",
        "--json",
        "--line",
        "2",
        "--column",
        "1",
        "geometry.knv",
        "(do \"☃\" (area 2 \"3\"))",
    ]);
    let replies = eval.assert_exit_code(1).json_replies();
    let error = &replies[0]["diagnostics"][0];
    assert_eq!(
        (&error["severity"], &error["code"], &error["file"]),
        (&json!("error"), &json!("L0401"), &json!("geometry.knv"))
    );
    assert_eq!(
        (
            &error["line"],
            &error["column"],
            &error["end_line"],
            &error["end_column"]
        ),
        (&json!(2), &json!(19), &json!(2), &json!(22))
    );
    assert!(eval.stdout().starts_with(
        r#"{"diagnostics":[{"severity":"error","code":"L0401","message":"mismatched types","file":"geometry.knv","line":2,"column":19,"end_line":2,"end_column":22,"rendered":"#
    ));
    assert_eq!(replies[1], json!({"status": "done", "exit": 1}));
}

#[test]
fn eval_json_reports_a_diagnostic_of_the_module_and_runs_nothing() {
    let sandbox =
        Sandbox::admitted("eval_json_module_error").with_file("geometry.knv", AREA_OF_A_STRING);
    let eval = sandbox.compiler(&["eval", "--json", "geometry.knv", "(println \"never\")"]);
    let replies = eval.assert_exit_code(1).json_replies();
    assert_eq!(replies.len(), 2, "{replies:?}");
    assert_eq!(replies[0]["diagnostics"][0]["code"], "L0401");
    assert_eq!(replies[1], json!({"status": "done", "exit": 1}));
    assert_eq!(eval.stderr(), "");
}

#[test]
fn eval_json_ends_with_the_exit_code_of_the_program() {
    let sandbox = Sandbox::admitted("eval_json_exit").with_file("exits.knv", EXITS);
    let eval = sandbox.compiler(&["eval", "--json", "exits.knv", "(exit 3)"]);
    assert_eq!(
        eval.assert_exit_code(3).json_replies(),
        [json!({"status": "done", "exit": 3})]
    );
}

#[test]
fn eval_json_ends_with_128_plus_the_signal_then_dies_by_it() {
    let sandbox = Sandbox::admitted("eval_json_signal").with_file("exits.knv", EXITS);
    let eval = sandbox.compiler(&["eval", "--json", "exits.knv", "(abort)"]);
    assert_eq!(
        eval.assert_killed_by(Outcome::SIGABRT).json_replies(),
        [json!({"status": "done", "exit": 134})]
    );
}

#[test]
fn eval_json_dies_by_sigpipe_when_its_output_closes() {
    let sandbox = Sandbox::admitted("eval_json_closed_output").with_file("session.knv", SESSION);
    let forms = "(for-each (range 0 1000000) (fn (i) (println i)))";
    sandbox
        .compiler_writing_to_a_closed_pipe(&["eval", "--json", "session.knv", forms])
        .assert_killed_by(Outcome::SIGPIPE);
}

#[test]
fn eval_json_writes_no_json_for_misplaced_forms() {
    let sandbox =
        Sandbox::admitted("eval_json_misplaced").with_file("geometry.knv", EVALUATED_GEOMETRY);
    let eval = sandbox.compiler(&[
        "eval",
        "--json",
        "--line",
        "9",
        "--column",
        "1",
        "geometry.knv",
        "(area 2 3)",
    ]);
    assert_eq!(eval.assert_exit_code(2).stdout(), "");
    assert!(
        eval.stderr()
            .starts_with("error: the forms are not the text")
    );
}

#[test]
fn eval_json_writes_no_json_for_a_missing_module() {
    let sandbox = Sandbox::admitted("eval_json_missing");
    let eval = sandbox.compiler(&["eval", "--json", "missing.knv", "1"]);
    assert_eq!(eval.assert_exit_code(2).stdout(), "");
    assert!(
        eval.stderr()
            .starts_with("error: cannot read `missing.knv`")
    );
}

#[test]
fn eval_rejects_an_id_without_json() {
    let sandbox = Sandbox::admitted("eval_id_without_json").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "--id", "7", "session.knv", "1"]);
    assert_eq!(eval.assert_exit_code(2).stdout(), "");
}

#[test]
fn eval_json_prints_a_value_beside_a_module_println() {
    let sandbox = Sandbox::admitted("eval_json_shadowed").with_file("square.knv", SHADOWED_PRINTLN);
    let eval = sandbox.compiler(&["eval", "--json", "square.knv", "(square 2)"]);
    assert_eq!(
        eval.assert_silent_success().json_replies()[0],
        json!({"value": "4", "form": 1})
    );
}

#[test]
fn eval_json_reports_a_warning_with_its_severity_and_code() {
    let sandbox = Sandbox::admitted("eval_json_warning").with_file("pick.knv", UNREACHABLE_ARM);
    let eval = sandbox.compiler(&["eval", "--json", "pick.knv", "(do)"]);
    let replies = eval.assert_silent_success().json_replies();
    let warning = &replies[0]["diagnostics"][0];
    assert_eq!(warning["severity"], "warning");
    assert!(warning["code"].is_string(), "{warning}");
}

#[test]
fn eval_json_stops_a_program_whose_output_closes() {
    let sandbox =
        Sandbox::admitted("eval_json_closed_count").with_file("count.knv", COUNT_THEN_FAIL);
    sandbox
        .compiler_writing_to_a_closed_pipe(&["eval", "--json", "count.knv", "(count-up 0)"])
        .assert_killed_by(Outcome::SIGPIPE);
}

#[test]
fn eval_json_ends_with_status_2_for_a_program_that_cannot_start() {
    let sandbox = Sandbox::admitted("eval_json_missing_program")
        .with_file("session.knv", SESSION)
        .with_executable("tools/rustc", SILENT_RUSTC)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let eval = sandbox.compiler_with_path("tools", &["eval", "--json", "session.knv", "1"]);
    assert_eq!(
        eval.assert_exit_code(2).json_replies(),
        [json!({"status": "done", "exit": 2})]
    );
    assert!(eval.stderr().starts_with("error: cannot run"));
}

#[test]
fn eval_json_ends_with_status_2_without_rustc() {
    let sandbox = Sandbox::admitted("eval_json_missing_rustc")
        .with_file("pick.knv", UNREACHABLE_ARM)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let eval = sandbox.compiler_with_path("tools", &["eval", "--json", "pick.knv", "(pick 1)"]);
    let replies = eval.assert_exit_code(2).json_replies();
    assert_eq!(replies[0]["diagnostics"][0]["severity"], "warning");
    assert_eq!(replies[1], json!({"status": "done", "exit": 2}));
}

#[test]
fn eval_json_ends_with_status_2_without_a_build_directory() {
    let sandbox = Sandbox::admitted("eval_json_no_temporary").with_file("session.knv", SESSION);
    let eval = sandbox
        .compiler_with_temporary_directory("missing", &["eval", "--json", "session.knv", "1"]);
    assert_eq!(
        eval.assert_exit_code(2).json_replies(),
        [json!({"status": "done", "exit": 2})]
    );
    assert!(
        eval.stderr()
            .starts_with("error: cannot create a build directory")
    );
}

#[test]
fn eval_json_prints_values_of_two_types_in_one_call() {
    let sandbox = Sandbox::admitted("eval_json_two_types").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&[
        "eval",
        "--json",
        "session.knv",
        "(square 3) (->point :x 4 :y 3)",
    ]);
    assert_eq!(
        eval.assert_silent_success().json_replies(),
        [
            json!({"value": "9", "form": 1}),
            json!({"value": "(->point :x 4 :y 3)", "form": 2}),
            json!({"status": "done", "exit": 0}),
        ]
    );
}

#[test]
fn eval_json_reports_a_reader_error_in_the_forms() {
    let sandbox = Sandbox::admitted("eval_json_reader_error").with_file("session.knv", SESSION);
    let eval = sandbox.compiler(&["eval", "--json", "session.knv", "(square 2"]);
    let replies = eval.assert_exit_code(1).json_replies();
    assert_eq!(replies[0]["diagnostics"][0]["code"], "L0101");
    assert_eq!(replies[1], json!({"status": "done", "exit": 1}));
    assert_eq!(eval.stderr(), "");
}

#[test]
fn color_diagnostics_on_a_terminal() {
    let sandbox = Sandbox::admitted("color_terminal").with_file("unbound.knv", UNBOUND_NAME);
    let check = sandbox.compiler_on_a_terminal(&[("TERM", "xterm")], &["check", "unbound.knv"]);
    assert!(check.stdout_is_colored(), "{}", check.stdout());
}

#[test]
fn color_stays_off_diagnostics_on_a_dumb_terminal() {
    let sandbox = Sandbox::admitted("color_dumb").with_file("unbound.knv", UNBOUND_NAME);
    let check = sandbox.compiler_on_a_terminal(&[("TERM", "dumb")], &["check", "unbound.knv"]);
    assert!(
        check.stdout().contains("error[L0201]"),
        "{}",
        check.stdout()
    );
    assert!(!check.stdout_is_colored(), "{}", check.stdout());
}

#[test]
fn color_stays_off_diagnostics_on_a_terminal_when_clicolor_is_zero() {
    let sandbox = Sandbox::admitted("color_clicolor").with_file("unbound.knv", UNBOUND_NAME);
    let environment = [("TERM", "xterm"), ("CLICOLOR", "0")];
    let check = sandbox.compiler_on_a_terminal(&environment, &["check", "unbound.knv"]);
    assert!(
        check.stdout().contains("error[L0201]"),
        "{}",
        check.stdout()
    );
    assert!(!check.stdout_is_colored(), "{}", check.stdout());
}

#[test]
fn color_stays_off_diagnostics_on_a_terminal_when_no_color_is_set() {
    let sandbox = Sandbox::admitted("color_no_color").with_file("unbound.knv", UNBOUND_NAME);
    let environment = [("TERM", "xterm"), ("NO_COLOR", "1")];
    let check = sandbox.compiler_on_a_terminal(&environment, &["check", "unbound.knv"]);
    assert!(
        check.stdout().contains("error[L0201]"),
        "{}",
        check.stdout()
    );
    assert!(!check.stdout_is_colored(), "{}", check.stdout());
}

#[test]
fn color_stays_off_diagnostics_written_to_a_file_from_a_terminal() {
    let sandbox = Sandbox::admitted("color_file").with_file("unbound.knv", UNBOUND_NAME);
    let arguments = ["check", "unbound.knv", "2>", "errors.log"];
    sandbox.compiler_on_a_terminal(&[("TERM", "xterm")], &arguments);
    let errors = sandbox.written_file("errors.log");
    assert!(errors.contains("error[L0201]"), "{errors}");
    assert!(!errors.contains(Outcome::ESCAPE), "{errors}");
}

#[test]
fn color_stays_off_diagnostics_in_a_pipe() {
    let sandbox = Sandbox::admitted("color_pipe").with_file("unbound.knv", UNBOUND_NAME);
    let check = sandbox.compiler_with_colors(&[("TERM", "xterm")], &["check", "unbound.knv"]);
    assert!(
        !check.assert_exit_code(1).stderr_is_colored(),
        "{}",
        check.stderr()
    );
}

#[test]
fn color_diagnostics_in_a_pipe_when_clicolor_force_is_set() {
    let sandbox = Sandbox::admitted("color_force").with_file("unbound.knv", UNBOUND_NAME);
    let check = sandbox.compiler_with_colors(&[("CLICOLOR_FORCE", "1")], &["check", "unbound.knv"]);
    assert!(
        check.assert_exit_code(1).stderr_is_colored(),
        "{}",
        check.stderr()
    );
}

#[test]
fn color_no_color_wins_over_clicolor_force() {
    let sandbox = Sandbox::admitted("color_no_color_force").with_file("unbound.knv", UNBOUND_NAME);
    let environment = [("CLICOLOR_FORCE", "1"), ("NO_COLOR", "1")];
    let check = sandbox.compiler_with_colors(&environment, &["check", "unbound.knv"]);
    assert!(
        !check.assert_exit_code(1).stderr_is_colored(),
        "{}",
        check.stderr()
    );
}

#[test]
fn color_follows_the_decision_in_a_doc_term_that_does_not_read() {
    let sandbox = Sandbox::admitted("color_doc_term");
    let doc = sandbox.compiler_with_colors(&[("CLICOLOR_FORCE", "1")], &["doc", "("]);
    assert!(
        doc.assert_exit_code(2).stderr_is_colored(),
        "{}",
        doc.stderr()
    );
}

#[test]
fn color_follows_the_decision_in_eval_forms_that_do_not_read() {
    let sandbox = Sandbox::admitted("color_eval_forms").with_file("session.knv", SESSION);
    let environment = [("CLICOLOR_FORCE", "1")];
    let eval = sandbox.compiler_with_colors(&environment, &["eval", "session.knv", "("]);
    assert!(eval.stderr().contains("L0101"), "{}", eval.stderr());
    assert!(eval.stderr_is_colored(), "{}", eval.stderr());
}

#[test]
fn color_always_colors_diagnostics_in_a_pipe() {
    let sandbox = Sandbox::admitted("color_always").with_file("unbound.knv", UNBOUND_NAME);
    let check = sandbox.compiler_with_colors(&[], &["--color", "always", "check", "unbound.knv"]);
    assert!(
        check.assert_exit_code(1).stderr_is_colored(),
        "{}",
        check.stderr()
    );
}

#[test]
fn color_never_wins_over_clicolor_force_after_the_subcommand() {
    let sandbox = Sandbox::admitted("color_never").with_file("unbound.knv", UNBOUND_NAME);
    let environment = [("CLICOLOR_FORCE", "1")];
    let check =
        sandbox.compiler_with_colors(&environment, &["check", "unbound.knv", "--color=never"]);
    assert!(
        !check.assert_exit_code(1).stderr_is_colored(),
        "{}",
        check.stderr()
    );
}

#[test]
fn color_never_keeps_the_help_plain_before_the_subcommand() {
    let sandbox = Sandbox::admitted("color_never_help");
    let environment = [("CLICOLOR_FORCE", "1")];
    let help = sandbox.compiler_with_colors(&environment, &["--color", "never", "--help"]);
    assert!(
        !help.assert_exit_code(0).stdout_is_colored(),
        "{}",
        help.stdout()
    );
}

#[test]
fn color_never_keeps_the_help_plain_after_the_subcommand() {
    let sandbox = Sandbox::admitted("color_never_command_help");
    let environment = [("CLICOLOR_FORCE", "1")];
    let help = sandbox.compiler_with_colors(&environment, &["check", "--help", "--color=never"]);
    assert!(
        !help.assert_exit_code(0).stdout_is_colored(),
        "{}",
        help.stdout()
    );
}

#[test]
fn color_always_colors_the_help_after_the_subcommand() {
    let sandbox = Sandbox::admitted("color_always_command_help");
    let help = sandbox.compiler_with_colors(&[], &["check", "--help", "--color", "always"]);
    assert!(
        help.assert_exit_code(0).stdout_is_colored(),
        "{}",
        help.stdout()
    );
}

#[test]
fn color_never_keeps_a_usage_error_plain() {
    let sandbox = Sandbox::admitted("color_never_usage");
    let environment = [("CLICOLOR_FORCE", "1")];
    let usage = sandbox.compiler_with_colors(&environment, &["--color", "never", "nonsense"]);
    assert!(
        !usage.assert_exit_code(2).stderr_is_colored(),
        "{}",
        usage.stderr()
    );
}

#[test]
fn color_always_colors_a_usage_error() {
    let sandbox = Sandbox::admitted("color_always_usage");
    let usage = sandbox.compiler_with_colors(&[], &["--color", "always", "nonsense"]);
    assert!(
        usage.assert_exit_code(2).stderr_is_colored(),
        "{}",
        usage.stderr()
    );
}

#[test]
fn color_after_the_end_of_options_is_not_read() {
    let sandbox = Sandbox::admitted("color_after_end");
    let usage = sandbox.compiler_with_colors(&[], &["nonsense", "--", "--color", "always"]);
    assert!(
        !usage.assert_exit_code(2).stderr_is_colored(),
        "{}",
        usage.stderr()
    );
}

#[test]
fn color_with_an_unknown_value_is_a_usage_error_under_auto() {
    let sandbox = Sandbox::admitted("color_unknown").with_file("unbound.knv", UNBOUND_NAME);
    let environment = [("CLICOLOR_FORCE", "1")];
    let arguments = ["--color", "sometimes", "check", "unbound.knv"];
    let forced = sandbox.compiler_with_colors(&environment, &arguments);
    let piped = sandbox.compiler_with_colors(&[], &arguments);
    assert!(
        forced.assert_exit_code(2).stderr().contains("sometimes"),
        "{}",
        forced.stderr()
    );
    assert!(forced.stderr_is_colored(), "{}", forced.stderr());
    assert!(
        !piped.assert_exit_code(2).stderr_is_colored(),
        "{}",
        piped.stderr()
    );
}

#[test]
fn color_follows_the_last_color_argument() {
    let sandbox = Sandbox::admitted("color_last");
    let arguments = ["--color", "always", "check", "--help", "--color", "never"];
    let help = sandbox.compiler_with_colors(&[], &arguments);
    assert!(
        !help.assert_exit_code(0).stdout_is_colored(),
        "{}",
        help.stdout()
    );
}

#[test]
fn color_always_keeps_eval_json_plain() {
    let sandbox = Sandbox::admitted("color_json").with_file("session.knv", SESSION);
    let arguments = [
        "--color",
        "always",
        "eval",
        "--json",
        "session.knv",
        "(+ 1 \"b\")",
    ];
    let eval = sandbox.compiler_with_colors(&[], &arguments);
    let replies = eval.assert_exit_code(1).json_replies();
    let rendered = replies[0]["diagnostics"][0]["rendered"].as_str();
    assert!(
        rendered.is_some_and(|text| text.starts_with("error[L0401]")),
        "{rendered:?}"
    );
}

#[test]
fn eval_notes_a_struct_that_the_module_defines() {
    let sandbox = Sandbox::admitted("eval_struct_definition").with_file("points.knv", POINTS);
    let eval = sandbox.compiler(&[
        "eval",
        "--line",
        "1",
        "--column",
        "1",
        "points.knv",
        "(defstruct point :x i64 :y i64)",
    ]);
    assert_eq!(eval.assert_exit_code(0).stdout(), "");
}

#[test]
fn repl_keeps_definitions_and_prints_expressions() {
    let sandbox = Sandbox::admitted("repl_definitions");
    let repl = sandbox.compiler_reading(PROMPT_DEFINITIONS, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_prints_a_doc_page_as_text() {
    let sandbox = Sandbox::admitted("repl_doc");
    let repl = sandbox.compiler_reading(PROMPT_DOC, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn eval_reports_a_document_of_a_name_the_module_does_not_define() {
    let sandbox =
        Sandbox::admitted("eval_undefined_documented_term").with_file("e.knv", DOCUMENTED_ONE);
    let eval = sandbox.compiler(&["eval", "e.knv", "(document (nope) \"Says nothing.\") (f)"]);
    insta::assert_snapshot!(eval.assert_exit_code(1).stderr());
    assert_eq!(eval.stdout(), "");
}

#[test]
fn eval_reports_a_misplaced_documented_definition_once() {
    let sandbox = Sandbox::admitted("eval_misplaced_documented_definition")
        .with_file("e.knv", DOCUMENTED_ONE);
    let eval = sandbox.compiler(&["eval", "e.knv", "(defn k () \"K doc.\" 2) (doc k)"]);
    let stderr = eval.assert_exit_code(1).stderr();
    assert_eq!(stderr.matches("error[L0208]").count(), 1, "{stderr}");
    assert!(!stderr.contains("L0351"), "{stderr}");
}

#[test]
fn repl_reports_a_document_of_an_unbound_name_once() {
    let sandbox = Sandbox::admitted("repl_undefined_documented_term");
    let repl = sandbox.compiler_reading(PROMPT_DOCUMENTED_UNBOUND_NAME, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_reports_a_document_entered_above_its_definition() {
    let sandbox = Sandbox::admitted("repl_document_above_its_definition");
    let repl = sandbox.compiler_reading(PROMPT_DOCUMENT_ABOVE_ITS_DEFINITION, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_keeps_a_document_entered_alone() {
    let sandbox = Sandbox::admitted("repl_document_alone");
    let repl = sandbox.compiler_reading(PROMPT_DOCUMENT_BELOW_ITS_DEFINITION, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_runs_a_document_beside_an_expression() {
    let sandbox = Sandbox::admitted("repl_document_beside_an_expression");
    let repl = sandbox.compiler_reading(PROMPT_DOCUMENT_BESIDE_AN_EXPRESSION, &["repl"]);
    let output = repl.assert_exit_code(0);
    assert_eq!(output.stdout(), "1\n");
    assert_eq!(output.stderr(), "");
}

#[test]
fn repl_replaces_an_earlier_document_of_the_same_term() {
    let sandbox = Sandbox::admitted("repl_document_entered_again");
    let repl = sandbox.compiler_reading(PROMPT_DOCUMENT_ENTERED_AGAIN, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_reports_a_document_that_a_replacing_document_sets_aside() {
    let sandbox = Sandbox::admitted("repl_document_leaving_another");
    let repl = sandbox.compiler_reading(PROMPT_DOCUMENT_LEAVING_ANOTHER, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_keeps_a_document_entered_beside_its_definition() {
    let sandbox = Sandbox::admitted("repl_document_beside_its_definition");
    let repl = sandbox.compiler_reading(PROMPT_DOCUMENT_BESIDE_ITS_DEFINITION, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_keeps_its_session_after_a_macro_passes_the_step_limit() {
    let sandbox = Sandbox::admitted("repl_step_limit");
    let repl = sandbox.compiler_reading(PROMPT_RUNAWAY_MACRO, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn eval_reports_a_macro_that_passes_the_step_limit() {
    let sandbox = Sandbox::admitted("eval_step_limit")
        .with_file("session.knv", "(defmacro spin () ((fn () (recur))))\n");
    let eval = sandbox.compiler(&["eval", "session.knv", "(with-macro-steps 1000 (spin))"]);
    insta::assert_snapshot!(eval.transcript());
}

#[test]
fn repl_prints_an_inferred_type_as_a_string() {
    let sandbox = Sandbox::admitted("repl_infer");
    let repl = sandbox.compiler_reading(PROMPT_INFER, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_shadows_a_prelude_name_and_replaces_its_own_definition_of_it() {
    let sandbox = Sandbox::admitted("repl_prelude_redefinition");
    let repl = sandbox.compiler_reading(PROMPT_PRELUDE_REDEFINITION, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_replaces_an_earlier_definition_of_the_same_name() {
    let sandbox = Sandbox::admitted("repl_redefinition");
    let repl = sandbox.compiler_reading(PROMPT_REDEFINITION, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_sets_aside_a_name_that_a_replacement_drops() {
    let sandbox = Sandbox::admitted("repl_dropping_replacement");
    let repl = sandbox.compiler_reading(PROMPT_DROPPING_REPLACEMENT, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_replaces_every_earlier_input_that_shares_a_name() {
    let sandbox = Sandbox::admitted("repl_replacement_of_two");
    let repl = sandbox.compiler_reading(PROMPT_REPLACEMENT_OF_TWO, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_rejects_a_failing_definition_and_keeps_the_buffer() {
    let sandbox = Sandbox::admitted("repl_failing_definition");
    let repl = sandbox.compiler_reading(PROMPT_FAILING_DEFINITION, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_enters_each_form_of_a_line_as_its_own_input() {
    let sandbox = Sandbox::admitted("repl_forms_on_one_line");
    let repl = sandbox.compiler_reading(PROMPT_FORMS_ON_ONE_LINE, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_reads_an_unclosed_list_or_string_across_lines() {
    let sandbox = Sandbox::admitted("repl_multi_line");
    let repl = sandbox.compiler_reading(PROMPT_MULTI_LINE, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_ends_an_input_at_an_extra_close() {
    let sandbox = Sandbox::admitted("repl_extra_close");
    let repl = sandbox.compiler_reading(PROMPT_EXTRA_CLOSE, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_resolves_use_from_the_root_and_sets_aside_an_import_it_drops() {
    let sandbox = Sandbox::admitted("repl_uses").with_file("lib/shapes.knv", SHAPES_OF_TWO);
    let repl = sandbox.compiler_reading(PROMPT_USES, &["repl", "--root", "lib"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_shows_a_panic_and_keeps_its_definitions() {
    let sandbox = Sandbox::admitted("repl_panic");
    let repl = sandbox.compiler_reading(PROMPT_PANIC, &["repl"]);
    let stderr = repl.assert_exit_code(0).stderr();
    assert!(stderr.contains("index out of bounds"), "{stderr}");
    assert!(
        stderr.ends_with("note: the program exited with code 101\n"),
        "{stderr}"
    );
    assert_eq!(repl.stdout(), "8\n");
}

#[test]
fn repl_notes_128_plus_the_signal_that_kills_a_program_and_keeps_going() {
    let sandbox = Sandbox::admitted("repl_abort");
    let repl = sandbox.compiler_reading(PROMPT_ABORT, &["repl"]);
    let stderr = repl.assert_exit_code(0).stderr();
    assert!(
        stderr.contains("note: the program exited with code 134\n"),
        "{stderr}"
    );
    assert_eq!(repl.stdout(), "3\n");
}

#[test]
fn repl_notes_a_nonzero_exit_of_a_program() {
    let sandbox = Sandbox::admitted("repl_exit");
    let repl = sandbox.compiler_reading(PROMPT_EXIT, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_reports_the_end_of_input_inside_a_list_and_quits() {
    let sandbox = Sandbox::admitted("repl_unclosed_end");
    let repl = sandbox.compiler_reading(PROMPT_UNCLOSED_END, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_replaces_an_enum_by_every_name_it_defines() {
    let sandbox = Sandbox::admitted("repl_enum_redefinition");
    let repl = sandbox.compiler_reading(PROMPT_ENUM_REDEFINITION, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_prints_a_warning_of_a_definition_once() {
    let sandbox = Sandbox::admitted("repl_warning");
    let repl = sandbox.compiler_reading(PROMPT_WARNING, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_reports_unreadable_input() {
    let sandbox = Sandbox::admitted("repl_unreadable_input");
    let repl = sandbox.compiler_reading(PROMPT_NOT_UTF8, &["repl"]);
    assert_eq!(repl.assert_exit_code(2).stdout(), "2\n");
    assert_eq!(
        repl.stderr(),
        "error: cannot read standard input: stream did not contain valid UTF-8\n"
    );
}

#[test]
fn eval_reports_unreadable_input() {
    let sandbox = Sandbox::admitted("eval_unreadable_input");
    let eval = sandbox.compiler_reading(b"\xff", &["eval", "--stdin", "buffer.knv", "1"]);
    assert_eq!(eval.assert_exit_code(2).stdout(), "");
    assert_eq!(
        eval.stderr(),
        "error: cannot read standard input: stream did not contain valid UTF-8\n"
    );
}

struct PromptColors;

impl PromptColors {
    const EXIT_NOTE: &str = "the program exited with code 3";
    const CONTROL_SEQUENCE: &str = "\u{1b}[";

    fn prompt() -> String {
        let style = DiagnosticRenderer::GUTTER_STYLE;
        format!("{style}> {style:#}")
    }

    fn exit_note() -> String {
        DiagnosticRenderer::styled(&SourceMap::default()).render_note(Self::EXIT_NOTE)
    }

    fn plain_exit_note() -> String {
        format!("note: {}", Self::EXIT_NOTE)
    }

    fn is_styled(session: &str) -> bool {
        session
            .split(Self::CONTROL_SEQUENCE)
            .skip(1)
            .any(|sequence| {
                sequence
                    .trim_start_matches(|character: char| {
                        character.is_ascii_digit() || character == ';'
                    })
                    .starts_with('m')
            })
    }

    fn session(name: &str, environment: &[(&str, &str)], arguments: &[&str]) -> String {
        let sandbox = Sandbox::admitted(name);
        sandbox
            .compiler_on_a_terminal_reading(PROMPT_EXIT_ON_A_TERMINAL, environment, arguments)
            .assert_exit_code(0)
            .stdout()
    }
}

#[test]
fn color_repl_prompt_and_exit_note_on_a_terminal() {
    let session = PromptColors::session("color_repl", &[("TERM", "xterm")], &["repl"]);
    assert!(session.contains(&PromptColors::prompt()), "{session:?}");
    assert!(session.contains(&PromptColors::exit_note()), "{session:?}");
}

#[test]
fn color_stays_off_the_repl_prompt_and_exit_note_when_no_color_is_set() {
    let session = PromptColors::session(
        "color_repl_no_color",
        &[("TERM", "xterm"), ("NO_COLOR", "1")],
        &["repl"],
    );
    assert!(!PromptColors::is_styled(&session), "{session:?}");
    assert!(session.contains("> "), "{session:?}");
    assert!(
        session.contains(&PromptColors::plain_exit_note()),
        "{session:?}"
    );
}

#[test]
fn color_never_keeps_the_repl_prompt_and_exit_note_plain() {
    let session = PromptColors::session(
        "color_repl_never",
        &[("TERM", "xterm")],
        &["--color", "never", "repl"],
    );
    assert!(!PromptColors::is_styled(&session), "{session:?}");
    assert!(session.contains("> "), "{session:?}");
    assert!(
        session.contains(&PromptColors::plain_exit_note()),
        "{session:?}"
    );
}

struct ValueColors;

impl ValueColors {
    const TAG: &str = "(defstruct tag :name string :size i64)\n";
    const TAG_FORM: &str = "(->tag :name (str \"an\" \"a\") :size (+ 1 1))";
    const TAG_VALUE: &str = "(->tag :name \"ana\" :size 2)";
    const PROGRAM_COLORS: &str = "\u{1b}[35mviolet\u{1b}[0m";

    fn painted_value() -> String {
        let keyword = anstyle::AnsiColor::Cyan.on_default();
        format!(
            "(->tag {} {} {} {})",
            Self::styled(keyword, ":name"),
            Self::styled(anstyle::AnsiColor::Green.on_default(), "\"ana\""),
            Self::styled(keyword, ":size"),
            Self::styled(anstyle::AnsiColor::Yellow.on_default(), "2"),
        )
    }

    fn styled(style: anstyle::Style, text: &str) -> String {
        format!("{style}{text}{style:#}")
    }

    fn assert_painted(output: &str) {
        let painted = Self::painted_value();
        assert!(output.contains(&painted), "{painted:?} in {output:?}");
    }

    fn assert_plain(output: &str) {
        assert!(output.contains(Self::TAG_VALUE), "{output:?}");
    }

    fn typed_value() -> String {
        format!("{}\r", Self::TAG_FORM)
    }

    fn session(name: &str, environment: &[(&str, &str)], arguments: &[&str]) -> String {
        let environment: Vec<(&str, &str)> = [("TERM", "xterm")]
            .into_iter()
            .chain(environment.iter().copied())
            .collect();
        let typed_tag = Self::TAG.replace('\n', "\r");
        let typed_value = Self::typed_value();
        Sandbox::admitted(name)
            .compiler_on_a_terminal_reading(
                &[
                    Keys::AtPrompt(&typed_tag),
                    Keys::AtPrompt(&typed_value),
                    Keys::AtPrompt(Keys::END_OF_INPUT),
                ],
                &environment,
                arguments,
            )
            .assert_exit_code(0)
            .stdout()
    }

    fn eval_on_a_terminal(name: &str, environment: &[(&str, &str)], forms: &str) -> Outcome {
        Self::eval_on_a_terminal_then(name, environment, forms, &[])
    }

    fn eval_on_a_terminal_then(
        name: &str,
        environment: &[(&str, &str)],
        forms: &str,
        shell_words: &[&str],
    ) -> Outcome {
        let environment: Vec<(&str, &str)> = [("TERM", "xterm")]
            .into_iter()
            .chain(environment.iter().copied())
            .collect();
        let quoted = format!("'{forms}'");
        let arguments: Vec<&str> = ["eval", "tags.knv", &quoted]
            .into_iter()
            .chain(shell_words.iter().copied())
            .collect();
        Sandbox::admitted(name)
            .with_file("tags.knv", Self::TAG)
            .compiler_on_a_terminal(&environment, &arguments)
    }
}

#[test]
fn color_repl_values_by_token_kind() {
    let session = ValueColors::session("color_repl_values", &[], &["repl"]);
    ValueColors::assert_painted(&session);
}

#[test]
fn color_repl_passes_the_program_escape_codes_unchanged() {
    let sandbox = Sandbox::admitted("color_repl_program_codes");
    let session = sandbox
        .compiler_on_a_terminal_reading(
            &[
                Keys::AtPrompt("(println \"\\u{1b}[35mviolet\\u{1b}[0m\")\r"),
                Keys::AtPrompt(Keys::END_OF_INPUT),
            ],
            &[("TERM", "xterm")],
            &["repl"],
        )
        .assert_exit_code(0)
        .stdout();
    assert!(session.contains(ValueColors::PROGRAM_COLORS), "{session:?}");
}

#[test]
fn color_repl_shows_the_program_prompt_before_it_reads() {
    let sandbox = Sandbox::admitted("color_repl_program_prompt");
    let session = sandbox
        .compiler_on_a_terminal_reading(
            &[
                Keys::AtPrompt("(do (println (str \"na\" \"me?\")) (read-line))\r"),
                Keys::AfterOutput("name?", "ana\r"),
                Keys::AtPrompt(Keys::END_OF_INPUT),
            ],
            &[("TERM", "xterm")],
            &["repl"],
        )
        .assert_exit_code(0)
        .stdout();
    let painted = ValueColors::styled(anstyle::AnsiColor::Green.on_default(), "\"ana\"");
    assert!(session.contains(&painted), "{session:?}");
}

#[test]
fn color_stays_off_repl_values_when_no_color_is_set() {
    let session = ValueColors::session(
        "color_repl_values_no_color",
        &[("NO_COLOR", "1")],
        &["repl"],
    );
    ValueColors::assert_plain(&session);
}

#[test]
fn color_never_keeps_repl_values_plain() {
    let session = ValueColors::session(
        "color_repl_values_never",
        &[],
        &["--color", "never", "repl"],
    );
    ValueColors::assert_plain(&session);
}

#[test]
fn color_stays_off_repl_values_in_a_pipe() {
    let input = format!("{}{}\n", ValueColors::TAG, ValueColors::TAG_FORM);
    let repl = Sandbox::admitted("color_repl_values_pipe").compiler_reading(input, &["repl"]);
    let output = repl.assert_exit_code(0).stdout();
    assert!(!output.contains(Outcome::ESCAPE), "{output:?}");
    ValueColors::assert_plain(&output);
}

#[test]
fn color_eval_values_on_a_terminal() {
    let eval = ValueColors::eval_on_a_terminal("color_eval_values", &[], ValueColors::TAG_FORM);
    ValueColors::assert_painted(&eval.assert_exit_code(0).stdout());
}

#[test]
fn color_stays_off_eval_values_when_no_color_is_set() {
    let eval = ValueColors::eval_on_a_terminal(
        "color_eval_values_no_color",
        &[("NO_COLOR", "1")],
        ValueColors::TAG_FORM,
    );
    ValueColors::assert_plain(&eval.assert_exit_code(0).stdout());
}

#[test]
fn color_eval_keeps_a_piped_value_plain_and_colors_the_diagnostics() {
    let forms = format!("(iter (vec 1 2)) {}", ValueColors::TAG_FORM);
    let eval =
        ValueColors::eval_on_a_terminal_then("color_eval_piped_value", &[], &forms, &["|", "cat"]);
    let output = eval.assert_exit_code(0).stdout();
    ValueColors::assert_plain(&output);
    assert!(output.contains("note"), "{output:?}");
    assert!(eval.stdout_is_colored(), "{output:?}");
}

struct DocColors;

impl DocColors {
    const SCALE_PROGRAM: &str = "(defn scale (:size i64 :factor i64 (defaults :factor 2))\n  \"Scales :size by \\\"factor\\\" 2.\"\n  (* size factor))\n";
    const SCALE_BODY: &str = "\n\nScales :size by \"factor\" 2.\n";
    const SCALE_HEADER: &str = "(defn scale (:size i64 :factor i64 (defaults :factor 2)))";

    fn painted_header() -> String {
        let keyword = |text| ValueColors::styled(anstyle::AnsiColor::Cyan.on_default(), text);
        let number = ValueColors::styled(anstyle::AnsiColor::Yellow.on_default(), "2");
        format!(
            "(defn scale ({} i64 {} i64 (defaults {} {number})))",
            keyword(":size"),
            keyword(":factor"),
            keyword(":factor"),
        )
    }

    fn page_on_a_terminal(name: &str, environment: &[(&str, &str)], flags: &[&str]) -> String {
        let environment: Vec<(&str, &str)> = [("TERM", "xterm")]
            .into_iter()
            .chain(environment.iter().copied())
            .collect();
        let arguments: Vec<&str> = ["doc"]
            .into_iter()
            .chain(flags.iter().copied())
            .chain(["--file", "scale.knv", "scale"])
            .collect();
        Sandbox::admitted(name)
            .with_file("scale.knv", Self::SCALE_PROGRAM)
            .compiler_on_a_terminal(&environment, &arguments)
            .assert_exit_code(0)
            .stdout()
            .replace("\r\n", "\n")
    }
}

#[test]
fn color_doc_header_on_a_terminal_and_leave_the_docstring_plain() {
    let page = DocColors::page_on_a_terminal("color_doc_header", &[], &[]);
    let expected = format!("{}{}", DocColors::painted_header(), DocColors::SCALE_BODY);
    assert!(page.ends_with(&expected), "{page:?}");
}

#[test]
fn color_doc_header_below_the_type_line() {
    let page = DocColors::page_on_a_terminal("color_doc_typed_header", &[], &["--types"]);
    let expected = format!("{}{}", DocColors::painted_header(), DocColors::SCALE_BODY);
    assert!(page.ends_with(&expected), "{page:?}");
}

#[test]
fn color_stays_off_the_doc_header_when_no_color_is_set() {
    let page = DocColors::page_on_a_terminal("color_doc_no_color", &[("NO_COLOR", "1")], &[]);
    let expected = format!("{}{}", DocColors::SCALE_HEADER, DocColors::SCALE_BODY);
    assert!(page.ends_with(&expected), "{page:?}");
}

struct RedefinitionSession;

impl RedefinitionSession {
    fn transcript(name: &str, input: &str) -> String {
        let sandbox = Sandbox::admitted(name).with_file("shapes.knv", SHAPES_OF_TWO);
        sandbox.compiler_reading(input, &["repl"]).transcript()
    }

    fn after_a_module_change(rest: &str) -> String {
        format!(
            "{WRITE_FILE}(use shapes circle square)\n(defn area () (square 2))\n{SHAPES_WITHOUT_SQUARE}{rest}"
        )
    }
}

#[test]
fn repl_sets_aside_an_input_that_a_redefinition_breaks() {
    insta::assert_snapshot!(RedefinitionSession::transcript(
        "repl_redefined_struct",
        PROMPT_REDEFINED_STRUCT
    ));
}

#[test]
fn repl_rejects_a_failed_redefinition_and_keeps_the_old_definition() {
    insta::assert_snapshot!(RedefinitionSession::transcript(
        "repl_failed_redefined_struct",
        PROMPT_FAILED_REDEFINED_STRUCT
    ));
}

#[test]
fn repl_sets_aside_the_inputs_that_a_set_aside_input_breaks() {
    insta::assert_snapshot!(RedefinitionSession::transcript(
        "repl_cascade",
        PROMPT_CASCADE
    ));
}

#[test]
fn repl_rejects_a_call_to_a_broken_macro() {
    insta::assert_snapshot!(RedefinitionSession::transcript(
        "repl_broken_macro_called",
        PROMPT_BROKEN_MACRO_CALLED
    ));
}

#[test]
fn repl_rejects_a_broken_macro_that_an_earlier_input_calls() {
    insta::assert_snapshot!(RedefinitionSession::transcript(
        "repl_broken_macro_redefined",
        PROMPT_BROKEN_MACRO_REDEFINED
    ));
}

#[test]
fn repl_notes_a_name_that_an_input_stops_binding() {
    insta::assert_snapshot!(RedefinitionSession::transcript(
        "repl_stops_binding",
        PROMPT_STOPS_BINDING
    ));
}

#[test]
fn repl_sets_aside_the_later_of_two_inputs_that_bind_one_name() {
    insta::assert_snapshot!(RedefinitionSession::transcript(
        "repl_two_binders",
        PROMPT_TWO_BINDERS
    ));
}

#[test]
fn repl_notes_what_a_rejected_input_would_set_aside() {
    insta::assert_snapshot!(RedefinitionSession::transcript(
        "repl_would_set_aside",
        PROMPT_WOULD_SET_ASIDE
    ));
}

#[test]
fn repl_sets_aside_the_inputs_of_a_module_changed_on_disk() {
    let input = RedefinitionSession::after_a_module_change("(defn z () 1)\n(area)\n");
    insta::assert_snapshot!(RedefinitionSession::transcript(
        "repl_module_changed",
        &input
    ));
}

#[test]
fn repl_helps_an_expression_after_a_module_change() {
    let input = RedefinitionSession::after_a_module_change("(circle 2)\n");
    insta::assert_snapshot!(RedefinitionSession::transcript(
        "repl_expression_after_module_change",
        &input
    ));
}

#[test]
fn repl_forgets_the_record_of_a_name_entered_again() {
    let sandbox = Sandbox::admitted("repl_re_entered_type").with_file("geo.knv", GEO_WITHOUT_POINT);
    let repl = sandbox.compiler_reading(PROMPT_RE_ENTERED_TYPE, &["repl"]);
    insta::assert_snapshot!(repl.transcript());
}

#[test]
fn repl_gives_an_expression_calling_a_broken_macro_no_module_help() {
    insta::assert_snapshot!(RedefinitionSession::transcript(
        "repl_expression_broken_macro",
        PROMPT_EXPRESSION_CALLING_A_BROKEN_MACRO
    ));
}

#[test]
fn repl_warns_once_for_an_input_with_two_errors() {
    insta::assert_snapshot!(RedefinitionSession::transcript(
        "repl_two_errors_in_one_input",
        PROMPT_TWO_ERRORS_IN_ONE_INPUT
    ));
}

#[test]
fn repl_keeps_the_suggestion_of_a_module_typo_before_the_help_to_enter_again() {
    let input = format!("{WRITE_FILE}(use shapes circle)\n{SHAPES_WITH_A_TYPO}(defn z () 1)\n");
    insta::assert_snapshot!(RedefinitionSession::transcript("repl_module_typo", &input));
}

#[test]
fn repl_helps_an_expression_whose_error_lies_in_a_changed_module() {
    let input = format!("{WRITE_FILE}(use shapes circle)\n{SHAPES_WITH_A_TYPO}(circle 2)\n");
    insta::assert_snapshot!(RedefinitionSession::transcript(
        "repl_expression_module_typo",
        &input
    ));
}

struct EditedSession {
    sandbox: Sandbox,
}

impl EditedSession {
    const INPUT_LINE: &str = "(f :x 1 \"s\") ; c\r";

    fn new(name: &str) -> Self {
        Self {
            sandbox: Sandbox::admitted(name),
        }
    }

    fn typing(&self, typed: &[Keys], environment: &[(&str, &str)]) -> Outcome {
        let environment: Vec<(&str, &str)> = [("TERM", "xterm")]
            .into_iter()
            .chain(environment.iter().copied())
            .collect();
        self.sandbox
            .compiler_on_a_terminal_reading(typed, &environment, &["repl"])
    }

    fn session(&self, typed: &[Keys], environment: &[(&str, &str)]) -> String {
        self.typing(typed, environment).assert_exit_code(0).stdout()
    }

    fn with_tool(self, name: &str, script: &str) -> Self {
        Self {
            sandbox: self
                .sandbox
                .with_executable(&format!("tools/{name}"), script),
        }
    }

    fn path_with_tools(&self) -> String {
        format!(
            "{}:{}",
            self.sandbox.directory.join("tools").display(),
            std::env::var("PATH").expect("the tests run with a PATH")
        )
    }

    fn history(&self) -> String {
        self.sandbox
            .written_file(&Self::history_path(Sandbox::STATE_DIRECTORY))
    }

    fn history_path(state: &str) -> String {
        format!("{state}/{}/history", Language::NAME)
    }

    fn styled(style: anstyle::Style, text: &str) -> String {
        format!("{style}{text}{style:#}")
    }

    fn printed_number(number: &str) -> String {
        let painted = Self::styled(anstyle::AnsiColor::Yellow.on_default(), number);
        format!("\r\n{painted}\r\n")
    }

    fn history_notes(session: &str) -> usize {
        session.matches("history is off").count()
    }
}

#[test]
fn repl_edits_a_line_on_a_terminal() {
    let edited = EditedSession::new("repl_edited_line");
    let typed = format!("(+ 2){} 5\r", Keys::LEFT);
    let session = edited.session(
        &[Keys::AtPrompt(&typed), Keys::AtPrompt(Keys::END_OF_INPUT)],
        &[("NO_COLOR", "1")],
    );
    assert!(session.contains("(+ 2 5)"), "{session:?}");
    assert!(session.contains("\r\n7\r\n"), "{session:?}");
}

#[test]
fn repl_indents_a_typed_line_inside_an_unclosed_list() {
    let edited = EditedSession::new("repl_typed_continuation");
    let session = edited.session(
        &[
            Keys::AtPrompt("(defn twice (x)\r(* 2 x))\r"),
            Keys::AtPrompt("(twice 4)\r"),
            Keys::AtPromptAfter("\r\n8\r\n", Keys::END_OF_INPUT),
        ],
        &[("NO_COLOR", "1")],
    );
    let screen = RenderedScreen::of(&session);
    assert!(
        screen.contains("> (defn twice (x)\n  (* 2 x))\n"),
        "{screen}"
    );
}

#[test]
fn repl_adds_no_spaces_inside_an_unclosed_string() {
    let edited = EditedSession::new("repl_string_continuation");
    let session = edited.session(
        &[
            Keys::AtPrompt("(println \"a\rb\")\r"),
            Keys::AtPromptAfter("\r\na\r\nb\r\n", Keys::END_OF_INPUT),
        ],
        &[("NO_COLOR", "1")],
    );
    let screen = RenderedScreen::of(&session);
    assert!(screen.contains("> (println \"a\nb\")\na\nb\n"), "{screen}");
}

#[test]
fn repl_reads_plain_lines_on_an_unsupported_terminal() {
    let edited = EditedSession::new("repl_dumb_terminal");
    let session = edited.session(
        &[
            Keys::AfterOutput("> ", "(+ 1 2)\n"),
            Keys::AfterOutput("\r\n3\r\n> ", "(+ 1\n"),
            Keys::AfterOutput("  ", Keys::END_OF_INPUT),
        ],
        &[("TERM", "dumb")],
    );
    assert!(session.contains("error[L0101]"), "{session:?}");
    assert!(
        !session.contains(TerminalScreen::PROMPT_READY),
        "{session:?}"
    );
}

#[test]
fn repl_shows_a_multi_line_paste_once() {
    let edited = EditedSession::new("repl_paste");
    let paste = format!(
        "{}(defn twice (x)\n  (* 2 x))\n(twice 4)\n{}\r",
        Keys::PASTE_START,
        Keys::PASTE_END
    );
    let session = edited.session(
        &[Keys::AtPrompt(&paste), Keys::AtPrompt(Keys::END_OF_INPUT)],
        &[("NO_COLOR", "1")],
    );
    assert!(
        session.contains("> (defn twice (x)\r\n  (* 2 x))\r\n(twice 4)\r\n"),
        "{session:?}"
    );
    assert!(session.contains("\r\n8\r\n"), "{session:?}");
    assert!(!session.contains("  > "), "{session:?}");
}

#[test]
fn repl_keeps_lines_typed_ahead_of_the_prompt() {
    let edited = EditedSession::new("repl_typed_ahead");
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r(+ 3\r 4)\r"),
            Keys::AtPromptAfter("\r\n7\r\n", Keys::END_OF_INPUT),
        ],
        &[("NO_COLOR", "1")],
    );
    assert!(session.contains("\r\n3\r\n"), "{session:?}");
    assert!(session.contains(" 4)\u{1b}[?2004l\r\n7\r\n"), "{session:?}");
}

#[test]
fn repl_colors_the_input_as_it_is_typed() {
    let edited = EditedSession::new("repl_input_colors");
    let session = edited
        .typing(
            &[
                Keys::AtPrompt(EditedSession::INPUT_LINE),
                Keys::AtPrompt(Keys::END_OF_INPUT),
            ],
            &[],
        )
        .stdout();
    for (color, text) in [
        (anstyle::AnsiColor::Cyan.on_default(), ":x"),
        (anstyle::AnsiColor::Yellow.on_default(), "1"),
        (anstyle::AnsiColor::Green.on_default(), "\"s\""),
        (anstyle::Style::new().dimmed(), "; c"),
    ] {
        let styled = EditedSession::styled(color, text);
        assert!(session.contains(&styled), "{styled:?} in {session:?}");
    }
}

#[test]
fn repl_leaves_the_input_plain_when_color_is_off() {
    let edited = EditedSession::new("repl_input_plain");
    let session = edited
        .typing(
            &[
                Keys::AtPrompt(EditedSession::INPUT_LINE),
                Keys::AtPrompt(Keys::END_OF_INPUT),
            ],
            &[("NO_COLOR", "1")],
        )
        .stdout();
    assert!(session.contains("(f :x 1 \"s\") ; c"), "{session:?}");
    assert!(!PromptColors::is_styled(&session), "{session:?}");
}

#[test]
fn repl_quits_at_an_empty_prompt_on_end_of_input() {
    let edited = EditedSession::new("repl_end_of_input");
    let quit = edited.typing(&[Keys::AtPrompt(Keys::END_OF_INPUT)], &[]);
    assert_eq!(quit.assert_exit_code(0).stderr(), "");
}

#[test]
fn repl_drops_the_typed_input_on_interrupt() {
    let edited = EditedSession::new("repl_interrupt_typing");
    let interrupted = format!("(+ 1{}", Keys::INTERRUPT);
    let session = edited.session(
        &[
            Keys::AtPrompt(&interrupted),
            Keys::AtPrompt("(+ 2 3)\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[],
    );
    assert!(
        session.contains(&EditedSession::printed_number("5")),
        "{session:?}"
    );
    assert_eq!(edited.history(), "#V2\n(+ 2 3)\n");
}

#[test]
fn repl_reports_unreadable_input_on_a_terminal() {
    let edited = EditedSession::new("repl_unreadable_terminal");
    let session = edited
        .typing(&[Keys::BytesAtPrompt(b"\xff\r")], &[("NO_COLOR", "1")])
        .assert_exit_code(2)
        .stdout();
    assert!(
        session.contains("error: cannot read standard input: invalid data"),
        "{session:?}"
    );
}

#[test]
fn repl_keeps_history_under_the_state_home() {
    let edited = EditedSession::new("repl_history");
    edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[],
    );
    let recalled = edited.session(
        &[
            Keys::AtPrompt("\u{1b}[A\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[],
    );
    assert!(
        recalled.contains(&EditedSession::printed_number("3")),
        "{recalled:?}"
    );
    assert_eq!(edited.history(), "#V2\n(+ 1 2)\n");
}

#[test]
fn repl_keeps_history_under_the_home_directory() {
    let edited = EditedSession::new("repl_history_home");
    let home = edited.sandbox.directory.join("home");
    let home = home.to_str().expect("the sandbox path is UTF-8");
    edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[("XDG_STATE_HOME", ""), ("HOME", home)],
    );
    let path = EditedSession::history_path("home/.local/state");
    assert_eq!(edited.sandbox.written_file(&path), "#V2\n(+ 1 2)\n");
}

#[test]
fn repl_works_without_history_when_no_state_directory_is_known() {
    let edited = EditedSession::new("repl_history_unknown");
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[("XDG_STATE_HOME", ""), ("HOME", "")],
    );
    assert!(
        session.contains("history is off: no state directory"),
        "{session:?}"
    );
    assert!(
        session.contains(&EditedSession::printed_number("3")),
        "{session:?}"
    );
}

#[test]
fn repl_works_without_history_when_the_state_directory_cannot_be_made() {
    let edited = EditedSession::new("repl_history_blocked");
    fs::write(edited.sandbox.directory.join("blocked"), "").expect("the sandbox accepts files");
    let blocked = edited.sandbox.directory.join("blocked");
    let blocked = blocked.to_str().expect("the sandbox path is UTF-8");
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[("XDG_STATE_HOME", blocked)],
    );
    assert!(
        session.contains("history is off: cannot write"),
        "{session:?}"
    );
    assert_eq!(EditedSession::history_notes(&session), 1, "{session:?}");
}

#[test]
fn repl_works_without_history_when_the_history_cannot_be_read() {
    let edited = EditedSession::new("repl_history_unreadable");
    let path = EditedSession::history_path(Sandbox::STATE_DIRECTORY);
    fs::create_dir_all(edited.sandbox.directory.join(&path))
        .expect("the sandbox accepts directories");
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[],
    );
    assert!(
        session.contains("history is off: cannot read"),
        "{session:?}"
    );
    assert!(
        session.contains(&EditedSession::printed_number("3")),
        "{session:?}"
    );
}

#[test]
fn repl_says_once_that_history_cannot_be_written() {
    let edited = EditedSession::new("repl_history_read_only");
    let path = EditedSession::history_path(Sandbox::STATE_DIRECTORY);
    let file = edited.sandbox.directory.join(&path);
    fs::create_dir_all(file.parent().expect("the history has a directory"))
        .expect("the sandbox accepts directories");
    fs::write(&file, "#V2\n").expect("the sandbox accepts files");
    fs::set_permissions(&file, fs::Permissions::from_mode(Sandbox::READ_ONLY))
        .expect("the sandbox sets permissions");
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AtPrompt("(+ 3 4)\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[],
    );
    assert!(
        session.contains("history is off: cannot write"),
        "{session:?}"
    );
    assert_eq!(EditedSession::history_notes(&session), 1, "{session:?}");
    assert!(
        session.contains(&EditedSession::printed_number("7")),
        "{session:?}"
    );
}

#[test]
fn build_stops_quietly_when_rustc_is_interrupted() {
    let sandbox = Sandbox::admitted("build_rustc_interrupted")
        .with_file("greeting.knv", GREETING)
        .with_executable("tools/rustc", INTERRUPTED_RUSTC)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let build = sandbox.compiler_with_path("tools", &["build", "greeting.knv"]);
    assert_eq!(build.assert_exit_code(130).stderr(), "");
}

#[test]
fn repl_interrupts_a_running_program_and_keeps_the_definitions() {
    let edited = EditedSession::new("repl_interrupt_program");
    let session = edited.session(
        &[
            Keys::AtPrompt("(defn spin (i) (if (< i 0) i (recur (+ i 1))))\r"),
            Keys::AtPrompt("(do (println \"spinning\") (spin 0)) (+ 40 2)\r"),
            Keys::AfterOutput("spinning\r\n", Keys::INTERRUPT),
            Keys::AtPromptAfter("interrupted\r\n", "(spin -2)\r"),
            Keys::AtPromptAfter("\r\n-2\r\n", Keys::END_OF_INPUT),
        ],
        &[("NO_COLOR", "1")],
    );
    assert!(!session.contains("exited with code"), "{session:?}");
    assert!(!session.contains("\r\n42\r\n"), "{session:?}");
    assert_eq!(session.matches("interrupted").count(), 1, "{session:?}");
}

#[test]
fn repl_interrupts_rustc_without_an_error() {
    let edited = EditedSession::new("repl_interrupt_rustc").with_tool("rustc", WAITING_RUSTC);
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AfterOutput("compiling\r\n", Keys::INTERRUPT),
            Keys::AtPromptAfter("interrupted\r\n", Keys::END_OF_INPUT),
        ],
        &[("NO_COLOR", "1"), ("PATH", &edited.path_with_tools())],
    );
    assert!(!session.contains("error"), "{session:?}");
}

#[test]
fn repl_interrupts_a_rustc_that_catches_the_signal() {
    let edited = EditedSession::new("repl_interrupt_catching_rustc")
        .with_tool("rustc", SIGNAL_CATCHING_RUSTC);
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AfterOutput("compiling\r\n", Keys::INTERRUPT),
            Keys::AtPromptAfter("interrupted\r\n", Keys::END_OF_INPUT),
        ],
        &[("NO_COLOR", "1"), ("PATH", &edited.path_with_tools())],
    );
    assert!(!session.contains("error"), "{session:?}");
}

#[test]
fn repl_reports_a_rustc_failure_on_a_terminal() {
    let edited = EditedSession::new("repl_rustc_failure_terminal")
        .with_tool("rustc", CRASHING_RUSTC)
        .with_tool("rustfmt", FAILING_RUSTFMT);
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AtPromptAfter("rustc crashed", Keys::END_OF_INPUT),
        ],
        &[("NO_COLOR", "1"), ("PATH", &edited.path_with_tools())],
    );
    assert!(session.contains("note: rustfmt failed"), "{session:?}");
    assert!(!session.contains("interrupted"), "{session:?}");
}

#[test]
fn repl_interrupts_a_rustfmt_that_catches_the_signal() {
    let edited = EditedSession::new("repl_interrupt_catching_rustfmt")
        .with_tool("rustfmt", SIGNAL_CATCHING_RUSTFMT);
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 40 2)\r"),
            Keys::AfterOutput("formatting\r\n", Keys::INTERRUPT),
            Keys::AtPromptAfter("interrupted\r\n", Keys::END_OF_INPUT),
        ],
        &[("NO_COLOR", "1"), ("PATH", &edited.path_with_tools())],
    );
    assert!(!session.contains("note"), "{session:?}");
    assert!(!session.contains("\r\n42\r\n"), "{session:?}");
}

#[test]
fn repl_interrupts_a_running_program_on_an_unsupported_terminal() {
    let edited = EditedSession::new("repl_interrupt_dumb_terminal");
    let session = edited.session(
        &[
            Keys::AfterOutput("> ", "(defn spin (i) (if (< i 0) i (recur (+ i 1))))\n"),
            Keys::AfterOutput("> ", "(do (println \"spinning\") (spin 0))\n"),
            Keys::AfterOutput("spinning\r\n", Keys::INTERRUPT),
            Keys::AfterOutput("interrupted\r\n> ", "(spin -2)\n"),
            Keys::AfterOutput("\r\n-2\r\n> ", Keys::END_OF_INPUT),
        ],
        &[("TERM", "dumb")],
    );
    assert!(!session.contains("exited with code"), "{session:?}");
}

#[test]
fn emit_stops_quietly_when_rustfmt_is_interrupted() {
    let sandbox = Sandbox::admitted("emit_rustfmt_interrupted")
        .with_file("greeting.knv", GREETING)
        .with_executable("tools/rustfmt", INTERRUPTED_RUSTFMT);
    let emit = sandbox.compiler_with_path("tools", &["emit", "greeting.knv"]);
    assert_eq!(emit.assert_exit_code(130).stderr(), "");
}

#[test]
fn emit_stops_quietly_when_rustfmt_is_interrupted_before_it_reads_its_input() {
    let sandbox = Sandbox::admitted("emit_rustfmt_interrupted_before_reading")
        .with_file("greeting.knv", &Sandbox::pipe_overflowing_greeting())
        .with_executable("tools/rustfmt", INTERRUPTED_RUSTFMT);
    let emit = sandbox.compiler_with_path("tools", &["emit", "greeting.knv"]);
    assert_eq!(emit.assert_exit_code(130).stderr(), "");
}

#[test]
fn emit_notes_a_rustfmt_that_fails_before_it_reads_its_input() {
    let sandbox = Sandbox::admitted("emit_rustfmt_failed_before_reading")
        .with_file("greeting.knv", &Sandbox::pipe_overflowing_greeting())
        .with_executable("tools/rustfmt", FAILING_RUSTFMT);
    let emit = sandbox.compiler_with_path("tools", &["emit", "greeting.knv"]);
    assert!(
        emit.assert_exit_code(0).stderr().contains("Broken pipe"),
        "{}",
        emit.stderr()
    );
}

#[test]
fn repl_interrupts_rustfmt_and_skips_the_input() {
    let edited = EditedSession::new("repl_interrupt_rustfmt").with_tool("rustfmt", WAITING_RUSTFMT);
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 40 2)\r"),
            Keys::AfterOutput("formatting\r\n", Keys::INTERRUPT),
            Keys::AtPromptAfter("interrupted\r\n", Keys::END_OF_INPUT),
        ],
        &[("NO_COLOR", "1"), ("PATH", &edited.path_with_tools())],
    );
    assert!(!session.contains("note"), "{session:?}");
    assert!(!session.contains("\r\n42\r\n"), "{session:?}");
}

#[test]
fn repl_skips_rustc_after_an_interrupt_in_the_front_end() {
    let edited =
        EditedSession::new("repl_interrupt_front_end").with_tool("rustfmt", UNINTERRUPTED_RUSTFMT);
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 40 2)\r"),
            Keys::AfterOutput("formatting\r\n", Keys::INTERRUPT),
            Keys::AtPromptAfter("interrupted\r\n", "(+ 1 2)\r"),
            Keys::AtPromptAfter("\r\n3\r\n", Keys::END_OF_INPUT),
        ],
        &[("NO_COLOR", "1"), ("PATH", &edited.path_with_tools())],
    );
    assert!(!session.contains("\r\n42\r\n"), "{session:?}");
}

#[test]
fn repl_on_piped_input_stops_at_an_interrupt() {
    let sandbox = Sandbox::admitted("repl_piped_interrupt");
    let mut child = sandbox
        .command(Path::new(Sandbox::COMPILER), &["repl"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the compiler starts");
    let mut input = child.stdin.take().expect("stdin is piped");
    std::io::Write::write_all(&mut input, b"(+ 1 2)\n").expect("the compiler reads its input");
    let mut first_value = String::new();
    BufReader::new(child.stdout.take().expect("stdout is piped"))
        .read_line(&mut first_value)
        .expect("the compiler prints the value");
    assert_eq!(first_value, "3\n");
    let interrupt = Command::new("kill")
        .args(["-INT", &child.id().to_string()])
        .status()
        .expect("kill runs");
    assert!(interrupt.success());
    let deadline = Instant::now() + Duration::from_secs(30);
    while child
        .try_wait()
        .expect("the compiler is waitable")
        .is_none()
    {
        if Instant::now() > deadline {
            child.kill().ok();
            panic!("the piped prompt kept running after an interrupt");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(input);
    let status = child.wait().expect("the compiler finishes");
    assert_eq!(status.signal(), Some(2));
}

const UNIMPORTED_TESTS: &str = r#"(defn pad (text) (str " " text))

(deftest pads-a-letter (assert (= (pad "a") " a")))

(deftest pads-nothing (assert (= (pad "") "") "the empty string grows"))
"#;
const PADDING_TESTS: &str = r#"(use prelude/test assert deftest)

(defn pad (text) (str " " text))

(deftest pads-a-letter (assert (= (pad "a") " a")))

(deftest pads-nothing
  "Pads the empty string to one space."
  (assert (= (pad "") "") "the empty string grows"))

(deftest unwraps-nothing (unwrap (the (option i64) none)))

(deftest counts-letters (assert (> (len (pad "")) 2)))
"#;

const CRASHING_TESTS: &str = r#"(use prelude/test assert deftest)

(def abort (rust "std::process::abort()" (fn () unit)))

(deftest runs-first (assert true))

(deftest crashes (exit 3))

(deftest exits-cleanly (exit 0))

(deftest aborts (abort))

(deftest runs-last (assert true))
"#;

const FAILING_DOC_EXAMPLE: &str = r#"(defn twice (x)
  "Doubles a number.

  (twice 3)
  => 7"
  (* 2 x))
"#;

#[test]
fn test_reports_a_failing_docstring_example_at_its_line() {
    let sandbox = Sandbox::admitted("test_doc_example").with_file("twice.knv", FAILING_DOC_EXAMPLE);
    let test = sandbox.compiler(&["test", "twice.knv"]);
    insta::assert_snapshot!(test.assert_exit_code(1).transcript());
}

#[test]
fn test_selects_a_docstring_example_by_its_full_name() {
    let sandbox = Sandbox::admitted("test_doc_filter").with_file("twice.knv", FAILING_DOC_EXAMPLE);
    let test = sandbox.compiler(&["test", "twice.knv", "--exact", "twice/doc:twice"]);
    insta::assert_snapshot!(test.assert_exit_code(1).transcript());
}

#[test]
fn test_filter_runs_only_docstring_examples() {
    let source = format!(
        "(use prelude/test assert deftest)\n\n(deftest plain (assert true))\n\n{FAILING_DOC_EXAMPLE}"
    );
    let sandbox = Sandbox::admitted("test_doc_only").with_file("twice.knv", &source);
    let test = sandbox.compiler(&["test", "twice.knv", "--filter", "doc:"]);
    insta::assert_snapshot!(test.assert_exit_code(1).transcript());
}

#[test]
fn test_runs_a_docstring_example_with_crlf_line_endings() {
    let sandbox = Sandbox::admitted("test_doc_crlf").with_file(
        "twice.knv",
        "(defn twice (x)\r\n  \"Doubles.\r\n\r\n  (twice 3)\r\n  => several forms ...\r\n  (twice 1)\r\n  => 2\"\r\n  (* 2 x))\r\n",
    );
    sandbox.compiler(&["test", "twice.knv"]).assert_exit_code(0);
}

#[test]
fn test_accepts_a_thousand_docstrings_without_a_docstring_example() {
    let source: String = (0..1100)
        .map(|number| format!("(defn term-{number} (x) \"Documented.\" x)\n"))
        .collect();
    let sandbox = Sandbox::admitted("test_doc_many").with_file("many.knv", &source);
    sandbox.compiler(&["test", "many.knv"]).assert_exit_code(0);
}

#[test]
fn test_runs_two_hundred_docstring_examples_in_one_paragraph() {
    let examples: String = (0..200).map(|_| "  (twice 1)\n  => 2\n").collect();
    let source = format!("(defn twice (x)\n  \"Doubles.\n\n{examples}\"\n  (* 2 x))\n");
    let sandbox = Sandbox::admitted("test_doc_paragraph").with_file("twice.knv", &source);
    sandbox.compiler(&["test", "twice.knv"]).assert_exit_code(0);
}

#[test]
fn check_leaves_a_docstring_example_unexpanded() {
    let sandbox = Sandbox::admitted("check_doc_example").with_file(
        "twice.knv",
        "(defn twice (x)\n  \"Doubles.\n\n  (twic 3)\n  => 6\"\n  (* 2 x))\n",
    );
    sandbox
        .compiler(&["check", "twice.knv"])
        .assert_exit_code(0);
}

#[test]
fn test_reports_passing_failing_and_panicking_tests() {
    let sandbox = Sandbox::admitted("test_report").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv"]);
    insta::assert_snapshot!(test.assert_exit_code(1).transcript());
}

#[test]
fn test_exits_zero_when_every_selected_test_passes() {
    let sandbox = Sandbox::admitted("test_pass").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv", "--filter", "pads-a"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest padding/pads-a-letter ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_runs_tests_that_use_no_module() {
    let sandbox = Sandbox::admitted("test_without_use").with_file("padding.knv", UNIMPORTED_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv"]);
    insta::assert_snapshot!(test.assert_exit_code(1).stdout());
}

#[test]
fn test_runs_the_tests_whose_full_name_contains_the_filter() {
    let sandbox = Sandbox::admitted("test_filter").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv", "--filter", "padding/pads"]);
    insta::assert_snapshot!(test.assert_exit_code(1).stdout());
}

#[test]
fn test_with_exact_runs_only_the_test_of_that_full_name() {
    let sandbox = Sandbox::admitted("test_exact").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv", "--exact", "padding/pads-a-letter"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest padding/pads-a-letter ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_with_exact_runs_no_test_whose_name_only_contains_it() {
    let sandbox = Sandbox::admitted("test_exact_part").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv", "--exact", "padding/pads"]);
    test.assert_exit_code(0);
    assert_eq!(test.stdout(), "running 0 tests\n0 passed, 0 failed\n");
    assert_eq!(test.stderr(), "note: no test is named `padding/pads`\n");
}

#[test]
fn test_notes_a_filter_that_matches_no_test() {
    let sandbox = Sandbox::admitted("test_no_match").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv", "--filter", "trims"]);
    test.assert_exit_code(0);
    assert_eq!(test.stdout(), "running 0 tests\n0 passed, 0 failed\n");
    assert_eq!(test.stderr(), "note: no test name contains `trims`\n");
}

#[test]
fn test_of_a_program_without_tests_runs_none() {
    let sandbox =
        Sandbox::admitted("test_none").with_file("plain.knv", "(defn twice (x) (* 2 x))\n");
    let test = sandbox.compiler(&["test", "plain.knv"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 0 tests\n0 passed, 0 failed\n"
    );
}

#[test]
fn test_points_a_bare_filter_to_the_filter_flag() {
    let sandbox = Sandbox::admitted("test_bare_filter").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv", "pads"]);
    insta::assert_snapshot!(test.assert_exit_code(2).stderr());
}

#[test]
fn test_rejects_both_a_filter_and_exact() {
    let sandbox =
        Sandbox::admitted("test_filter_and_exact").with_file("padding.knv", PADDING_TESTS);
    sandbox
        .compiler(&[
            "test",
            "padding.knv",
            "--filter",
            "pads",
            "--exact",
            "padding/pads-nothing",
        ])
        .assert_exit_code(2);
}

#[test]
fn test_reports_a_crash_and_counts_the_tests_not_run() {
    let sandbox = Sandbox::admitted("test_crash").with_file("crash.knv", CRASHING_TESTS);
    let test = sandbox.compiler(&["test", "crash.knv"]);
    insta::assert_snapshot!(test.assert_exit_code(1).transcript());
}

#[test]
fn test_reports_a_test_that_exits_with_zero_as_a_crash() {
    let sandbox = Sandbox::admitted("test_exit_zero").with_file("crash.knv", CRASHING_TESTS);
    let test = sandbox.compiler(&["test", "crash.knv", "--filter", "exits"]);
    assert_eq!(
        test.assert_exit_code(1).stdout(),
        "running 1 test\n\
         test crash/exits-cleanly ... CRASH\n\
         CRASH crash/exits-cleanly: the program exited with code 0\n\
         0 passed, 0 failed, 1 crashed, 0 not run\n"
    );
}

#[test]
fn test_reports_an_abort_by_its_signal() {
    let sandbox = Sandbox::admitted("test_abort").with_file("crash.knv", CRASHING_TESTS);
    let test = sandbox.compiler(&["test", "crash.knv", "--filter", "aborts"]);
    assert_eq!(
        test.assert_exit_code(1).stdout(),
        "running 1 test\n\
         test crash/aborts ... CRASH\n\
         CRASH crash/aborts: the program stopped on signal 6 (SIGABRT)\n\
         0 passed, 0 failed, 1 crashed, 0 not run\n"
    );
}

#[test]
fn test_puts_the_result_after_the_output_of_the_test() {
    let sandbox = Sandbox::admitted("test_output").with_file(
        "talking.knv",
        "(use prelude/test deftest)\n\n(deftest prints-a-line (println \"hello\"))\n\n\
         (deftest prints-a-word (print \"hello\"))\n\n\
         (deftest reads (prn (read-line)))\n",
    );
    let test = sandbox.compiler_reading("line one\n", &["test", "talking.knv"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 3 tests\n\
         test talking/prints-a-line ... hello\nok\n\
         test talking/prints-a-word ... hello\nok\n\
         test talking/reads ... (ok (some \"line one\"))\nok\n\
         3 passed, 0 failed\n"
    );
}

#[test]
fn test_checks_the_entry_main_without_running_it() {
    let sandbox = Sandbox::admitted("test_main").with_file(
        "app.knv",
        "(use prelude/test deftest)\n\n(defn main () (println \"main ran\"))\n\n(deftest calls-main (main))\n",
    );
    let test = sandbox.compiler(&["test", "app.knv"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest app/calls-main ... main ran\nok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_runs_the_tests_of_every_module_of_a_directory() {
    let sandbox = Sandbox::admitted("test_directory")
        .with_file("checks/text.knv", "(use prelude/test assert deftest)\n(use shelf/stock restock)\n\n(deftest restocks (assert (= (restock 1) 2)))\n")
        .with_file("checks/notes.txt", "(deftest ignored (assert false))\n")
        .with_file("checks/shelf/stock.knv", "(use prelude/test assert deftest)\n\n(export restock)\n\n(defn restock (count) (+ count 1))\n\n(deftest keeps-count (assert (= (restock 0) 1)))\n");
    let test = sandbox.compiler(&["test", "checks"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 2 tests\n\
         test shelf/stock/keeps-count ... ok\n\
         test text/restocks ... ok\n\
         2 passed, 0 failed\n"
    );
}

#[test]
fn test_skips_hidden_directories_and_the_target_directory_of_its_walk() {
    let sandbox = Sandbox::admitted("test_skipped_directories")
        .with_file("checks/stock.knv", PROJECT_TESTS)
        .with_file("checks/.direnv/stock.knv", UNCLOSED)
        .with_file("checks/target/stock.knv", UNCLOSED)
        .with_file("checks/shelf/target/stock.knv", PROJECT_TESTS);
    let test = sandbox.compiler(&["test", "checks"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 2 tests\n\
         test shelf/target/stock/adds ... ok\n\
         test stock/adds ... ok\n\
         2 passed, 0 failed\n"
    );
}

#[test]
fn test_in_a_project_walks_a_target_directory_of_its_test_directory() {
    let sandbox = Sandbox::admitted("project_test_inner_target")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("tests/target/stock.knv", PROJECT_TESTS);
    let test = sandbox.compiler(&["test", "tests"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest target/stock/adds ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_in_a_project_skips_only_the_project_build_directory() {
    let sandbox = Sandbox::admitted("project_test_skipped_directories")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("tests/stock.knv", PROJECT_TESTS)
        .with_file("tests/target/stock.knv", PROJECT_TESTS)
        .with_file("target/stock.knv", UNCLOSED)
        .with_file(".direnv/stock.knv", UNCLOSED);
    let test = sandbox.compiler(&["test", "."]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 2 tests\n\
         test tests/stock/adds ... ok\n\
         test tests/target/stock/adds ... ok\n\
         2 passed, 0 failed\n"
    );
}

#[test]
fn test_lists_the_exports_that_no_test_writes() {
    let sandbox = Sandbox::admitted("test_untested")
        .with_file("app.knv", "(use prelude/test assert deftest)\n(use shelf restock)\n\n(deftest restocks (assert (= (restock 1) 2)))\n")
        .with_file("shelf.knv", "(export restock shelve stack)\n\n(defn restock (count) (+ count 1))\n\n(defn shelve (count) (- count 1))\n\n(defn stack (count) (* count 2))\n");
    let test = sandbox.compiler(&["test", "app.knv", "--untested", "shelf"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "untested in shelf (2 of 3): shelve stack\n\
         running 1 test\n\
         test app/restocks ... ok\n\
         1 passed, 0 failed\n"
    );
}

#[test]
fn test_rejects_untested_for_a_module_the_program_does_not_load() {
    let sandbox =
        Sandbox::admitted("test_untested_unloaded").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler(&["test", "padding.knv", "--untested", "shelf"]);
    test.assert_exit_code(2);
    assert_eq!(test.stdout(), "");
    assert_eq!(
        test.stderr(),
        "error: the program does not load module `shelf`\n"
    );
}

#[test]
fn test_of_a_program_with_errors_reports_them_and_runs_nothing() {
    let sandbox = Sandbox::admitted("test_errors").with_file(
        "broken.knv",
        "(use prelude/test assert deftest)\n\n(deftest pads (assert (= (missing 1) 2)))\n",
    );
    let test = sandbox.compiler(&["test", "broken.knv"]);
    test.assert_exit_code(1);
    assert_eq!(test.stdout(), "");
    assert!(test.stderr().contains("error[L0201]"), "{}", test.stderr());
}

#[test]
fn test_of_a_missing_path_is_a_usage_error() {
    let sandbox = Sandbox::admitted("test_missing_path");
    sandbox
        .compiler(&["test", "missing.knv"])
        .assert_exit_code(2);
}

#[test]
fn test_runs_the_prelude_tests_and_lists_the_untested_prelude_names() {
    let mut command = Command::new(Sandbox::COMPILER);
    command
        .args(["test", "prelude/tests", "--untested", "prelude"])
        .current_dir(env!("CARGO_MANIFEST_DIR"));
    Sandbox::isolated(&mut command, &Sandbox::unsandboxed_cache());
    let test = Outcome::of(&mut command);
    insta::assert_snapshot!(test.assert_silent_success().stdout());
}

#[test]
fn test_ends_quietly_when_its_reader_closes() {
    let sandbox = Sandbox::admitted("test_closed_pipe").with_file("padding.knv", PADDING_TESTS);
    sandbox
        .compiler_writing_to_a_closed_pipe(&["test", "padding.knv"])
        .assert_silent_success();
}

#[test]
#[cfg(target_os = "linux")]
fn test_reports_a_standard_output_it_cannot_write() {
    let sandbox = Sandbox::admitted("test_unwritable").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler_writing_to_a_full_device(&["test", "padding.knv"]);
    assert!(
        test.assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot write standard output: "),
        "{}",
        test.stderr()
    );
}

const ASSERTING_PROGRAM: &str = "(use prelude/test assert deftest)\n\n\
(defn positive (number)\n  (assert (> number 0) \"needs a positive number\")\n  number)\n\n\
(deftest keeps-a-positive-number (assert (= (positive 2) 2)))\n\n\
(defn main ()\n  (assert (= (positive 2) 2))\n  (println \"passed\"))\n";

const FAILING_ASSERT: &str = "(use prelude/test assert)\n\n(defn main ()\n  (assert (= (str \"a\") \"b\") \"they differ\"))\n";

const FAILED_ASSERT_TEXT: &str = "assertion failed at failing.knv:4:3: \
(assert (= (str \"a\") \"b\") \"they differ\")\nleft:  \"a\"\nright: \"b\"\nthey differ\n";

#[test]
fn assert_in_a_helper_shared_with_a_test_builds_and_runs() {
    let sandbox = Sandbox::admitted("assert_shared").with_file("shared.knv", ASSERTING_PROGRAM);
    sandbox
        .compiler(&["build", "shared.knv"])
        .assert_silent_success();
    let run = sandbox.compiler(&["run", "shared.knv"]);
    assert_eq!(run.assert_silent_success().stdout(), "passed\n");
    let test = sandbox.compiler(&["test", "shared.knv"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest shared/keeps-a-positive-number ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn a_failed_assert_in_main_prints_its_location_and_both_sides() {
    let sandbox = Sandbox::admitted("assert_failed_run").with_file("failing.knv", FAILING_ASSERT);
    let run = sandbox.compiler(&["run", "failing.knv"]);
    assert!(
        run.assert_exit_code(101)
            .stderr()
            .contains(FAILED_ASSERT_TEXT),
        "{}",
        run.stderr()
    );
}

#[test]
fn assert_runs_under_eval() {
    let sandbox = Sandbox::admitted("assert_eval").with_file("shared.knv", ASSERTING_PROGRAM);
    let eval = sandbox.compiler(&["eval", "shared.knv", "(assert (= (positive 2) 2))"]);
    eval.assert_silent_success();
}

#[test]
fn a_failed_assert_under_eval_prints_both_sides() {
    let sandbox =
        Sandbox::admitted("assert_eval_failed").with_file("shared.knv", ASSERTING_PROGRAM);
    let eval = sandbox.compiler(&["eval", "shared.knv", "(assert (= (positive 2) 3))"]);
    assert!(
        eval.assert_exit_code(101).stderr().contains(
            "assertion failed at <eval>:1:1: (assert (= (positive 2) 3))\nleft:  2\nright: 3\n"
        ),
        "{}",
        eval.stderr()
    );
}

#[test]
fn assert_runs_at_the_prompt() {
    let sandbox = Sandbox::admitted("assert_prompt");
    let prompt = sandbox.compiler_reading(
        "(use prelude/test assert)\n(assert (= 1 1))\n(println \"passed\")\n(assert (= 1 2))\n",
        &["repl"],
    );
    assert_eq!(prompt.assert_exit_code(0).stdout(), "passed\n");
    assert!(
        prompt
            .stderr()
            .contains("assertion failed at <input 4>:1:1: (assert (= 1 2))\nleft:  1\nright: 2\n"),
        "{}",
        prompt.stderr()
    );
}

#[test]
fn test_prints_no_names_when_a_test_writes_every_export() {
    let sandbox = Sandbox::admitted("test_all_written")
        .with_file(
            "app.knv",
            "(use prelude/test assert deftest)\n(use shelf restock)\n\n(deftest restocks (assert (= (restock 1) 2)))\n",
        )
        .with_file(
            "shelf.knv",
            "(export restock)\n\n(defn restock (count) (+ count 1))\n",
        );
    let test = sandbox.compiler(&["test", "app.knv", "--untested", "shelf"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "untested in shelf (0 of 1)\nrunning 1 test\ntest app/restocks ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_does_not_count_a_binding_of_the_same_name_as_an_export() {
    let sandbox = Sandbox::admitted("test_same_name")
        .with_file(
            "app.knv",
            "(use prelude/test assert deftest)\n(use shelf shelve)\n\n(defn restock () (shelve 2))\n\n(deftest restocks (assert (= (restock) 1)))\n",
        )
        .with_file(
            "shelf.knv",
            "(export restock shelve)\n\n(defn restock (count) (+ count 1))\n\n(defn shelve (count) (- count 1))\n",
        );
    let test = sandbox.compiler(&["test", "app.knv", "--untested", "shelf"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "untested in shelf (2 of 2): restock shelve\nrunning 1 test\ntest app/restocks ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_reports_a_missing_build_directory() {
    let sandbox =
        Sandbox::admitted("test_no_build_directory").with_file("padding.knv", PADDING_TESTS);
    let test = sandbox.compiler_with_temporary_directory("missing", &["test", "padding.knv"]);
    assert!(
        test.assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot create a build directory"),
        "{}",
        test.stderr()
    );
}

#[test]
fn test_reports_a_program_that_cannot_start() {
    let sandbox = Sandbox::admitted("test_missing_program")
        .with_file("padding.knv", PADDING_TESTS)
        .with_executable("tools/rustc", SILENT_RUSTC)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let test = sandbox.compiler_with_path("tools", &["test", "padding.knv"]);
    assert!(
        test.assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot run"),
        "{}",
        test.stderr()
    );
}

#[test]
fn test_reports_a_directory_it_cannot_read() {
    let sandbox = Sandbox::admitted("test_unreadable_directory")
        .with_file("checks/hidden/stock.knv", "(defn restock () 1)\n");
    let hidden = sandbox.directory.join("checks/hidden");
    fs::set_permissions(&hidden, fs::Permissions::from_mode(Sandbox::NO_ACCESS))
        .expect("the sandbox changes permissions");
    let test = sandbox.compiler(&["test", "checks"]);
    fs::set_permissions(&hidden, fs::Permissions::from_mode(Sandbox::EXECUTABLE))
        .expect("the sandbox changes permissions");
    assert!(
        test.assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot read `checks`"),
        "{}",
        test.stderr()
    );
}

#[test]
fn form_location_keeps_the_name_of_a_source_outside_the_root() {
    let sandbox = Sandbox::admitted("form_location_outside_root").with_file(
        "library/located.knv",
        "(use code form-location)\n\n(def here (macro (form) (form-location form)))\n",
    );
    let eval = sandbox.compiler(&["eval", "library/located.knv", "(println (here))"]);
    assert_eq!(eval.assert_silent_success().stdout(), "<eval>:1:10\n");
}

#[test]
fn test_lists_the_untested_names_of_a_program_with_no_tests() {
    let sandbox = Sandbox::admitted("test_untested_no_tests")
        .with_file(
            "app.knv",
            "(use shelf restock)\n\n(defn main () (println (restock 1)))\n",
        )
        .with_file(
            "shelf.knv",
            "(export restock)\n\n(defn restock (count) (+ count 1))\n",
        );
    let test = sandbox.compiler(&["test", "app.knv", "--untested", "shelf"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "untested in shelf (1 of 1): restock\nrunning 0 tests\n0 passed, 0 failed\n"
    );
}

const PROJECT: &str = "(defproject greeter)\n";
const PROJECT_WITH_UNKNOWN_KEY: &str = "(defproject greeter :entyr \"src/main.knv\")\n";
const UNLAID_PROJECT: &str = "(defproject browser :version \"0.1.0\" :entry \"src/main.knv\"\n  (libraries (hints :path \"../hints\"))\n\n  (dependencies (cef \"144.0\") (serde \"1.0\" :features (\"derive\"))))\n";
const BARE_NAMES_PROJECT: &str = "(defproject demo alpha beta gamma delta epsilon zeta eta theta iota kappa lambda)\n\n(libraries alpha beta gamma delta epsilon zeta eta theta iota kappa lambda mu)\n\n(dependencies alpha beta gamma delta epsilon zeta eta theta iota kappa lambda)\n\n(dev-dependencies alpha beta gamma delta epsilon zeta eta theta iota kappa lambda)\n";
const MISSING_COMMIT: &str = "0000000000000000000000000000000000000000";
const UNREACHABLE_REPOSITORY: &str = "http://10.255.255.1/grid.git";
const SELF_IMPORT: &str = "(use sub/c)\n\n(defn f () 1)\n";
const PROJECT_ENTRY: &str =
    "(use text/shout shout)\n\n(defn main ()\n  (println (shout \"hi\")))\n";
const PROJECT_SHOUT: &str =
    "(use text/marks bang)\n\n(export shout)\n\n(defn shout (text) (str text bang))\n";
const PROJECT_MARKS: &str = "(export bang)\n\n(def bang \"!\")\n";
const PRELUDE_NAMED_ENTRY: &str = "(use prelude use def fn)\n(use prelude/text println)\n\n(def main (fn () (println \"hello\")))\n";
const PROJECT_SCRIPT: &str = "(use helper twice)\n\n(defn main ()\n  (println (twice 2)))\n";
const PROJECT_HELPER: &str = "(export twice)\n\n(defn twice (n) (* 2 n))\n";
const PROJECT_TESTS: &str =
    "(use prelude/test assert deftest)\n\n(deftest adds (assert (= (+ 1 1) 2)))\n";

impl Sandbox {
    fn project_program(name: &str) -> PathBuf {
        Path::new("target")
            .join(Language::NAME)
            .join(name)
            .join(name)
    }

    fn with_project(self, project: &str) -> Self {
        self.with_file(&Language::project_file_name(), project)
            .with_file("src/main.knv", PROJECT_ENTRY)
            .with_file("src/text/shout.knv", PROJECT_SHOUT)
            .with_file("src/text/marks.knv", PROJECT_MARKS)
    }
}

#[test]
fn check_defaults_to_the_project_entry() {
    let sandbox = Sandbox::admitted("project_check").with_project(PROJECT);
    sandbox.compiler(&["check"]).assert_silent_success();
}

#[test]
fn check_of_a_project_file_named_like_a_prelude_module_imports_the_prelude_module() {
    let sandbox = Sandbox::admitted("project_prelude_named_entry")
        .with_project(PROJECT)
        .with_file("src/prelude/text.knv", PRELUDE_NAMED_ENTRY);
    sandbox
        .compiler(&["check", "src/prelude/text.knv"])
        .assert_silent_success();
}

#[test]
fn run_finds_the_project_from_a_subdirectory() {
    let sandbox = Sandbox::admitted("project_run").with_project(PROJECT);
    let run = sandbox.compiler_in("src/text", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "hi!\n");
}

#[test]
fn build_writes_a_project_under_its_root_with_the_project_name() {
    let sandbox = Sandbox::admitted("project_build").with_project(PROJECT);
    sandbox.compiler_in("src", &["build"]).assert_exit_code(0);
    let greeter = sandbox.built_program(Sandbox::project_program("greeter"));
    assert_eq!(greeter.assert_exit_code(0).stdout(), "hi!\n");
}

#[test]
fn building_a_file_beside_the_entry_leaves_the_project_program_alone() {
    let sandbox = Sandbox::admitted("project_build_script")
        .with_project(PROJECT)
        .with_file("tools/script.knv", PROJECT_SCRIPT)
        .with_file("tools/helper.knv", PROJECT_HELPER);
    sandbox.compiler(&["build"]).assert_exit_code(0);
    sandbox
        .compiler(&["build", "tools/script.knv"])
        .assert_exit_code(0);
    let greeter = sandbox.built_program(Sandbox::project_program("greeter"));
    assert_eq!(greeter.assert_exit_code(0).stdout(), "hi!\n");
}

#[test]
fn run_in_a_project_with_only_dev_crates_builds_without_cargo() {
    let sandbox = Sandbox::admitted("crate_dev_only_run").with_fixture_tree("crates");
    let run = sandbox.compiler_in("dev-only-app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "hi\n");
    assert!(
        !sandbox
            .directory
            .join("dev-only-app/target/knave/dev-only-app/Cargo.toml")
            .exists()
    );
}

#[test]
fn a_second_test_run_through_cargo_rewrites_and_relinks_nothing() {
    let sandbox = Sandbox::admitted("crate_test_unchanged").with_fixture_tree("crates");
    let built = || {
        sandbox
            .compiler_in("dev-only-app", &["test"])
            .assert_exit_code(0);
        let deps = sandbox.shared_target().join("debug/deps");
        let binary = fs::read_dir(&deps)
            .expect("the shared target holds the built crates")
            .map(|entry| entry.expect("the target lists its files").path())
            .find(|path| {
                let name = path.file_name().unwrap_or_default().to_string_lossy();
                name.starts_with("dev_only_app_tests_") && path.extension().is_none()
            })
            .expect("the test target is built");
        let source = sandbox
            .directory
            .join("dev-only-app/target/knave/dev-only-app/test_runner/src/main.rs");
        [binary, source].map(|path| {
            fs::metadata(path)
                .and_then(|metadata| metadata.modified())
                .expect("the built files have a time")
        })
    };
    let first = built();
    assert_eq!(built(), first);
}

#[test]
fn two_test_runs_of_one_project_at_once_both_pass() {
    let sandbox = Sandbox::admitted("crate_test_together").with_fixture_tree("crates");
    let runs: Vec<Child> = (0..2)
        .map(|_| {
            sandbox
                .command(Path::new(Sandbox::COMPILER), &["test"])
                .current_dir(sandbox.directory.join("dev-only-app"))
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .expect("the compiler starts")
        })
        .collect();
    for run in runs {
        let output = run.wait_with_output().expect("the run ends");
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(output.status.success(), "{stdout}");
        assert!(
            stdout.contains("test checks/reads-the-dev-crate ... ok"),
            "{stdout}"
        );
    }
}

#[test]
fn a_test_run_waits_while_another_run_builds_the_same_crate() {
    let sandbox = Sandbox::admitted("crate_test_waiting").with_fixture_tree("crates");
    let crate_directory = sandbox.directory.join(format!(
        "dev-only-app/target/{}/dev-only-app/test_runner",
        Language::NAME
    ));
    fs::create_dir_all(&crate_directory).expect("the sandbox accepts directories");
    let held = fs::File::create(crate_directory.join("build.lock")).expect("the lock file opens");
    let locked = unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&held), libc::LOCK_EX) };
    assert_eq!(locked, 0);
    let mut run = sandbox
        .command(Path::new(Sandbox::COMPILER), &["test"])
        .current_dir(sandbox.directory.join("dev-only-app"))
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the compiler starts");
    let mut first_line = String::new();
    BufReader::new(run.stderr.take().expect("standard error is piped"))
        .read_line(&mut first_line)
        .expect("standard error is readable");
    drop(held);
    let output = run.wait_with_output().expect("the run ends");
    assert!(
        first_line.starts_with("note: waiting for another build in `"),
        "{first_line}"
    );
    assert!(output.status.success());
}

#[test]
fn a_test_run_holds_its_crate_lock_while_cargo_builds() {
    let sandbox = Sandbox::admitted("crate_test_lock_held").with_fixture_tree("crates");
    let release = sandbox.directory.join("release-cargo");
    let fifo = std::ffi::CString::new(release.as_os_str().as_encoded_bytes())
        .expect("the sandbox path has no zero byte");
    assert_eq!(unsafe { libc::mkfifo(fifo.as_ptr(), 0o600) }, 0);
    let blocked_cargo = format!("#!/bin/sh\n: < '{}'\nexit 101\n", release.display());
    let fake_cargo = sandbox.directory.join("blocked-bin/cargo");
    fs::create_dir_all(fake_cargo.parent().expect("the fake cargo has a directory"))
        .expect("the sandbox accepts directories");
    fs::write(&fake_cargo, blocked_cargo).expect("the sandbox accepts files");
    fs::set_permissions(&fake_cargo, fs::Permissions::from_mode(Sandbox::EXECUTABLE))
        .expect("the sandbox sets permissions");
    let mut run = sandbox
        .command(Path::new(Sandbox::COMPILER), &["test"])
        .current_dir(sandbox.directory.join("dev-only-app"))
        .env("PATH", sandbox.directory.join("blocked-bin"))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("the compiler starts");
    let crate_directory = sandbox.directory.join(format!(
        "dev-only-app/target/{}/dev-only-app/test_runner",
        Language::NAME
    ));
    let started = Instant::now();
    while !crate_directory.join("src/main.rs").is_file() {
        assert!(
            started.elapsed() < Duration::from_secs(60),
            "the crate is written"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    let lock = fs::File::open(crate_directory.join("build.lock")).expect("the lock file exists");
    let taken = unsafe {
        libc::flock(
            std::os::fd::AsRawFd::as_raw_fd(&lock),
            libc::LOCK_EX | libc::LOCK_NB,
        )
    };
    fs::write(&release, "").expect("the fake cargo is released");
    run.wait().expect("the run ends");
    assert_eq!(taken, -1, "the run holds its lock while cargo builds");
}

#[test]
fn a_test_program_does_not_pass_its_marker_to_child_processes() {
    let sandbox = Sandbox::admitted("test_marker_hidden").with_file(
        "hidden.knv",
        "(use prelude/test assert deftest)\n\n(def marker-hidden\n  (rust \"std::env::var(\\\"KNAVE_TEST_MARKER\\\").is_err()\" (fn () bool)))\n\n(deftest hides-the-marker\n  (assert (marker-hidden)))\n",
    );
    let stdout = sandbox
        .compiler(&["test", "hidden.knv"])
        .assert_exit_code(0)
        .stdout();
    assert!(
        stdout.contains("test hidden/hides-the-marker ... ok"),
        "{stdout}"
    );
}

#[test]
fn test_builds_through_cargo_with_only_dev_crates() {
    let sandbox = Sandbox::admitted("crate_dev_only_test").with_fixture_tree("crates");
    let stdout = sandbox
        .compiler_in("dev-only-app", &["test"])
        .assert_exit_code(0)
        .stdout();
    assert!(
        stdout.contains("test checks/reads-the-dev-crate ... ok"),
        "{stdout}"
    );
}

#[test]
fn eval_names_a_module_in_a_directory_that_does_not_exist() {
    let sandbox = Sandbox::admitted("project_absent_directory");
    let eval = sandbox.compiler_reading(
        "(defn f () 1)\n",
        &["eval", "--stdin", "notes/draft.knv", "(f)"],
    );
    assert_eq!(eval.assert_silent_success().stdout(), "1\n");
}

#[test]
fn eval_with_a_root_names_a_module_by_its_path_from_the_root() {
    let sandbox = Sandbox::admitted("root_module_name").with_file("sub/c.knv", SELF_IMPORT);
    let eval = sandbox.compiler(&["eval", "--root", ".", "sub/c.knv", "(f)"]);
    insta::assert_snapshot!(eval.assert_exit_code(1).stderr());
}

#[test]
fn check_resolves_use_from_the_source_root_for_a_module_in_a_subdirectory() {
    let sandbox = Sandbox::admitted("project_module").with_project(PROJECT);
    sandbox
        .compiler(&["check", "src/text/shout.knv"])
        .assert_silent_success();
}

#[test]
fn a_file_outside_the_source_root_resolves_use_from_its_directory() {
    let sandbox = Sandbox::admitted("project_script")
        .with_project(PROJECT)
        .with_file("tools/script.knv", PROJECT_SCRIPT)
        .with_file("tools/helper.knv", PROJECT_HELPER);
    let run = sandbox.compiler(&["run", "tools/script.knv"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "4\n");
}

#[test]
fn a_command_without_a_file_outside_a_project_is_a_usage_error() {
    let sandbox = Sandbox::admitted("project_missing");
    let check = sandbox.compiler(&["check"]);
    insta::assert_snapshot!(check.assert_exit_code(2).stderr());
}

#[test]
fn a_project_file_error_stops_the_command() {
    let sandbox = Sandbox::admitted("project_error").with_project(PROJECT_WITH_UNKNOWN_KEY);
    let check = sandbox.compiler(&["check", "src/main.knv"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn eval_resolves_use_from_the_project_source_root() {
    let sandbox = Sandbox::admitted("project_eval").with_project(PROJECT);
    let eval = sandbox.compiler_in("src/text", &["eval", "shout.knv", "(shout \"a\")"]);
    assert_eq!(eval.assert_silent_success().stdout(), "\"a!\"\n");
}

#[test]
fn repl_resolves_use_from_the_project_source_root() {
    let sandbox = Sandbox::admitted("project_repl").with_project(PROJECT);
    let repl = sandbox.compiler_reading("(use text/shout shout)\n(shout \"b\")\n", &["repl"]);
    assert_eq!(repl.assert_exit_code(0).stdout(), "\"b!\"\n");
}

struct PlacedTestsFixture;

impl PlacedTestsFixture {
    fn link(sandbox: &Sandbox, link: &str, target: &str) {
        std::os::unix::fs::symlink(target, sandbox.directory.join(link))
            .expect("the sandbox accepts symbolic links");
    }

    fn at_level(name: &str, level: &str) -> Sandbox {
        Sandbox::admitted(name)
            .with_fixture_tree("placed-tests")
            .with_file(
                &format!("stock/{}", Language::project_file_name()),
                &format!("(defproject stock\n  (libraries (shelving :path \"src/vendor/shelving\"))\n  (lints (test-outside-tests {level})))\n"),
            )
    }
}

#[test]
fn test_keeps_silent_on_a_test_linked_under_the_tests_directory() {
    let sandbox = PlacedTestsFixture::at_level("placed_tests_linked", "warn");
    PlacedTestsFixture::link(&sandbox, "stock/tests/aliased.knv", "../shared/filed.knv");
    let test = sandbox.compiler_in("stock", &["test"]);
    let stdout = test.assert_exit_code(0).stdout();
    let stderr = test.stderr();
    assert!(
        stdout.contains("test aliased/restocks-through-a-file-link ... ok"),
        "{stdout}"
    );
    assert!(!stderr.contains("through-a-file-link"), "{stderr}");
}

#[test]
fn test_skips_a_folder_linked_out_of_the_tests_directory() {
    let sandbox = PlacedTestsFixture::at_level("placed_tests_folder_link", "warn");
    PlacedTestsFixture::link(&sandbox, "stock/tests/shelf", "../shelf");
    let test = sandbox.compiler_in("stock", &["test"]);
    let stdout = test.assert_exit_code(0).stdout();
    assert!(stdout.contains("test restocking/"), "{stdout}");
    assert!(!stdout.contains("through-a-folder-link"), "{stdout}");
}

#[test]
fn test_keeps_silent_on_a_test_used_through_a_folder_linked_under_the_tests_directory() {
    let sandbox = PlacedTestsFixture::at_level("placed_tests_used_through_link", "warn")
        .with_file("stock/tests/shelved.knv", "(use shelf/outside)\n");
    PlacedTestsFixture::link(&sandbox, "stock/tests/shelf", "../shelf");
    let test = sandbox.compiler_in("stock", &["test"]);
    let stdout = test.assert_exit_code(0).stdout();
    let stderr = test.stderr();
    assert!(
        stdout.contains("test shelf/outside/restocks-through-a-folder-link ... ok"),
        "{stdout}"
    );
    assert!(!stderr.contains("through-a-folder-link"), "{stderr}");
}

#[test]
fn test_keeps_silent_on_a_test_file_linked_into_the_tasks_directory() {
    let sandbox = PlacedTestsFixture::at_level("placed_tests_linked_task", "warn");
    PlacedTestsFixture::link(&sandbox, "stock/tests/tasked.knv", "../tasks/restock.knv");
    let test = sandbox.compiler_in("stock", &["test"]);
    let stdout = test.assert_exit_code(0).stdout();
    let stderr = test.stderr();
    assert!(
        stdout.contains("test tasked/restocks-a-shelf ... ok"),
        "{stdout}"
    );
    assert!(!stderr.contains("tests/tasked.knv"), "{stderr}");
}

#[test]
fn check_keeps_silent_on_a_test_in_a_library_under_the_tasks_directory() {
    let sandbox = Sandbox::admitted("placed_tests_task_library").with_fixture_tree("placed-tests");
    let check = sandbox.compiler_in("stock", &["check"]);
    let stderr = check.assert_exit_code(0).stderr();
    assert!(stderr.contains("restocks-a-shelf"), "{stderr}");
    assert!(!stderr.contains("counts-crates"), "{stderr}");
}

#[test]
fn check_warns_of_a_source_link_into_the_tests_directory() {
    let sandbox = Sandbox::admitted("placed_tests_source_link").with_fixture_tree("placed-tests");
    PlacedTestsFixture::link(
        &sandbox,
        "stock/src/borrowed.knv",
        "../tests/deep/counting.knv",
    );
    let check = sandbox.compiler_in("stock", &["check", "src/borrowed.knv"]);
    insta::assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn test_warns_of_each_test_outside_the_tests_directory_and_runs_it() {
    let sandbox = PlacedTestsFixture::at_level("placed_tests_warn", "warn");
    let test = sandbox.compiler_in("stock", &["test"]);
    test.assert_exit_code(0);
    insta::assert_snapshot!(format!("{}\n{}", test.stdout(), test.stderr()));
}

#[test]
fn test_fails_on_a_denied_test_outside_the_tests_directory() {
    let sandbox = PlacedTestsFixture::at_level("placed_tests_deny", "deny");
    let test = sandbox.compiler_in("stock", &["test"]);
    let stderr = test.assert_exit_code(1).stderr();
    assert!(stderr.contains("error[L0810]"), "{stderr}");
}

#[test]
fn check_warns_of_each_test_outside_the_tests_directory() {
    let sandbox = Sandbox::admitted("placed_tests_check").with_fixture_tree("placed-tests");
    let check = sandbox.compiler_in("stock", &["check"]);
    insta::assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn test_skips_the_project_file_in_a_directory() {
    let sandbox = Sandbox::admitted("project_test")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/checks.knv", PROJECT_TESTS);
    let test = sandbox.compiler(&["test", "."]);
    assert!(test.assert_exit_code(0).stdout().contains("1 passed"));
}

#[test]
fn test_in_a_project_reaches_a_source_module() {
    let sandbox = Sandbox::admitted("project_test_source").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("tested-app", &["test", "tests", "--exact", "parse/parses"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest parse/parses ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_of_a_file_in_a_project_reaches_a_source_module() {
    let sandbox = Sandbox::admitted("project_test_file").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("tested-app", &["test", "tests/parse.knv"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 2 tests\n\
         test parse/parses ... ok\n\
         test parser/parses-itself ... ok\n\
         2 passed, 0 failed\n"
    );
}

#[test]
fn test_of_the_project_root_loads_each_source_module_once() {
    let sandbox = Sandbox::admitted("project_test_root").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("tested-app", &["test", ".", "--filter", "pars"]);
    insta::assert_snapshot!(test.assert_silent_success().stdout());
}

#[test]
fn test_in_a_project_reaches_a_library() {
    let sandbox = Sandbox::admitted("project_test_library").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("tested-app", &["test", "tests", "--exact", "shout/shouts"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest shout/shouts ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_directory_module_shadows_a_source_module() {
    let sandbox = Sandbox::admitted("project_test_shadowing").with_fixture_tree("libraries");
    let test = sandbox.compiler_in(
        "tested-app",
        &[
            "test",
            "shadowing-tests",
            "--exact",
            "greets/reads-the-test-greeting",
        ],
    );
    assert_eq!(
        test.assert_exit_code(0).stdout(),
        "running 1 test\ntest greets/reads-the-test-greeting ... ok\n1 passed, 0 failed\n"
    );
    insta::assert_snapshot!(test.stderr());
}

#[test]
fn test_in_a_project_warns_of_a_source_module_hidden_by_a_library() {
    let sandbox = Sandbox::admitted("project_test_hidden_source")
        .with_fixture_tree("libraries")
        .with_file("tested-app/src/hints.knv", "(def unused 1)\n");
    let test = sandbox.compiler_in("tested-app", &["test", "tests", "--exact", "shout/shouts"]);
    insta::assert_snapshot!(test.assert_exit_code(0).stderr());
}

#[test]
fn test_refuses_a_test_file_that_takes_a_compiler_module_path() {
    let failing_test = "(use prelude/test deftest assert)\n(deftest fails (assert false))\n";
    let sandbox = Sandbox::admitted("test_compiler_module_paths")
        .with_file("tests/prelude.knv", failing_test)
        .with_file("tests/kernel.knv", failing_test)
        .with_file("tests/code.knv", "this does not ) read (\n")
        .with_file("tests/prelude/vec.knv", failing_test)
        .with_file("tests/prelude/extra.knv", failing_test)
        .with_file("tests/other.knv", failing_test);
    let test = sandbox.compiler(&["test", "tests"]);
    insta::assert_snapshot!(test.assert_exit_code(1).stderr());
}

#[test]
fn test_of_one_file_refuses_a_file_that_takes_a_compiler_module_path() {
    let failing_test = "(use prelude/test deftest assert)\n(deftest fails (assert false))\n";
    let sandbox = Sandbox::admitted("test_one_compiler_module_path")
        .with_file("tests/kernel.knv", failing_test);
    let test = sandbox.compiler(&["test", "tests/kernel.knv"]);
    insta::assert_snapshot!(test.assert_exit_code(1).stderr());
}

#[test]
fn test_refuses_a_test_file_that_takes_a_library_module_path() {
    let failing_test = "(use prelude/test deftest assert)\n(deftest fails (assert false))\n";
    let sandbox = Sandbox::admitted("test_library_module_paths")
        .with_fixture_tree("libraries")
        .with_file("tested-app/tests/hints.knv", failing_test)
        .with_file("tested-app/tests/hints/extra.knv", failing_test);
    let test = sandbox.compiler_in("tested-app", &["test"]);
    insta::assert_snapshot!(test.assert_exit_code(1).stderr());
}

#[test]
fn test_refuses_a_source_file_that_takes_a_library_module_path() {
    let sandbox = Sandbox::admitted("test_source_library_module_path")
        .with_fixture_tree("libraries")
        .with_file("tested-app/src/hints.knv", "(def unused 1)\n");
    let test = sandbox.compiler_in("tested-app", &["test", "src"]);
    insta::assert_snapshot!(test.assert_exit_code(1).stderr());
}

#[test]
fn test_outside_a_project_resolves_use_from_the_directory_alone() {
    let sandbox = Sandbox::admitted("loose_test").with_fixture_tree("loose-tests");
    let test = sandbox.compiler(&["test", "tests"]);
    insta::assert_snapshot!(test.assert_exit_code(1).stderr());
}

#[test]
fn test_without_a_path_runs_the_project_tests_directory_from_a_subdirectory() {
    let sandbox = Sandbox::admitted("project_test_default").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("tested-app/src", &["test"]);
    insta::assert_snapshot!(test.assert_silent_success().stdout());
}

#[test]
fn test_without_a_path_in_a_project_without_tests_directory_runs_no_tests() {
    let sandbox = Sandbox::admitted("project_test_no_tests").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("app", &["test"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 0 tests\n0 passed, 0 failed\n"
    );
}

#[test]
fn test_without_a_path_in_a_project_whose_tests_is_a_file_runs_no_tests() {
    let sandbox = Sandbox::admitted("project_test_tests_file")
        .with_fixture_tree("libraries")
        .with_file("app/tests", "");
    let test = sandbox.compiler_in("app", &["test"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 0 tests\n0 passed, 0 failed\n"
    );
}

#[test]
fn test_of_a_named_missing_tests_directory_in_a_project_is_a_usage_error() {
    let sandbox = Sandbox::admitted("project_test_named_no_tests").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("app", &["test", "tests"]);
    assert!(
        test.assert_exit_code(2)
            .stderr()
            .starts_with("error: cannot read `tests`"),
        "{}",
        test.stderr()
    );
}

#[test]
fn test_without_a_path_outside_a_project_is_a_usage_error() {
    let test = Sandbox::admitted("test_without_path").compiler(&["test"]);
    insta::assert_snapshot!(test.assert_exit_code(2).stderr());
}

#[test]
fn fmt_check_without_a_path_prints_paths_relative_to_the_working_directory() {
    let sandbox = Sandbox::admitted("fmt_project_check_paths")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/twice.knv", UNFORMATTED);
    let from_root = sandbox.compiler(&["fmt", "--check"]);
    let from_source = sandbox.compiler_in("src", &["fmt", "--check"]);
    assert_eq!(
        [
            from_root.assert_exit_code(1).stdout(),
            from_source.assert_exit_code(1).stdout()
        ],
        ["src/twice.knv\n", "../src/twice.knv\n"]
    );
}

#[test]
fn fmt_without_a_path_lays_out_the_whole_project_from_a_subdirectory() {
    let sandbox = Sandbox::admitted("fmt_project_default")
        .with_file(
            &format!("browser/{}", Language::project_file_name()),
            UNLAID_PROJECT,
        )
        .with_file(
            &format!("hints/{}", Language::project_file_name()),
            "(defproject hints)\n",
        )
        .with_file("hints/src/lib.knv", "(def hint 1)\n")
        .with_file("browser/src/twice.knv", UNFORMATTED)
        .with_file("browser/src/.direnv/limit.knv", UNFORMATTED);
    sandbox
        .compiler_in("browser/src", &["fmt"])
        .assert_silent_success();
    assert_eq!(
        [
            sandbox.contents("browser/src/twice.knv"),
            sandbox.contents("browser/src/.direnv/limit.knv"),
        ],
        [FORMATTED, UNFORMATTED].map(String::from)
    );
    insta::assert_snapshot!(
        sandbox.contents(&format!("browser/{}", Language::project_file_name()))
    );
}

#[test]
fn new_creates_a_project_that_runs() {
    let sandbox = Sandbox::admitted("new_project");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let run = sandbox.compiler_in("demo-app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "hello, world\n");
}

#[test]
fn new_records_the_compiler_version_in_the_project_file() {
    let sandbox = Sandbox::admitted("new_project_version");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    assert_eq!(
        sandbox.contents("demo-app/project.knv"),
        format!(
            "(defproject demo-app :knave \"{}\")\n",
            env!("CARGO_PKG_VERSION")
        )
    );
}

#[test]
fn new_writes_a_gitignore_that_lists_the_build_and_doc_folders() {
    let sandbox = Sandbox::admitted("new_gitignore");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    assert_eq!(sandbox.contents("demo-app/.gitignore"), "/target/\n/doc/\n");
}

#[test]
fn new_writes_a_gitattributes_that_highlights_knave_as_clojure() {
    let sandbox = Sandbox::admitted("new_gitattributes");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    assert_eq!(sandbox.contents(GITATTRIBUTES_FILE), LINGUIST_LINE);
}

#[test]
fn new_writes_the_same_agent_skill_for_each_agent_tool() {
    let sandbox = Sandbox::admitted("new_agent_skill_folders");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let [shared, claude] = AGENT_SKILL_PATHS.map(|path| sandbox.contents(path));
    assert_eq!(shared, claude);
}

#[test]
fn new_writes_the_compiler_version_into_the_agent_skill() {
    let sandbox = Sandbox::admitted("new_agent_skill_version");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let skill = sandbox.contents(AGENT_SKILL_PATHS[0]);
    let version_line = format!("knave-version: \"{}\"\n", env!("CARGO_PKG_VERSION"));
    assert!(skill.contains(&version_line));
    assert!(!skill.contains(VERSION_SLOT));
}

#[test]
fn new_writes_every_component_by_default() {
    let sandbox = Sandbox::admitted("new_every_component");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    assert_eq!(sandbox.project_files("demo-app"), EVERY_NEW_FILE);
}

#[test]
fn new_skips_the_github_workflow() {
    let sandbox = Sandbox::admitted("new_skip_github");
    sandbox
        .compiler(&["new", "demo-app", "--skip-github"])
        .assert_silent_success();
    assert_eq!(
        sandbox.project_files("demo-app"),
        [
            ".agents/skills/writing-knave/SKILL.md",
            ".claude/skills/writing-knave/SKILL.md",
            ".gitignore",
            "project.knv",
            "src/greeting.knv",
            "src/main.knv",
            STARTER_TASK_FILE,
            INTEGRATION_TESTS_KEEPER,
            STARTER_TEST_FILE,
        ]
    );
    assert!(!sandbox.directory.join(GITATTRIBUTES_FILE).exists());
}

#[test]
fn new_skips_the_setup_knave_action_with_the_github_workflow() {
    let sandbox = Sandbox::admitted("new_skip_setup_knave");
    sandbox
        .compiler(&["new", "demo-app", "--skip-github"])
        .assert_silent_success();
    assert!(!sandbox.directory.join("demo-app/.github").exists());
}

#[test]
fn new_skips_the_agent_skill() {
    let sandbox = Sandbox::admitted("new_skip_agent_skill");
    sandbox
        .compiler(&["new", "demo-app", "--skip-agent-skill"])
        .assert_silent_success();
    assert_eq!(
        sandbox.project_files("demo-app"),
        [
            ".gitattributes",
            ".github/actions/setup-knave/action.yml",
            ".github/actions/setup-knave/read-version.sh",
            ".github/workflows/knave.yml",
            ".gitignore",
            "project.knv",
            "src/greeting.knv",
            "src/main.knv",
            STARTER_TASK_FILE,
            INTEGRATION_TESTS_KEEPER,
            STARTER_TEST_FILE,
        ]
    );
}

#[test]
fn new_skips_git_and_keeps_the_github_workflow() {
    let sandbox = Sandbox::admitted("new_skip_git");
    sandbox
        .compiler(&["new", "demo-app", "--skip-git"])
        .assert_silent_success();
    assert_eq!(
        sandbox.project_files("demo-app"),
        [
            ".agents/skills/writing-knave/SKILL.md",
            ".claude/skills/writing-knave/SKILL.md",
            ".gitattributes",
            ".github/actions/setup-knave/action.yml",
            ".github/actions/setup-knave/read-version.sh",
            ".github/workflows/knave.yml",
            "project.knv",
            "src/greeting.knv",
            "src/main.knv",
            STARTER_TASK_FILE,
            INTEGRATION_TESTS_KEEPER,
            STARTER_TEST_FILE,
        ]
    );
    assert!(!sandbox.has_git_repository("demo-app"));
}

#[test]
fn test_refuses_a_test_file_that_cannot_be_a_module() {
    let sandbox = Sandbox::admitted("test_unnamable_file")
        .with_file(&Language::project_file_name(), "(defproject unnamable)\n")
        .with_file("src/main.knv", "(defn main () (println 1))\n")
        .with_file("tests/bad name.knv", "(deftest t (assert true))\n");
    let test = sandbox.compiler(&["test"]).assert_exit_code(2).stderr();
    assert!(
        test.contains("error: `tests/bad name.knv` cannot be a module"),
        "{test}"
    );
    assert!(!test.contains("<tests>"), "{test}");
}

#[test]
fn new_writes_a_project_that_passes_its_own_checks() {
    let sandbox = Sandbox::admitted("new_project_checks");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    for check in NEW_PROJECT_CHECKS {
        sandbox.compiler_in("demo-app", check).assert_exit_code(0);
    }
}

#[test]
fn new_writes_a_test_of_the_programs_own_function() {
    let sandbox = Sandbox::admitted("new_starter_test");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let test = sandbox.compiler_in("demo-app", &["test"]);
    assert_eq!(
        test.assert_exit_code(0).stdout(),
        "running 1 test\ntest unit/greeting-tests/greeting-says-hello ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn new_writes_a_task_that_greets_by_name() {
    let sandbox = Sandbox::admitted("new_starter_task");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let task = sandbox.compiler_in("demo-app", &["task", "greet", "--name", "Ana"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "hello, Ana\n");
}

#[test]
fn new_writes_a_workflow_that_runs_each_check() {
    let sandbox = Sandbox::admitted("new_workflow_checks");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let workflow = sandbox.contents("demo-app/.github/workflows/knave.yml");
    for check in NEW_PROJECT_CHECKS {
        let step = format!("run: knave {}\n", check.join(" "));
        assert!(workflow.contains(&step), "the workflow has no `{step}`");
    }
}

#[test]
fn new_writes_a_setup_knave_action_that_the_workflow_uses() {
    let sandbox = Sandbox::admitted("new_setup_knave_action");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let workflow = sandbox.contents(&format!("demo-app/{WORKFLOW_FILE}"));
    assert!(workflow.contains(SETUP_KNAVE_STEP), "{workflow}");
    for path in [SETUP_KNAVE_ACTION, READ_VERSION_SCRIPT] {
        assert!(
            sandbox.directory.join("demo-app").join(path).exists(),
            "{path}"
        );
    }
}

#[test]
fn new_writes_a_setup_knave_action_that_runs_its_script_and_installs_knave() {
    let sandbox = Sandbox::admitted("new_setup_knave_steps");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let action = sandbox.contents(&format!("demo-app/{SETUP_KNAVE_ACTION}"));
    for step in [
        SETUP_KNAVE_SCRIPT_RUN,
        SETUP_KNAVE_INSTALL,
        SETUP_KNAVE_CACHE_KEY,
    ] {
        assert!(action.contains(step), "{action}");
    }
    let action_folder = Path::new(SETUP_KNAVE_ACTION)
        .parent()
        .expect("the action lies in a folder");
    let script = sandbox
        .directory
        .join("demo-app")
        .join(action_folder)
        .join(SETUP_KNAVE_SCRIPT_NAME);
    assert!(script.exists(), "{}", script.display());
}

#[test]
fn new_runs_git_init() {
    let sandbox = Sandbox::admitted("new_git_init");
    sandbox
        .compiler_outside_git_in(".", &["new", "demo-app"])
        .assert_silent_success();
    assert!(sandbox.has_git_repository("demo-app"));
}

#[test]
fn new_inside_a_git_repository_runs_no_git_init() {
    let sandbox = Sandbox::admitted("new_inside_git");
    sandbox
        .compiler_outside_git_in(".", &["new", "outer"])
        .assert_silent_success();
    sandbox
        .compiler_outside_git_in("outer", &["new", "inner"])
        .assert_silent_success();
    assert!(!sandbox.has_git_repository("outer/inner"));
}

#[test]
fn new_without_git_writes_the_project_and_warns() {
    let sandbox = Sandbox::admitted("new_without_git").with_file("no-tools/.keep", "");
    let new = sandbox.compiler_with_path("no-tools", &["new", "demo-app"]);
    insta::assert_snapshot!(new.assert_exit_code(0).stderr());
    assert_eq!(sandbox.project_files("demo-app"), EVERY_NEW_FILE);
}

#[test]
fn new_warns_when_git_init_fails() {
    let sandbox =
        Sandbox::admitted("new_git_init_fails").with_executable("failing-bin/git", FAILING_GIT);
    let new = sandbox.compiler_with_path("failing-bin", &["new", "demo-app"]);
    insta::assert_snapshot!(new.assert_exit_code(0).stderr());
}

#[test]
fn new_warns_when_git_cannot_start() {
    let sandbox =
        Sandbox::admitted("new_git_cannot_start").with_file("locked-bin/git", FAILING_GIT);
    let new = sandbox.compiler_with_path("locked-bin", &["new", "demo-app"]);
    insta::assert_snapshot!(new.assert_exit_code(0).stderr());
}

#[test]
fn new_writes_a_workflow_that_holds_no_version() {
    let sandbox = Sandbox::admitted("new_workflow_version");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let workflow = sandbox.contents(&format!("demo-app/{WORKFLOW_FILE}"));
    assert!(!workflow.contains(env!("CARGO_PKG_VERSION")));
    assert!(!workflow.contains(VERSION_SLOT));
}

#[test]
fn new_writes_a_workflow_that_says_knave_upgrade_rewrites_it() {
    let sandbox = Sandbox::admitted("new_workflow_owned");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let workflow = sandbox.contents(&format!("demo-app/{WORKFLOW_FILE}"));
    assert!(
        workflow.starts_with(
            "# `knave upgrade` rewrites this file. Put the project's own steps in another workflow.\n"
        ),
        "{workflow}"
    );
}

#[test]
fn new_writes_a_workflow_that_reads_the_version_from_the_project_file() {
    let sandbox = Sandbox::admitted("new_workflow_reads_version");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (
            true,
            format!("KNAVE_VERSION={}\n", env!("CARGO_PKG_VERSION")),
            String::new()
        )
    );
}

#[test]
fn new_writes_a_workflow_that_builds_between_lint_and_test() {
    let sandbox = Sandbox::admitted("new_workflow_build_step");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let workflow = sandbox.contents(&format!("demo-app/{WORKFLOW_FILE}"));
    let commands: Vec<&str> = workflow
        .lines()
        .filter_map(|line| line.trim().strip_prefix("run: knave "))
        .collect();
    assert_eq!(commands, ["fmt --check", "lint", "build", "test"]);
}

#[test]
fn new_writes_a_workflow_that_fails_without_a_recorded_version() {
    let sandbox = Sandbox::admitted("new_workflow_without_version");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "; was :knave \"0.17.0\"\n(defproject demo-app)\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (false, String::new(), MISSING_VERSION_ERROR.to_string())
    );
}

#[test]
fn new_writes_a_workflow_that_fails_without_a_project_file() {
    let sandbox = Sandbox::admitted("new_workflow_without_project_file");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.without_file("demo-app/project.knv");
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (false, String::new(), MISSING_VERSION_ERROR.to_string())
    );
}

#[test]
fn new_writes_a_workflow_that_fails_on_a_version_two_spaces_from_its_key() {
    let sandbox = Sandbox::admitted("new_workflow_spaced_version");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject d :knave  \"0.20.2\")\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (false, String::new(), MISSING_VERSION_ERROR.to_string())
    );
}

#[test]
fn new_writes_a_workflow_that_skips_a_commented_version() {
    let sandbox = Sandbox::admitted("new_workflow_commented_version");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject demo-app\n  ; was :knave \"0.17.0\"\n  :knave \"0.19.0\")\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (true, "KNAVE_VERSION=0.19.0\n".to_string(), String::new())
    );
}

#[test]
fn new_writes_a_workflow_that_skips_a_comment_after_the_version() {
    let sandbox = Sandbox::admitted("new_workflow_trailing_comment");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject demo-app :knave \"0.19.0\") ; was :knave \"0.18.0\"\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (true, "KNAVE_VERSION=0.19.0\n".to_string(), String::new())
    );
}

#[test]
fn new_writes_a_workflow_that_skips_a_version_in_a_trailing_comment() {
    let sandbox = Sandbox::admitted("new_workflow_version_in_trailing_comment");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject demo-app) ; add :knave \"0.18.0\" later\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (false, String::new(), MISSING_VERSION_ERROR.to_string())
    );
}

#[test]
fn new_writes_a_workflow_that_reads_past_a_semicolon_in_a_string() {
    let sandbox = Sandbox::admitted("new_workflow_semicolon_in_string");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject demo-app :description \"a;b\" :knave \"0.19.0\")\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (true, "KNAVE_VERSION=0.19.0\n".to_string(), String::new())
    );
}

#[test]
fn new_writes_a_workflow_that_reads_past_an_escaped_quote_in_a_string() {
    let sandbox = Sandbox::admitted("new_workflow_escaped_quote_in_string");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject demo-app :description \"a\\\";b\" :knave \"0.19.0\") ; was :knave \"0.18.0\"\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (true, "KNAVE_VERSION=0.19.0\n".to_string(), String::new())
    );
}

#[test]
fn new_writes_a_workflow_that_reads_past_a_semicolon_in_a_string_across_lines() {
    let sandbox = Sandbox::admitted("new_workflow_semicolon_in_string_across_lines");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject d :description \"a\n b ; c\" :knave \"0.19.0\")\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (true, "KNAVE_VERSION=0.19.0\n".to_string(), String::new())
    );
}

#[test]
fn new_writes_a_workflow_that_fails_on_two_recorded_versions() {
    let sandbox = Sandbox::admitted("new_workflow_two_versions");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject demo-app\n  :knave \"0.18.0\"\n  :knave \"0.19.0\")\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (
            false,
            String::new(),
            "::error file=project.knv::project.knv records more than one :knave version\n"
                .to_string()
        )
    );
}

#[test]
fn new_writes_a_workflow_that_fails_on_two_versions_in_one_line() {
    let sandbox = Sandbox::admitted("new_workflow_two_versions_in_one_line");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file(
        "demo-app/project.knv",
        "(defproject demo-app :knave \"0.18.0\" :knave \"0.19.0\")\n",
    );
    assert_eq!(
        sandbox.run_version_step("demo-app"),
        (
            false,
            String::new(),
            "::error file=project.knv::project.knv records more than one :knave version\n"
                .to_string()
        )
    );
}

#[test]
fn upgrade_rewrites_each_outdated_file_and_records_the_version() {
    let sandbox = Sandbox::with_outdated_project("upgrade_outdated_files", &[]);
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    insta::assert_snapshot!(Sandbox::without_version(
        &upgrade.assert_exit_code(0).stderr()
    ));
    sandbox
        .compiler(&["new", "fresh-app"])
        .assert_silent_success();
    for path in EVERY_OWNED_FILE {
        assert_eq!(
            sandbox.contents(&format!("demo-app/{path}")),
            sandbox.contents(&format!("fresh-app/{path}")),
            "`{path}` holds an outdated text"
        );
    }
    assert_eq!(
        sandbox.contents("demo-app/project.knv"),
        format!(
            "(defproject demo-app :knave \"{}\")\n",
            env!("CARGO_PKG_VERSION")
        )
    );
}

#[test]
fn upgrade_rewrites_a_committed_workflow_with_an_added_step() {
    let sandbox = Sandbox::with_committed_project("upgrade_changed_workflow");
    let workflow = format!("demo-app/{WORKFLOW_FILE}");
    let current = sandbox.contents(&workflow);
    let changed = format!("{current}      - name: Build\n        run: knave task build\n");
    let sandbox = sandbox.with_file(&workflow, &changed);
    sandbox.git(
        "demo-app",
        &["commit", "--quiet", "--all", "--message", "Build"],
    );
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_eq!(
        upgrade.assert_exit_code(0).stderr(),
        format!("rewrote `{WORKFLOW_FILE}`\n")
    );
    assert_eq!(sandbox.contents(&workflow), current);
}

#[test]
fn upgrade_rewrites_a_workflow_edited_since_the_last_commit() {
    let sandbox = Sandbox::with_committed_project("upgrade_edited_workflow");
    let workflow = format!("demo-app/{WORKFLOW_FILE}");
    let current = sandbox.contents(&workflow);
    let sandbox = sandbox.with_file(&workflow, &format!("{current}{OUTDATED_LINE}"));
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(0);
    assert_eq!(sandbox.contents(&workflow), current);
}

#[test]
fn upgrade_rewrites_an_edited_setup_knave_action() {
    let sandbox = Sandbox::with_committed_project("upgrade_edited_setup_knave");
    let action = format!("demo-app/{SETUP_KNAVE_ACTION}");
    let current = sandbox.contents(&action);
    let sandbox = sandbox.with_file(&action, &format!("{current}{OUTDATED_LINE}"));
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_eq!(
        upgrade.assert_exit_code(0).stderr(),
        format!("rewrote `{SETUP_KNAVE_ACTION}`\n")
    );
    assert_eq!(sandbox.contents(&action), current);
}

#[test]
fn upgrade_keeps_the_workflow_when_the_setup_knave_action_cannot_be_written() {
    let sandbox = Sandbox::with_committed_project("upgrade_setup_knave_unwritable");
    let workflow = format!("demo-app/{WORKFLOW_FILE}");
    let outdated = format!("{}{OUTDATED_LINE}", sandbox.contents(&workflow));
    let sandbox = sandbox
        .with_file(&workflow, &outdated)
        .without_directory(ACTIONS_FOLDER)
        .with_file(ACTIONS_FOLDER, "");
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(2);
    assert_eq!(sandbox.contents(&workflow), outdated);
}

#[test]
fn upgrade_without_git_rewrites_the_workflow_with_no_warning() {
    let sandbox = Sandbox::with_committed_project("upgrade_without_git");
    let workflow = format!("demo-app/{WORKFLOW_FILE}");
    let current = sandbox.contents(&workflow);
    let sandbox = sandbox.with_file(&workflow, &format!("{current}{OUTDATED_LINE}"));
    let upgrade = sandbox.compiler_without_programs("demo-app", &["upgrade"]);
    let stderr = upgrade.assert_exit_code(0).stderr();
    assert!(!stderr.contains("warning"), "{stderr}");
    assert_eq!(sandbox.contents(&workflow), current);
}

#[test]
fn upgrade_keeps_the_recorded_version_when_a_write_fails() {
    let sandbox = Sandbox::with_recorded_version("upgrade_failed_write", EARLIER_VERSION);
    let workflow = format!("demo-app/{WORKFLOW_FILE}");
    let outdated = format!("{}{OUTDATED_LINE}", sandbox.contents(&workflow));
    let sandbox = sandbox.with_file(&workflow, &outdated);
    sandbox.git(
        "demo-app",
        &["commit", "--quiet", "--all", "--message", "Old"],
    );
    fs::set_permissions(
        sandbox.directory.join(&workflow),
        fs::Permissions::from_mode(Sandbox::READ_ONLY),
    )
    .expect("the sandbox sets permissions");
    let project = sandbox.contents("demo-app/project.knv");
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(2);
    assert_eq!(sandbox.contents("demo-app/project.knv"), project);
    assert!(project.contains(EARLIER_VERSION), "{project}");
}

#[test]
fn upgrade_appends_the_linguist_line_on_a_line_of_its_own() {
    let sandbox = Sandbox::with_committed_project("upgrade_linguist_appended")
        .with_file(GITATTRIBUTES_FILE, "*.png binary");
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_eq!(
        upgrade.assert_exit_code(0).stderr(),
        "added the `*.knv` line to `.gitattributes`\n"
    );
    assert_eq!(
        sandbox.contents(GITATTRIBUTES_FILE),
        format!("*.png binary\n{LINGUIST_LINE}")
    );
}

#[test]
fn upgrade_replaces_an_outdated_linguist_line_in_place() {
    let sandbox = Sandbox::with_committed_project("upgrade_linguist_replaced").with_file(
        GITATTRIBUTES_FILE,
        "*.png binary\n*.knv linguist-language=Lisp\n*.txt text\n",
    );
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_eq!(
        upgrade.assert_exit_code(0).stderr(),
        "rewrote the `*.knv` line of `.gitattributes`\n"
    );
    assert_eq!(
        sandbox.contents(GITATTRIBUTES_FILE),
        format!("*.png binary\n{LINGUIST_LINE}*.txt text\n")
    );
}

#[test]
fn upgrade_leaves_a_current_linguist_line_alone() {
    let written = format!("*.png binary\r\n{LINGUIST_LINE}*.txt text");
    let sandbox = Sandbox::with_committed_project("upgrade_linguist_current")
        .with_file(GITATTRIBUTES_FILE, &written);
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    let stderr = upgrade.assert_exit_code(0).stderr();
    assert!(!stderr.contains(".gitattributes"), "{stderr}");
    assert_eq!(sandbox.contents(GITATTRIBUTES_FILE), written);
}

#[test]
fn upgrade_writes_a_missing_gitattributes_beside_the_workflow() {
    let sandbox = Sandbox::with_committed_project("upgrade_missing_gitattributes")
        .without_file(GITATTRIBUTES_FILE);
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_eq!(
        upgrade.assert_exit_code(0).stderr(),
        "wrote `.gitattributes`\n"
    );
    assert_eq!(sandbox.contents(GITATTRIBUTES_FILE), LINGUIST_LINE);
}

#[test]
fn upgrade_writes_a_missing_setup_knave_action_beside_the_workflow() {
    let sandbox = Sandbox::with_committed_project("upgrade_missing_setup_knave")
        .without_directory(SETUP_KNAVE_FOLDER);
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_eq!(
        upgrade.assert_exit_code(0).stderr(),
        format!("wrote `{SETUP_KNAVE_ACTION}`\nwrote `{READ_VERSION_SCRIPT}`\n")
    );
    sandbox
        .compiler(&["new", "fresh-app"])
        .assert_silent_success();
    for path in [SETUP_KNAVE_ACTION, READ_VERSION_SCRIPT] {
        assert_eq!(
            sandbox.contents(&format!("demo-app/{path}")),
            sandbox.contents(&format!("fresh-app/{path}"))
        );
    }
}

#[test]
fn upgrade_without_the_workflow_writes_no_github_file() {
    let sandbox = Sandbox::with_committed_project("upgrade_missing_github")
        .without_file(GITATTRIBUTES_FILE)
        .without_file(&format!("demo-app/{WORKFLOW_FILE}"));
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(0);
    assert!(!sandbox.directory.join(GITATTRIBUTES_FILE).exists());
    assert!(
        !sandbox
            .directory
            .join("demo-app")
            .join(WORKFLOW_FILE)
            .exists()
    );
}

#[test]
fn upgrade_without_the_workflow_writes_no_setup_knave_file() {
    let sandbox = Sandbox::with_committed_project("upgrade_setup_knave_without_workflow")
        .without_file(&format!("demo-app/{READ_VERSION_SCRIPT}"))
        .without_file(&format!("demo-app/{WORKFLOW_FILE}"));
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(0);
    for path in [READ_VERSION_SCRIPT, WORKFLOW_FILE] {
        assert!(
            !sandbox.directory.join("demo-app").join(path).exists(),
            "{path}"
        );
    }
}

#[test]
fn upgrade_without_the_workflow_leaves_gitattributes_alone() {
    let sandbox = Sandbox::with_committed_project("upgrade_gitattributes_without_workflow")
        .without_file(&format!("demo-app/{WORKFLOW_FILE}"))
        .with_file(GITATTRIBUTES_FILE, "*.png binary");
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(0);
    assert_eq!(sandbox.contents(GITATTRIBUTES_FILE), "*.png binary");
}

#[test]
fn upgrade_writes_a_missing_copy_of_the_skill() {
    let [kept, missing] = AGENT_SKILL_PATHS;
    let sandbox =
        Sandbox::with_committed_project("upgrade_missing_skill_copy").without_file(missing);
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert_eq!(
        upgrade.assert_exit_code(0).stderr(),
        format!("wrote `{}`\n", missing.trim_start_matches("demo-app/"))
    );
    assert_eq!(sandbox.contents(missing), sandbox.contents(kept));
}

#[test]
fn upgrade_writes_no_skill_when_both_copies_are_missing() {
    let sandbox = AGENT_SKILL_PATHS.into_iter().fold(
        Sandbox::with_committed_project("upgrade_missing_skill"),
        |sandbox, path| sandbox.without_file(path),
    );
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(0);
    for path in AGENT_SKILL_PATHS {
        assert!(!sandbox.directory.join(path).exists(), "{path}");
    }
}

#[test]
fn upgrade_rewrites_a_workflow_that_is_not_utf8() {
    let sandbox = Sandbox::with_committed_project("upgrade_workflow_not_utf8");
    let workflow = format!("demo-app/{WORKFLOW_FILE}");
    let current = sandbox.contents(&workflow);
    fs::write(sandbox.directory.join(&workflow), NOT_UTF8).expect("the sandbox accepts files");
    sandbox.git(
        "demo-app",
        &["commit", "--quiet", "--all", "--message", "Bytes"],
    );
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(0);
    assert_eq!(sandbox.contents(&workflow), current);
}

#[test]
fn upgrade_reports_a_gitattributes_that_is_not_utf8() {
    let sandbox = Sandbox::with_committed_project("upgrade_gitattributes_not_utf8");
    let gitattributes = sandbox.directory.join(GITATTRIBUTES_FILE);
    fs::write(&gitattributes, NOT_UTF8).expect("the sandbox accepts files");
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    let stderr = upgrade.assert_exit_code(2).stderr();
    assert!(
        stderr.contains("error: cannot read `.gitattributes`"),
        "{stderr}"
    );
    assert_eq!(fs::read(&gitattributes).expect("the file stays"), NOT_UTF8);
}

#[test]
fn upgrade_reads_every_knave_file_before_it_writes_one() {
    let sandbox = Sandbox::with_committed_project("upgrade_reads_before_writes").with_file(
        "demo-app/project.knv",
        &format!("(defproject demo-app :knave \"{EARLIER_VERSION}\")\n"),
    );
    let workflow = format!("demo-app/{WORKFLOW_FILE}");
    let changed = format!("{}{OUTDATED_LINE}", sandbox.contents(&workflow));
    let sandbox = sandbox.with_file(&workflow, &changed);
    fs::write(sandbox.directory.join(GITATTRIBUTES_FILE), NOT_UTF8)
        .expect("the sandbox accepts files");
    sandbox.git(
        "demo-app",
        &["commit", "--quiet", "--all", "--message", "Old"],
    );
    let before = sandbox.files_with_bytes("demo-app");
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    let stderr = upgrade.assert_exit_code(2).stderr();
    assert!(stderr.contains("`.gitattributes`"), "{stderr}");
    assert_eq!(sandbox.files_with_bytes("demo-app"), before);
}

#[test]
fn upgrade_takes_knave_files_with_crlf_endings_as_current() {
    let sandbox = Sandbox::with_committed_project("upgrade_crlf_files");
    let paths: Vec<String> = EVERY_OWNED_FILE
        .into_iter()
        .map(|path| format!("demo-app/{path}"))
        .collect();
    let sandbox = paths.iter().fold(sandbox, |sandbox, path| {
        let crlf = sandbox.contents(path).replace('\n', "\r\n");
        sandbox.with_file(path, &crlf)
    });
    sandbox.git(
        "demo-app",
        &["commit", "--quiet", "--all", "--message", "Crlf"],
    );
    let before = sandbox.files_with_bytes("demo-app");
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    let stderr = upgrade.assert_exit_code(0).stderr();
    assert!(
        stderr.starts_with("note: the project already uses Knave"),
        "{stderr}"
    );
    assert_eq!(sandbox.files_with_bytes("demo-app"), before);
}

#[test]
fn upgrade_writes_no_skill_into_a_project_made_without_one() {
    let sandbox = Sandbox::with_outdated_project("upgrade_without_skill", &["--skip-agent-skill"]);
    sandbox
        .compiler_in("demo-app", &["upgrade"])
        .assert_exit_code(0);
    assert_eq!(
        sandbox.project_files("demo-app"),
        [
            ".gitattributes",
            ".github/actions/setup-knave/action.yml",
            ".github/actions/setup-knave/read-version.sh",
            ".github/workflows/knave.yml",
            ".gitignore",
            "project.knv",
            "src/greeting.knv",
            "src/main.knv",
            STARTER_TASK_FILE,
            INTEGRATION_TESTS_KEEPER,
            STARTER_TEST_FILE,
        ]
    );
}

#[test]
fn upgrade_of_a_current_project_changes_nothing() {
    let sandbox = Sandbox::with_committed_project("upgrade_current");
    let before = sandbox.files_with_contents("demo-app");
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    insta::assert_snapshot!(Sandbox::without_version(
        &upgrade.assert_exit_code(0).stderr()
    ));
    assert_eq!(sandbox.files_with_contents("demo-app"), before);
}

#[test]
fn upgrade_of_a_current_project_without_a_skill_says_it_is_current() {
    let sandbox = Sandbox::admitted("upgrade_current_without_skill");
    sandbox
        .compiler(&["new", "demo-app", "--skip-agent-skill"])
        .assert_silent_success();
    let sandbox = sandbox.committed("demo-app");
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert!(
        upgrade
            .assert_exit_code(0)
            .stderr()
            .starts_with("note: the project already uses Knave")
    );
}

#[test]
fn upgrade_outside_a_project_is_a_usage_error() {
    let sandbox = Sandbox::admitted("upgrade_outside_project");
    insta::assert_snapshot!(sandbox.compiler(&["upgrade"]).assert_exit_code(2).stderr());
}

#[test]
fn a_compiler_older_than_the_project_fails_check() {
    let sandbox = Sandbox::with_recorded_version("version_older_compiler", NEWER_VERSION);
    let check = sandbox.compiler_in("demo-app", &["check"]);
    insta::assert_snapshot!(Sandbox::without_version(
        &check.assert_exit_code(1).stderr()
    ));
}

#[test]
fn upgrade_by_a_compiler_older_than_the_project_keeps_the_project_file() {
    let sandbox = Sandbox::with_recorded_version("upgrade_older_compiler", NEWER_VERSION);
    let before = sandbox.contents("demo-app/project.knv");
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    assert!(
        upgrade
            .assert_exit_code(1)
            .stderr()
            .contains(COMPILER_TOO_OLD_ERROR)
    );
    assert_eq!(sandbox.contents("demo-app/project.knv"), before);
}

#[test]
fn a_compiler_older_than_a_project_with_an_unknown_key_reports_only_the_version() {
    let sandbox = Sandbox::with_recorded_version("version_older_unknown_key", NEWER_VERSION)
        .with_file(
            "demo-app/project.knv",
            &format!(
                "(defproject demo-app :knave \"{NEWER_VERSION}\" :newkey \"x\" :description \"{}\")\n",
                "a description long enough that fmt lays out one key per line"
            ),
        );
    let before = sandbox.files_with_contents("demo-app");
    for command in [
        &["check"][..],
        &["upgrade"],
        &["fmt"],
        &["fmt", "--check"],
        &["fmt", "project.knv"],
    ] {
        let stderr = sandbox
            .compiler_in("demo-app", command)
            .assert_exit_code(1)
            .stderr();
        assert_eq!(
            stderr.matches(COMPILER_TOO_OLD_ERROR).count(),
            1,
            "`knave {}` printed:\n{stderr}",
            command.join(" ")
        );
        assert!(!stderr.contains("L0704"), "{stderr}");
        assert!(!stderr.contains("cannot load the project"), "{stderr}");
        assert_eq!(sandbox.files_with_contents("demo-app"), before);
    }
}

#[test]
fn a_compiler_older_than_a_library_reports_the_library_problems_only() {
    let stderr = Sandbox::with_library_project(
        "version_older_library_unknown_key",
        &format!("(defproject lib1 :knave \"{NEWER_VERSION}\" :newkey \"x\")\n"),
    )
    .compiler_in("app", &["check"])
    .assert_exit_code(1)
    .stderr();
    assert!(stderr.contains("error[L0704]"), "{stderr}");
    assert!(!stderr.contains("L0736"), "{stderr}");
}

#[test]
fn a_compiler_older_than_a_library_checks_the_app_silently() {
    Sandbox::with_library_project(
        "version_older_library",
        &format!("(defproject lib1 :knave \"{NEWER_VERSION}\")\n"),
    )
    .compiler_in("app", &["check"])
    .assert_silent_success();
}

#[test]
fn a_compiler_older_than_the_app_reports_only_the_version_before_its_libraries() {
    let sandbox = Sandbox::admitted("version_older_app_before_libraries")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            &format!(
                "(defproject app :knave \"{NEWER_VERSION}\" (libraries (lib1 :path \"../lib1\")))\n"
            ),
        )
        .with_file(
            "app/src/main.knv",
            "(defn main ()\n  (println \"hello\"))\n",
        )
        .with_file(
            &format!("lib1/{}", Language::project_file_name()),
            "(defproject lib1 :newkey \"x\")\n",
        )
        .with_file("lib1/src/lib.knv", "(export help)\n\n(defn help () 1)\n");
    for command in [&["check"][..], &["lint"], &["upgrade"], &["fmt"]] {
        let stderr = sandbox
            .compiler_in("app", command)
            .assert_exit_code(1)
            .stderr();
        assert_eq!(
            stderr.matches(COMPILER_TOO_OLD_ERROR).count(),
            1,
            "`knave {}` printed:\n{stderr}",
            command[0]
        );
        assert!(
            !stderr.contains("L0704"),
            "`knave {}` printed:\n{stderr}",
            command[0]
        );
    }
}

#[test]
fn a_compiler_newer_than_the_project_warns_when_a_library_fails_to_load() {
    let sandbox = Sandbox::admitted("version_newer_failing_library")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            &format!(
                "(defproject app :knave \"{EARLIER_VERSION}\" (libraries (lib1 :path \"../lib1\")))\n"
            ),
        )
        .with_file(
            "app/src/main.knv",
            "(defn main ()\n  (println \"hello\"))\n",
        )
        .with_file(
            &format!("lib1/{}", Language::project_file_name()),
            "(defproject lib1 :edition 1999)\n",
        )
        .with_file("lib1/src/lib.knv", "(export help)\n\n(defn help () 1)\n");
    let stderr = sandbox
        .compiler_in("app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert_eq!(
        stderr.matches(NEWER_COMPILER_WARNING).count(),
        1,
        "{stderr}"
    );
    assert!(stderr.contains("[L0717]"), "{stderr}");
}

#[test]
fn fmt_under_a_newer_compiler_shows_the_project_file_from_the_root() {
    let sandbox = Sandbox::with_recorded_version("fmt_newer_compiler_path", FILLED_VERSION);
    let stderr = sandbox
        .compiler_in("demo-app", &["fmt"])
        .assert_exit_code(0)
        .stderr();
    assert!(stderr.contains("--> project.knv:"), "{stderr}");
}

#[test]
fn a_compiler_older_than_a_nested_library_leaves_fmt_of_the_app_silent() {
    let sandbox = Sandbox::admitted("version_older_nested_library")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (libraries (lib1 :path \"libs/lib1\")))\n",
        )
        .with_file(
            "app/src/main.knv",
            "(defn main ()\n  (println \"hello\"))\n",
        )
        .with_file(
            &format!("app/libs/lib1/{}", Language::project_file_name()),
            &format!("(defproject lib1 :knave \"{NEWER_VERSION}\")\n"),
        )
        .with_file(
            "app/libs/lib1/src/lib.knv",
            "(export help)\n\n(defn help () 1)\n",
        );
    for command in [&["fmt"][..], &["fmt", "--check"], &["check"]] {
        let stderr = sandbox
            .compiler_in("app", command)
            .assert_exit_code(0)
            .stderr();
        assert_eq!(
            stderr,
            "",
            "`knave {}` printed:\n{stderr}",
            command.join(" ")
        );
    }
    let stderr = sandbox
        .compiler_in("app/libs/lib1", &["fmt"])
        .assert_exit_code(1)
        .stderr();
    assert_eq!(
        stderr.matches(COMPILER_TOO_OLD_ERROR).count(),
        1,
        "{stderr}"
    );
}

#[test]
fn a_compiler_newer_than_the_project_warns_once_per_command() {
    let sandbox = Sandbox::with_recorded_version("version_newer_compiler", FILLED_VERSION);
    for command in [
        &["check"][..],
        &["run"],
        &["test"],
        &["fmt", "project.knv"],
        &["fmt", "--check", "project.knv"],
        &["fmt", "src/main.knv", "project.knv"],
        &["eval", "src/main.knv", "(greeting \"Ana\")"],
    ] {
        let stderr = sandbox
            .compiler_in("demo-app", command)
            .assert_exit_code(0)
            .stderr();
        assert_eq!(
            stderr.matches(NEWER_COMPILER_WARNING).count(),
            1,
            "`knave {}` printed:\n{stderr}",
            command.join(" ")
        );
    }
    let repl = sandbox.compiler_reading_in(
        "demo-app",
        "(greeting \"Ana\")\n(greeting \"Ana\")\n",
        &["repl"],
    );
    let stderr = repl.assert_exit_code(0).stderr();
    assert_eq!(
        stderr.matches(NEWER_COMPILER_WARNING).count(),
        1,
        "`knave repl` printed:\n{stderr}"
    );
}

#[test]
fn a_compiler_older_than_the_project_fails_each_command_once() {
    let sandbox = Sandbox::with_recorded_version("version_older_commands", NEWER_VERSION)
        .with_file("demo-app/tasks/hello.knv", HELLO_TASK);
    for command in VERSION_CHECKED_COMMANDS {
        let stderr = sandbox
            .compiler_in("demo-app", command)
            .assert_exit_code(1)
            .stderr();
        assert_eq!(
            stderr.matches("[L073").count(),
            1,
            "`knave {}` printed:\n{stderr}",
            command.join(" ")
        );
        assert!(stderr.contains(COMPILER_TOO_OLD_ERROR), "{stderr}");
    }
}

#[test]
fn a_compiler_newer_than_the_project_warns_once_in_each_command() {
    let sandbox = Sandbox::with_recorded_version("version_newer_commands", FILLED_VERSION)
        .with_file("demo-app/tasks/hello.knv", HELLO_TASK);
    for command in VERSION_CHECKED_COMMANDS {
        let stderr = sandbox
            .compiler_in("demo-app", command)
            .assert_exit_code(0)
            .stderr();
        assert_eq!(
            stderr.matches("[L073").count(),
            1,
            "`knave {}` printed:\n{stderr}",
            command.join(" ")
        );
        assert!(stderr.contains(NEWER_COMPILER_WARNING), "{stderr}");
        assert!(!stderr.contains("cannot load the project"), "{stderr}");
    }
}

#[test]
fn fmt_of_standard_input_under_an_older_compiler_fails_once() {
    let sandbox = Sandbox::with_recorded_version("version_older_fmt_input", NEWER_VERSION);
    let formatted = sandbox.compiler_reading_in(
        "demo-app",
        UNFORMATTED,
        &["fmt", "--stdin-path", "src/main.knv", "-"],
    );
    let stderr = formatted.assert_exit_code(1).stderr();
    assert_eq!(stderr.matches("[L073").count(), 1, "{stderr}");
    assert!(stderr.contains(COMPILER_TOO_OLD_ERROR), "{stderr}");
    assert_eq!(formatted.stdout(), "");
}

#[test]
fn fmt_under_a_newer_recorded_knave_lays_out_the_project() {
    let sandbox = Sandbox::with_recorded_version("version_newer_fmt", FILLED_VERSION)
        .with_file("demo-app/src/twice.knv", UNFORMATTED);
    sandbox
        .compiler_in("demo-app", &["fmt"])
        .assert_exit_code(0);
    assert_eq!(sandbox.contents("demo-app/src/twice.knv"), FORMATTED);
}

#[test]
fn a_compiler_newer_than_the_project_warns_with_the_upgrade_help() {
    let sandbox = Sandbox::with_recorded_version("version_newer_help", FILLED_VERSION);
    let check = sandbox.compiler_in("demo-app", &["check"]);
    insta::assert_snapshot!(Sandbox::without_version(
        &check.assert_exit_code(0).stderr()
    ));
}

#[test]
fn upgrade_of_an_earlier_version_records_it_without_the_warning() {
    let sandbox = Sandbox::with_recorded_version("upgrade_earlier_version", FILLED_VERSION);
    let upgrade = sandbox.compiler_in("demo-app", &["upgrade"]);
    insta::assert_snapshot!(Sandbox::without_version(
        &upgrade.assert_exit_code(0).stderr()
    ));
    sandbox
        .compiler_in("demo-app", &["check"])
        .assert_silent_success();
}

#[test]
fn upgrade_keeps_a_comment_after_the_project_name_on_its_line() {
    let sandbox = Sandbox::admitted("upgrade_name_comment");
    sandbox.compiler(&["new", "demo"]).assert_silent_success();
    let sandbox = sandbox.committed("demo").with_file(
        "demo/project.knv",
        ";; my project\n(defproject demo ; the name\n  :version \"1.0.0\" ; ver\n  (dependencies (serde \"1.0\"))) ; trailing\n\n;; end\n",
    );
    sandbox
        .compiler_in("demo", &["upgrade"])
        .assert_exit_code(0);
    let project = sandbox.contents("demo/project.knv");
    assert!(
        project.contains("(defproject demo ; the name\n"),
        "{project}"
    );
}

#[test]
fn upgrade_reads_only_the_root_project_file() {
    let unreachable_libraries = [
        (
            "upgrade_uncached_git_library",
            "(libraries (gone :git \"https://example.invalid/x.git\" :rev \"0123456789abcdef0123456789abcdef01234567\"))",
        ),
        (
            "upgrade_missing_path_library",
            "(libraries (gone :path \"../gone\"))",
        ),
    ];
    for (test_name, libraries) in unreachable_libraries {
        let sandbox = Sandbox::with_outdated_project(test_name, &[]).with_file(
            "demo-app/project.knv",
            &format!("(defproject demo-app {libraries})\n"),
        );
        sandbox
            .compiler_in("demo-app", &["upgrade"])
            .assert_exit_code(0);
        let recorded = format!(":knave \"{}\"", env!("CARGO_PKG_VERSION"));
        let project = sandbox.contents("demo-app/project.knv");
        assert!(project.contains(&recorded), "{project}");
        sandbox
            .compiler(&["new", "fresh-app"])
            .assert_silent_success();
        for path in EVERY_OWNED_FILE {
            assert_eq!(
                sandbox.contents(&format!("demo-app/{path}")),
                sandbox.contents(&format!("fresh-app/{path}")),
                "`{path}` holds an outdated text"
            );
        }
    }
}

#[test]
fn a_project_without_a_recorded_version_reports_no_version() {
    let sandbox = Sandbox::admitted("version_unrecorded");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox.with_file("demo-app/project.knv", "(defproject demo-app)\n");
    for command in [["check"], ["run"], ["test"]] {
        let stderr = sandbox
            .compiler_in("demo-app", &command)
            .assert_exit_code(0)
            .stderr();
        assert!(
            !stderr.contains("[L073"),
            "`knave {}` printed:\n{stderr}",
            command[0]
        );
    }
}

#[test]
fn new_refuses_a_directory_that_exists() {
    let sandbox = Sandbox::admitted("new_existing").with_file("demo-app/notes.txt", "kept\n");
    let new = sandbox.compiler(&["new", "demo-app"]);
    insta::assert_snapshot!(new.assert_exit_code(2).stderr());
}

#[test]
fn new_rejects_a_name_that_is_not_kebab_case() {
    let sandbox = Sandbox::admitted("new_bad_name");
    let new = sandbox.compiler(&["new", "DemoApp"]);
    insta::assert_snapshot!(new.assert_exit_code(1).stderr());
}

#[test]
fn fmt_lays_out_the_project_file_by_its_shapes() {
    let sandbox =
        Sandbox::admitted("fmt_project").with_file(&Language::project_file_name(), UNLAID_PROJECT);
    let fmt = sandbox.compiler_reading(
        UNLAID_PROJECT,
        &["fmt", "-", "--stdin-path", &Language::project_file_name()],
    );
    insta::assert_snapshot!(fmt.assert_silent_success().stdout());
}

#[test]
fn fmt_puts_each_bare_name_in_the_project_file_on_its_own_line() {
    let sandbox = Sandbox::admitted("fmt_project_names");
    let fmt = sandbox.compiler_reading(
        BARE_NAMES_PROJECT,
        &["fmt", "-", "--stdin-path", &Language::project_file_name()],
    );
    insta::assert_snapshot!(fmt.assert_silent_success().stdout());
}

#[test]
fn new_labels_each_rejected_name_on_the_argument() {
    let sandbox = Sandbox::admitted("new_rejected_names");
    let rejected = [
        ("digit_first", "1abc"),
        ("spaced", "a b"),
        ("entry_injection", "x :entry \"../outside/escaped\""),
    ];
    for (label, name) in rejected {
        let new = sandbox.compiler(&["new", name]);
        insta::assert_snapshot!(
            format!("new_rejects_{label}"),
            new.assert_exit_code(1).stderr()
        );
    }
    assert_eq!(
        fs::read_dir(&sandbox.directory)
            .expect("the sandbox is readable")
            .count(),
        0
    );
}

#[test]
fn new_reports_a_directory_it_cannot_write() {
    let sandbox = Sandbox::admitted("new_unwritable");
    fs::set_permissions(
        &sandbox.directory,
        fs::Permissions::from_mode(Sandbox::UNWRITABLE_DIRECTORY),
    )
    .expect("the sandbox sets permissions");
    let new = sandbox.compiler(&["new", "demo"]);
    let stderr = new.assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with("error: cannot write `demo/project.knv`: "),
        "{stderr}"
    );
}

#[test]
fn new_rejects_an_empty_name_as_a_usage_error() {
    let sandbox = Sandbox::admitted("new_empty_name");
    let new = sandbox.compiler(&["new", ""]);
    insta::assert_snapshot!(new.assert_exit_code(2).stderr());
}

#[cfg(target_os = "linux")]
#[test]
fn new_removes_its_directory_after_a_failed_write() {
    let sandbox = Sandbox::admitted("new_failed_write");
    let new = Outcome::of(&mut sandbox.command(
        Path::new("sh"),
        &[
            "-c",
            "trap '' XFSZ; ulimit -f 0; exec \"$0\" new demo",
            Sandbox::COMPILER,
        ],
    ));
    let stderr = new.assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with("error: cannot write `demo/project.knv`: "),
        "{stderr}"
    );
    assert!(!sandbox.directory.join("demo").exists());
}

#[test]
fn run_uses_a_path_library_and_the_library_it_lists() {
    let sandbox = Sandbox::admitted("library_run").with_fixture_tree("libraries");
    let run = sandbox.compiler_in("app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "hi!k\n!\n");
}

#[test]
fn a_library_listed_twice_at_one_source_loads_once() {
    let sandbox = Sandbox::admitted("library_listed_twice").with_fixture_tree("libraries");
    let run = sandbox.compiler_in("listed-twice", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "hi!k\n");
}

#[test]
fn eval_with_a_root_reaches_the_project_libraries() {
    let sandbox = Sandbox::admitted("library_eval_root").with_fixture_tree("libraries");
    let eval = sandbox.compiler_in(
        "app",
        &["eval", "--root", "src", "src/main.knv", "(shout \"e\")"],
    );
    assert_eq!(eval.assert_silent_success().stdout(), "\"e!k\"\n");
}

#[test]
fn repl_with_a_root_reaches_the_project_libraries() {
    let sandbox = Sandbox::admitted("library_repl_root").with_fixture_tree("libraries");
    let repl = sandbox.compiler_reading_in(
        "app",
        "(use hints shout)\n(shout \"r\")\n",
        &["repl", "--root", "src"],
    );
    assert_eq!(repl.assert_exit_code(0).stdout(), "\"r!k\"\n");
}

#[test]
fn a_program_cannot_use_a_library_its_project_does_not_list() {
    let check = Sandbox::check_fixture("libraries/unlisted");
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_library_named_as_the_entry_module_leaves_the_entry_in_the_program() {
    Sandbox::check_fixture("libraries/main-library").assert_silent_success();
}

#[test]
fn a_library_at_two_sources_stops_the_command() {
    let check = Sandbox::check_fixture("libraries/two-sources");
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_library_that_hides_a_local_module_warns_once() {
    let check = Sandbox::check_fixture("libraries/hidden-file");
    insta::assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn a_library_macro_cannot_import_the_prelude_only_require_module() {
    let check = Sandbox::check_fixture("libraries/loader-app");
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_library_that_hides_a_local_directory_warns() {
    let check = Sandbox::check_fixture("libraries/hidden-directory");
    insta::assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn a_library_type_that_hides_a_kernel_type_warns_only_at_the_app_import() {
    let check = Sandbox::check_fixture("libraries/money-app");
    insta::assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn a_program_macro_around_a_library_macro_warns_only_at_its_own_binder() {
    let check = Sandbox::check_fixture("libraries/money-wrap-app");
    insta::assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn a_macro_that_a_library_macro_generates_leaves_its_binder_silent() {
    Sandbox::check_fixture("libraries/money-generate-app").assert_silent_success();
}

#[test]
fn a_binder_the_app_passes_to_a_library_generator_names_no_macro() {
    let check = Sandbox::check_fixture("libraries/money-generate-with-app");
    insta::assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn a_program_macro_that_a_library_macro_calls_warns_at_its_own_binder() {
    let check = Sandbox::check_fixture("libraries/money-apply-app");
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_library_checked_alone_warns_at_its_types_that_hide_kernel_types() {
    let check = Sandbox::compiler_in_fixture("libraries/money", &["check", "src/lib.knv"]);
    insta::assert_snapshot!(check.assert_exit_code(0).stderr());
}

#[test]
fn a_library_without_a_project_file_names_the_entry() {
    let check = Sandbox::check_fixture("libraries/missing-project");
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_library_without_its_root_module_loads_while_no_use_reaches_it() {
    Sandbox::check_fixture("libraries/missing-lib").assert_exit_code(0);
}

#[test]
fn a_library_without_its_root_module_still_lends_its_other_modules() {
    Sandbox::check_fixture("libraries/rootless-app").assert_exit_code(0);
}

#[test]
fn a_missing_module_of_a_rootless_library_is_not_its_root_module() {
    let check = Sandbox::check_fixture("libraries/rootless-missing-module");
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_use_of_a_missing_root_module_names_the_file() {
    let check = Sandbox::check_fixture("libraries/missing-lib-used");
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_library_module_never_falls_back_to_a_local_file() {
    let check = Sandbox::check_fixture("libraries/hidden-directory-module");
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_local_module_that_shares_a_library_path_is_an_error() {
    let check = Sandbox::check_fixture("libraries/local-keymap");
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[cfg(target_os = "linux")]
struct DeepProgram;

#[cfg(target_os = "linux")]
impl DeepProgram {
    const FILE: &str = "deep.knv";

    fn nested(prefix: &str, open: &str, innermost: &str, close: &str, suffix: &str) -> String {
        format!(
            "{prefix}{}{innermost}{}{suffix}",
            open.repeat(DEEP_NESTING),
            close.repeat(DEEP_NESTING)
        )
    }

    fn blocks() -> String {
        Self::nested("(defn main () (println ", "(do ", "1", ")", "))\n")
    }

    fn calls() -> String {
        Self::nested(
            "(defn add (a b) (+ a b))\n(defn main () (println ",
            "(add 1 ",
            "1",
            ")",
            "))\n",
        )
    }

    fn matches() -> String {
        let depth = DEEP_NESTING / 2;
        format!(
            "(defn step (n) (if (> n 1000) none (some (+ n 1))))\n(defn main () (println {}n{}))\n",
            "(match (step 0) ((some n) ".repeat(depth),
            ") (none 0))".repeat(depth)
        )
    }

    fn recur_body() -> String {
        Self::nested(
            "(defn count-down (n) (if (> n 0) ",
            "(do ",
            "(recur (- n 1))",
            ")",
            " n))\n(defn main () (println (count-down 3)))\n",
        )
    }

    fn passes_on_a_short_stack(test_name: &str, source: &str, command: &str) {
        let sandbox = Sandbox::admitted(test_name).with_file(Self::FILE, source);
        sandbox
            .compiler_on_a_short_stack(&[command, Self::FILE])
            .assert_exit_code(0);
    }
}

#[cfg(target_os = "linux")]
#[test]
fn deep_blocks_check_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_blocks_check", &DeepProgram::blocks(), "check");
}

#[cfg(target_os = "linux")]
#[test]
fn deep_calls_check_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_calls_check", &DeepProgram::calls(), "check");
}

#[cfg(target_os = "linux")]
#[test]
fn deep_matches_check_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_matches_check", &DeepProgram::matches(), "check");
}

#[cfg(target_os = "linux")]
#[test]
fn a_deep_recur_body_checks_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_recur_check", &DeepProgram::recur_body(), "check");
}

#[cfg(target_os = "linux")]
#[test]
fn deep_blocks_emit_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_blocks_emit", &DeepProgram::blocks(), "emit");
}

#[cfg(target_os = "linux")]
#[test]
fn deep_calls_emit_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_calls_emit", &DeepProgram::calls(), "emit");
}

#[cfg(target_os = "linux")]
#[test]
fn deep_matches_emit_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_matches_emit", &DeepProgram::matches(), "emit");
}

#[cfg(target_os = "linux")]
#[test]
fn a_deep_recur_body_emits_on_a_short_stack() {
    DeepProgram::passes_on_a_short_stack("deep_recur_emit", &DeepProgram::recur_body(), "emit");
}

#[test]
fn run_fetches_a_git_library_into_the_cache_by_commit() {
    let (sandbox, commit) = Sandbox::admitted("git_library_run").with_git_library(None);
    let run = sandbox.compiler_in("git-app/src", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "k\n");
    let checkout = sandbox
        .directory
        .join(Sandbox::CACHE_DIRECTORY)
        .join(Language::NAME)
        .join("git")
        .join(&commit);
    assert!(checkout.join("src/lib.knv").is_file());
}

#[test]
fn a_fetched_git_library_needs_no_repository_again() {
    let (sandbox, _) = Sandbox::admitted("git_library_cached").with_git_library(None);
    sandbox
        .compiler_in("git-app", &["check"])
        .assert_silent_success();
    fs::remove_dir_all(sandbox.directory.join("keymap.git"))
        .expect("the sandbox removes directories");
    let run = sandbox.compiler_in("git-app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "k\n");
}

#[test]
fn a_git_library_at_a_missing_commit_names_the_library() {
    let (sandbox, _) =
        Sandbox::admitted("git_library_missing_commit").with_git_library(Some(MISSING_COMMIT));
    let check = sandbox.compiler_in("git-app", &["check"]);
    let stderr = check.assert_exit_code(1).stderr();
    insta::assert_snapshot!(Sandbox::without_git_messages(&stderr));
    let store = sandbox
        .directory
        .join(Sandbox::CACHE_DIRECTORY)
        .join(Language::NAME)
        .join("git");
    assert_eq!(fs::read_dir(store).expect("the store exists").count(), 0);
}

#[test]
fn a_git_library_without_git_is_an_environment_error() {
    let (sandbox, _) = Sandbox::admitted("git_library_no_git").with_git_library(None);
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["check"]);
    command
        .current_dir(sandbox.directory.join("git-app"))
        .env("PATH", sandbox.directory.join("no-tools"));
    let check = Outcome::of(&mut command);
    let stderr = check.assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with("error: cannot run `git` to fetch git libraries: "),
        "{stderr}"
    );
}

#[test]
fn a_git_library_without_a_cache_directory_is_an_environment_error() {
    let (sandbox, _) = Sandbox::admitted("git_library_no_cache").with_git_library(None);
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["check"]);
    command
        .current_dir(sandbox.directory.join("git-app"))
        .env_remove(Sandbox::CACHE_HOME_VARIABLE)
        .env_remove("HOME");
    let check = Outcome::of(&mut command);
    insta::assert_snapshot!(check.assert_exit_code(2).stderr());
}

#[test]
fn fmt_with_an_unreadable_project_file_warns_that_it_cannot_read_it() {
    let sandbox = Sandbox::admitted("fmt_unreadable_project")
        .with_file(&Language::project_file_name(), "(defproject app)\n")
        .with_file("src/main.knv", LOOP_CALL);
    let project_file = sandbox.directory.join(Language::project_file_name());
    fs::set_permissions(
        &project_file,
        fs::Permissions::from_mode(Sandbox::NO_ACCESS),
    )
    .expect("the sandbox changes permissions");
    let fmt = sandbox.compiler(&["fmt", "src/main.knv"]);
    insta::assert_snapshot!(fmt.assert_exit_code(0).stderr());
}

#[test]
fn fmt_without_a_cache_directory_warns_that_git_libraries_have_no_cache() {
    let (sandbox, _) = Sandbox::admitted("fmt_git_no_cache").with_git_library(None);
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["fmt", "src/main.knv"]);
    command
        .current_dir(sandbox.directory.join("git-app"))
        .env_remove(Sandbox::CACHE_HOME_VARIABLE)
        .env_remove("HOME");
    let fmt = Outcome::of(&mut command);
    insta::assert_snapshot!(fmt.assert_exit_code(0).stderr());
}

#[test]
fn a_git_library_falls_back_to_the_cache_under_home() {
    let (sandbox, commit) = Sandbox::admitted("git_library_home_cache").with_git_library(None);
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["check"]);
    command
        .current_dir(sandbox.directory.join("git-app"))
        .env_remove(Sandbox::CACHE_HOME_VARIABLE)
        .env("HOME", sandbox.directory.join("home"));
    Outcome::of(&mut command).assert_silent_success();
    let checkout = sandbox
        .directory
        .join("home/.cache")
        .join(Language::NAME)
        .join("git")
        .join(&commit);
    assert!(checkout.is_dir());
}

#[test]
fn a_git_library_with_an_unwritable_cache_is_an_environment_error() {
    let (sandbox, _) = Sandbox::admitted("git_library_unwritable_cache").with_git_library(None);
    let cache = sandbox.directory.join(Sandbox::CACHE_DIRECTORY);
    fs::create_dir_all(&cache).expect("the sandbox accepts directories");
    fs::set_permissions(
        &cache,
        fs::Permissions::from_mode(Sandbox::UNWRITABLE_DIRECTORY),
    )
    .expect("the sandbox sets permissions");
    let check = sandbox.compiler_in("git-app", &["check"]);
    let stderr = check.assert_exit_code(2).stderr();
    fs::set_permissions(&cache, fs::Permissions::from_mode(Sandbox::EXECUTABLE))
        .expect("the sandbox sets permissions");
    assert!(stderr.starts_with("error: cannot write `"), "{stderr}");
}

#[test]
fn a_git_scheme_outside_the_allowed_list_is_refused() {
    let (sandbox, commit) = Sandbox::admitted("git_library_scheme").with_git_library(None);
    let project =
        format!("(defproject app (libraries (keymap :git \"ext::true\" :rev \"{commit}\")))\n");
    let sandbox = sandbox.with_file(
        &format!("git-app/{}", Language::project_file_name()),
        &project,
    );
    let check = sandbox.compiler_in("git-app", &["check"]);
    let stderr = check.assert_exit_code(1).stderr();
    assert!(
        stderr.starts_with("error[L0725]: cannot fetch git library `keymap`"),
        "{stderr}"
    );
    assert!(stderr.contains("not allowed"), "{stderr}");
}

#[test]
fn git_runs_with_no_prompt_the_allowed_schemes_and_batch_ssh() {
    let (sandbox, _) = Sandbox::admitted("git_library_environment").with_git_library(None);
    let stderr = sandbox
        .compiler_with_fake_git(None)
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.contains(
            "git says: fatal: prompt=0 schemes=file:git:http:https:ssh ssh=ssh -o BatchMode=yes"
        ),
        "{stderr}"
    );
}

#[test]
fn a_git_clone_that_stays_silent_stops_and_names_the_wait() {
    let (sandbox, _) = Sandbox::admitted("git_library_silent").with_git_library(None);
    let started = Instant::now();
    let check = sandbox.compiler_with_silent_git(&["check"]);
    assert!(started.elapsed() < Sandbox::INPUT_PATIENCE);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn fmt_stops_a_silent_git_clone_and_warns_once() {
    let (sandbox, _) = Sandbox::admitted("fmt_git_library_silent").with_git_library(None);
    let started = Instant::now();
    let fmt = sandbox.compiler_with_silent_git(&["fmt", "src/main.knv"]);
    assert!(started.elapsed() < Sandbox::INPUT_PATIENCE);
    let stderr = fmt.assert_exit_code(0).stderr();
    assert_eq!(
        stderr.matches("cannot load the project").count(),
        1,
        "{stderr}"
    );
    assert!(stderr.contains("git showed no progress"), "{stderr}");
}

#[test]
fn a_terminated_compiler_ends_the_children_of_its_git_clone() {
    let (sandbox, _) = Sandbox::admitted("git_library_terminated").with_git_library(None);
    let (mut compiler, pid_file) = sandbox.check_with_a_lingering_git_child();
    let lingering = Sandbox::process_written_to(&pid_file);
    Sandbox::terminate(&compiler);
    let status = compiler.wait().expect("the compiler ends");
    assert_eq!(status.signal(), Some(libc::SIGTERM));
    assert!(
        EndingProcess::with_id(lingering).ends_soon(),
        "the clone's child {lingering} still runs"
    );
}

#[test]
fn a_compiler_that_ignores_hangups_fetches_through_one() {
    let (sandbox, _) = Sandbox::admitted("git_library_ignored_hangup").with_git_library(None);
    sandbox
        .check_ignoring_hangups_from_its_git()
        .assert_silent_success();
}

#[test]
fn git_keeps_the_ssh_command_the_user_set() {
    let (sandbox, _) = Sandbox::admitted("git_library_user_ssh").with_git_library(None);
    let stderr = sandbox
        .compiler_with_fake_git(Some("ssh -p 2222"))
        .assert_exit_code(1)
        .stderr();
    assert!(stderr.contains(" ssh=ssh -p 2222"), "{stderr}");
}

#[test]
fn two_git_libraries_share_one_store() {
    let sandbox = Sandbox::admitted("git_library_two").with_fixture_tree("libraries");
    let keymap = sandbox.git_repository("keymap");
    let marks = sandbox.git_repository("marks");
    let project = format!(
        "(defproject app (libraries (keymap :git \"../keymap.git\" :rev \"{keymap}\") (marks :git \"../marks.git\" :rev \"{marks}\")))\n"
    );
    let sandbox = sandbox.with_file(
        &format!("two-git-app/{}", Language::project_file_name()),
        &project,
    );
    let run = sandbox.compiler_in("two-git-app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "k?\n");
}

#[test]
fn an_empty_cache_variable_falls_back_to_home() {
    let (sandbox, commit) = Sandbox::admitted("git_library_empty_cache").with_git_library(None);
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["check"]);
    command
        .current_dir(sandbox.directory.join("git-app"))
        .env(Sandbox::CACHE_HOME_VARIABLE, "")
        .env("HOME", sandbox.directory.join("home"));
    Outcome::of(&mut command).assert_silent_success();
    let checkout = sandbox
        .directory
        .join("home/.cache")
        .join(Language::NAME)
        .join("git")
        .join(commit);
    assert!(checkout.is_dir());
}

#[test]
fn a_git_library_lib_outside_its_checkout_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_lib_outside")
        .with_one_git_library("lib-outside", "../lib-outside.git");
    let check = sandbox.compiler_in("git-app", &["check"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_git_library_path_outside_its_checkout_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_path_outside")
        .with_one_git_library("path-outside", "../path-outside.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.starts_with("error[L0728]: library `other` names a `:path` outside its checkout"),
        "{stderr}"
    );
}

#[test]
fn a_git_library_relative_git_outside_its_checkout_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_git_outside")
        .with_one_git_library("git-outside", "../git-outside.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.starts_with("error[L0728]: library `other` names a `:git` outside its checkout"),
        "{stderr}"
    );
}

#[test]
fn a_library_inside_a_git_checkout_stays_inside_it_too() {
    let sandbox =
        Sandbox::admitted("git_library_chain").with_one_git_library("chain", "../chain.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.starts_with("error[L0728]: library `far` names a `:path` outside its checkout"),
        "{stderr}"
    );
}

#[test]
fn a_git_library_file_url_outside_its_checkout_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_file_url")
        .with_one_git_library("file-url-outside", "../file-url-outside.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.starts_with("error[L0728]: library `other` names a `:git` outside its checkout"),
        "{stderr}"
    );
}

#[test]
fn a_git_library_absolute_path_with_a_colon_is_local() {
    let sandbox = Sandbox::admitted("git_library_colon_path")
        .with_one_git_library("colon-path-outside", "../colon-path-outside.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.starts_with("error[L0728]: library `other` names a `:git` outside its checkout"),
        "{stderr}"
    );
}

#[test]
fn a_git_library_lib_through_a_symbolic_link_outside_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_linked_lib")
        .with_one_git_library("linked-lib", "../linked-lib.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr
            .starts_with("error[L0728]: library `linked-lib` names a `:lib` outside its checkout"),
        "{stderr}"
    );
}

#[test]
fn libraries_in_one_git_checkout_may_name_each_other() {
    let sandbox = Sandbox::admitted("git_library_monorepo")
        .with_one_git_library("monorepo", "../monorepo.git")
        .with_file(
            "git-app/src/main.knv",
            "(defn main ()\n  (println \"hi\"))\n",
        );
    sandbox
        .compiler_in("git-app", &["check"])
        .assert_silent_success();
}

#[test]
fn a_git_library_lib_that_climbs_past_a_missing_directory_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_lib_climb")
        .with_one_git_library("lib-climb", "../lib-climb.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.starts_with("error[L0728]: library `lib-climb` names a `:lib` outside its checkout"),
        "{stderr}"
    );
}

#[test]
fn a_git_library_may_list_another_git_library() {
    let sandbox = Sandbox::admitted("git_library_nested_git").with_fixture_tree("libraries");
    let inner = sandbox.git_repository("inner-git");
    let bundle = sandbox.directory.join("outer-git/inner.bundle");
    sandbox.git(
        "inner-git-source",
        &[
            "bundle",
            "create",
            "--quiet",
            &bundle.display().to_string(),
            "--all",
        ],
    );
    let outer_project = format!(
        "(defproject outer-git (libraries (inner-git :git \"inner.bundle\" :rev \"{inner}\")))\n"
    );
    let sandbox = sandbox.with_file(
        &format!("outer-git/{}", Language::project_file_name()),
        &outer_project,
    );
    let outer = sandbox.git_repository("outer-git");
    let project = format!(
        "(defproject app (libraries (outer-git :git \"../outer-git.git\" :rev \"{outer}\")))\n"
    );
    let sandbox = sandbox
        .with_file(
            &format!("git-app/{}", Language::project_file_name()),
            &project,
        )
        .with_file(
            "git-app/src/main.knv",
            "(use outer-git)\n\n(defn main ()\n  (println \"hi\"))\n",
        );
    let run = sandbox.compiler_in("git-app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "hi\n");
}

#[test]
fn a_module_file_linked_outside_a_git_checkout_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_linked_module").with_fixture_tree("libraries");
    let sandbox = sandbox.with_one_git_library_from_tree("linked-module", "../linked-module.git");
    let sandbox = sandbox.with_file(
        "git-app/src/main.knv",
        "(use linked-module key)\n\n(defn main ()\n  (println key))\n",
    );
    let check = sandbox.compiler_in("git-app", &["check"]);
    let stderr = check.assert_exit_code(1).stderr();
    insta::assert_snapshot!(sandbox.masked(&stderr));
}

#[test]
fn run_builds_a_program_with_a_path_crate_through_cargo() {
    let sandbox = Sandbox::admitted("crate_run").with_fixture_tree("crates");
    let run = sandbox.compiler_in("app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "42\n");
    assert!(sandbox.directory.join("app/Cargo.lock").is_file());
}

#[test]
fn a_rustc_error_in_a_crate_build_maps_to_the_source() {
    let sandbox = Sandbox::admitted("crate_wrong_call").with_fixture_tree("crates");
    let build = sandbox.compiler_in("wrong-call-app", &["build"]);
    insta::assert_snapshot!(build.assert_exit_code(1).stderr());
}

#[test]
fn a_crate_that_fails_to_build_is_named() {
    let sandbox = Sandbox::admitted("crate_broken").with_fixture_tree("crates");
    let build = sandbox.compiler_in("broken-app", &["build"]);
    let stderr = build.assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with("error: crate `broken` failed to build:"),
        "{stderr}"
    );
    assert!(stderr.contains("mismatched types"), "{stderr}");
}

#[test]
fn a_crate_cargo_cannot_resolve_prints_cargo_text() {
    let sandbox = Sandbox::admitted("crate_unresolved").with_fixture_tree("crates");
    let build = sandbox.compiler_in("unresolved-app", &["build"]);
    let stderr = build.assert_exit_code(2).stderr();
    assert!(stderr.starts_with("error: "), "{stderr}");
    assert!(stderr.contains("Cargo.toml"), "{stderr}");
}

#[test]
fn a_crate_build_without_cargo_is_an_environment_error() {
    let sandbox = Sandbox::admitted("crate_no_cargo").with_fixture_tree("crates");
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["build"]);
    command
        .current_dir(sandbox.directory.join("app"))
        .env("PATH", sandbox.directory.join("no-tools"));
    let stderr = Outcome::of(&mut command).assert_exit_code(2).stderr();
    assert!(
        stderr
            .contains("error: cannot run cargo, which builds a project with crate dependencies: "),
        "{stderr}"
    );
}

#[test]
fn eval_in_a_project_with_crates_says_it_cannot_use_them_yet() {
    let eval = Sandbox::compiler_in_fixture("crates/app", &["eval", "src/main.knv", "1"]);
    insta::assert_snapshot!(eval.assert_exit_code(1).stderr());
}

#[test]
fn repl_in_a_project_with_crates_says_it_cannot_use_them_yet() {
    let repl = Sandbox::compiler_in_fixture("crates/app", &["repl"]);
    insta::assert_snapshot!(repl.assert_exit_code(1).stderr());
}

#[test]
fn test_builds_through_cargo_with_only_the_project_crates() {
    let sandbox = Sandbox::admitted("crate_test_without_dev").with_fixture_tree("crates");
    let stdout = sandbox
        .compiler_in("app", &["test"])
        .assert_exit_code(0)
        .stdout();
    assert!(
        stdout.contains("test answers/reads-the-crate ... ok"),
        "{stdout}"
    );
}

#[test]
fn test_builds_through_cargo_with_the_crates_and_dev_crates() {
    let sandbox = Sandbox::admitted("crate_test").with_fixture_tree("crates");
    let stdout = sandbox
        .compiler_in("tested-app", &["test"])
        .assert_exit_code(0)
        .stdout();
    assert!(
        stdout.contains("test checks/matches-the-expected-value ... ok"),
        "{stdout}"
    );
    assert!(
        sandbox
            .directory
            .join("tested-app/target/knave/tested-app/test_runner/Cargo.toml")
            .is_file()
    );
}

#[test]
fn crate_requests_that_cannot_merge_are_an_error() {
    let check = Sandbox::check_fixture("crates/conflict-app");
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_program_behaves_the_same_built_by_rustc_and_by_cargo() {
    let sandbox = Sandbox::admitted("crate_compare").with_fixture_tree("crates");
    for scenario in ["overflow", "zero", "leave"] {
        for profile in [None, Some("--release")] {
            let direct = sandbox.compared_run(scenario, profile, false);
            let through_cargo = sandbox.compared_run(scenario, profile, true);
            assert_eq!(direct, through_cargo, "{scenario} {profile:?}");
        }
    }
}

#[test]
fn a_git_library_crate_path_outside_its_checkout_is_an_error() {
    let sandbox = Sandbox::admitted("git_library_crate_outside")
        .with_one_git_library("crate-outside", "../crate-outside.git");
    let stderr = sandbox
        .compiler_in("git-app", &["check"])
        .assert_exit_code(1)
        .stderr();
    assert!(
        stderr.starts_with(
            "error[L0728]: crate `answer` names a `:path` outside its library's checkout"
        ),
        "{stderr}"
    );
}

#[test]
fn a_library_crate_joins_the_program_manifest() {
    let sandbox = Sandbox::admitted("crate_from_library").with_fixture_tree("crates");
    let run = sandbox.compiler_in("library-app", &["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "42\n");
    let manifest = fs::read_to_string(
        sandbox
            .directory
            .join("library-app/target/knave/app/Cargo.toml"),
    )
    .expect("the build writes a manifest");
    let shown: Vec<String> = sandbox
        .masked(&manifest)
        .lines()
        .map(|line| match line.strip_prefix(Sandbox::BIN_NAME_PREFIX) {
            Some(_) => format!("{}<hash>\"", Sandbox::BIN_NAME_PREFIX),
            None => line.to_string(),
        })
        .collect();
    insta::assert_snapshot!(shown.join("\n"));
}

#[test]
fn an_unchanged_program_keeps_its_generated_source_file() {
    let sandbox = Sandbox::admitted("crate_unchanged_source").with_fixture_tree("crates");
    sandbox.compiler_in("app", &["build"]).assert_exit_code(0);
    let source = sandbox.directory.join("app/target/knave/app/src/main.rs");
    let first = fs::metadata(&source)
        .and_then(|metadata| metadata.modified())
        .expect("the source exists");
    sandbox.compiler_in("app", &["build"]).assert_exit_code(0);
    let second = fs::metadata(&source)
        .and_then(|metadata| metadata.modified())
        .expect("the source exists");
    assert_eq!(first, second);
}

#[test]
fn run_of_another_file_in_a_project_with_crates_builds_through_cargo() {
    let sandbox = Sandbox::admitted("crate_other_file").with_fixture_tree("crates");
    let run = sandbox.compiler_in("app", &["run", "src/tools/next.knv"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "43\n");
}

#[test]
fn run_of_a_loose_file_in_a_project_with_crates_never_runs_another_file_program() {
    let sandbox = Sandbox::with_loose_crate_programs("crate_loose_stale");
    let run = |file| sandbox.compiler_in("app/scratch", &["run", file]);
    run("answer.knv").assert_exit_code(0);
    run("next.knv").assert_exit_code(0);
    assert_eq!(run("answer.knv").assert_exit_code(0).stdout(), "42\n");
}

#[test]
fn run_of_a_loose_file_that_fails_in_rustc_after_another_build_reports_the_error() {
    let sandbox = Sandbox::with_loose_crate_programs("crate_loose_failed");
    let run = |file| sandbox.compiler_in("app/scratch", &["run", file]);
    run("dangling.knv").assert_exit_code(1);
    run("answer.knv").assert_exit_code(0);
    let rerun = run("dangling.knv");
    assert_eq!(rerun.stdout(), "");
    let stderr = rerun.assert_exit_code(1).stderr();
    assert!(stderr.starts_with("error[E0515]"), "{stderr}");
}

#[test]
fn two_copies_of_a_project_with_crates_each_run_their_own_program() {
    let sandbox = Sandbox::admitted("crate_project_copies").with_fixture_tree("crates");
    Sandbox::copy_tree(
        &sandbox.directory.join("app"),
        &sandbox.directory.join("app-copy"),
    );
    let sandbox = sandbox.with_file(
        "app-copy/src/main.knv",
        "(def answer\n  (rust \"answer::answer()\" (fn () i64)))\n\n\
         (defn main () (println (+ (answer) 1000)))\n",
    );
    let run = |project| sandbox.compiler_in(project, &["run"]);
    run("app").assert_exit_code(0);
    run("app-copy").assert_exit_code(0);
    assert_eq!(run("app").assert_exit_code(0).stdout(), "42\n");
}

#[test]
fn loose_files_in_a_project_with_crates_share_the_built_crates() {
    let sandbox = Sandbox::with_loose_crate_programs("crate_loose_shared");
    for file in ["answer.knv", "next.knv"] {
        sandbox
            .compiler_in("app/scratch", &["run", file])
            .assert_exit_code(0);
    }
    assert_eq!(sandbox.built_libraries_of("answer"), 1);
}

#[test]
fn a_missing_crate_path_resolves_from_the_project_root() {
    let sandbox = Sandbox::admitted("crate_missing_path")
        .with_fixture_tree("crates")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app (dependencies (answer :path \"../nowhere\")))\n",
        );
    let stderr = sandbox
        .compiler_in("app", &["build"])
        .assert_exit_code(2)
        .stderr();
    assert!(
        sandbox
            .masked(&stderr)
            .contains("<sandbox>/nowhere/Cargo.toml"),
        "{stderr}"
    );
}

#[test]
fn a_dependency_named_like_the_program_package_is_still_a_dependency() {
    let sandbox = Sandbox::admitted("crate_program_like_name").with_fixture_tree("crates");
    Sandbox::copy_tree(
        &sandbox.directory.join("broken"),
        &sandbox.directory.join("knave-program-broken"),
    );
    let sandbox = sandbox.with_file(
        &format!("broken-app/{}", Language::project_file_name()),
        "(defproject app (dependencies (broken :path \"../knave-program-broken\")))\n",
    );
    let stderr = sandbox
        .compiler_in("broken-app", &["build"])
        .assert_exit_code(2)
        .stderr();
    assert!(
        stderr.starts_with("error: crate `broken` failed to build:"),
        "{stderr}"
    );
}

#[test]
fn a_build_uses_the_project_cargo_lock() {
    let sandbox = Sandbox::admitted("crate_lock_in").with_fixture_tree("crates");
    sandbox.compiler_in("app", &["build"]).assert_exit_code(0);
    let lock = sandbox.directory.join("app/Cargo.lock");
    let written = fs::read_to_string(&lock).expect("the build writes a lock file");
    let older = written.replacen("version = 4", "version = 3", 1);
    fs::write(&lock, &older).expect("the sandbox accepts files");
    let entry = sandbox.directory.join("app/src/main.knv");
    let source = fs::read_to_string(&entry).expect("the entry is readable");
    fs::write(&entry, format!("{source}\n")).expect("the sandbox accepts files");
    sandbox.compiler_in("app", &["build"]).assert_exit_code(0);
    let kept = fs::read_to_string(&lock).expect("the lock file stays");
    assert!(kept.contains("version = 3"), "{kept}");
}

#[test]
fn a_dev_crate_that_cannot_merge_with_a_dependency_is_an_error() {
    let check = Sandbox::check_fixture("crates/dev-conflict-app");
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_dev_crate_that_cannot_merge_with_a_library_crate_is_an_error() {
    let check = Sandbox::check_fixture("crates/dev-library-conflict-app");
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn eval_names_the_library_that_adds_crates() {
    let eval =
        Sandbox::compiler_in_fixture("crates/library-eval-app", &["eval", "src/main.knv", "1"]);
    insta::assert_snapshot!(eval.assert_exit_code(1).stderr());
}

#[test]
fn eval_with_a_root_in_a_project_with_crates_says_it_cannot_use_them_yet() {
    let eval = Sandbox::compiler_in_fixture(
        "crates/app",
        &["eval", "--root", "src", "src/main.knv", "1"],
    );
    assert!(
        eval.assert_exit_code(1)
            .stderr()
            .starts_with("error[L0719]: `eval` cannot use crate dependencies yet")
    );
}

#[test]
fn add_writes_a_crate_with_the_version_cargo_picks_and_its_features() {
    let sandbox = Sandbox::admitted("add_crate").with_fake_registry();
    sandbox
        .compiler_with_registry(&["add", "fake-json", "--features", "derive,std"])
        .assert_silent_success();
    insta::assert_snapshot!(sandbox.project_file_text());
    sandbox.compiler(&["check"]).assert_silent_success();
}

#[test]
fn add_keeps_the_features_a_listed_crate_has() {
    let sandbox = Sandbox::admitted("add_listed_crate").with_fake_registry();
    sandbox
        .compiler_with_registry(&["add", "fake-json", "--features", "derive"])
        .assert_silent_success();
    sandbox
        .compiler_with_registry(&["add", "fake-json", "--features", "std"])
        .assert_silent_success();
    assert!(
        sandbox
            .project_file_text()
            .contains(":features (\"derive\" \"std\")")
    );
}

#[test]
fn add_of_a_crate_cargo_cannot_find_prints_cargo_text() {
    let sandbox = Sandbox::admitted("add_unknown_crate").with_fake_registry();
    let stderr = sandbox
        .compiler_with_registry(&["add", "no-such-crate"])
        .assert_exit_code(2)
        .stderr();
    assert!(
        stderr.starts_with("error: the crate `no-such-crate` could not be found"),
        "{stderr}"
    );
    assert_eq!(sandbox.project_file_text(), "(defproject demo)\n");
}

#[test]
fn add_outside_a_project_is_a_usage_error() {
    let sandbox = Sandbox::admitted("add_outside_project");
    insta::assert_snapshot!(
        sandbox
            .compiler(&["add", "fake-json"])
            .assert_exit_code(2)
            .stderr()
    );
}

#[test]
fn add_without_cargo_is_an_environment_error() {
    let sandbox = Sandbox::admitted("add_no_cargo").with_fake_registry();
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["add", "fake-json"]);
    command.env("PATH", sandbox.directory.join("no-tools"));
    let stderr = Outcome::of(&mut command).assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with("error: cannot run cargo, which finds the version of a crate to add: "),
        "{stderr}"
    );
}

#[test]
fn remove_deletes_the_entry_and_the_emptied_section() {
    let sandbox = Sandbox::admitted("remove_crate").with_fake_registry();
    sandbox
        .compiler_with_registry(&["add", "fake-json"])
        .assert_silent_success();
    sandbox
        .compiler(&["remove", "fake-json"])
        .assert_silent_success();
    assert_eq!(sandbox.project_file_text(), "(defproject demo)\n");
}

#[test]
fn add_with_dev_writes_the_crate_into_dev_dependencies() {
    let sandbox = Sandbox::admitted("add_dev_crate").with_fake_registry();
    sandbox
        .compiler_with_registry(&["add", "--dev", "fake-json", "--features", "std"])
        .assert_silent_success();
    insta::assert_snapshot!(sandbox.project_file_text());
}

#[test]
fn add_with_dev_refuses_a_path_crate_listed_in_dev_dependencies() {
    let sandbox = Sandbox::admitted("add_dev_path_crate")
        .with_fake_registry()
        .with_file(
            &Language::project_file_name(),
            "(defproject demo (dev-dependencies (fake-json :path \"../fake-json\")))\n",
        );
    let stderr = sandbox
        .compiler_with_registry(&["add", "--dev", "fake-json"])
        .assert_exit_code(2)
        .stderr();
    assert_eq!(
        stderr,
        "error: `fake-json` is listed with `:path`\nhelp: run `knave remove --dev fake-json` first to switch it to a version\n"
    );
}

#[test]
fn add_with_dev_refuses_a_path_crate_listed_in_dependencies() {
    let sandbox = Sandbox::admitted("add_dev_over_path_dependency")
        .with_fake_registry()
        .with_file(
            &Language::project_file_name(),
            "(defproject demo (dependencies (fake-json :path \"../fake-json\")))\n",
        );
    let stderr = sandbox
        .compiler_with_registry(&["add", "--dev", "fake-json"])
        .assert_exit_code(2)
        .stderr();
    assert_eq!(
        stderr,
        "error: `fake-json` is listed with `:path`\nhelp: run `knave remove fake-json` first to switch it to a version\n"
    );
}

#[test]
fn add_with_dev_keeps_the_features_of_the_dev_entry() {
    let sandbox = Sandbox::admitted("add_dev_beside_dependency")
        .with_fake_registry()
        .with_file(
            &Language::project_file_name(),
            "(defproject demo\n  (dependencies (fake-json \"1.0\"))\n  (dev-dependencies (fake-json \"1.0\" :features (\"std\"))))\n",
        );
    sandbox
        .compiler_with_registry(&["add", "--dev", "fake-json"])
        .assert_silent_success();
    insta::assert_snapshot!(sandbox.project_file_text());
}

#[test]
fn remove_of_a_crate_only_the_other_section_lists_names_that_section() {
    let sandbox = Sandbox::admitted("remove_from_other_section")
        .with_fake_registry()
        .with_file(
            &Language::project_file_name(),
            "(defproject demo (dev-dependencies (fake-json \"1.0\")))\n",
        );
    let stderr = sandbox
        .compiler(&["remove", "fake-json"])
        .assert_exit_code(2)
        .stderr();
    assert_eq!(
        stderr,
        "error: the project's `dependencies` do not list `fake-json`\nhelp: `dev-dependencies` lists it: run `knave remove --dev fake-json`\n"
    );
}

#[test]
fn remove_with_dev_of_a_crate_only_dependencies_list_names_them() {
    let sandbox = Sandbox::admitted("remove_dev_from_other_section")
        .with_fake_registry()
        .with_file(
            &Language::project_file_name(),
            "(defproject demo (dependencies (fake-json \"1.0\")))\n",
        );
    let stderr = sandbox
        .compiler(&["remove", "--dev", "fake-json"])
        .assert_exit_code(2)
        .stderr();
    assert_eq!(
        stderr,
        "error: the project's `dev-dependencies` do not list `fake-json`\nhelp: `dependencies` lists it: run `knave remove fake-json`\n"
    );
}

#[test]
fn remove_with_dev_leaves_the_dependencies_alone() {
    let sandbox = Sandbox::admitted("remove_dev_crate").with_fake_registry();
    for arguments in [
        ["add", "fake-json"].as_slice(),
        &["add", "--dev", "fake-json"],
    ] {
        sandbox
            .compiler_with_registry(arguments)
            .assert_silent_success();
    }
    sandbox
        .compiler(&["remove", "--dev", "fake-json"])
        .assert_silent_success();
    let text = sandbox.project_file_text();
    assert!(text.contains("(dependencies (fake-json"), "{text}");
    assert!(!text.contains("dev-dependencies"), "{text}");
}

#[test]
fn remove_with_dev_of_an_unlisted_crate_names_dev_dependencies() {
    let sandbox = Sandbox::admitted("remove_dev_unlisted").with_fake_registry();
    let stderr = sandbox
        .compiler(&["remove", "--dev", "fake-json"])
        .assert_exit_code(2)
        .stderr();
    assert_eq!(
        stderr,
        "error: the project's `dev-dependencies` do not list `fake-json`\n"
    );
}

#[test]
fn remove_of_a_crate_the_project_does_not_list_is_a_usage_error() {
    let sandbox = Sandbox::admitted("remove_unlisted").with_fake_registry();
    let remove = sandbox.compiler(&["remove", "fake-json"]);
    insta::assert_snapshot!(remove.assert_exit_code(2).stderr());
}

#[test]
fn add_of_a_feature_a_crate_already_has_lists_it_once() {
    let sandbox = Sandbox::admitted("add_same_feature").with_fake_registry();
    for _ in 0..2 {
        sandbox
            .compiler_with_registry(&["add", "fake-json", "--features", "derive"])
            .assert_silent_success();
    }
    assert!(
        sandbox
            .project_file_text()
            .contains(":features (\"derive\")")
    );
}

#[test]
fn add_of_a_feature_cargo_cannot_find_prints_cargo_text() {
    let sandbox = Sandbox::admitted("add_unknown_feature").with_fake_registry();
    let add = sandbox.compiler_with_registry(&["add", "fake-json", "--features", "nope"]);
    let stderr = add.assert_exit_code(2).stderr();
    assert!(stderr.contains("nope"), "{stderr}");
    assert_eq!(sandbox.project_file_text(), "(defproject demo)\n");
}

#[test]
fn remove_keeps_a_comment_before_the_entry() {
    let sandbox = Sandbox::admitted("remove_after_comment").with_fake_registry().with_file(
        &Language::project_file_name(),
        "(defproject demo\n  (dependencies ; first\n    (other \"1.0\")\n    ; json\n    (fake-json \"1.4.2\")))\n",
    );
    sandbox
        .compiler(&["remove", "fake-json"])
        .assert_silent_success();
    insta::assert_snapshot!(sandbox.project_file_text());
}

#[test]
fn add_of_a_name_that_is_not_a_crate_name_is_a_usage_error() {
    let sandbox = Sandbox::admitted("add_bad_name").with_fake_registry();
    for name in ["--path=x", "a b", "fake-json@1.4", "-quiet"] {
        let stderr = sandbox
            .compiler_with_registry(&["add", "--", name])
            .assert_exit_code(2)
            .stderr();
        assert_eq!(stderr, format!("error: `{name}` is not a crate name\n"));
    }
    assert_eq!(sandbox.project_file_text(), "(defproject demo)\n");
}

#[test]
fn add_of_a_value_that_is_not_a_feature_name_is_a_usage_error() {
    let sandbox = Sandbox::admitted("add_bad_feature").with_fake_registry();
    for feature in ["derive std", "a/b/c", "/derive", "-x", "--dry-run"] {
        let value = format!("--features={feature}");
        let add = sandbox.compiler_with_registry(&["add", "fake-json", &value]);
        assert_eq!(
            add.assert_exit_code(2).stderr(),
            format!("error: `{feature}` is not a feature name\n")
        );
    }
    sandbox
        .compiler_with_registry(&["add", "fake-json", "--features", "serde/std"])
        .assert_exit_code(2);
}

#[test]
fn add_of_a_crate_listed_with_a_path_is_a_usage_error() {
    let project = "(defproject demo (dependencies (fake-json :path \"../fake-json\")))\n";
    let sandbox = Sandbox::admitted("add_path_crate")
        .with_fake_registry()
        .with_file(&Language::project_file_name(), project);
    let add = sandbox.compiler_with_registry(&["add", "fake-json"]);
    insta::assert_snapshot!(add.assert_exit_code(2).stderr());
    assert_eq!(sandbox.project_file_text(), project);
}

#[test]
fn add_without_a_temporary_directory_is_an_environment_error() {
    let sandbox = Sandbox::admitted("add_no_temporary_directory").with_fake_registry();
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["add", "fake-json"]);
    command
        .env("CARGO_HOME", sandbox.directory.join("cargo-home"))
        .env(
            Sandbox::TEMPORARY_DIRECTORY_VARIABLE,
            sandbox.directory.join("missing"),
        );
    let stderr = Outcome::of(&mut command).assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with("error: cannot write a scratch manifest for cargo: "),
        "{stderr}"
    );
}

#[test]
fn add_to_a_project_in_a_read_only_directory_reports_the_file() {
    let sandbox = Sandbox::admitted("add_read_only_project").with_fake_registry();
    fs::set_permissions(
        &sandbox.directory,
        fs::Permissions::from_mode(Sandbox::UNWRITABLE_DIRECTORY),
    )
    .expect("the sandbox sets permissions");
    let add = sandbox.compiler_with_registry(&["add", "fake-json"]);
    fs::set_permissions(
        &sandbox.directory,
        fs::Permissions::from_mode(Sandbox::EXECUTABLE),
    )
    .expect("the sandbox sets permissions");
    let stderr = add.assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with(&format!(
            "error: cannot write `{}`: ",
            Language::project_file_name()
        )),
        "{stderr}"
    );
    assert_eq!(sandbox.project_file_text(), "(defproject demo)\n");
}

#[test]
fn add_writes_the_crate_name_cargo_wrote() {
    let sandbox = Sandbox::admitted("add_translated_name").with_fake_registry();
    sandbox
        .compiler_with_translating_cargo(&["add", "fake-json"])
        .assert_silent_success();
    assert_eq!(
        sandbox.project_file_text(),
        "(defproject demo (dependencies (fake_json \"1.0.0\")))\n"
    );
}

#[test]
fn add_refuses_a_path_crate_listed_under_the_name_cargo_wrote() {
    let project = "(defproject demo (dependencies (fake_json :path \"../fake-json\")))\n";
    let sandbox = Sandbox::admitted("add_translated_path_crate")
        .with_fake_registry()
        .with_file(&Language::project_file_name(), project);
    let stderr = sandbox
        .compiler_with_translating_cargo(&["add", "fake-json"])
        .assert_exit_code(2)
        .stderr();
    assert!(
        stderr.starts_with("error: `fake_json` is listed with `:path`"),
        "{stderr}"
    );
    assert_eq!(sandbox.project_file_text(), project);
}

#[test]
fn add_keeps_the_project_file_link_and_mode() {
    let sandbox = Sandbox::admitted("add_linked_project").with_fake_registry();
    let real = sandbox.directory.join("real-project.knv");
    fs::rename(sandbox.directory.join(Language::project_file_name()), &real)
        .expect("the sandbox renames files");
    std::os::unix::fs::symlink(
        "real-project.knv",
        sandbox.directory.join(Language::project_file_name()),
    )
    .expect("the sandbox accepts symbolic links");
    fs::set_permissions(&real, fs::Permissions::from_mode(Sandbox::PRIVATE_FILE))
        .expect("the sandbox sets permissions");
    sandbox
        .compiler_with_registry(&["add", "fake-json"])
        .assert_silent_success();
    let link = fs::symlink_metadata(sandbox.directory.join(Language::project_file_name()))
        .expect("the link stays");
    assert!(link.file_type().is_symlink());
    let mode = fs::metadata(&real)
        .expect("the file stays")
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, Sandbox::PRIVATE_FILE);
    assert!(
        fs::read_to_string(&real)
            .expect("the file is readable")
            .contains("fake-json")
    );
}

#[test]
fn add_when_cargo_writes_no_version_is_an_environment_error() {
    let sandbox = Sandbox::admitted("add_versionless").with_fake_registry();
    let add = sandbox.compiler_with_fake_cargo(Sandbox::VERSIONLESS_CARGO, &["add", "fake-json"]);
    assert_eq!(
        add.assert_exit_code(2).stderr(),
        "error: cargo added `fake-json` without a version\n"
    );
    assert_eq!(sandbox.project_file_text(), "(defproject demo)\n");
}

#[test]
fn a_crate_build_puts_cargo_output_in_the_shared_target() {
    let sandbox = Sandbox::admitted("crate_shared_target").with_fixture_tree("crates");
    sandbox.compiler_in("app", &["build"]).assert_exit_code(0);
    assert!(sandbox.shared_target().join("debug").is_dir());
    let build_directory = sandbox
        .directory
        .join("app/target")
        .join(Language::NAME)
        .join("app");
    assert!(build_directory.join("Cargo.toml").is_file());
    assert!(!build_directory.join("target").exists());
}

#[test]
fn a_user_cargo_target_dir_wins_over_the_shared_target() {
    let sandbox = Sandbox::admitted("crate_own_target").with_fixture_tree("crates");
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["build"]);
    command.current_dir(sandbox.directory.join("app")).env(
        Sandbox::CARGO_TARGET_VARIABLE,
        sandbox.directory.join("own-target"),
    );
    Outcome::of(&mut command).assert_exit_code(0);
    assert!(sandbox.directory.join("own-target/debug").is_dir());
    assert!(!sandbox.shared_target().exists());
}

#[test]
fn projects_in_deleted_directories_leave_one_program_in_the_shared_target() {
    let sandbox = Sandbox::admitted("crate_deleted_projects").with_fixture_tree("crates");
    for copy in ["first-copy", "second-copy", "third-copy"] {
        sandbox.build_in_a_copy_of_app(copy).assert_exit_code(0);
        sandbox.delete_directory(copy);
    }
    let programs = sandbox.programs_in_the_shared_target();
    assert_eq!(programs.len(), 1, "{programs:?}");
    assert_eq!(sandbox.built_libraries_of("answer"), 1);
}

#[test]
fn path_crates_in_deleted_directories_leave_the_incremental_data_of_one_build() {
    let sandbox = Sandbox::admitted("crate_deleted_path_crates");
    for copy in ["first-copy", "second-copy", "third-copy"] {
        sandbox
            .build_in_a_copy_of_the_crates(copy)
            .assert_exit_code(0);
        sandbox.delete_directory(copy);
    }
    let data = sandbox.shared_names("debug/incremental");
    assert_eq!(data.len(), 1, "{data:?}");
    assert!(data[0].starts_with("answer-"), "{data:?}");
}

#[test]
fn an_unchanged_build_keeps_the_crates_of_a_program_that_passes_the_limit_alone() {
    let sandbox = Sandbox::admitted("crate_alone_past_limit");
    let build = || {
        sandbox
            .build_in_a_copy_of_the_crates("only-copy")
            .assert_exit_code(0);
    };
    build();
    sandbox.grow_the_program_of_newest_build(11_000_000_000);
    let built = sandbox.built_crate_files();
    build();
    assert_eq!(sandbox.built_crate_files(), built);
}

#[test]
fn an_unchanged_build_of_the_older_of_two_programs_past_the_limit_keeps_its_crates() {
    let sandbox = Sandbox::admitted("crate_older_past_limit");
    let build = |copy| {
        sandbox
            .build_in_a_copy_of_the_crates(copy)
            .assert_exit_code(0);
        sandbox.grow_the_program_of_newest_build(6_000_000_000);
    };
    build("older-copy");
    let built = sandbox.built_crate_files();
    build("newer-copy");
    sandbox
        .build_in_a_copy_of_the_crates("older-copy")
        .assert_exit_code(0);
    let left = sandbox.built_crate_files();
    assert!(built.iter().all(|file| left.contains(file)), "{left:?}");
}

#[test]
fn a_user_choice_of_incremental_compilation_reaches_a_path_crate() {
    let sandbox = Sandbox::admitted("crate_incremental_choice");
    let build = |copy, arguments: &[&str], choice| {
        let environment = [(Sandbox::INCREMENTAL_VARIABLE, Path::new(choice))];
        sandbox
            .build_in_a_copy_of_the_crates_with(copy, arguments, &environment)
            .assert_exit_code(0);
    };
    build("off-copy", &["build"], "0");
    assert!(sandbox.shared_names("debug/incremental").is_empty());
    build("on-copy", &["build", "--release"], "1");
    let data = sandbox.shared_names("release/incremental");
    assert_eq!(data.len(), 1, "{data:?}");
    assert!(data[0].starts_with("answer-"), "{data:?}");
}

#[test]
fn a_cargo_config_file_makes_a_release_program_incremental_while_its_project_exists() {
    Sandbox::admitted("crate_release_config")
        .with_file(".cargo/config.toml", "[build]\nincremental = true\n")
        .assert_release_data_lives_as_long_as_its_project(&[]);
}

#[test]
fn a_cargo_profile_variable_makes_a_release_program_incremental_while_its_project_exists() {
    let environment = [("CARGO_PROFILE_RELEASE_INCREMENTAL", Path::new("true"))];
    Sandbox::admitted("crate_release_variable")
        .assert_release_data_lives_as_long_as_its_project(&environment);
}

#[test]
fn an_unchanged_build_does_not_measure_the_shared_target() {
    let sandbox = Sandbox::admitted("crate_sweep_once");
    let build = || {
        sandbox
            .build_in_a_copy_of_the_crates("copy")
            .assert_exit_code(0);
        sandbox.sweep_time()
    };
    let measured = build();
    assert_eq!(build(), measured);
}

#[test]
fn a_debug_crate_build_keeps_its_incremental_data_in_its_build_directory() {
    let sandbox = Sandbox::admitted("crate_incremental").with_fixture_tree("crates");
    sandbox.build_in_a_copy_of_app("copy").assert_exit_code(0);
    let incremental = sandbox
        .directory
        .join("copy/target")
        .join(Language::NAME)
        .join("app/incremental");
    let sessions = fs::read_dir(incremental).expect("the build is incremental");
    assert_eq!(sessions.count(), 1);
}

#[test]
fn a_crate_build_removes_the_output_that_an_earlier_version_left() {
    let sandbox = Sandbox::admitted("crate_earlier_output").with_fixture_tree("crates");
    let old_output = Sandbox::leave_old_output(&sandbox.shared_target());
    sandbox.compiler_in("app", &["build"]).assert_exit_code(0);
    let left: Vec<&PathBuf> = old_output.iter().filter(|path| path.exists()).collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn a_crate_build_removes_old_output_even_when_it_cannot_write_its_record() {
    let sandbox = Sandbox::admitted("crate_full_disk").with_fixture_tree("crates");
    let old_output = Sandbox::leave_old_output(&sandbox.shared_target());
    let records = sandbox
        .shared_target()
        .join(format!("{}-programs", Language::NAME));
    fs::write(records, "").expect("the sandbox accepts files");
    let build = sandbox.compiler_in("app", &["build"]);
    let stderr = build.assert_exit_code(2).stderr();
    assert!(
        stderr.starts_with("error: cannot record what the build uses in the shared target"),
        "{stderr}"
    );
    assert!(old_output.iter().all(|path| !path.exists()));
}

#[test]
fn an_old_dependency_with_a_build_script_stays_while_a_project_uses_it() {
    Sandbox::admitted("crate_old_build_script")
        .with_fixture_tree("crates")
        .with_file("answer/build.rs", "fn main() {}\n")
        .assert_an_old_dependency_stays();
}

#[test]
fn an_old_dependency_whose_files_have_no_hash_stays_while_a_project_uses_it() {
    let sandbox = Sandbox::admitted("crate_old_cdylib").with_fixture_tree("crates");
    let manifest = sandbox.written_file("answer/Cargo.toml");
    sandbox
        .with_file(
            "answer/Cargo.toml",
            &manifest.replace("[lib]\n", "[lib]\ncrate-type = [\"cdylib\", \"rlib\"]\n"),
        )
        .assert_an_old_dependency_stays();
}

#[test]
fn deleted_copies_leave_the_crates_of_a_live_project_with_a_cdylib() {
    Sandbox::assert_deleted_copies_leave_the_crates_of_a_live_project(Sandbox::ONLY_A_C_LIBRARY);
}

#[test]
fn deleted_copies_leave_the_crates_of_a_live_project_with_a_cdylib_and_an_rlib() {
    Sandbox::assert_deleted_copies_leave_the_crates_of_a_live_project(r#"["cdylib", "rlib"]"#);
}

#[test]
fn deleted_copies_leave_the_crates_of_a_live_project_with_a_dylib() {
    Sandbox::assert_deleted_copies_leave_the_crates_of_a_live_project(r#"["dylib"]"#);
}

#[test]
fn deleted_copies_leave_the_crates_of_a_live_project_with_a_staticlib_and_an_rlib() {
    Sandbox::assert_deleted_copies_leave_the_crates_of_a_live_project(r#"["staticlib", "rlib"]"#);
}

#[test]
fn two_live_projects_keep_the_data_of_their_own_copy_of_a_crate_without_a_hash() {
    let sandbox = Sandbox::admitted("crate_two_live");
    let copies = ["first-copy", "second-copy"];
    for copy in copies {
        sandbox.copy_the_crates_as(copy, r#"["cdylib", "rlib"]"#);
        sandbox.build_a_copy_with(copy, &["build"]);
    }
    let used = sandbox.crate_data_and_units("debug");
    assert_eq!(used.each_ref().map(Vec::len), [2, 2], "{used:?}");
    for copy in copies {
        Sandbox::age(&sandbox.shared_target(), 1);
        sandbox.build_a_copy_with(copy, &["build"]);
        assert_eq!(sandbox.crate_data_and_units("debug"), used);
    }
}

#[test]
fn a_build_that_waits_records_only_its_own_copy_of_a_crate() {
    Sandbox::admitted("crate_waits")
        .assert_a_build_that_waits_records_only_its_own_output(r#"["rlib"]"#);
}

#[test]
fn a_build_that_waits_records_only_its_own_copy_of_a_crate_without_a_hash() {
    Sandbox::admitted("crate_waits_unhashed")
        .assert_a_build_that_waits_records_only_its_own_output(r#"["cdylib", "rlib"]"#);
}

#[test]
fn a_build_that_passes_the_limit_removes_the_other_profile_of_its_project() {
    let sandbox = Sandbox::admitted("crate_other_profile");
    sandbox
        .build_in_a_copy_of_the_crates_with("copy", &["build", "--release"], &[])
        .assert_exit_code(0);
    let program = sandbox.shared_directory_named(
        "release/.fingerprint",
        &format!("{}-program-", Language::NAME),
    );
    let release_bytes = Sandbox::bytes_of(&sandbox.shared_target());
    let bytes_left = 100_000;
    fs::File::create(program.join("large-output"))
        .and_then(|file| file.set_len(10_000_000_000 - release_bytes - bytes_left))
        .expect("the sandbox accepts files");
    sandbox
        .build_in_a_copy_of_the_crates("copy")
        .assert_exit_code(0);
    assert!(!program.exists());
}

#[test]
fn a_user_cargo_build_dir_keeps_its_output_and_the_shared_target_stays_bounded() {
    let sandbox = Sandbox::admitted("crate_own_build_dir");
    let own_build = sandbox.directory.join("own-build");
    let old_output = Sandbox::leave_old_output(&own_build);
    for copy in ["first-copy", "second-copy", "third-copy"] {
        let environment = [("CARGO_BUILD_BUILD_DIR", own_build.as_path())];
        sandbox
            .build_in_a_copy_of_the_crates_with(copy, &["build"], &environment)
            .assert_exit_code(0);
        sandbox.delete_directory(copy);
    }
    assert!(old_output.iter().all(|path| path.exists()));
    sandbox.assert_a_user_build_dir_took_the_crates(&own_build);
}

#[test]
fn a_build_dir_in_a_cargo_config_file_reaches_cargo() {
    let sandbox = Sandbox::admitted("crate_config_build_dir").with_file(
        ".cargo/config.toml",
        "[build]\nbuild-dir = \"config-build\"\n",
    );
    sandbox
        .build_in_a_copy_of_the_crates("copy")
        .assert_exit_code(0);
    let config_build = sandbox.directory.join("config-build");
    sandbox.assert_a_user_build_dir_took_the_crates(&config_build);
}

#[test]
fn an_interrupted_crate_build_stops_quietly_and_records_the_crates_it_finished() {
    let sandbox = Sandbox::admitted("crate_interrupted")
        .with_fixture_tree("crates")
        .with_executable("tools/cargo", INTERRUPTED_CARGO)
        .with_executable("tools/rustfmt", PASSTHROUGH_RUSTFMT);
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["build"]);
    command
        .current_dir(sandbox.directory.join("app"))
        .env("PATH", sandbox.directory.join("tools"));
    assert_eq!(Outcome::of(&mut command).assert_exit_code(130).stderr(), "");
    let records = sandbox
        .shared_target()
        .join(format!("{}-programs", Language::NAME));
    let record = fs::read_dir(records)
        .expect("the shared target holds records")
        .next()
        .expect("the build left a record")
        .expect("the sandbox lists its entries");
    let text = fs::read_to_string(record.path()).expect("the record is readable");
    assert!(text.starts_with("aaaaaaaaaaaaaaaa\n"), "{text}");
}

#[test]
fn a_crate_build_waits_while_another_command_removes_old_output() {
    let sandbox = Sandbox::admitted("crate_during_removal").with_fixture_tree("crates");
    sandbox.compiler_in("app", &["build"]).assert_exit_code(0);
    let profile = sandbox.shared_target().join("debug");
    let held = Sandbox::CARGO_LOCKS.map(|name| {
        let lock = fs::File::create(profile.join(name)).expect("the lock file opens");
        let locked = unsafe { libc::flock(std::os::fd::AsRawFd::as_raw_fd(&lock), libc::LOCK_EX) };
        assert_eq!(locked, 0);
        lock
    });
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["build"]);
    let mut build = command
        .current_dir(sandbox.directory.join("app"))
        .stderr(Stdio::piped())
        .spawn()
        .expect("the compiler starts");
    let mut stderr = BufReader::new(build.stderr.take().expect("the standard error is piped"));
    let mut note = String::new();
    stderr
        .read_line(&mut note)
        .expect("the standard error is readable");
    assert!(note.contains("waiting for another build in"), "{note}");
    fs::remove_dir_all(profile.join(".fingerprint")).expect("the sandbox removes directories");
    fs::remove_dir_all(profile.join("deps")).expect("the sandbox removes directories");
    drop(held);
    assert!(build.wait().expect("the build ends").success());
    assert_eq!(sandbox.programs_in_the_shared_target().len(), 1);
}

#[test]
fn crate_builds_at_once_succeed_while_each_removes_old_output() {
    let sandbox = Sandbox::admitted("crate_builds_at_once").with_fixture_tree("crates");
    Sandbox::leave_old_output(&sandbox.shared_target());
    thread::scope(|scope| {
        for copy in ["first-copy", "second-copy", "third-copy", "fourth-copy"] {
            let sandbox = &sandbox;
            scope.spawn(move || {
                sandbox.build_in_a_copy_of_app(copy).assert_exit_code(0);
                sandbox.build_in_a_copy_of_app(copy).assert_exit_code(0);
                sandbox.delete_directory(copy);
            });
        }
    });
}

#[test]
fn a_crate_build_removes_nothing_from_a_user_cargo_target_dir() {
    Sandbox::admitted("crate_own_target_kept")
        .assert_a_build_keeps_old_output_in(Sandbox::CARGO_TARGET_VARIABLE);
}

#[test]
fn a_crate_build_removes_nothing_from_a_user_cargo_build_target_dir() {
    Sandbox::admitted("crate_own_build_target_kept")
        .assert_a_build_keeps_old_output_in(Sandbox::CARGO_BUILD_TARGET_VARIABLE);
}

#[test]
fn a_crate_build_waiting_on_another_build_says_so() {
    let sandbox = Sandbox::admitted("crate_waiting").with_fixture_tree("crates");
    let fake_cargo = sandbox.directory.join("waiting-bin/cargo");
    fs::create_dir_all(fake_cargo.parent().expect("the fake cargo has a directory"))
        .expect("the sandbox accepts directories");
    fs::write(&fake_cargo, Sandbox::WAITING_CARGO).expect("the sandbox accepts files");
    fs::set_permissions(&fake_cargo, fs::Permissions::from_mode(Sandbox::EXECUTABLE))
        .expect("the sandbox sets permissions");
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["build"]);
    command
        .current_dir(sandbox.directory.join("app"))
        .env("PATH", sandbox.directory.join("waiting-bin"));
    let stderr = Outcome::of(&mut command).stderr();
    let shown = sandbox.masked(&stderr);
    let expected = format!(
        "note: waiting for another build in `<sandbox>/cache/{}/target`",
        Language::NAME
    );
    assert!(shown.contains(&expected), "{shown}");
}

#[test]
fn a_user_cargo_build_target_dir_wins_over_the_shared_target() {
    let sandbox = Sandbox::admitted("crate_own_build_target").with_fixture_tree("crates");
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["build"]);
    command.current_dir(sandbox.directory.join("app")).env(
        Sandbox::CARGO_BUILD_TARGET_VARIABLE,
        sandbox.directory.join("own-target"),
    );
    Outcome::of(&mut command).assert_exit_code(0);
    assert!(sandbox.directory.join("own-target/debug").is_dir());
    assert!(!sandbox.shared_target().exists());
}

#[test]
fn a_relative_cache_variable_is_ignored() {
    let sandbox = Sandbox::admitted("crate_relative_cache").with_fixture_tree("crates");
    let mut command = sandbox.command(Path::new(Sandbox::COMPILER), &["build"]);
    command
        .current_dir(sandbox.directory.join("app"))
        .env(Sandbox::CACHE_HOME_VARIABLE, "relative-cache")
        .env("HOME", sandbox.directory.join("home"));
    Outcome::of(&mut command).assert_exit_code(0);
    let home_target = sandbox
        .directory
        .join("home/.cache")
        .join(Language::NAME)
        .join("target");
    assert!(home_target.join("debug").is_dir());
    let build_directory = sandbox
        .directory
        .join("app/target")
        .join(Language::NAME)
        .join("app");
    assert!(!build_directory.join("relative-cache").exists());
}

#[test]
fn test_calls_only_the_project_own_tests() {
    let sandbox = Sandbox::admitted("test_own_tests").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("own-tests-app", &["test"]);
    assert_eq!(
        test.assert_exit_code(0).stdout(),
        "running 1 test\ntest app/uses-double ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_of_a_module_that_asks_for_library_examples_runs_only_its_own_tests() {
    let sandbox = Sandbox::admitted("test_asks_library").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("asks-library-app", &["test"]);
    assert_eq!(
        test.assert_exit_code(0).stdout(),
        "running 1 test\ntest app/runs ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn test_checks_the_docstring_examples_of_a_library() {
    let sandbox = Sandbox::admitted("test_library_doc").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("doc-checked-app", &["test"]);
    assert!(
        test.assert_exit_code(1)
            .stderr()
            .starts_with("error[L0401]: mismatched types\n --> ../doc-checked/src/lib.knv:6:10\n")
    );
}

#[test]
fn library_examples_check_without_emitting_or_checking_the_project() {
    let sandbox = Sandbox::admitted("library_examples_emit").with_fixture_tree("libraries");
    let emit = sandbox.compiler_in("library-examples-app", &["emit"]);
    let emitted = emit.assert_exit_code(0).stdout();
    let (program, _) = emitted
        .split_once("\nmod rt {")
        .expect("the program carries the runtime");
    assert!(!emitted.contains("check_equal"), "{emitted}");
    assert!(!program.contains("|| {"), "{emitted}");
}

#[test]
fn library_examples_take_steps_in_proportion_to_the_modules_of_the_project() {
    const MODULES: usize = 200;
    const STEPS_PER_MODULE: usize = 100;
    let sandbox = Sandbox::admitted("library_examples_steps")
        .with_library_example_check_over_modules(MODULES, MODULES * STEPS_PER_MODULE);
    sandbox.compiler(&["check", "main.knv"]).assert_exit_code(0);
}

#[test]
fn project_modules_keep_the_order_of_program_modules_around_a_library() {
    let sandbox = Sandbox::admitted("module_order").with_fixture_tree("libraries");
    let run = sandbox.compiler_in("module-order-app", &["run"]);
    insta::assert_snapshot!(run.assert_exit_code(0).stdout());
}

#[test]
fn run_tests_from_a_program_main_checks_only_project_examples() {
    let sandbox = Sandbox::admitted("own_runner_check").with_fixture_tree("libraries");
    sandbox
        .compiler_in("own-runner-app", &["check"])
        .assert_exit_code(0);
}

#[test]
fn test_reports_library_and_project_example_errors_together() {
    let sandbox = Sandbox::admitted("test_example_errors").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("unbound-example-app", &["test"]);
    let stderr = test.assert_exit_code(1).stderr();
    assert!(
        stderr.contains("cannot find `absent-in-project` in this scope\n --> tests/app.knv:7:4\n"),
        "{stderr}"
    );
    assert!(
        stderr.contains(
            "cannot find `absent-in-library` in this scope\n --> ../unbound-example/src/lib.knv:6:4\n"
        ),
        "{stderr}"
    );
}

#[test]
fn test_checks_the_tests_of_a_library() {
    let sandbox = Sandbox::admitted("test_library_test").with_fixture_tree("libraries");
    let test = sandbox.compiler_in("test-checked-app", &["test"]);
    assert!(
        test.assert_exit_code(1)
            .stderr()
            .starts_with("error[L0401]: mismatched types\n --> ../test-checked/src/lib.knv:8:22\n")
    );
}

const TASK_PROJECT: &str = "(defproject chores)\n";
const CYCLE_FIRST_TASK: &str = "(use second)\n\n(deftask first () (println 1))\n";
const CYCLE_SECOND_TASK: &str = "(use first)\n\n(deftask second () (println 2))\n";
const ROOT_ENTRY_PROJECT: &str = "(defproject chores :entry \"main.knv\")\n";
const ROOT_ENTRY: &str = "(defn main () (println \"m\"))\n";
const HELPER_TASK: &str = "(export loud)\n\n(defn loud (text) (str text \"!\"))\n\n(deftask shout (who) (println (loud who)))\n";
const HELPER_TASK_TEST: &str = "(use prelude/test assert deftest)\n(use tasks/build loud)\n\n(deftest louder (assert (= (loud \"a\") \"a!\")))\n";
const TASK_MODULE: &str = "(export greeting)\n\n(defn greeting (name) (str \"hello \" name))\n\n(defn main () (println (greeting \"main\")))\n";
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
const MISNAMED_TASK: &str = "(deftask Tidy_up () (println \"x\"))\n";
const LATE_MISNAMED_TASK: &str = "(deftask tidy_up () (println \"x\"))\n";
const DOUBLE_DASHED_TASK: &str = "(deftask tidy--up () (println \"x\"))\n";
const REPEATED_TASK: &str = "(deftask where () (println \"again\"))\n";
const MISTYPED_TASK: &str = "(deftask sum (:by u16) (println (+ by \"x\")))\n";
const FLAG_BEFORE_POSITIONAL_TASK: &str = "(deftask mix (:fast u16 who) (println who))\n";
const FAILING_TASK: &str = "(deftask refuse () (err (str \"refused\")))\n";

impl Sandbox {
    fn with_tasks(test_name: &str) -> Self {
        Self::admitted(test_name)
            .with_file(&Language::project_file_name(), TASK_PROJECT)
            .with_file("src/main.knv", TASK_MODULE)
            .with_file("tasks/chores.knv", TASKS)
    }
}

#[test]
fn task_without_a_name_lists_the_tasks_with_their_parameters_and_summaries() {
    let listing = Sandbox::with_tasks("task_listing").compiler_in("src", &["task"]);
    insta::assert_snapshot!(listing.assert_exit_code(0).stdout());
}

#[test]
fn task_binds_positional_arguments_flags_and_switches() {
    let sandbox = Sandbox::with_tasks("task_arguments");
    let given = sandbox.compiler(&["task", "greet", "ana", "--loud", "--times", "3"]);
    let defaulted = sandbox.compiler(&["task", "greet", "ana"]);
    assert_eq!(
        [
            given.assert_exit_code(0).stdout(),
            defaulted.assert_exit_code(0).stdout()
        ],
        ["hello ana 3 true\n", "hello ana 1 false\n"]
    );
}

#[test]
fn task_runs_at_the_project_root_from_a_subdirectory() {
    let sandbox = Sandbox::with_tasks("task_root");
    let root = fs::canonicalize(&sandbox.directory).expect("the sandbox has a canonical path");
    let task = sandbox.compiler_in("src", &["task", "where"]);
    assert_eq!(
        task.assert_exit_code(0).stdout(),
        format!("{}\n", root.display())
    );
}

#[test]
fn task_exits_with_the_tasks_exit_code() {
    let task = Sandbox::with_tasks("task_exit_code").compiler(&["task", "leave", "7"]);
    task.assert_exit_code(7);
}

#[test]
fn task_that_returns_an_err_fails_as_main_does() {
    let task = Sandbox::with_tasks("task_err")
        .with_file("tasks/failing.knv", FAILING_TASK)
        .compiler(&["task", "refuse"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_command_line_errors_name_the_parameter_and_exit_two() {
    let sandbox = Sandbox::with_tasks("task_command_line_errors");
    let errors: Vec<String> = [
        vec!["task", "greet"],
        vec!["task", "greet", "ana", "bo"],
        vec!["task", "greet", "ana", "--shout"],
        vec!["task", "greet", "ana", "--times"],
        vec!["task", "greet", "ana", "--times", "many"],
        vec!["task", "count"],
    ]
    .iter()
    .map(|arguments| sandbox.compiler(arguments).assert_exit_code(2).stderr())
    .collect();
    insta::assert_snapshot!(errors.join("---\n"));
}

#[test]
fn task_with_an_unknown_name_suggests_the_closest_task() {
    let task = Sandbox::with_tasks("task_unknown").compiler(&["task", "gret"]);
    insta::assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn task_with_an_unknown_name_far_from_every_task_says_how_to_list_them() {
    let task = Sandbox::with_tasks("task_unknown_far").compiler(&["task", "deploy-everything"]);
    insta::assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn task_in_a_project_without_tasks_directory_is_a_usage_error() {
    let task = Sandbox::admitted("task_no_directory")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(2).stderr());
}

const LINT_TASK: &str = "(deftask lint () (println \"no problems found\"))\n";

struct ExportingProject;

impl ExportingProject {
    fn of(test_name: &str, project: &str) -> Sandbox {
        Sandbox::admitted(test_name)
            .with_file(&Language::project_file_name(), project)
            .with_file("tasks/lint.knv", LINT_TASK)
    }
}

#[test]
fn a_project_checks_the_tasks_its_section_exports() {
    let sandbox = ExportingProject::of(
        "exported_task_checks",
        "(defproject linter (exported-tasks lint))\n",
    );
    sandbox.compiler(&["check"]).assert_exit_code(0);
    let listing = sandbox.compiler(&["task"]);
    assert_eq!(listing.assert_exit_code(0).stdout(), "lint\n");
}

#[test]
fn an_exported_name_close_to_a_task_suggests_the_task() {
    let check = ExportingProject::of(
        "exported_task_misspelled",
        "(defproject linter (exported-tasks lnt))\n",
    )
    .compiler(&["check"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn an_exported_name_far_from_every_task_says_how_to_define_it() {
    let task = ExportingProject::of(
        "exported_task_far",
        "(defproject linter (exported-tasks release-everything))\n",
    )
    .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn an_exporting_project_without_tasks_reports_each_name() {
    let sandbox = Sandbox::admitted("exported_tasks_without_tasks").with_file(
        &Language::project_file_name(),
        "(defproject linter (exported-tasks lint fix))\n",
    );
    let check = sandbox.compiler(&["check"]).assert_exit_code(1).stderr();
    let task = sandbox.compiler(&["task"]).assert_exit_code(1).stderr();
    assert_eq!(check, task);
    insta::assert_snapshot!(check);
}

#[test]
fn every_missing_exported_name_is_reported_beside_the_tasks_errors() {
    let check = ExportingProject::of(
        "exported_tasks_missing_with_errors",
        "(defproject linter (exported-tasks lnt release-all))\n",
    )
    .with_file("tasks/broken.knv", MISTYPED_TASK)
    .compiler(&["check"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn lint_reports_a_missing_export() {
    let lint = ExportingProject::of(
        "lint_missing_export",
        "(defproject linter (exported-tasks lnt))\n",
    )
    .compiler(&["lint"]);
    assert!(lint.assert_exit_code(1).stderr().contains("error[L0367]"));
}

#[test]
fn task_with_a_missing_export_fails_before_it_runs() {
    let task = ExportingProject::of(
        "task_missing_export",
        "(defproject linter (exported-tasks lnt))\n",
    )
    .compiler(&["task", "lint"]);
    let task = task.assert_exit_code(1);
    assert_eq!(
        (
            task.stdout().is_empty(),
            task.stderr().contains("error[L0367]")
        ),
        (true, true)
    );
}

#[test]
fn lint_prints_the_tasks_diagnostics_beside_a_missing_export() {
    let lint = ExportingProject::of(
        "lint_tasks_beside_missing_export",
        "(defproject linter (exported-tasks lnt))\n",
    )
    .with_file(
        "tasks/spare.knv",
        "(deftask spare () (let (unused 1) (println \"spare\")))\n",
    )
    .compiler(&["lint"]);
    let stderr = lint.assert_exit_code(1).stderr();
    let codes = ["error[L0367]", "warning[L0801]"];
    assert_eq!(
        codes.map(|code| stderr.contains(code)),
        [true, true],
        "{stderr}"
    );
}

#[test]
fn task_named_by_a_missing_export_stops_at_the_export() {
    let task = ExportingProject::of(
        "task_named_by_missing_export",
        "(defproject linter (exported-tasks lnt))\n",
    )
    .compiler(&["task", "lnt"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn an_empty_exported_tasks_section_counts_as_tasks() {
    let sandbox = Sandbox::admitted("exported_tasks_empty").with_file(
        &Language::project_file_name(),
        "(defproject linter (exported-tasks))\n",
    );
    sandbox.compiler(&["check"]).assert_exit_code(0);
    let listing = sandbox.compiler(&["task"]);
    assert_eq!(listing.assert_exit_code(0).stdout(), "");
}

#[test]
fn a_tasks_file_in_an_exporting_project_is_an_absent_folder() {
    let check = Sandbox::admitted("exported_tasks_tasks_file")
        .with_file(
            &Language::project_file_name(),
            "(defproject linter (exported-tasks lint))\n",
        )
        .with_file("tasks", "not a folder\n")
        .compiler(&["check"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn lint_without_an_unwritten_entry_lints_the_tasks_alone() {
    ExportingProject::of("lint_tasks_without_entry", TASK_PROJECT)
        .compiler(&["lint"])
        .assert_exit_code(0);
}

#[test]
fn an_exported_entry_that_is_no_name_is_an_unexpected_form() {
    let check = ExportingProject::of(
        "exported_task_string",
        "(defproject linter (exported-tasks \"lint\"))\n",
    )
    .compiler(&["check"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn an_exported_name_listed_twice_is_a_duplicate_entry() {
    let check = ExportingProject::of(
        "exported_task_twice",
        "(defproject linter (exported-tasks lint lint))\n",
    )
    .compiler(&["check"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_program_that_calls_the_exported_tasks_section_is_an_error() {
    let check = Sandbox::admitted("exported_tasks_in_program")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file(
            "src/main.knv",
            "(use prelude/project-file exported-tasks)\n\n(exported-tasks lint)\n\n(defn main () (println 1))\n",
        )
        .compiler(&["check"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn check_without_an_unwritten_entry_checks_the_tasks_alone() {
    let check = ExportingProject::of("tasks_without_entry", TASK_PROJECT)
        .with_file("tasks/broken.knv", MISTYPED_TASK)
        .compiler(&["check"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn check_with_a_written_entry_that_names_no_file_stays_an_error() {
    let check = ExportingProject::of(
        "tasks_with_missing_written_entry",
        "(defproject linter :entry \"src/app.knv\")\n",
    )
    .compiler(&["check"]);
    insta::assert_snapshot!(check.assert_exit_code(2).stderr());
}

#[test]
fn check_without_an_entry_or_tasks_stays_an_error() {
    let check = Sandbox::admitted("no_entry_no_tasks")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .compiler(&["check"]);
    insta::assert_snapshot!(check.assert_exit_code(2).stderr());
}

const SHELF_PROJECT: &str = "(defproject shelf)\n";
const SHELF_LIBRARY: &str = "(export shelve)\n\n(defn shelve (count) (* 2 count))\n";
const MISTYPED_SHELF_LIBRARY: &str = "(export shelve)\n\n(defn shelve (count) (+ count \"x\"))\n";
const UNCLOSED_SHELF_LIBRARY: &str = "(export shelve)\n\n(defn shelve (count)\n";
const UNUSED_BINDING_SHELF_LIBRARY: &str =
    "(export shelve)\n\n(defn shelve (count) (let (unused 1) (* 2 count)))\n";
const UNIMPLEMENTED_TRAIT_ERROR: &str = "error[L0404]";
const MISMATCHED_TYPES_ERROR: &str = "error[L0401]";
const UNREADABLE_SOURCE: &[u8] = b"\xff\xfe";
const UNREADABLE_ENTRY: &str = "cannot read `src/main.knv`";
const SHELF_ENTRY: &str = "(defn main () (println 1))\n";
const MISTYPED_SHELF_ENTRY: &str = "(defn main () (println (+ 1 \"x\")))\n";
const SHELF_ENTRY_USING_LIBRARY: &str = "(use lib shelve)\n\n(defn main () (println (shelve 2)))\n";
const SHELF_LIBRARY_WITH_A_PRIVATE_FUNCTION: &str = "(export shelve)\n\n(defn shelve (count) (twice count))\n\n(defn twice (count) (* 2 count))\n\n(defn spare () 1)\n";
const MISTYPED_PRIVATE_SHELF_LIBRARY: &str =
    "(export shelve)\n\n(defn shelve (count) (* 2 count))\n\n(defn spare () (+ 1 \"x\"))\n";
const PRINTING_SHELF_LIBRARY: &str = "(export main)\n\n(defn main () (println 1))\n";
const TESTED_SHELF_LIBRARY: &str = "(export check-shelf)\n\n(use prelude/test assert deftest run-tests)\n\n(deftest adds (assert (= (+ 1 1) 2)))\n\n(defn check-shelf () (run-tests))\n";
const TESTED_SHELF_LIBRARY_WITH_A_MAIN: &str = "(export main)\n\n(use prelude/test assert deftest run-tests)\n\n(deftest adds (assert (= (+ 1 1) 2)))\n\n(defn main () (run-tests))\n";
const GENERIC_SHELF_LIBRARY: &str = "(export keep)\n\n(defn keep (item) item)\n";
const SHELF_TASK: &str = "(deftask stock () (println 1))\n";
const STARTER_LIBRARY: &str =
    "(export shout)\n\n(use greeting greeting)\n\n(defn shout (name) (greeting name))\n";

impl Sandbox {
    fn with_unreadable_entry(self) -> Self {
        self.with_unreadable_file("src/main.knv")
    }

    fn with_unreadable_file(self, path: &str) -> Self {
        let file = self.directory.join(path);
        fs::create_dir_all(file.parent().expect("a file has a folder"))
            .expect("the sandbox accepts directories");
        fs::write(file, UNREADABLE_SOURCE).expect("the sandbox accepts a source file");
        self
    }
}

struct LibraryProject;

impl LibraryProject {
    const SOURCE: &str = "lib.rs";
    const START_UP_CALL: &str = "restore_default_sigpipe();";

    fn of(test_name: &str, library: &str) -> Sandbox {
        Sandbox::admitted(test_name)
            .with_file(&Language::project_file_name(), SHELF_PROJECT)
            .with_file("src/lib.knv", library)
    }

    fn build_directory(root: &Path, project: &str) -> PathBuf {
        root.join("target").join(Language::NAME).join(project)
    }

    fn file_stem(project: &str) -> String {
        format!("lib{}", project.replace('-', "_"))
    }

    fn crate_directory(root: &Path, project: &str) -> PathBuf {
        Self::build_directory(root, project).join(Self::file_stem(project))
    }

    fn built_library(root: &Path, project: &str) -> PathBuf {
        Self::build_directory(root, project).join(format!("{}.rlib", Self::file_stem(project)))
    }

    fn assert_holds_only_the_panic_message(sandbox: &Sandbox) {
        sandbox.compiler(&["build"]).assert_exit_code(0);
        assert!(Self::built_library(&sandbox.directory, "shelf").is_file());
        let emitted = Self::emitted_library(&sandbox.directory, "shelf");
        assert_eq!(emitted.matches("fn panic_message(").count(), 1, "{emitted}");
        assert!(!emitted.contains("panic_hook"), "{emitted}");
        assert!(!emitted.contains("PanicReport"), "{emitted}");
    }

    fn emitted_library(root: &Path, project: &str) -> String {
        fs::read_to_string(Self::crate_directory(root, project).join(Self::SOURCE))
            .expect("the library build writes its Rust")
    }
}

struct ProjectOfTasks;

impl ProjectOfTasks {
    const NOTHING_TO_BUILD: &str = "nothing to build: the project has no entry and no library root";

    fn assert_nothing_to_build(sandbox: &Sandbox) {
        let stderr = sandbox.compiler(&["build"]).assert_exit_code(0).stderr();
        assert_eq!(
            stderr.matches(Self::NOTHING_TO_BUILD).count(),
            1,
            "{stderr}"
        );
        assert!(
            !sandbox
                .directory
                .join("target")
                .join(Language::NAME)
                .exists()
        );
    }
}

struct WrittenLib;

impl WrittenLib {
    const UNREADABLE: &str = "cannot read `src/shelf.knv`";

    fn missing(test_name: &str) -> Sandbox {
        Sandbox::admitted(test_name)
            .with_file(
                &Language::project_file_name(),
                "(defproject shelf :lib \"src/shelf.knv\")\n",
            )
            .with_file("tasks/stock.knv", SHELF_TASK)
    }
}

#[test]
fn check_and_lint_pass_in_a_library_project_that_type_checks() {
    let sandbox = LibraryProject::of("library_project_passes", SHELF_LIBRARY);
    sandbox.compiler(&["check"]).assert_exit_code(0);
    sandbox.compiler(&["lint"]).assert_exit_code(0);
}

#[test]
fn check_reports_a_type_error_in_a_library_project() {
    let check = LibraryProject::of("library_project_type_error", MISTYPED_SHELF_LIBRARY)
        .compiler(&["check"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn lint_reports_an_unused_binding_in_a_library_project() {
    let lint = LibraryProject::of(
        "library_project_unused_binding",
        UNUSED_BINDING_SHELF_LIBRARY,
    )
    .compiler(&["lint"]);
    insta::assert_snapshot!(lint.assert_exit_code(1).stderr());
}

#[test]
fn check_covers_a_library_project_root_that_the_entry_never_uses() {
    LibraryProject::of("library_project_unused_root", MISTYPED_SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY)
        .compiler(&["check"])
        .assert_exit_code(1);
}

#[test]
fn check_reports_a_library_project_root_that_the_entry_uses_once() {
    let check = LibraryProject::of("library_project_used_root", MISTYPED_SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY_USING_LIBRARY)
        .compiler(&["check"]);
    let stderr = check.assert_exit_code(1).stderr();
    assert_eq!(
        stderr.matches(UNIMPLEMENTED_TRAIT_ERROR).count(),
        1,
        "{stderr}"
    );
}

#[test]
fn check_starts_a_library_project_from_its_written_library_root() {
    let check = Sandbox::admitted("library_project_written_root")
        .with_file(
            &Language::project_file_name(),
            "(defproject shelf :lib \"src/shelf.knv\")\n",
        )
        .with_file("src/shelf.knv", MISTYPED_SHELF_LIBRARY)
        .compiler(&["check"]);
    assert!(check.assert_exit_code(1).stderr().contains("src/shelf.knv"));
}

#[test]
fn check_in_a_library_project_with_a_written_entry_that_names_no_file_stays_an_error() {
    let check = Sandbox::admitted("library_project_missing_written_entry")
        .with_file(
            &Language::project_file_name(),
            "(defproject shelf :entry \"src/app.knv\")\n",
        )
        .with_file("src/lib.knv", SHELF_LIBRARY)
        .compiler(&["check"]);
    insta::assert_snapshot!(check.assert_exit_code(2).stderr());
}

#[test]
fn build_in_a_library_project_builds_its_library_root_as_a_library_crate() {
    let sandbox = LibraryProject::of(
        "library_project_build",
        SHELF_LIBRARY_WITH_A_PRIVATE_FUNCTION,
    );
    sandbox.compiler(&["build"]).assert_exit_code(0);
    assert!(LibraryProject::built_library(&sandbox.directory, "shelf").is_file());
    let emitted = LibraryProject::emitted_library(&sandbox.directory, "shelf");
    assert!(emitted.contains("pub fn shelve("), "{emitted}");
    assert!(emitted.contains("\nfn spare()"), "{emitted}");
    assert!(!emitted.contains("fn main("), "{emitted}");
}

#[test]
fn build_in_a_library_project_builds_a_library_that_runs_its_tests() {
    let sandbox = LibraryProject::of("library_project_runs_tests", TESTED_SHELF_LIBRARY);
    LibraryProject::assert_holds_only_the_panic_message(&sandbox);
}

#[test]
fn build_in_a_library_project_builds_an_exported_main_that_runs_the_tests() {
    let sandbox = LibraryProject::of(
        "library_project_main_runs_tests",
        TESTED_SHELF_LIBRARY_WITH_A_MAIN,
    );
    LibraryProject::assert_holds_only_the_panic_message(&sandbox);
}

#[test]
fn build_reports_a_type_error_in_a_library_project_before_rustc() {
    let sandbox = LibraryProject::of("library_project_build_type_error", MISTYPED_SHELF_LIBRARY);
    let stderr = sandbox.compiler(&["build"]).assert_exit_code(1).stderr();
    assert!(stderr.contains(UNIMPLEMENTED_TRAIT_ERROR), "{stderr}");
    assert!(!LibraryProject::built_library(&sandbox.directory, "shelf").exists());
}

#[test]
fn run_in_a_library_project_says_the_library_has_no_entry_to_run() {
    let run = LibraryProject::of("library_project_run", SHELF_LIBRARY).compiler(&["run"]);
    insta::assert_snapshot!(run.assert_exit_code(2).stderr());
}

#[test]
fn build_covers_a_library_root_that_the_entry_never_uses() {
    let sandbox = LibraryProject::of("library_project_build_unused_root", MISTYPED_SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY);
    let stderr = sandbox.compiler(&["build"]).assert_exit_code(1).stderr();
    assert!(stderr.contains(UNIMPLEMENTED_TRAIT_ERROR), "{stderr}");
    let shelf = sandbox.built_program(Sandbox::project_program("shelf"));
    assert_eq!(shelf.assert_exit_code(0).stdout(), "1\n");
}

#[test]
fn build_in_a_library_project_builds_a_library_root_that_the_entry_uses() {
    let sandbox = LibraryProject::of("library_project_build_used_root", SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY_USING_LIBRARY);
    sandbox.compiler(&["build"]).assert_exit_code(0);
    assert!(LibraryProject::built_library(&sandbox.directory, "shelf").is_file());
    let shelf = sandbox.built_program(Sandbox::project_program("shelf"));
    assert_eq!(shelf.assert_exit_code(0).stdout(), "4\n");
}

#[test]
fn build_in_a_library_project_reports_an_uncalled_private_error_once() {
    let sandbox = LibraryProject::of(
        "library_project_build_uncalled_error",
        MISTYPED_PRIVATE_SHELF_LIBRARY,
    )
    .with_file("src/main.knv", SHELF_ENTRY_USING_LIBRARY);
    let stderr = sandbox.compiler(&["build"]).assert_exit_code(1).stderr();
    assert_eq!(
        stderr.matches(MISMATCHED_TYPES_ERROR).count(),
        1,
        "{stderr}"
    );
}

#[test]
fn build_in_a_library_project_reports_an_error_of_a_used_function_once() {
    let sandbox = LibraryProject::of("library_project_build_used_error", MISTYPED_SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY_USING_LIBRARY);
    let stderr = sandbox.compiler(&["build"]).assert_exit_code(1).stderr();
    assert_eq!(
        stderr.matches(UNIMPLEMENTED_TRAIT_ERROR).count(),
        1,
        "{stderr}"
    );
}

#[test]
fn build_in_a_library_project_builds_the_library_after_a_failed_entry() {
    let sandbox = LibraryProject::of("library_project_build_failed_entry", SHELF_LIBRARY)
        .with_file("src/main.knv", MISTYPED_SHELF_ENTRY);
    let stderr = sandbox.compiler(&["build"]).assert_exit_code(1).stderr();
    assert!(stderr.contains(MISMATCHED_TYPES_ERROR), "{stderr}");
    assert!(LibraryProject::built_library(&sandbox.directory, "shelf").is_file());
}

#[test]
fn build_in_a_project_named_library_leaves_both_the_binary_and_the_library() {
    let sandbox = Sandbox::admitted("library_project_named_library")
        .with_file(&Language::project_file_name(), "(defproject library)\n")
        .with_file("src/lib.knv", SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY);
    sandbox.compiler(&["build"]).assert_exit_code(0);
    assert!(LibraryProject::built_library(&sandbox.directory, "library").is_file());
    let binary = sandbox.built_program(Sandbox::project_program("library"));
    assert_eq!(binary.assert_exit_code(0).stdout(), "1\n");
}

#[test]
fn build_in_a_library_project_with_an_entry_writes_only_the_binary_to_the_output_path() {
    let sandbox = LibraryProject::of("library_project_build_entry_output", SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY);
    sandbox
        .compiler(&["build", "-o", "shelf-binary"])
        .assert_exit_code(0);
    let shelf = sandbox.built_program("shelf-binary");
    assert_eq!(shelf.assert_exit_code(0).stdout(), "1\n");
    assert!(LibraryProject::built_library(&sandbox.directory, "shelf").is_file());
}

#[test]
fn build_in_a_library_project_with_a_written_entry_that_names_no_file_stays_an_error() {
    let build = Sandbox::admitted("library_project_build_missing_written_entry")
        .with_file(
            &Language::project_file_name(),
            "(defproject shelf :entry \"src/app.knv\")\n",
        )
        .with_file("src/lib.knv", SHELF_LIBRARY)
        .compiler(&["build"]);
    assert!(
        build
            .assert_exit_code(2)
            .stderr()
            .contains("cannot read `src/app.knv`")
    );
}

#[test]
fn build_in_a_project_of_tasks_alone_has_nothing_to_build() {
    let sandbox = Sandbox::admitted("project_of_tasks_build")
        .with_file(&Language::project_file_name(), SHELF_PROJECT)
        .with_file("tasks/stock.knv", SHELF_TASK);
    ProjectOfTasks::assert_nothing_to_build(&sandbox);
}

#[test]
fn build_in_a_project_of_tasks_that_only_exports_tasks_has_nothing_to_build() {
    let sandbox = Sandbox::admitted("project_of_tasks_build_exported").with_file(
        &Language::project_file_name(),
        "(defproject shelf (exported-tasks stock))\n",
    );
    ProjectOfTasks::assert_nothing_to_build(&sandbox);
}

#[test]
fn build_in_a_project_of_tasks_reads_no_task() {
    let sandbox = Sandbox::admitted("project_of_tasks_build_broken_task")
        .with_file(&Language::project_file_name(), SHELF_PROJECT)
        .with_file("tasks/sum.knv", MISTYPED_TASK);
    ProjectOfTasks::assert_nothing_to_build(&sandbox);
}

#[test]
fn build_without_a_program_names_what_a_project_of_tasks_would_need() {
    let build = Sandbox::admitted("project_of_tasks_build_nothing")
        .with_file(&Language::project_file_name(), SHELF_PROJECT)
        .compiler(&["build"]);
    insta::assert_snapshot!(build.assert_exit_code(2).stderr());
}

#[test]
fn build_in_a_project_of_tasks_with_a_written_entry_that_names_no_file_stays_an_error() {
    let build = Sandbox::admitted("project_of_tasks_build_missing_written_entry")
        .with_file(
            &Language::project_file_name(),
            "(defproject shelf :entry \"src/app.knv\")\n",
        )
        .with_file("tasks/stock.knv", SHELF_TASK)
        .compiler(&["build"]);
    let stderr = build.assert_exit_code(2).stderr();
    assert!(stderr.contains("cannot read `src/app.knv`"), "{stderr}");
}

#[test]
fn run_in_a_project_of_tasks_says_the_project_has_no_entry_to_run() {
    let sandbox = Sandbox::admitted("project_of_tasks_run")
        .with_file(&Language::project_file_name(), SHELF_PROJECT)
        .with_file("tasks/stock.knv", SHELF_TASK);
    let run = sandbox.compiler(&["run"]);
    insta::assert_snapshot!(run.assert_exit_code(2).stderr());
    assert!(!sandbox.directory.join("target").exists());
}

#[test]
fn run_with_a_written_lib_that_names_no_file_says_the_library_has_no_entry_to_run() {
    let sandbox = WrittenLib::missing("written_lib_run");
    let run = sandbox.compiler(&["run"]);
    insta::assert_snapshot!(run.assert_exit_code(2).stderr());
    assert!(!sandbox.directory.join("target").exists());
}

#[test]
fn a_written_lib_that_names_no_file_fails_check_lint_and_build_once() {
    let sandbox = WrittenLib::missing("written_lib_missing");
    for command in ["check", "lint", "build"] {
        let stderr = sandbox.compiler(&[command]).assert_exit_code(2).stderr();
        assert_eq!(
            stderr.matches(WrittenLib::UNREADABLE).count(),
            1,
            "{command}: {stderr}"
        );
    }
}

#[test]
fn check_with_a_written_lib_that_names_no_file_still_checks_the_entry_first() {
    let check = WrittenLib::missing("written_lib_check_entry_first")
        .with_file("src/main.knv", MISTYPED_SHELF_ENTRY)
        .compiler(&["check"]);
    let stderr = check.assert_exit_code(1).stderr();
    let entry_error = stderr.find(MISMATCHED_TYPES_ERROR);
    let library_error = stderr.find(WrittenLib::UNREADABLE);
    assert!(
        entry_error.is_some() && entry_error < library_error,
        "{stderr}"
    );
}

#[test]
fn build_with_a_written_lib_that_names_no_file_still_builds_the_entry() {
    let sandbox =
        WrittenLib::missing("written_lib_build_entry").with_file("src/main.knv", SHELF_ENTRY);
    let stderr = sandbox.compiler(&["build"]).assert_exit_code(2).stderr();
    assert!(stderr.contains(WrittenLib::UNREADABLE), "{stderr}");
    let shelf = sandbox.built_program(Sandbox::project_program("shelf"));
    assert_eq!(shelf.assert_exit_code(0).stdout(), "1\n");
}

#[test]
fn check_with_a_written_entry_and_a_written_lib_that_name_no_file_reports_both() {
    let check = Sandbox::admitted("written_lib_and_entry_missing")
        .with_file(
            &Language::project_file_name(),
            "(defproject shelf :entry \"src/app.knv\" :lib \"src/shelf.knv\")\n",
        )
        .compiler(&["check"]);
    let stderr = check.assert_exit_code(2).stderr();
    let entry_error = stderr.find("cannot read `src/app.knv`");
    let library_error = stderr.find(WrittenLib::UNREADABLE);
    assert!(
        entry_error.is_some() && entry_error < library_error,
        "{stderr}"
    );
}

#[test]
fn a_new_project_made_a_library_passes_each_step_of_its_workflow() {
    let sandbox = Sandbox::admitted("library_project_workflow");
    sandbox
        .compiler(&["new", "demo-app"])
        .assert_silent_success();
    let sandbox = sandbox
        .without_file("demo-app/src/main.knv")
        .with_file("demo-app/src/lib.knv", STARTER_LIBRARY);
    for step in [&["fmt", "--check"][..], &["lint"], &["build"], &["test"]] {
        sandbox.compiler_in("demo-app", step).assert_exit_code(0);
    }
}

#[test]
fn build_of_a_library_project_emits_only_what_it_reaches_of_a_listed_library() {
    let sandbox =
        Sandbox::admitted("library_project_build_lists_a_library").with_fixture_tree("libraries");
    sandbox
        .compiler_in("shelf-library", &["build"])
        .assert_exit_code(0);
    let library = sandbox.directory.join("shelf-library");
    assert!(LibraryProject::built_library(&library, "shelf-library").is_file());
    let emitted = LibraryProject::emitted_library(&library, "shelf-library");
    assert!(emitted.contains("pub fn label<"), "{emitted}");
    assert!(emitted.contains("pub fn shout<"), "{emitted}");
}

#[test]
fn build_of_a_library_project_with_crates_copies_its_library_out_of_cargo() {
    let sandbox = Sandbox::admitted("crate_library_build").with_fixture_tree("crates");
    sandbox
        .compiler_in("answer-library", &["build"])
        .assert_exit_code(0);
    let library = sandbox.directory.join("answer-library");
    assert!(LibraryProject::built_library(&library, "answer-library").is_file());
}

#[test]
fn build_of_a_library_project_writes_the_library_to_the_output_path() {
    let sandbox = LibraryProject::of("library_project_build_output", SHELF_LIBRARY);
    sandbox
        .compiler(&["build", "-o", "shelf.rlib"])
        .assert_exit_code(0);
    assert!(sandbox.directory.join("shelf.rlib").is_file());
}

#[test]
fn build_of_a_library_project_emits_an_unpinned_export_as_a_generic_function() {
    let sandbox = LibraryProject::of("library_project_build_generic", GENERIC_SHELF_LIBRARY);
    sandbox.compiler(&["build"]).assert_exit_code(0);
    let emitted = LibraryProject::emitted_library(&sandbox.directory, "shelf");
    assert!(
        emitted.contains("pub fn keep<A>(item: A) -> A"),
        "{emitted}"
    );
}

#[test]
fn build_of_a_library_project_starts_no_function_named_main() {
    let sandbox = LibraryProject::of("library_project_build_main", PRINTING_SHELF_LIBRARY);
    sandbox.compiler(&["build"]).assert_exit_code(0);
    let emitted = LibraryProject::emitted_library(&sandbox.directory, "shelf");
    assert!(emitted.contains("pub fn main()"), "{emitted}");
    assert!(
        !emitted.contains(LibraryProject::START_UP_CALL),
        "{emitted}"
    );
    assert!(!emitted.contains("PanicReport"), "{emitted}");
}

#[test]
fn check_of_a_named_file_skips_the_library_project_root() {
    LibraryProject::of("library_project_named_file", MISTYPED_SHELF_LIBRARY)
        .with_file("src/main.knv", SHELF_ENTRY)
        .compiler(&["check", "src/main.knv"])
        .assert_exit_code(0);
}

#[test]
fn check_reads_a_library_project_root_that_is_the_entry_once() {
    let sandbox = Sandbox::admitted("library_project_root_is_entry")
        .with_file(
            &Language::project_file_name(),
            "(defproject shelf :lib \"src/main.knv\")\n",
        )
        .with_unreadable_entry();
    let check = sandbox.compiler(&["check"]);
    let check_errors = check.assert_exit_code(2).stderr();
    assert_eq!(
        check_errors.matches(UNREADABLE_ENTRY).count(),
        1,
        "{check_errors}"
    );
    let lint_errors = sandbox.compiler(&["lint"]).stderr();
    assert_eq!(
        lint_errors.matches(UNREADABLE_ENTRY).count(),
        1,
        "{lint_errors}"
    );
}

#[test]
fn lint_reads_an_unreadable_entry_once() {
    let sandbox = Sandbox::admitted("lint_unreadable_entry")
        .with_file(&Language::project_file_name(), SHELF_PROJECT)
        .with_unreadable_entry();
    for arguments in [&["lint"][..], &["lint", "src/main.knv"]] {
        let lint_errors = sandbox.compiler(arguments).assert_exit_code(2).stderr();
        assert_eq!(
            lint_errors.matches(UNREADABLE_ENTRY).count(),
            1,
            "{lint_errors}"
        );
    }
}

#[test]
fn lint_with_a_written_entry_that_names_no_file_exits_as_check_does() {
    for library in [MISTYPED_SHELF_LIBRARY, UNCLOSED_SHELF_LIBRARY] {
        let sandbox = Sandbox::admitted("lint_missing_written_entry")
            .with_file(
                &Language::project_file_name(),
                "(defproject shelf :entry \"src/app.knv\")\n",
            )
            .with_file("src/lib.knv", library);
        sandbox.compiler(&["check"]).assert_exit_code(2);
        sandbox.compiler(&["lint"]).assert_exit_code(2);
    }
}

#[test]
fn lint_exits_with_the_first_failing_program_as_check_does() {
    let sandbox = Sandbox::admitted("lint_first_failing_program")
        .with_file(&Language::project_file_name(), SHELF_PROJECT)
        .with_file("src/main.knv", MISTYPED_SHELF_ENTRY)
        .with_unreadable_file("src/lib.knv");
    sandbox.compiler(&["check"]).assert_exit_code(1);
    sandbox.compiler(&["lint"]).assert_exit_code(1);
}

const LENDING_PROJECT: &str = "(defproject lint :knave \"99.0.0\" (exported-tasks check where) (lints (unused-binding deny)))\n";
const LENT_TASKS: &str = "(deftask check (:path string \".\")
  \"Checks the files under a path.\"
  (let (unused 1) (println (str \"checking \" path))))

(deftask where () (println (working-directory)))

(deftask release () (println \"releasing\"))

(deftask noisy () (match 1 (_ (println \"first\")) (_ (println \"second\"))))

(def working-directory
  (rust \"std::env::current_dir().unwrap().display().to_string()\"
    (fn () string)))
";
const OTHER_LENDER: &str = "(defproject other (exported-tasks check))\n";
const OTHER_LENT_TASK: &str = "(deftask check () (println \"other check\"))\n";

struct LendingLibraries;

impl LendingLibraries {
    fn of(test_name: &str, app: &str) -> Sandbox {
        Sandbox::admitted(test_name)
            .with_file("lint/project.knv", LENDING_PROJECT)
            .with_file("lint/tasks/check.knv", LENT_TASKS)
            .with_file("other/project.knv", OTHER_LENDER)
            .with_file("other/tasks/check.knv", OTHER_LENT_TASK)
            .with_file("app/project.knv", app)
    }

    fn lint_only(test_name: &str) -> Sandbox {
        Self::of(
            test_name,
            "(defproject app (libraries (lint :path \"../lint\")))\n",
        )
    }

    fn both(test_name: &str) -> Sandbox {
        Self::of(
            test_name,
            "(defproject app (libraries (lint :path \"../lint\") (other :path \"../other\")))\n",
        )
    }
}

#[test]
fn a_library_task_runs_with_its_arguments_and_no_library_lint() {
    let run = LendingLibraries::lint_only("library_task_run")
        .compiler_in("app", &["task", "check", "--path", "src"]);
    let run = run.assert_exit_code(0);
    assert_eq!(
        (run.stdout(), run.stderr()),
        ("checking src\n".to_string(), String::new())
    );
}

#[test]
fn a_library_task_runs_at_the_dependents_root() {
    let sandbox = LendingLibraries::lint_only("library_task_root");
    let root = fs::canonicalize(sandbox.directory.join("app")).expect("the app resolves");
    let run = sandbox.compiler_in("app", &["task", "where"]);
    assert_eq!(
        run.assert_exit_code(0).stdout(),
        format!("{}\n", root.display())
    );
}

#[test]
fn a_library_task_builds_beside_the_dependents_program() {
    let sandbox = LendingLibraries::lint_only("library_task_build");
    sandbox
        .compiler_in("app", &["task", "check"])
        .assert_exit_code(0);
    let binary = sandbox
        .directory
        .join("app/target/knave/app/library_tasks/lint/check/check");
    assert!(binary.is_file(), "no binary at {}", binary.display());
}

#[test]
fn a_library_task_copies_the_librarys_lock_and_never_writes_it_back() {
    let lock = "# a lock file\n";
    let sandbox =
        LendingLibraries::lint_only("library_task_lock").with_file("lint/Cargo.lock", lock);
    sandbox
        .compiler_in("app", &["task", "check"])
        .assert_exit_code(0);
    let copy = sandbox
        .directory
        .join("app/target/knave/app/library_tasks/lint/Cargo.lock");
    let read = |path: &Path| fs::read_to_string(path).expect("the lock file reads");
    assert_eq!(
        [
            read(&copy),
            read(&sandbox.directory.join("lint/Cargo.lock"))
        ],
        [lock, lock]
    );
}

#[test]
fn a_librarys_task_runs_beside_the_projects_own_tasks() {
    let run = LendingLibraries::lint_only("library_task_beside_own")
        .with_file(
            "app/tasks/own.knv",
            "(deftask deploy () (println \"deploying\"))\n",
        )
        .compiler_in("app", &["task", "check"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "checking .\n");
}

#[test]
fn a_task_of_a_librarys_library_does_not_reach_the_project() {
    let task = LendingLibraries::lint_only("library_task_nested")
        .with_file(
            "deep/project.knv",
            "(defproject deep (exported-tasks dig))\n",
        )
        .with_file(
            "deep/tasks/dig.knv",
            "(deftask dig () (println \"digging\"))\n",
        )
        .with_file(
            "lint/project.knv",
            "(defproject lint (libraries (deep :path \"../deep\")) (exported-tasks check where))\n",
        )
        .compiler_in("app", &["task", "dig"]);
    insta::assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn the_listing_qualifies_a_name_the_projects_task_shadows() {
    let listing = LendingLibraries::lint_only("library_task_listing_shadowed")
        .with_file("hints/project.knv", "(defproject hints)\n")
        .with_file(
            "app/project.knv",
            "(defproject app (libraries (lint :path \"../lint\") (hints :path \"../hints\")))\n",
        )
        .with_file(
            "app/tasks/own.knv",
            "(deftask where () (println \"here\"))\n",
        )
        .compiler_in("app", &["task"]);
    insta::assert_snapshot!(listing.assert_exit_code(0).stdout());
}

#[test]
fn a_qualified_task_runs_the_librarys_task() {
    let run = LendingLibraries::both("library_task_qualified")
        .compiler_in("app", &["task", "other/check"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "other check\n");
}

#[test]
fn the_projects_own_task_shadows_a_librarys() {
    let sandbox = LendingLibraries::lint_only("library_task_shadowed").with_file(
        "app/tasks/own.knv",
        "(deftask check () (println \"own check\"))\n",
    );
    let own = sandbox.compiler_in("app", &["task", "check"]);
    let lent = sandbox.compiler_in("app", &["task", "lint/check"]);
    assert_eq!(
        [
            own.assert_exit_code(0).stdout(),
            lent.assert_exit_code(0).stdout()
        ],
        ["own check\n", "checking .\n"]
    );
}

#[test]
fn library_task_names_that_resolve_to_nothing_are_usage_errors() {
    let sandbox = LendingLibraries::both("library_task_unresolved")
        .with_file("hints/project.knv", "(defproject hints)\n")
        .with_file("keymap/project.knv", "(defproject keymap)\n")
        .with_file(
            "app/tasks/tidy.knv",
            "(deftask tidy () (println \"tidy\"))\n",
        );
    let commit = sandbox.git_repository("keymap");
    let sandbox = sandbox.with_file(
        "app/project.knv",
        &format!(
            "(defproject app (libraries (lint :path \"../lint\") (other :path \"../other\") (hints :path \"../hints\") (keymap :git \"../keymap.git\" :rev \"{commit}\")))\n"
        ),
    );
    let errors: Vec<String> = [
        "check",
        "lnt/check",
        "hints/check",
        "keymap/bind",
        "lint/release",
        "release",
        "wher",
        "lint/",
        "/check",
        "lint/check/again",
    ]
    .iter()
    .map(|name| {
        sandbox
            .compiler_in("app", &["task", name])
            .assert_exit_code(2)
            .stderr()
    })
    .collect();
    insta::assert_snapshot!(errors.join("---\n").replace(&commit, "<commit>"));
}

#[test]
fn a_task_named_after_a_library_without_exports_names_the_library_in_a_project_without_tasks() {
    let (sandbox, commit) =
        Sandbox::admitted("library_task_no_exports_no_tasks").with_git_library(None);
    let sandbox = sandbox.with_file("quiet/project.knv", "(defproject quiet)\n").with_file(
        &format!("git-app/{}", Language::project_file_name()),
        &format!(
            "(defproject app (libraries (keymap :git \"../keymap.git\" :rev \"{commit}\") (quiet :path \"../quiet\")))\n"
        ),
    );
    let errors: Vec<String> = ["keymap", "keymap/bind", "quiet", "quiet/check", "lint"]
        .iter()
        .map(|name| {
            sandbox
                .compiler_in("git-app", &["task", name])
                .assert_exit_code(2)
                .stderr()
        })
        .collect();
    insta::assert_snapshot!(errors.join("---\n").replace(&commit, "<commit>"));
}

#[test]
fn three_libraries_exporting_one_name_are_each_named() {
    let task = LendingLibraries::both("library_task_three_way")
        .with_file("third/project.knv", OTHER_LENDER.replace("other", "third").as_str())
        .with_file("third/tasks/check.knv", OTHER_LENT_TASK)
        .with_file(
            "app/project.knv",
            "(defproject app (libraries (lint :path \"../lint\") (other :path \"../other\") (third :path \"../third\")))\n",
        )
        .compiler_in("app", &["task", "check"]);
    insta::assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn a_missing_export_of_a_path_library_names_the_library() {
    let sandbox = LendingLibraries::lint_only("library_missing_export_path").with_file(
        "lint/project.knv",
        "(defproject lint (exported-tasks chek check))\n",
    );
    let task = sandbox.compiler_in("app", &["task", "lint/check"]);
    let stderr = task.assert_exit_code(1).stderr();
    insta::assert_snapshot!(sandbox.masked(&stderr));
}

#[test]
fn a_missing_export_of_a_git_library_asks_for_another_commit() {
    let sandbox = Sandbox::admitted("library_missing_export_git")
        .with_file(
            "lint/project.knv",
            "(defproject lint (exported-tasks chek check))\n",
        )
        .with_file("lint/tasks/check.knv", LENT_TASKS);
    let commit = sandbox.git_repository("lint");
    let sandbox = sandbox.with_file(
        "app/project.knv",
        &format!("(defproject app (libraries (lint :git \"../lint.git\" :rev \"{commit}\")))\n"),
    );
    let task = sandbox.compiler_in("app", &["task", "lint/check"]);
    let stderr = task.assert_exit_code(1).stderr();
    insta::assert_snapshot!(sandbox.masked(&stderr).replace(&commit, "<commit>"));
}

#[test]
fn the_listing_shows_each_lending_library_as_a_block() {
    let sandbox = LendingLibraries::both("library_task_listing").with_file(
        "app/tasks/own.knv",
        "(deftask deploy () \"Deploys the app.\" (println \"deploying\"))\n",
    );
    let listing = sandbox.compiler_in("app", &["task"]);
    insta::assert_snapshot!(listing.assert_exit_code(0).stdout());
}

#[test]
fn the_listing_without_own_tasks_starts_with_the_first_block() {
    let listing =
        LendingLibraries::lint_only("library_task_listing_alone").compiler_in("app", &["task"]);
    insta::assert_snapshot!(listing.assert_exit_code(0).stdout());
}

#[test]
fn a_failing_library_drops_its_block_and_fails_the_listing() {
    let sandbox = LendingLibraries::both("library_task_listing_failure").with_file(
        "other/project.knv",
        "(defproject other (exported-tasks chek))\n",
    );
    let listing = sandbox.compiler_in("app", &["task"]);
    let listing = listing.assert_exit_code(1);
    assert_eq!(
        (listing.stdout(), listing.stderr().contains("error[L0367]")),
        (
            "lint\n  check [--path .]  Checks the files under a path.\n  where\n".to_string(),
            true
        )
    );
}

#[test]
fn check_and_lint_check_each_lending_librarys_tasks() {
    let sandbox = LendingLibraries::both("library_task_check")
        .with_file(
            "other/project.knv",
            "(defproject other (exported-tasks chek))\n",
        )
        .with_file("app/src/main.knv", "(defn main () (println \"app\"))\n");
    let check = sandbox.compiler_in("app", &["check"]);
    let lint = sandbox.compiler_in("app", &["lint"]);
    let check = check.assert_exit_code(1).stderr();
    let lint = lint.assert_exit_code(1).stderr();
    assert_eq!(check, lint);
    assert!(
        check.contains("note: library `other` exports this name"),
        "{check}"
    );
}

#[test]
fn check_of_a_task_file_skips_lenders() {
    LendingLibraries::both("library_task_check_of_a_file")
        .with_file(
            "other/project.knv",
            "(defproject other (exported-tasks chek))\n",
        )
        .with_file(
            "app/tasks/own.knv",
            "(deftask deploy () (println \"deploying\"))\n",
        )
        .compiler_in("app", &["check", "tasks/own.knv"])
        .assert_exit_code(0);
}

#[test]
fn check_applies_no_lending_librarys_lint_levels() {
    LendingLibraries::lint_only("library_task_check_levels")
        .with_file("app/src/main.knv", "(defn main () (println \"app\"))\n")
        .compiler_in("app", &["check"])
        .assert_exit_code(0);
}

#[test]
fn a_linter_library_lints_a_dependent_that_has_no_tasks() {
    let sandbox = Sandbox::admitted("ledelint_like")
        .with_file(
            "linter/project.knv",
            "(defproject linter (exported-tasks linter))\n",
        )
        .with_file(
            "linter/tasks/linter.knv",
            "(deftask linter (:path string \".\")
  \"Counts the Knave files under a path.\"
  (println (str \"linted \" path)))
",
        )
        .with_file(
            "shop/project.knv",
            "(defproject shop (libraries (linter :path \"../linter\")))\n",
        )
        .with_file("shop/src/main.knv", "(defn main () (println \"shop\"))\n");
    let listing = sandbox.compiler_in("shop", &["task"]);
    let run = sandbox.compiler_in("shop/src", &["task", "linter", "--path", "src"]);
    assert_eq!(
        [
            listing.assert_exit_code(0).stdout(),
            run.assert_exit_code(0).stdout()
        ],
        [
            "linter\n  linter [--path .]  Counts the Knave files under a path.\n",
            "linted src\n"
        ]
    );
}

#[test]
fn a_git_librarys_task_program_keeps_its_checkout_bounds() {
    let sandbox = Sandbox::admitted("library_task_linked_module")
        .with_file("outside/secret.knv", "not = a module of the library\n")
        .with_file(
            "leaky-source/project.knv",
            "(defproject leaky (exported-tasks peek))\n",
        )
        .with_file(
            "leaky-source/tasks/peek.knv",
            "(use secret)\n\n(deftask peek () (println \"peeking\"))\n",
        );
    fs::create_dir_all(sandbox.directory.join("leaky-source/src"))
        .expect("the sandbox is writable");
    std::os::unix::fs::symlink(
        sandbox.directory.join("outside/secret.knv"),
        sandbox.directory.join("leaky-source/src/secret.knv"),
    )
    .expect("the sandbox accepts symbolic links");
    sandbox.git("leaky-source", &["init", "--quiet"]);
    sandbox.git("leaky-source", &["add", "--all"]);
    sandbox.git(
        "leaky-source",
        &["commit", "--quiet", "--message", "Add the library"],
    );
    let commit = sandbox.git("leaky-source", &["rev-parse", "HEAD"]);
    sandbox.git(
        ".",
        &["clone", "--quiet", "--bare", "leaky-source", "leaky.git"],
    );
    let sandbox = sandbox
        .with_file(
            "app/project.knv",
            &format!(
                "(defproject app (libraries (leaky :git \"../leaky.git\" :rev \"{commit}\")))\n"
            ),
        )
        .with_file("app/src/main.knv", "(defn main () (println \"app\"))\n");
    let check = sandbox.compiler_in("app", &["check"]);
    let stderr = check.assert_exit_code(1).stderr();
    assert!(!stderr.contains("not = a module"), "{stderr}");
    insta::assert_snapshot!(sandbox.masked(&stderr).replace(&commit, "<commit>"));
}

#[test]
fn an_error_in_a_module_shared_with_a_librarys_task_prints_once() {
    let check = LendingLibraries::lint_only("library_task_shared_error")
        .with_file("lint/src/util.knv", "(export suffix)\n\n(def suffix (+ 1 \" done\"))\n")
        .with_file(
            "lint/tasks/check.knv",
            "(use util suffix)\n\n(deftask check () (println suffix))\n\n(deftask where () (println \"here\"))\n",
        )
        .with_file(
            "app/src/main.knv",
            "(use lint/util suffix)\n\n(defn main () (println suffix))\n",
        )
        .compiler_in("app", &["check"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn a_project_without_tasks_or_lending_libraries_is_a_usage_error() {
    let task = Sandbox::admitted("task_no_tasks_no_lenders")
        .with_file("hints/project.knv", "(defproject hints)\n")
        .with_file(
            "app/project.knv",
            "(defproject app (libraries (hints :path \"../hints\")))\n",
        )
        .compiler_in("app", &["task", "check"]);
    insta::assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn task_outside_a_project_is_a_usage_error() {
    let task = Sandbox::admitted("task_outside_project").compiler(&["task", "greet"]);
    insta::assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn task_with_a_name_that_is_not_kebab_case_is_an_error() {
    let task = Sandbox::with_tasks("task_misnamed")
        .with_file("tasks/misnamed.knv", MISNAMED_TASK)
        .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_defined_twice_is_an_error() {
    let task = Sandbox::with_tasks("task_repeated")
        .with_file("tasks/repeated.knv", REPEATED_TASK)
        .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_modules_that_import_each_other_name_the_tasks_entry_in_the_cycle() {
    let task = Sandbox::with_tasks("task_cycle")
        .with_file("tasks/first.knv", CYCLE_FIRST_TASK)
        .with_file("tasks/second.knv", CYCLE_SECOND_TASK)
        .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn test_can_use_a_task_module_beside_a_root_entry() {
    let sandbox = Sandbox::admitted("test_task_helper")
        .with_file(&Language::project_file_name(), ROOT_ENTRY_PROJECT)
        .with_file("main.knv", ROOT_ENTRY)
        .with_file("tasks/build.knv", HELPER_TASK)
        .with_file("tests/build_test.knv", HELPER_TASK_TEST);
    let test = sandbox.compiler(&["test"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest tests/build_test/louder ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn check_without_a_file_checks_every_task() {
    let sandbox = Sandbox::with_tasks("check_tasks");
    let clean = sandbox.compiler(&["check"]);
    clean.assert_exit_code(0);
    let mistyped = sandbox
        .with_file("tasks/mistyped.knv", MISTYPED_TASK)
        .compiler(&["check"]);
    insta::assert_snapshot!(mistyped.assert_exit_code(1).stderr());
}

#[test]
fn check_of_a_named_file_skips_the_project_tasks() {
    let check = Sandbox::with_tasks("check_named_file_skips_tasks")
        .with_file("tasks/mistyped.knv", MISTYPED_TASK)
        .compiler(&["check", "src/main.knv"]);
    check.assert_exit_code(0);
}

#[test]
fn check_of_a_task_file_resolves_use_from_the_source_root() {
    let check = Sandbox::with_tasks("check_task_file").compiler(&["check", "tasks/chores.knv"]);
    check.assert_exit_code(0);
}

const CRATE_TASK: &str = "(def answer
  (rust \"answer::answer()\" (fn () i64)))

(deftask show (:offset i64 2)
  (println (+ (answer) offset)))
";

#[test]
fn task_in_a_project_with_crates_builds_through_cargo_beside_the_program() {
    let sandbox = Sandbox::admitted("crate_task")
        .with_fixture_tree("crates")
        .with_file("app/tasks/show.knv", CRATE_TASK);
    let task = sandbox.compiler_in("app", &["task", "show"]);
    let run = sandbox.compiler_in("app", &["run"]);
    assert_eq!(
        [
            task.assert_exit_code(0).stdout(),
            run.assert_exit_code(0).stdout()
        ],
        ["44\n", "42\n"]
    );
}

#[test]
fn task_with_an_unknown_name_in_a_project_with_no_tasks_says_none_is_defined() {
    let task = Sandbox::admitted("task_none_defined")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/notes.knv", "(def note 1)\n")
        .compiler(&["task", "greet"]);
    insta::assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn check_without_a_file_in_a_project_without_tasks_checks_the_entry() {
    let check = Sandbox::admitted("check_no_tasks_directory")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .compiler(&["check"]);
    check.assert_silent_success();
}

#[test]
fn task_list_ends_each_line_and_prints_nothing_without_tasks() {
    let listing = Sandbox::with_tasks("task_listing_lines").compiler(&["task"]);
    let empty = Sandbox::admitted("task_listing_empty")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/notes.knv", "(def note 1)\n")
        .compiler(&["task"]);
    assert_eq!(
        [
            listing.assert_exit_code(0).stdout().lines().count(),
            empty.assert_exit_code(0).stdout().len()
        ],
        [6, 0]
    );
    assert!(
        listing
            .stdout()
            .ends_with("Prints the working directory.\n")
    );
}

#[test]
fn task_flag_takes_a_string_or_true_default() {
    let sandbox = Sandbox::with_tasks("task_true_default");
    let defaulted = sandbox.compiler(&["task", "clean-up2"]);
    let given = sandbox.compiler(&[
        "task",
        "clean-up2",
        "--label",
        "kitchen",
        "--shown",
        "false",
    ]);
    assert_eq!(
        [
            defaulted.assert_exit_code(0).stdout(),
            given.assert_exit_code(0).stdout()
        ],
        ["none true\n", "kitchen false\n"]
    );
}

#[test]
fn task_name_breaks_kebab_case_after_its_first_letter() {
    let sandbox = Sandbox::with_tasks("task_late_misnamed");
    let underscored = sandbox
        .with_file("tasks/misnamed.knv", LATE_MISNAMED_TASK)
        .compiler(&["task"]);
    let sandbox = Sandbox::with_tasks("task_double_dashed");
    let double_dashed = sandbox
        .with_file("tasks/misnamed.knv", DOUBLE_DASHED_TASK)
        .compiler(&["task"]);
    assert_eq!(
        [
            underscored.assert_exit_code(1).stderr().lines().next(),
            double_dashed.assert_exit_code(1).stderr().lines().next()
        ],
        [
            Some("error[L0357]: task name `tidy_up` is not kebab-case"),
            Some("error[L0357]: task name `tidy--up` is not kebab-case")
        ]
    );
}

#[test]
fn task_flag_without_type_or_default_is_required_beside_a_defaulted_flag() {
    let sandbox = Sandbox::with_tasks("task_flat_flags");
    let painted = sandbox.compiler(&["task", "paint", "--color", "teal"]);
    let missing = sandbox.compiler(&["task", "paint", "--coats", "3"]);
    assert_eq!(
        [
            painted.assert_exit_code(0).stdout(),
            missing.assert_exit_code(2).stderr()
        ],
        [
            "teal 3\n",
            "error: task `paint` needs `--color`\nusage: paint --color <color> [--coats 2]\n"
        ]
    );
}

#[test]
fn task_positional_parameter_after_a_flag_is_an_error() {
    let task = Sandbox::with_tasks("task_flag_before_positional")
        .with_file("tasks/mix.knv", FLAG_BEFORE_POSITIONAL_TASK)
        .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

const INFERRED_TASKS: &str = "(defn double ((port u16)) (* port 2))

(defn square (x) (* x x))

(deftask pinned (port) (println (double port)))

(deftask hail (who) (println who))

(deftask area (side) (println (square side)))
";
const SIGNATURE_LOOKUP: &str = "(use prelude/task task-signature)

(deftask known ((port u16) :times 2 :quiet false) (println port times quiet))

(deftask open (who) (println who))
";
const OPEN_LOCAL: &str = "(defn main ()\n  (local x (parse \"1\"))\n  (println \"ok\"))\n";

#[test]
fn task_parameter_that_nothing_fixes_takes_a_string() {
    let task = Sandbox::with_tasks("task_open_parameter")
        .with_file("tasks/inferred.knv", INFERRED_TASKS)
        .compiler(&["task", "hail", "ana"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "ana\n");
}

#[test]
fn task_parameter_keeps_the_type_inference_gives_it() {
    let sandbox = Sandbox::with_tasks("task_pinned_parameter")
        .with_file("tasks/inferred.knv", INFERRED_TASKS);
    let doubled = sandbox.compiler(&["task", "pinned", "21"]);
    let too_big = sandbox.compiler(&["task", "pinned", "70000"]);
    assert_eq!(
        [
            doubled.assert_exit_code(0).stdout(),
            too_big.assert_exit_code(2).stderr()
        ],
        [
            "42\n",
            "error: task `pinned` cannot read `70000` as `<port>`\n"
        ]
    );
}

#[test]
fn task_parameter_whose_body_needs_more_than_a_string_is_a_type_error() {
    let task = Sandbox::with_tasks("task_bound_string")
        .with_file("tasks/inferred.knv", INFERRED_TASKS)
        .compiler(&["task", "area", "3"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_signature_shows_each_task_type_as_inferred() {
    let sandbox =
        Sandbox::with_tasks("task_signature").with_file("tasks/lookup.knv", SIGNATURE_LOOKUP);
    let known = sandbox.compiler(&["eval", "tasks/lookup.knv", "(task-signature \"known\")"]);
    let open = sandbox.compiler(&["eval", "tasks/lookup.knv", "(task-signature \"open\")"]);
    insta::assert_snapshot!(format!(
        "{}{}",
        known.assert_exit_code(0).stdout(),
        open.assert_exit_code(0).stdout()
    ));
}

#[test]
fn check_keeps_an_open_local_outside_tasks_an_error() {
    let check = Sandbox::admitted("open_local")
        .with_file("open.knv", OPEN_LOCAL)
        .compiler(&["check", "open.knv"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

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
const STRAY_TASK_MODULE: &str = "(export x)\n\n(def x 1)\n\n(deftask sneaky () (println \"s\"))\n";
const STRAY_TASK_USER: &str = "(use stray x)\n\n(deftask t () (println x))\n";
const SHARED_BROKEN: &str = "(export helper)\n\n(defn helper () (println (+ 1 \"x\")))\n";

impl Sandbox {
    fn with_one_task(test_name: &str, task: &str) -> Self {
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
}

#[test]
fn task_errors_point_at_the_parameter_or_the_task_never_at_generated_code() {
    let reports: Vec<String> = ["total", "hi", "add", "docless", "d", "area"]
        .iter()
        .map(|task| {
            Sandbox::with_one_task(&format!("task_located_{task}"), task)
                .compiler(&["task", task])
                .assert_exit_code(1)
                .stderr()
        })
        .collect();
    assert!(reports.iter().all(|report| !report.contains("<task")));
    insta::assert_snapshot!(reports.join("---\n"));
}

#[test]
fn task_string_parameter_reaches_a_user_trait_that_string_implements() {
    let task =
        Sandbox::with_one_task("task_user_trait", "shout").compiler(&["task", "shout", "ana"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "ana!\n");
}

#[test]
fn task_open_parameter_that_the_task_borrows_takes_a_string() {
    let task =
        Sandbox::with_one_task("task_borrowed_open", "echo").compiler(&["task", "echo", "bo"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "bo\nbo\n");
}

#[test]
fn task_open_parameter_that_the_task_changes_takes_a_string() {
    let task =
        Sandbox::with_one_task("task_changed_open", "cheer").compiler(&["task", "cheer", "bo"]);
    let report = task.assert_exit_code(1).stderr();
    assert!(
        report.contains("L0514") && !report.contains("L0407"),
        "{report}"
    );
}

#[test]
fn task_open_parameter_beside_a_defaulted_flag_keeps_the_flag_a_number() {
    let task = Sandbox::with_one_task("task_open_beside_default", "mixed")
        .compiler(&["task", "mixed", "bo", "--times", "3"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "bo 4\n");
}

#[test]
fn check_without_a_file_rejects_what_task_rejects() {
    let check = Sandbox::with_one_task("check_rejects_task", "add").compiler(&["check"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn check_without_a_file_reports_an_error_shared_by_entry_and_task_once() {
    let check = Sandbox::admitted("check_shared_error")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/shared.knv", SHARED_BROKEN)
        .with_file(
            "src/main.knv",
            "(use shared helper)\n\n(defn main () (helper))\n",
        )
        .with_file(
            "tasks/t.knv",
            "(use shared helper)\n\n(deftask t () (helper))\n",
        )
        .compiler(&["check"]);
    assert_eq!(
        check
            .assert_exit_code(1)
            .stderr()
            .matches("mismatched types")
            .count(),
        1
    );
}

#[test]
fn task_cannot_reach_tests_when_the_entry_sits_at_the_root() {
    let sandbox = Sandbox::admitted("task_root_entry")
        .with_file(
            &Language::project_file_name(),
            "(defproject rootreach :entry \"main.knv\")\n",
        )
        .with_file(
            "main.knv",
            "(export shout)\n\n(def shout \"hey\")\n\n(defn main () (println shout))\n",
        )
        .with_file(
            "tests/support.knv",
            "(export helper)\n\n(defn helper () (println \"t\"))\n",
        )
        .with_file(
            "tasks/u.knv",
            "(use main shout)\n\n(deftask u () (println shout))\n",
        );
    let root_module = sandbox.compiler(&["task", "u"]);
    let tests_module = sandbox
        .with_file(
            "tasks/t.knv",
            "(use tests/support helper)\n\n(deftask t () (helper))\n",
        )
        .compiler(&["task", "t"]);
    assert_eq!(root_module.assert_exit_code(0).stdout(), "hey\n");
    insta::assert_snapshot!(tests_module.assert_exit_code(1).stderr());
}

#[test]
fn task_parses_flag_shapes_the_way_command_lines_write_them() {
    let sandbox = Sandbox::with_tasks("task_flag_shapes");
    let outcomes: Vec<String> = [
        vec!["task", "greet", "ana", "--times=3"],
        vec!["task", "greet", "ana", "--loud=true"],
        vec!["task", "greet", "--", "--ana"],
        vec!["task", "greet", "ana", "--times", "1", "--times", "2"],
        vec!["task", "greet", "--help"],
    ]
    .iter()
    .map(|arguments| {
        let outcome = sandbox.compiler(arguments);
        format!(
            "{:?}\n{}{}",
            outcome.output.status.code(),
            outcome.stdout(),
            outcome.stderr()
        )
    })
    .collect();
    insta::assert_snapshot!(outcomes.join("---\n"));
}

#[test]
fn task_refuses_a_task_file_that_takes_a_library_module_path() {
    let sandbox = Sandbox::admitted("task_library_module_paths")
        .with_fixture_tree("libraries")
        .with_file(
            "tested-app/tasks/hints.knv",
            "(deftask from-hints () (println \"ran\"))\n",
        );
    let task = sandbox.compiler_in("tested-app", &["task"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn check_of_a_task_file_reports_a_task_defined_twice() {
    let check = Sandbox::with_tasks("check_task_file_duplicate")
        .with_file(
            "tasks/twice.knv",
            "(deftask serve () (println \"a\"))\n(deftask serve () (println \"b\"))\n",
        )
        .compiler(&["check", "tasks/twice.knv"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn lint_of_a_task_file_reports_a_task_defined_twice() {
    let lint = Sandbox::with_tasks("lint_task_file_duplicate")
        .with_file(
            "tasks/twice.knv",
            "(deftask serve () (println \"a\"))\n(deftask serve () (println \"b\"))\n",
        )
        .compiler(&["lint", "tasks/twice.knv"]);
    lint.assert_exit_code(1);
    assert!(lint.stderr().contains("error[L0356]"), "{}", lint.stderr());
}

#[test]
fn check_refuses_a_task_file_that_takes_a_library_module_path() {
    let sandbox = Sandbox::admitted("check_task_library_module_paths")
        .with_fixture_tree("libraries")
        .with_file(
            "tested-app/tasks/hints.knv",
            "(deftask from-hints () (println \"ran\"))\n",
        );
    let check = sandbox.compiler_in("tested-app", &["check"]);
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn task_refuses_a_task_file_that_takes_a_compiler_module_path() {
    let task = Sandbox::with_tasks("task_compiler_module_paths")
        .with_file(
            "tasks/kernel.knv",
            "(deftask from-kernel () (println \"ran\"))\n",
        )
        .with_file(
            "tasks/prelude.knv",
            "(deftask from-prelude () (println \"ran\"))\n",
        )
        .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_deftask_outside_tasks_is_an_error_at_the_form() {
    let task = Sandbox::with_tasks("task_stray")
        .with_file("src/stray.knv", STRAY_TASK_MODULE)
        .with_file("tasks/stray-user.knv", STRAY_TASK_USER)
        .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_without_tasks_directory_names_it_relative_from_a_subdirectory() {
    let task = Sandbox::admitted("task_no_directory_subdirectory")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .compiler_in("src", &["task"]);
    insta::assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn task_file_needs_no_import_of_deftask() {
    let task = Sandbox::admitted("task_no_import")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/plain.knv",
            "(deftask plain () (println \"plain\"))\n",
        )
        .compiler(&["task", "plain"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "plain\n");
}

const OWN_DEFINE_TASK: &str = "(defn define-task (x) (+ x 1))

(deftask one () (println (define-task 1)))

(deftask two () (println (define-task 2)))
";

#[test]
fn task_expansion_leaves_the_name_define_task_to_the_program() {
    let sandbox = Sandbox::admitted("task_own_define_task")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/own.knv", OWN_DEFINE_TASK);
    let own = sandbox.compiler(&["task", "two"]);
    let unbound = sandbox
        .with_file(
            "tasks/bare.knv",
            "(deftask three () (println (define-task 3)))\n",
        )
        .compiler(&["task", "three"]);
    assert_eq!(own.assert_exit_code(0).stdout(), "3\n");
    assert!(
        unbound
            .assert_exit_code(1)
            .stderr()
            .starts_with("error[L0201]: cannot find `define-task` in this scope")
    );
}

#[test]
fn emitted_task_program() {
    let sandbox = Sandbox::with_tasks("emitted_task_program");
    sandbox
        .compiler(&["task", "greet", "ana"])
        .assert_exit_code(0);
    let program = sandbox.contents("target/knave/chores/tasks/greet/main.rs");
    insta::assert_snapshot!(program);
}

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
    fn with_parameter_tasks(test_name: &str) -> Self {
        Self::admitted(test_name)
            .with_file(&Language::project_file_name(), TASK_PROJECT)
            .with_file("src/main.knv", TASK_MODULE)
            .with_file("tasks/round.knv", PARAMETER_TASKS)
    }
}

#[test]
fn task_open_parameter_beside_a_display_only_defaulted_flag_keeps_its_default_type() {
    let task =
        Sandbox::with_parameter_tasks("task_display_default").compiler(&["task", "shown", "bo"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "bo 2\n");
}

#[test]
fn task_open_parameter_beside_a_concrete_parameter_leaves_the_concrete_one_alone() {
    let task = Sandbox::with_parameter_tasks("task_concrete_beside_open")
        .compiler(&["task", "doubled", "bo", "21"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "bo 42\n");
}

#[test]
fn task_name_may_hold_a_word_that_starts_with_a_digit() {
    let task = Sandbox::with_parameter_tasks("task_digit_word").compiler(&["task", "build-2024"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "built\n");
}

#[test]
fn check_without_a_file_accepts_a_task_that_only_fails() {
    let sandbox = Sandbox::with_parameter_tasks("check_only_fails");
    sandbox.compiler(&["check"]).assert_exit_code(0);
    let task = sandbox.compiler(&["task", "fails"]);
    assert_eq!(task.assert_exit_code(1).stderr(), "boom\n");
}

#[test]
fn task_with_an_open_error_type_is_refused_at_its_name_under_task_and_check() {
    let sandbox = Sandbox::admitted("task_open_error")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/k.knv", "(deftask k () (ok (do)))\n");
    let task = sandbox
        .compiler(&["task", "k"])
        .assert_exit_code(1)
        .stderr();
    let check = sandbox.compiler(&["check"]).assert_exit_code(1).stderr();
    assert_eq!(task, check);
    insta::assert_snapshot!(task);
}

#[test]
fn task_with_a_nested_open_result_type_is_refused_at_its_name_under_task_and_check() {
    let sandbox = Sandbox::admitted("task_nested_open_result")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/k.knv",
            "(deftask failing () (if true (ok (do)) (err (vec))))\n\n(deftask listing () (if true (ok (vec)) (err \"x\")))\n",
        );
    let task = ["failing", "listing"]
        .map(|name| {
            sandbox
                .compiler(&["task", name])
                .assert_exit_code(1)
                .stderr()
        })
        .join("\n");
    let check = sandbox.compiler(&["check"]).assert_exit_code(1).stderr();
    assert_eq!(task, check);
    insta::assert_snapshot!(task);
}

#[test]
fn task_result_that_holds_a_parameter_given_a_string_runs_under_task_and_check() {
    let sandbox = Sandbox::admitted("task_result_holds_parameter")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/k.knv",
            "(deftask compare (n)\n  (match (parse \"x\")\n    ((ok v) (do (println (= v n)) (ok (do))))\n    ((err e) (err e))))\n",
        );
    sandbox.compiler(&["check"]).assert_exit_code(0);
    let task = sandbox.compiler(&["task", "compare", "x"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "true\n");
}

#[test]
fn task_help_prints_the_usage_and_the_docstring() {
    let task =
        Sandbox::with_parameter_tasks("task_help_docstring").compiler(&["task", "told", "--help"]);
    insta::assert_snapshot!(task.assert_exit_code(0).stdout());
}

#[test]
fn task_reports_a_switch_value_and_a_flag_without_value_clearly() {
    let sandbox = Sandbox::with_parameter_tasks("task_switch_and_flag_values");
    let switch_value = sandbox.compiler(&["task", "told", "bo", "--loud", "true"]);
    let flag_then_flag = sandbox.compiler(&["task", "told", "bo", "--times", "--loud"]);
    insta::assert_snapshot!(format!(
        "{}---\n{}",
        switch_value.assert_exit_code(2).stderr(),
        flag_then_flag.assert_exit_code(2).stderr()
    ));
}

#[test]
fn task_definition_errors_have_their_own_codes() {
    let reports: Vec<String> = [
        ("help_flag", "(deftask hv (:help \"x\") (println help))\n"),
        ("docless", "(deftask docless () \"only a docstring\")\n"),
    ]
    .iter()
    .map(|(name, source)| {
        Sandbox::admitted(&format!("task_definition_{name}"))
            .with_file(&Language::project_file_name(), TASK_PROJECT)
            .with_file("src/main.knv", TASK_MODULE)
            .with_file("tasks/t.knv", source)
            .compiler(&["task"])
            .assert_exit_code(1)
            .stderr()
    })
    .collect();
    insta::assert_snapshot!(reports.join("---\n"));
}

#[test]
fn deftask_in_an_entry_module_is_an_error_under_run_and_check() {
    let sandbox = Sandbox::admitted("deftask_in_main")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file(
            "src/main.knv",
            "(deftask hidden () (println \"h\"))\n\n(defn main () (println \"m\"))\n",
        );
    let check = sandbox.compiler(&["check"]).assert_exit_code(1).stderr();
    let run = sandbox.compiler(&["run"]).assert_exit_code(1).stderr();
    assert_eq!(check, run);
    insta::assert_snapshot!(check);
}

#[test]
fn task_cannot_reach_tests_through_a_dotted_entry_a_parent_path_or_a_link() {
    let support = "(export helper)\n\n(defn helper () (println \"from tests\"))\n";
    let dotted = Sandbox::admitted("task_tests_dotted")
        .with_file(
            &Language::project_file_name(),
            "(defproject dotted :entry \"./main.knv\")\n",
        )
        .with_file("main.knv", "(defn main () (println \"m\"))\n")
        .with_file("tests/support.knv", support)
        .with_file(
            "tasks/t.knv",
            "(use tests/support helper)\n\n(deftask t () (helper))\n",
        )
        .compiler(&["task", "t"]);
    let parent = Sandbox::admitted("task_tests_parent")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tests/support.knv", support)
        .with_file(
            "tasks/t.knv",
            "(use ../tests/support helper)\n\n(deftask t () (helper))\n",
        )
        .compiler(&["task", "t"]);
    let linked_sandbox = Sandbox::admitted("task_tests_link")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tests/support.knv", support)
        .with_file(
            "tasks/t.knv",
            "(use link/support helper)\n\n(deftask t () (helper))\n",
        );
    std::os::unix::fs::symlink("../tests", linked_sandbox.directory.join("src/link"))
        .expect("the sandbox accepts a symbolic link");
    let linked = linked_sandbox.compiler(&["task", "t"]);
    let reports = [dotted, parent, linked].map(|outcome| outcome.assert_exit_code(1).stderr());
    insta::assert_snapshot!(reports.join("---\n"));
}

#[test]
fn task_module_hiding_a_source_module_names_the_tasks_directory() {
    let task = Sandbox::admitted("task_hides_source")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("src/util.knv", "(export x)\n\n(def x 1)\n")
        .with_file("tasks/util.knv", "(export x)\n\n(def x 2)\n")
        .with_file(
            "tasks/t.knv",
            "(use util x)\n\n(deftask t () (println x))\n",
        )
        .compiler(&["task", "t"]);
    insta::assert_snapshot!(task.assert_exit_code(0).stderr());
}

#[test]
fn task_listing_warns_of_a_task_module_hiding_a_source_module() {
    let task = Sandbox::admitted("task_listing_hides_source")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("src/util.knv", "(export x)\n\n(def x 1)\n")
        .with_file("tasks/util.knv", "(export x)\n\n(def x 2)\n")
        .with_file(
            "tasks/t.knv",
            "(use util x)\n\n(deftask t () (println x))\n",
        )
        .compiler(&["task"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "t\n");
    insta::assert_snapshot!(task.stderr());
}

#[test]
fn task_refuses_a_task_in_a_folder_that_the_task_tree_skips() {
    let task = Sandbox::admitted("task_in_hidden_folder")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/.hidden/more.knv",
            "(deftask hid () (println \"h\"))\n",
        )
        .with_file(
            "tasks/t.knv",
            "(use .hidden/more)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_refuses_a_task_in_a_library_that_lies_under_tasks() {
    let task = Sandbox::admitted("task_in_library_under_tasks")
        .with_file(
            &Language::project_file_name(),
            "(defproject chores (libraries (hints :path \"tasks/lib\")))\n",
        )
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/lib/project.knv",
            "(defproject hints :lib \"hints.knv\")\n",
        )
        .with_file(
            "tasks/lib/hints.knv",
            "(deftask lib-task () (println \"l\"))\n",
        )
        .with_file(
            "tasks/t.knv",
            "(use hints)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_tree_reads_a_folder_named_like_the_build_folder() {
    let task = Sandbox::admitted("task_in_target_folder")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/target/more.knv",
            "(deftask more () (println \"m\"))\n",
        )
        .compiler(&["task"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "more\n");
}

#[test]
fn task_refuses_a_task_in_a_project_file_under_tasks() {
    let task = Sandbox::admitted("task_in_project_file")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/sub/project.knv",
            "(deftask hid () (println \"h\"))\n",
        )
        .with_file(
            "tasks/t.knv",
            "(use sub/project)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_in_a_hidden_folder_of_a_library_under_tasks_names_the_hidden_folder() {
    let task = Sandbox::admitted("task_in_hidden_library_folder")
        .with_file(
            &Language::project_file_name(),
            "(defproject chores (libraries (hints :path \"tasks/lib\")))\n",
        )
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/lib/project.knv",
            "(defproject hints :lib \"hints.knv\")\n",
        )
        .with_file("tasks/lib/hints.knv", "(export x)\n\n(def x 1)\n")
        .with_file("tasks/lib/.priv/x.knv", "(deftask p () (println \"p\"))\n")
        .with_file(
            "tasks/t.knv",
            "(use hints/.priv/x)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_in_a_dotted_hidden_folder_names_the_hidden_folder() {
    let task = Sandbox::admitted("task_in_dotted_hidden_folder")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/.shared.d/more.knv",
            "(deftask more () (println \"m\"))\n",
        )
        .with_file(
            "tasks/t.knv",
            "(use .shared.d/more)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_tree_reads_its_target_folder_beside_a_project_file() {
    let task = Sandbox::admitted("task_target_beside_project_file")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/project.knv", "(defproject inner)\n")
        .with_file(
            "tasks/target/more.knv",
            "(deftask more () (println \"m\"))\n",
        )
        .with_file(
            "tasks/t.knv",
            "(use target/more)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "more\nt\n");
}

#[test]
fn task_reached_through_a_hidden_link_beside_hidden_folders_runs() {
    let sandbox = Sandbox::admitted("task_other_path_beside_hidden")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/.a/keep.knv", "(def kept 1)\n")
        .with_file("tasks/.b/keep.knv", "(def kept 2)\n")
        .with_file("tasks/sub/more.knv", "(deftask more () (println \"m\"))\n")
        .with_file(
            "tasks/t.knv",
            "(use .alias/more)\n\n(deftask t () (println \"t\"))\n",
        );
    std::os::unix::fs::symlink("sub", sandbox.directory.join("tasks/.alias"))
        .expect("the sandbox can hold a symbolic link");
    let task = sandbox.compiler(&["task", "t"]);
    assert_eq!(
        task.assert_exit_code(0).stdout(),
        "t
"
    );
}

#[test]
fn test_using_a_source_module_through_a_parent_part_is_told_its_module_path() {
    let sandbox = Sandbox::admitted("test_dotted_source_module")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/text/marks.knv", PROJECT_MARKS)
        .with_file("tests/marks.knv", DOTTED_MARKS_TEST);
    let test = sandbox.compiler(&["test", "tests"]);
    insta::assert_snapshot!(test.assert_exit_code(1).stderr());
}

#[test]
fn test_using_a_hidden_source_module_through_a_parent_part_is_told_the_file_exists() {
    let sandbox = Sandbox::admitted("test_dotted_hidden_source_module")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/text/marks.knv", PROJECT_MARKS)
        .with_file("tests/text/marks.knv", PROJECT_MARKS)
        .with_file("tests/marks.knv", DOTTED_MARKS_TEST);
    let test = sandbox.compiler(&["test", "tests/marks.knv"]);
    insta::assert_snapshot!(test.assert_exit_code(1).stderr());
}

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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn task_dotted_use_through_a_link_names_the_file_it_reaches() {
    let sandbox = Sandbox::admitted("task_dotted_use_through_link")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tests/support.knv",
            "(export helper)\n\n(defn helper () 1)\n",
        )
        .with_file("tests/x/keep.knv", "(def kept 1)\n")
        .with_file(
            "tasks/t.knv",
            "(use link/../support helper)\n\n(deftask t () (println (helper)))\n",
        );
    std::os::unix::fs::symlink("../tests/x", sandbox.directory.join("tasks/link"))
        .expect("the sandbox can hold a symbolic link");
    let support = fs::canonicalize(sandbox.directory.join("tests/support.knv"))
        .expect("the support file resolves");
    let task = sandbox.compiler(&["task", "t"]);
    let stderr = task.assert_exit_code(1).stderr();
    assert!(
        stderr.contains(&format!(
            "`{}` exists, under a directory a task cannot reach this way",
            support.display()
        )),
        "{stderr}"
    );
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn task_library_under_tests_with_a_dotted_use_helps_with_its_path() {
    let sandbox = Sandbox::admitted("task_library_under_tests_dotted")
        .with_file(
            &Language::project_file_name(),
            "(defproject chores (libraries (fixtures :path \"tests/support-lib\")))\n",
        )
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tests/support-lib/project.knv", "(defproject fixtures)\n")
        .with_file(
            "tests/support-lib/src/lib.knv",
            "(use ./pad)\n\n(export helper)\n\n(defn helper () 1)\n",
        )
        .with_file("tests/support-lib/src/pad.knv", "(def kept 1)\n")
        .with_file(
            "tasks/t.knv",
            "(use fixtures helper)\n\n(deftask t () (println (helper)))\n",
        );
    let task = sandbox.compiler(&["task", "t"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn test_of_the_project_using_a_source_module_through_its_folder_is_told_its_module_path() {
    let sandbox = Sandbox::admitted("test_project_dotted_source")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/text/marks.knv", PROJECT_MARKS)
        .with_file(
            "tests/marks.knv",
            "(use ./src/text/marks bang)\n\n(use prelude/test assert deftest)\n\n(deftest bangs (assert (= bang \"!\")))\n",
        );
    let test = sandbox.compiler(&["test", "."]);
    insta::assert_snapshot!(test.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn test_in_a_root_entry_project_using_a_folder_named_like_a_library_is_told_its_path() {
    let sandbox = Sandbox::admitted("test_root_entry_library_folder")
        .with_file(
            &format!("app/{}", Language::project_file_name()),
            "(defproject app :entry \"main.knv\" (libraries (shapes :path \"../shapes\")))\n",
        )
        .with_file(
            "app/main.knv",
            "(use shapes area)\n\n(defn main () (println (area 2)))\n",
        )
        .with_file("app/tests/shapes/helpers.knv", "(export side)\n\n(def side 4)\n")
        .with_file(
            "app/tests/a.knv",
            "(use ./shapes/helpers side)\n\n(use prelude/test assert deftest)\n\n(deftest sides (assert (= side 4)))\n",
        )
        .with_file(
            &format!("shapes/{}", Language::project_file_name()),
            "(defproject shapes)\n",
        )
        .with_file(
            "shapes/src/lib.knv",
            "(export area)\n\n(defn area (side) (* side side))\n",
        );
    let test = sandbox.compiler_in("app", &["test", "tests"]);
    insta::assert_snapshot!(test.assert_exit_code(1).stderr());
}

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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn use_of_one_file_by_one_path_twice_loads_it_once() {
    let sandbox = Sandbox::admitted("use_one_path_twice")
        .with_file(
            "main.knv",
            "(use shapes/box count)\n(use shapes/box size)\n\n(defn main () (println (+ count (size))))\n",
        )
        .with_file(
            "shapes/box.knv",
            "(export count size)\n\n(def count 1)\n\n(defn size () 2)\n",
        );
    let run = sandbox.compiler(&["run", "main.knv"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "3\n");
}

#[test]
fn task_reaching_a_task_file_through_a_hidden_link_before_the_tree_is_told_its_tree_path() {
    let sandbox = Sandbox::admitted("task_link_before_tree")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/sub/more.knv", "(deftask more () (println \"m\"))\n")
        .with_file(
            "tasks/a.knv",
            "(use .alias/more)\n\n(deftask a () (println \"a\"))\n",
        );
    std::os::unix::fs::symlink("sub", sandbox.directory.join("tasks/.alias"))
        .expect("the sandbox can hold a symbolic link");
    let task = sandbox.compiler(&["task", "a"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn test_of_a_folder_with_a_linked_folder_inside_runs_each_test_once() {
    let sandbox = Sandbox::admitted("test_linked_folder_once")
        .with_file("tests/sub/a_test.knv", PROJECT_TESTS);
    std::os::unix::fs::symlink("sub", sandbox.directory.join("tests/alias"))
        .expect("the sandbox can hold a symbolic link");
    let test = sandbox.compiler(&["test", "tests"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest alias/a_test/adds ... ok\n1 passed, 0 failed\n"
    );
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn test_of_the_project_with_a_library_inside_the_source_root_loads_it_once() {
    let sandbox = Sandbox::admitted("test_project_vendored_library")
        .with_file(
            &Language::project_file_name(),
            "(defproject tiles\n  (libraries (shapes :path \"src/vendor/shapes\")))\n",
        )
        .with_file(
            "src/main.knv",
            "(use shapes area)\n\n(defn main () (prn (area 2)))\n",
        )
        .with_file("src/vendor/shapes/project.knv", "(defproject shapes)\n")
        .with_file(
            "src/vendor/shapes/src/lib.knv",
            "(export area)\n\n(defn area (side) (* side side))\n",
        )
        .with_file("tests/a_test.knv", PROJECT_TESTS);
    sandbox.compiler(&["test", "."]).assert_exit_code(0);
}

#[test]
fn test_of_the_project_runs_a_vendored_library_test_after_main_uses_it() {
    let test = VendoredLibraryProject::new("vendored_used_first", "src/main.knv").test_everything();
    assert_eq!(test, VendoredLibraryProject::EVERY_TEST_RUN);
}

#[test]
fn test_of_the_project_runs_a_vendored_library_test_before_a_module_uses_it() {
    let test = VendoredLibraryProject::new("vendored_used_last", "src/zz.knv").test_everything();
    assert_eq!(test, VendoredLibraryProject::EVERY_TEST_RUN);
}

struct VendoredLibraryProject {
    sandbox: Sandbox,
}

impl VendoredLibraryProject {
    const EVERY_TEST_RUN: &str = "running 2 tests\ntest tests/a_test/adds ... ok\ntest vendor/shapes/src/lib/adds ... ok\n2 passed, 0 failed\n";

    fn new(name: &str, user: &str) -> Self {
        let sandbox = Sandbox::admitted(name)
            .with_file(
                &Language::project_file_name(),
                "(defproject tiles\n  (libraries (shapes :path \"src/vendor/shapes\")))\n",
            )
            .with_file(user, "(use shapes area)\n\n(export twice)\n\n(defn twice () (area 2))\n")
            .with_file("src/vendor/shapes/project.knv", "(defproject shapes)\n")
            .with_file(
                "src/vendor/shapes/src/lib.knv",
                "(use prelude/test assert deftest)\n\n(export area)\n\n(defn area (side) (* side side))\n\n(deftest adds (assert (= (area 2) 4)))\n",
            )
            .with_file("tests/a_test.knv", PROJECT_TESTS);
        Self { sandbox }
    }

    fn test_everything(&self) -> String {
        let test = self.sandbox.compiler(&["test", "."]);
        test.assert_silent_success().stdout().to_string()
    }
}

#[test]
fn doc_write_with_a_linked_folder_inside_the_source_root_loads_each_file_once() {
    let sandbox = Sandbox::admitted("doc_write_linked_folder")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file(
            "src/main.knv",
            "(use shapes/box area)\n\n(defn main () (prn (area 2)))\n",
        )
        .with_file(
            "src/shapes/box.knv",
            "(export area)\n\n(defn area (side) (* side side))\n",
        );
    std::os::unix::fs::symlink("shapes", sandbox.directory.join("src/alias"))
        .expect("the sandbox can hold a symbolic link");
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(0);
}

#[test]
fn task_with_a_linked_folder_inside_tasks_runs() {
    let sandbox = Sandbox::admitted("task_linked_folder_inside")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/sub/more.knv", "(deftask more () (println \"m\"))\n")
        .with_file("tasks/a.knv", "(deftask a () (println \"a\"))\n");
    std::os::unix::fs::symlink("sub", sandbox.directory.join("tasks/alias"))
        .expect("the sandbox can hold a symbolic link");
    let task = sandbox.compiler(&["task", "a"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "a\n");
}

#[test]
fn test_of_a_folder_skips_a_link_out_of_it() {
    let sandbox = Sandbox::admitted("test_link_out_of_folder")
        .with_file("tests/a_test.knv", PROJECT_TESTS)
        .with_file("extra/b_test.knv", PROJECT_TESTS);
    std::os::unix::fs::symlink("../extra", sandbox.directory.join("tests/ext"))
        .expect("the sandbox can hold a symbolic link");
    let test = sandbox.compiler(&["test", "tests"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 1 test\ntest a_test/adds ... ok\n1 passed, 0 failed\n"
    );
}

#[test]
fn doc_write_of_a_module_written_through_a_linked_folder_finds_it() {
    let sandbox = Sandbox::admitted("doc_write_module_through_link")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file(
            "src/main.knv",
            "(use alias/box area)\n\n(defn main () (prn (area 2)))\n",
        )
        .with_file(
            "src/shapes/box.knv",
            "(export area)\n\n(defn area (side) (* side side))\n",
        );
    std::os::unix::fs::symlink("shapes", sandbox.directory.join("src/alias"))
        .expect("the sandbox can hold a symbolic link");
    sandbox.compiler(&["doc", "--write"]).assert_exit_code(0);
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

#[test]
fn task_in_a_hidden_folder_reached_through_a_link_runs() {
    let sandbox = Sandbox::admitted("task_link_to_hidden_folder")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/a.knv", "(deftask a () (println \"a\"))\n")
        .with_file("tasks/.more/m.knv", "(deftask more () (println \"m\"))\n");
    std::os::unix::fs::symlink(".more", sandbox.directory.join("tasks/more"))
        .expect("the sandbox can hold a symbolic link");
    let task = sandbox.compiler(&["task", "more"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "m\n");
}

#[test]
fn test_in_a_hidden_folder_reached_through_a_link_runs() {
    let sandbox = Sandbox::admitted("test_link_to_hidden_folder")
        .with_file("tests/a_test.knv", PROJECT_TESTS)
        .with_file("tests/.shared/b_test.knv", PROJECT_TESTS);
    std::os::unix::fs::symlink(".shared", sandbox.directory.join("tests/shared"))
        .expect("the sandbox can hold a symbolic link");
    let test = sandbox.compiler(&["test", "tests"]);
    assert_eq!(
        test.assert_silent_success().stdout(),
        "running 2 tests\ntest a_test/adds ... ok\ntest shared/b_test/adds ... ok\n2 passed, 0 failed\n"
    );
}

#[test]
fn libraries_that_list_one_library_under_two_names_both_load_it() {
    let sandbox = Sandbox::admitted("two_names_for_one_library")
        .with_file(
            &Language::project_file_name(),
            "(defproject app\n  (libraries (a :path \"libs/a\") (b :path \"libs/b\")))\n",
        )
        .with_file(
            "src/main.knv",
            "(use a fa)\n(use b fb)\n\n(defn main () (println (+ (fa) (fb))))\n",
        )
        .with_file(
            "libs/a/project.knv",
            "(defproject a\n  (libraries (c :path \"../c\")))\n",
        )
        .with_file(
            "libs/a/src/lib.knv",
            "(use c one)\n\n(export fa)\n\n(defn fa () one)\n",
        )
        .with_file(
            "libs/b/project.knv",
            "(defproject b\n  (libraries (cc :path \"../c\")))\n",
        )
        .with_file(
            "libs/b/src/lib.knv",
            "(use cc one)\n\n(export fb)\n\n(defn fb () one)\n",
        )
        .with_file("libs/c/project.knv", "(defproject c)\n")
        .with_file("libs/c/src/lib.knv", "(export one)\n\n(def one 1)\n");
    let run = sandbox.compiler(&["run"]);
    assert_eq!(run.assert_exit_code(0).stdout(), "2\n");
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
    insta::assert_snapshot!(check.assert_exit_code(1).stderr());
}

const DOTTED_MARKS_TEST: &str = "(use ../src/text/marks bang)\n\n(use prelude/test assert deftest)\n\n(deftest bangs (assert (= bang \"!\")))\n";
const DOTTED_LIBRARY_ROOT: &str =
    "(use ./square side)\n\n(use ../square)\n\n(export area)\n\n(defn area (side) (* side side))\n";

#[test]
fn task_reached_through_a_hidden_link_runs_with_the_tree_module() {
    let sandbox = Sandbox::admitted("task_through_hidden_link")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/sub/more.knv", "(deftask more () (println \"m\"))\n")
        .with_file(
            "tasks/t.knv",
            "(use .alias/more)\n\n(deftask t () (println \"t\"))\n",
        );
    std::os::unix::fs::symlink("sub", sandbox.directory.join("tasks/.alias"))
        .expect("the sandbox can hold a symbolic link");
    let task = sandbox.compiler(&["task", "t"]);
    assert_eq!(
        task.assert_exit_code(0).stdout(),
        "t
"
    );
}

#[test]
fn task_in_the_second_hidden_folder_names_the_hidden_folder() {
    let task = Sandbox::admitted("task_in_second_hidden_folder")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file("tasks/.a/keep.knv", "(def kept 1)\n")
        .with_file("tasks/.b/more.knv", "(deftask more () (println \"m\"))\n")
        .with_file(
            "tasks/t.knv",
            "(use .b/more)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_file_may_still_import_deftask_from_prelude_task() {
    let task = Sandbox::admitted("task_explicit_import")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/t.knv",
            "(use prelude/task deftask)\n\n(deftask t () (println \"t\"))\n",
        )
        .compiler(&["task", "t"]);
    assert_eq!(task.assert_exit_code(0).stdout(), "t\n");
}

#[test]
fn check_separates_a_task_warning_from_an_entry_warning() {
    let sandbox = Sandbox::admitted("check_task_and_entry_warnings")
        .with_file(&Language::project_file_name(), PROJECT)
        .with_file("src/main.knv", LintsFixture::PICKS)
        .with_file(
            "tasks/pick.knv",
            "(deftask pick-again ()\n  (println (match 3 (_ 1) (_ 2))))\n",
        );
    let check = sandbox.compiler(&["check"]);
    let stderr = check.assert_exit_code(0).stderr();
    assert!(!stderr.starts_with('\n'), "{stderr}");
    insta::assert_snapshot!(stderr);
}

#[test]
fn deftask_in_an_entry_module_is_an_error_beside_a_tasks_directory() {
    let check = Sandbox::with_tasks("deftask_in_main_beside_tasks")
        .with_file(
            "src/main.knv",
            "(deftask hidden () (println \"h\"))\n\n(defn main () (println \"m\"))\n",
        )
        .compiler(&["check"]);
    assert!(
        check
            .assert_exit_code(1)
            .stderr()
            .starts_with("error[L0359]: `deftask` defines a task only in a file under `tasks/`")
    );
}

#[test]
fn task_cannot_reach_another_task_module_through_the_source_root() {
    let reports: Vec<String> = [false, true]
        .iter()
        .map(|with_tests| {
            let sandbox = Sandbox::admitted(&format!("task_through_source_root_{with_tests}"))
                .with_file(
                    &Language::project_file_name(),
                    "(defproject rootent :entry \"main.knv\")\n",
                )
                .with_file("main.knv", "(defn main () (println \"m\"))\n")
                .with_file("tasks/util.knv", "(export h)\n\n(def h \"h\")\n")
                .with_file(
                    "tasks/t.knv",
                    "(use tasks/util h)\n\n(deftask t () (println h))\n",
                );
            let sandbox = if *with_tests {
                sandbox.with_file("tests/kept.knv", "(def kept 1)\n")
            } else {
                sandbox
            };
            sandbox
                .compiler(&["task", "t"])
                .assert_exit_code(1)
                .stderr()
        })
        .collect();
    assert_eq!(reports[0], reports[1]);
    insta::assert_snapshot!(reports[0]);
}

#[test]
fn task_with_a_bounded_open_success_is_refused_at_its_name() {
    let task = Sandbox::admitted("task_bounded_success")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/p.knv",
            "(deftask p ()\n  (let-try (x (parse \"1\"))\n    (ok x)))\n",
        )
        .compiler(&["task", "p"]);
    insta::assert_snapshot!(task.assert_exit_code(1).stderr());
}

#[test]
fn task_help_keeps_the_docstring_indentation_relative_to_its_text() {
    let task = Sandbox::admitted("task_help_indentation")
        .with_file(&Language::project_file_name(), TASK_PROJECT)
        .with_file("src/main.knv", TASK_MODULE)
        .with_file(
            "tasks/t.knv",
            "(deftask t ()\n  \"Runs it.\n\n  For example:\n\n      knave task t\"\n  (println \"t\"))\n",
        )
        .compiler(&["task", "t", "--help"]);
    assert_eq!(
        task.assert_exit_code(0).stdout(),
        "usage: t\n\nRuns it.\n\nFor example:\n\n    knave task t\n"
    );
}

#[test]
fn task_file_whose_name_cannot_be_a_module_is_a_usage_error() {
    let task = Sandbox::with_tasks("task_unnamable_file")
        .with_file("tasks/Has Space.knv", "(deftask spaced () (println 1))\n")
        .compiler(&["task"]);
    insta::assert_snapshot!(task.assert_exit_code(2).stderr());
}

#[test]
fn task_tree_keeps_its_subdirectories_and_skips_a_link_that_leaves_it() {
    let sandbox = Sandbox::with_tasks("task_tree_links")
        .with_file(
            "tests/support.knv",
            "(export helper)\n\n(defn helper () (println \"t\"))\n",
        )
        .with_file(
            "tasks/shared/text.knv",
            "(export word)\n\n(def word \"shared\")\n",
        )
        .with_file(
            "tasks/uses.knv",
            "(use shared/text word)\n\n(deftask shared () (println word))\n",
        );
    std::os::unix::fs::symlink("../tests", sandbox.directory.join("tasks/link"))
        .expect("the sandbox accepts a symbolic link");
    let shared = sandbox.compiler(&["task", "shared"]);
    let linked = sandbox
        .with_file(
            "tasks/linked.knv",
            "(use link/support helper)\n\n(deftask linked () (helper))\n",
        )
        .compiler(&["task", "linked"]);
    assert_eq!(shared.assert_exit_code(0).stdout(), "shared\n");
    let report = linked.assert_exit_code(1).stderr();
    assert!(!report.contains("<tasks>"));
    assert!(report.contains(" --> tasks/linked.knv:1:6"));
}

struct ReferenceSources {
    pages: Vec<(String, String)>,
}

impl ReferenceSources {
    fn written() -> Self {
        let mut pages: Vec<(String, String)> = fs::read_dir(ReferencePages::FOLDER)
            .expect("the reference folder is readable")
            .map(|entry| entry.expect("the reference folder lists").path())
            .map(|path| Self::page_of(&path))
            .collect();
        pages.sort();
        Self { pages }
    }

    fn page_of(path: &Path) -> (String, String) {
        let name = path.file_stem().expect("a page has a name");
        let text = fs::read_to_string(path).expect("a reference page is readable");
        (ReferencePages::written_file(&name.to_string_lossy()), text)
    }

    fn written_files(&self) -> Vec<String> {
        self.pages.iter().map(|(file, _)| file.clone()).collect()
    }

    fn sources(&self) -> &[(String, String)] {
        &self.pages
    }
}

struct ExactName {
    arguments: TestArguments,
}

impl ExactName {
    fn from_process() -> Self {
        Self::of(TestArguments::from_process())
    }

    fn of(arguments: TestArguments) -> Self {
        Self { arguments }
    }
}

impl Narrowing for ExactName {
    fn narrows(&self) -> bool {
        let Selection { filters, exact } = self.arguments.selection();
        exact && !filters.is_empty()
    }
}

struct WholeCliRun;

impl WholeCliRun {
    const SMALL_SUBSTRING: &str = "help_lists_every_command";

    fn output() -> Output {
        RunEnvironment::cleared_test_binary()
            .arg(Self::SMALL_SUBSTRING)
            .output()
            .expect("the test binary starts")
    }
}

#[test]
fn a_cli_run_without_exact_names_no_test() {
    for arguments in [
        vec!["--test-threads", "4", "--skip", "fmt", "--quiet"],
        vec!["_"],
        vec!["doc"],
        vec!["doc", "--", "--exact"],
    ] {
        let arguments = arguments.into_iter().map(String::from);
        assert!(!ExactName::of(TestArguments::of(arguments)).narrows());
    }
}

#[test]
fn a_cli_filter_with_exact_names_one_test() {
    let arguments = ["fmt_lays_out", "--exact"].map(String::from);
    assert!(ExactName::of(TestArguments::of(arguments)).narrows());
}

#[test]
fn a_one_character_cli_filter_with_exact_names_one_test() {
    let arguments = ["e", "--exact"].map(String::from);
    assert!(ExactName::of(TestArguments::of(arguments)).narrows());
}

#[test]
fn a_local_cli_run_without_exact_stops_with_the_refusal() {
    let output = WholeCliRun::output();
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(!output.status.success(), "{errors}");
    assert_eq!(errors.matches(HeavyTestRun::REFUSAL).count(), 1, "{errors}");
}
