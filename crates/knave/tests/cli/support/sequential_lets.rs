pub struct SequentialLets {
    pub count: usize,
}

impl SequentialLets {
    pub const FILE: &str = "lets.knv";

    pub fn source(&self) -> String {
        let count = self.count;
        let lets: String = (1..=count)
            .map(|index| format!("  (local x{index} (step x{}))\n", index - 1))
            .collect();
        format!(
            "(defn step (x) (+ x 1))\n(def main (fn ()\n  (local x0 0)\n{lets}  (println x{count})))\n"
        )
    }
}
