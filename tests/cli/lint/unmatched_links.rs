use crate::support::sandbox::Sandbox;
use crate::support::snapshots::assert_snapshot;

#[test]
fn lint_warns_at_a_bracketed_name_that_a_page_matches_to_no_term() {
    let sandbox = Sandbox::with_unmatched_links("lint_unmatched_links").with_file(
        "src/main.knv",
        "(use prelude/documentation documentation-page)
(use a)

(def page
  (documentation-page a
                      (a)
                      (prelude/documentation prelude/sequence)
                      ()))

(defn main () (println page))
",
    );
    let lint = sandbox.compiler(&["lint", "src/a.knv"]);
    assert_snapshot!(lint.assert_exit_code(1).stderr());
}
