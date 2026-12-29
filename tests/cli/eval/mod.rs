mod attached_forms;
mod color;
mod definitions;
mod denied_lints;
mod diagnostics;
mod evaluation;
mod failed_names;
mod json_outcomes;
mod json_values;
mod naming_forms;
mod outcomes;
mod project;
mod set_aside;
mod values;

const SESSION: &str = "(defn square (n) (* n n))\n(defstruct point :x i64 :y i64)\n(defn main () (println \"written main\"))\n";
const EVALUATED_GEOMETRY: &str = "(defn area (w h) (* w h))\n(area 2 3)\n(defn report ()\n  (println (area 4 5)))\n(do (defn twice (n) (* 2 n)))\n";
const EXITS: &str = "(def exit (rust \"std::process::exit({0})\" (fn (i32) unit)))\n(def abort (rust \"std::process::abort()\" (fn () unit)))\n";
