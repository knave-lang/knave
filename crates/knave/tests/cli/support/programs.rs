pub const GREETING: &str = "(defn main ()\n  (println \"hello from the sandbox\"))\n";
pub const UNBOUND_NAME: &str = "(defn main ()\n  (println greeting))\n";
pub const MISTYPED_SUM: &str = "(defn main () (println (+ 1 \"two\")))\n";
pub const OTHER_DEFINITION_FAILS: &str = "(defn twice (x) \"Doubles a number.\" (* 2 x))\n(defn bad () (+ 1 \"a\"))\n(defn main () (println (twice 2)))\n";
pub const PAGE_PROGRAM: &str = "(defn twice (x) \"Doubles a number.\" (* 2 x))\n(def page (doc-page twice))\n(defn main () (println page))\n";
pub const TWICE_PAGE: &str = "(defn twice (x))\n\nDoubles a number.\n";
pub const BARE_ARROW_AND_TILDE_FENCE: &str = "(export pick)\n\n(defn pick (x)\n  \"Picks a number.\n\n  (pick   1)\n  =>\n\n  ~~~\n  (pick   2)\n  => 9\n  ~~~\"\n  x)\n";
pub const MISSING_BANG: &str = "(defn clamp (x)\n  (if (> x 10) (set! x 10) (do))\n  (println x))\n\n(defn main ()\n  (local total 12)\n  (clamp total))\n";
pub const UNUSED_BINDING: &str = "(defn main ()\n  (let (unused 1)\n    (println 2)))\n";
pub const AREA_OF_A_STRING: &str = "(defn area (w h) (* w h))\n(defn report () (area 2 \"3\"))\n";
pub const UNREACHABLE_ARM: &str = "(defn pick (x) (match x (_ 1) (_ 2)))\n";
pub const PROMPT_DEFINITIONS: &str = "(defn square (n) (* n n))\n(defstruct point :x i64 :y i64)\n(->point (square 2) 3)\n(println \"side \" (square 3))\n";
pub const SECOND_TRAIT_PATH: &str = include_str!("../../fixtures/check/second_trait_path.knv");
pub const UNCLOSED: &str = "(defn main ()\n  (println 1)\n";
pub const LOOP_SHAPE: &str = "(use prelude/macros header-shape)\n\n(export dotimes)\n\n(defrule dotimes ((binding body ...) (do body ...)))\n\n(header-shape (dotimes binding))\n";
pub const LOOPING_LIBRARY_ROOT: &str = "(use shapes/loops dotimes)\n\n(export dotimes)\n";
pub const PADDING_TESTS: &str = r#"(use prelude/test assert deftest)

(defn pad (text) (str " " text))

(deftest pads-a-letter (assert (= (pad "a") " a")))

(deftest pads-nothing
  "Pads the empty string to one space."
  (assert (= (pad "") "") "the empty string grows"))

(deftest unwraps-nothing (unwrap (the (option i64) none)))

(deftest counts-letters (assert (> (len (pad "")) 2)))
"#;
pub const ASSERTING_PROGRAM: &str = "(use prelude/test assert deftest)\n\n\
(defn positive (number)\n  (assert (> number 0) \"needs a positive number\")\n  number)\n\n\
(deftest keeps-a-positive-number (assert (= (positive 2) 2)))\n\n\
(defn main ()\n  (assert (= (positive 2) 2))\n  (println \"passed\"))\n";
pub const PRELUDE_MODULE_BEFORE_PRELUDE: &str = "(use prelude/text println)\n(use prelude use def fn)\n\n(def main (fn () (println \"hello\")))\n";
