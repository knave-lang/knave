use std::fs;
use std::os::unix::fs::PermissionsExt;

use crate::repl::edited_session::EditedSession;
use crate::support::keys::Keys;
use crate::support::sandbox::Sandbox;

#[test]
fn repl_keeps_history_under_the_state_home() {
    let edited = EditedSession::new("repl_history");
    edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[],
    );
    let recalled = edited.session(
        &[
            Keys::AtPrompt("\u{1b}[A\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[],
    );
    assert!(
        recalled.contains(&EditedSession::printed_number("3")),
        "{recalled:?}"
    );
    assert_eq!(edited.history(), "#V2\n(+ 1 2)\n");
}

#[test]
fn repl_keeps_history_under_the_home_directory() {
    let edited = EditedSession::new("repl_history_home");
    let home = edited.sandbox.directory.join("home");
    let home = home.to_str().expect("the sandbox path is UTF-8");
    edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[("XDG_STATE_HOME", ""), ("HOME", home)],
    );
    let path = EditedSession::history_path("home/.local/state");
    assert_eq!(edited.sandbox.written_file(&path), "#V2\n(+ 1 2)\n");
}

#[test]
fn repl_works_without_history_when_no_state_directory_is_known() {
    let edited = EditedSession::new("repl_history_unknown");
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[("XDG_STATE_HOME", ""), ("HOME", "")],
    );
    assert!(
        session.contains("history is off: no state directory"),
        "{session:?}"
    );
    assert!(
        session.contains(&EditedSession::printed_number("3")),
        "{session:?}"
    );
}

#[test]
fn repl_works_without_history_when_the_state_directory_cannot_be_made() {
    let edited = EditedSession::new("repl_history_blocked");
    fs::write(edited.sandbox.directory.join("blocked"), "").expect("the sandbox accepts files");
    let blocked = edited.sandbox.directory.join("blocked");
    let blocked = blocked.to_str().expect("the sandbox path is UTF-8");
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[("XDG_STATE_HOME", blocked)],
    );
    assert!(
        session.contains("history is off: cannot write"),
        "{session:?}"
    );
    assert_eq!(EditedSession::history_notes(&session), 1, "{session:?}");
}

#[test]
fn repl_works_without_history_when_the_history_cannot_be_read() {
    let edited = EditedSession::new("repl_history_unreadable");
    let path = EditedSession::history_path(Sandbox::STATE_DIRECTORY);
    fs::create_dir_all(edited.sandbox.directory.join(&path))
        .expect("the sandbox accepts directories");
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[],
    );
    assert!(
        session.contains("history is off: cannot read"),
        "{session:?}"
    );
    assert!(
        session.contains(&EditedSession::printed_number("3")),
        "{session:?}"
    );
}

#[test]
fn repl_says_once_that_history_cannot_be_written() {
    let edited = EditedSession::new("repl_history_read_only");
    let path = EditedSession::history_path(Sandbox::STATE_DIRECTORY);
    let file = edited.sandbox.directory.join(&path);
    fs::create_dir_all(file.parent().expect("the history has a directory"))
        .expect("the sandbox accepts directories");
    fs::write(&file, "#V2\n").expect("the sandbox accepts files");
    fs::set_permissions(&file, fs::Permissions::from_mode(Sandbox::READ_ONLY))
        .expect("the sandbox sets permissions");
    let session = edited.session(
        &[
            Keys::AtPrompt("(+ 1 2)\r"),
            Keys::AtPrompt("(+ 3 4)\r"),
            Keys::AtPrompt(Keys::END_OF_INPUT),
        ],
        &[],
    );
    assert!(
        session.contains("history is off: cannot write"),
        "{session:?}"
    );
    assert_eq!(EditedSession::history_notes(&session), 1, "{session:?}");
    assert!(
        session.contains(&EditedSession::printed_number("7")),
        "{session:?}"
    );
}
