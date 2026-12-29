use knave::language::Language;

use crate::support::sandbox::Sandbox;
use crate::support::shelf_library::SHELF_TASK;

pub struct WrittenLib;

impl WrittenLib {
    pub const UNREADABLE: &str = "cannot read `src/shelf.knv`";

    pub fn missing(test_name: &str) -> Sandbox {
        Sandbox::admitted(test_name)
            .with_file(
                &Language::project_file_name(),
                "(defproject shelf :lib \"src/shelf.knv\")\n",
            )
            .with_file("tasks/stock.knv", SHELF_TASK)
    }
}
