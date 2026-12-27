use crate::support::programs::BARE_ARROW_AND_TILDE_FENCE;
use crate::support::sandbox::Sandbox;

const BARE_ARROW_AND_TILDE_FENCE_PAGE: &str = "# pick\n\n<a id=\"pick\"></a>\n\n## `pick`\n\n```knave\n(defn pick (x))\n\n(type pick (where (a) (fn (a) a)))\n```\n\nPicks a number.\n\n(pick   1)\n=>\n\n~~~knave\n(pick 2)\n=> 9\n~~~\n";
const UNREADABLE_PAGE_FENCE: &str =
    "(export pick)\n\n(defn pick (x)\n  \"Picks a number.\n\n  ```\n  (pick   1\n  ```\"\n  x)\n";
const MULTI_LINE_STRING_FENCE: &str = "(export count-lines)\n\n(defn count-lines (text)\n  \"Counts the lines of a text.\n\n  ```\n  (count-lines   \\\"first\n  second\\\")\n  ```\"\n  (len text))\n";
const MULTI_LINE_STRING_EXAMPLE: &str = "(export count-lines)\n\n(defn count-lines (text)\n  \"Counts the lines of a text.\n\n  (count-lines \\\"a\n    b\\\")\n  => 2\"\n  (len text))\n";
const QUOTES_OUTSIDE_CODE: &str = "(export wrap)\n\n(defn wrap (text)\n  \"Wraps a text in a \\\" mark.\n\n  Each wrapped \\\" line\n  starts at the margin.\n\n  ```rust\n  let quote = '\\\"';\n  let mark = 1;\n  ```\n\n  After the fence.\n\n  (wrap \\\"a\n    b\\\"\n        1)\n  => 1\n\n  The end.\"\n  text)\n";
const QUOTES_OUTSIDE_CODE_BODY: &str = "Wraps a text in a \" mark.\n\nEach wrapped \" line\nstarts at the margin.\n\n```rust\nlet quote = '\"';\nlet mark = 1;\n```\n\nAfter the fence.\n\n```knave\n(wrap \"a\n    b\"\n      1)\n=> 1\n```\n\nThe end.\n";
const LONG_TYPED_LENGTHS: &str = "(export combine-lengths)\n\n(defn combine-lengths (first-measured-length second-measured-length)\n  \"Adds two lengths.\n\n  ```\n  (combine-lengths   1   2)\n  ```\"\n  (+ first-measured-length second-measured-length))\n";
const LONG_TYPED_LENGTHS_PAGE: &str = "# lengths\n\n<a id=\"combine-lengths\"></a>\n\n## `combine-lengths`\n\n```knave\n(defn combine-lengths (first-measured-length second-measured-length))\n\n(type combine-lengths\n  (where ((a number)) (fn (a a) a)))\n```\n\nAdds two lengths.\n\n```knave\n(combine-lengths 1 2)\n```\n";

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
