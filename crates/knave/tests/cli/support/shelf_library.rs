pub const SHELF_PROJECT: &str = "(defproject shelf)\n";
pub const SHELF_LIBRARY: &str = "(export shelve)\n\n(defn shelve (count) (* 2 count))\n";
pub const MISTYPED_SHELF_LIBRARY: &str =
    "(export shelve)\n\n(defn shelve (count) (+ count \"x\"))\n";
pub const SHELF_ENTRY: &str = "(defn main () (println 1))\n";
pub const MISTYPED_SHELF_ENTRY: &str = "(defn main () (println (+ 1 \"x\")))\n";
pub const SHELF_ENTRY_USING_LIBRARY: &str =
    "(use lib shelve)\n\n(defn main () (println (shelve 2)))\n";
pub const SHELF_TASK: &str = "(deftask stock () (println 1))\n";
