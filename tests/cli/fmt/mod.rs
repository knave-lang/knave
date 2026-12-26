mod compiler_version;
mod layout;
mod load_warnings;
mod shapes;
mod usage;
mod walked_files;

const UNFORMATTED: &str = "(defn twice (x)\n      (* 2 x))   ; doubles\n(def limit 10)\n";
const FORMATTED: &str = "(defn twice (x) (* 2 x)) ; doubles\n\n(def limit 10)\n";
const LOOP_CALL: &str = "(use shapes/loops dotimes)\n\n(dotimes (index 10) (println \"first line of the body\") (println index))\n";
const LOOP_CALL_SHAPED: &str = "(use shapes/loops dotimes)\n\n(dotimes (index 10)\n  (println \"first line of the body\")\n  (println index))\n";
const UNLAID_PROJECT: &str = "(defproject browser :version \"0.1.0\" :entry \"src/main.knv\"\n  (libraries (hints :path \"../hints\"))\n\n  (dependencies (cef \"144.0\") (serde \"1.0\" :features (\"derive\"))))\n";
