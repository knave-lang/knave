use crate::support::sandbox::Sandbox;
use crate::support::value_colors::ValueColors;

#[test]
fn color_follows_the_decision_in_a_doc_term_that_does_not_read() {
    let sandbox = Sandbox::admitted("color_doc_term");
    let doc = sandbox.compiler_with_colors(&[("CLICOLOR_FORCE", "1")], &["doc", "("]);
    assert!(
        doc.assert_exit_code(2).stderr_is_colored(),
        "{}",
        doc.stderr()
    );
}

struct DocColors;

impl DocColors {
    const SCALE_PROGRAM: &str = "(defn scale (:size i64 :factor i64 (defaults :factor 2))\n  \"Scales :size by \\\"factor\\\" 2.\"\n  (* size factor))\n";
    const SCALE_BODY: &str = "\n\nScales :size by \"factor\" 2.\n";
    const SCALE_HEADER: &str = "(defn scale (:size i64 :factor i64 (defaults :factor 2)))";

    fn painted_header() -> String {
        let keyword = |text| ValueColors::styled(anstyle::AnsiColor::Cyan.on_default(), text);
        let number = ValueColors::styled(anstyle::AnsiColor::Yellow.on_default(), "2");
        format!(
            "(defn scale ({} i64 {} i64 (defaults {} {number})))",
            keyword(":size"),
            keyword(":factor"),
            keyword(":factor"),
        )
    }

    fn page_on_a_terminal(name: &str, environment: &[(&str, &str)], flags: &[&str]) -> String {
        let environment: Vec<(&str, &str)> = [("TERM", "xterm")]
            .into_iter()
            .chain(environment.iter().copied())
            .collect();
        let arguments: Vec<&str> = ["doc"]
            .into_iter()
            .chain(flags.iter().copied())
            .chain(["--file", "scale.knv", "scale"])
            .collect();
        Sandbox::admitted(name)
            .with_file("scale.knv", Self::SCALE_PROGRAM)
            .compiler_on_a_terminal(&environment, &arguments)
            .assert_exit_code(0)
            .stdout()
            .replace("\r\n", "\n")
    }
}

#[test]
fn color_doc_header_on_a_terminal_and_leave_the_docstring_plain() {
    let page = DocColors::page_on_a_terminal("color_doc_header", &[], &[]);
    let expected = format!("{}{}", DocColors::painted_header(), DocColors::SCALE_BODY);
    assert!(page.ends_with(&expected), "{page:?}");
}

#[test]
fn color_doc_header_below_the_type_line() {
    let page = DocColors::page_on_a_terminal("color_doc_typed_header", &[], &["--types"]);
    let expected = format!("{}{}", DocColors::painted_header(), DocColors::SCALE_BODY);
    assert!(page.ends_with(&expected), "{page:?}");
}

#[test]
fn color_stays_off_the_doc_header_when_no_color_is_set() {
    let page = DocColors::page_on_a_terminal("color_doc_no_color", &[("NO_COLOR", "1")], &[]);
    let expected = format!("{}{}", DocColors::SCALE_HEADER, DocColors::SCALE_BODY);
    assert!(page.ends_with(&expected), "{page:?}");
}
