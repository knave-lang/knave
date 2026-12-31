use crate::support::sandbox::Sandbox;

const DEEP_NESTING: usize = 1000;

pub struct DeepProgram;

impl DeepProgram {
    const FILE: &str = "deep.knv";

    fn nested(prefix: &str, open: &str, innermost: &str, close: &str, suffix: &str) -> String {
        format!(
            "{prefix}{}{innermost}{}{suffix}",
            open.repeat(DEEP_NESTING),
            close.repeat(DEEP_NESTING)
        )
    }

    pub fn blocks() -> String {
        Self::nested("(defn main () (println ", "(do ", "1", ")", "))\n")
    }

    pub fn calls() -> String {
        Self::nested(
            "(defn add (a b) (+ a b))\n(defn main () (println ",
            "(add 1 ",
            "1",
            ")",
            "))\n",
        )
    }

    pub fn matches() -> String {
        let depth = DEEP_NESTING / 2;
        format!(
            "(defn step (n) (if (> n 1000) none (some (+ n 1))))\n(defn main () (println {}n{}))\n",
            "(match (step 0) ((some n) ".repeat(depth),
            ") (none 0))".repeat(depth)
        )
    }

    pub fn recur_body() -> String {
        Self::nested(
            "(defn count-down (n) (if (> n 0) ",
            "(do ",
            "(recur (- n 1))",
            ")",
            " n))\n(defn main () (println (count-down 3)))\n",
        )
    }

    pub fn passes_on_a_short_stack(test_name: &str, source: &str, command: &str) {
        let sandbox = Sandbox::admitted(test_name).with_file(Self::FILE, source);
        sandbox
            .compiler_on_a_short_stack(&[command, Self::FILE])
            .assert_exit_code(0);
    }
}
