mod color;
mod documents;
mod edited_session;
mod history;
mod interrupts;
mod lint_levels;
mod project;
mod prompt_colors;
mod redefinition;
mod rendered_screen;
mod session;
mod terminal;
mod warnings;

const SHAPES_OF_TWO: &str =
    "(export circle square)\n(defn circle (r) (* 3 r r))\n(defn square (s) (* s s))\n";
