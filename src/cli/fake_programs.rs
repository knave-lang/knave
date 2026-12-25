pub struct FakePrograms;

impl FakePrograms {
    pub const PRINTS_A_SUM: &str = "(defn main () (println (+ 1 2)))\n";
    pub const WITHOUT_MAIN: &str = "(def width (+ 1 2))\n";
    pub const MISTYPED: &str = "(def width (+ 1 \"two\"))\n";
    pub const UNREACHABLE_ARM: &str =
        "(defenum shape (circle f64) point)\n\n(defn area (s)\n  (match s (_ 0.0) (point 1.0)))\n";
}
