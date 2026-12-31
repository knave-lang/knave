use std::ops::Range;

use super::dependency_reader::DependencyReader;
use super::dependency_section::DependencySection;
use super::fields::FieldScanner;
use super::section::Section;
use super::vocabulary::ProjectVocabulary;
use crate::reader::Form;

pub struct CrateEntry {
    pub name: String,
    pub version: String,
    pub features: Vec<String>,
}

pub struct ProjectEditor<'t> {
    text: &'t str,
    project: &'t Form,
    vocabulary: &'t ProjectVocabulary,
}

impl CrateEntry {
    fn text(&self) -> String {
        let mut text = format!("({} \"{}\"", self.name, self.version);
        if !self.features.is_empty() {
            let features: Vec<String> = self
                .features
                .iter()
                .map(|feature| format!("\"{feature}\""))
                .collect();
            text.push_str(&format!(" :features ({})", features.join(" ")));
        }
        text.push(')');
        text
    }
}

impl<'t> ProjectEditor<'t> {
    const LINE_SPACE: [char; 2] = [' ', '\t'];
    const NEWLINE: char = '\n';
    const COMMENT: char = ';';
    const LINE_BREAKS: [&'static str; 2] = ["\r\n", "\n"];

    pub fn of(text: &'t str, forms: &'t [Form], vocabulary: &'t ProjectVocabulary) -> Option<Self> {
        let project = forms
            .iter()
            .find(|form| Self::head_named(form, vocabulary.head()))?;
        Some(Self {
            text,
            project,
            vocabulary,
        })
    }

    pub fn with_crate(&self, section: DependencySection, entry: &CrateEntry) -> String {
        let Some(section_form) = self.section(section) else {
            let new_section = format!(
                "\n({} {})",
                self.vocabulary.section_name(Section::Dependency(section)),
                entry.text()
            );
            return self.splice(Self::before_close(self.project), &new_section);
        };
        match Self::entry_named(section_form, &entry.name) {
            Some(listed) => self.splice(listed.span().range(), &entry.text()),
            None => self.splice(
                Self::before_close(section_form),
                &format!(" {}", entry.text()),
            ),
        }
    }

    pub fn with_field(&self, key: &str, value: &str) -> Option<String> {
        let Some(listed) = self.field_value(key) else {
            return Some(self.with_new_field(&format!(":{key} {value}")));
        };
        let range = listed.span().range();
        let holds_value = self.text[range.clone()] == *value;
        (!holds_value).then(|| self.splice(range, value))
    }

    fn field_value(&self, key: &str) -> Option<&'t Form> {
        let parts = Self::entries(self.project);
        let position = parts
            .iter()
            .position(|part| FieldScanner::key_of(part) == Some(key))?;
        parts.get(position + 1)
    }

    pub fn without_crate(&self, section: DependencySection, name: &str) -> Option<String> {
        let section_form = self.section(section)?;
        let listed = Self::entry_named(section_form, name)?;
        let only_entry = Self::entries(section_form).len() == 1;
        let removed = if only_entry { section_form } else { listed };
        Some(self.splice(self.with_leading_space(removed), ""))
    }

    fn section(&self, section: DependencySection) -> Option<&'t Form> {
        let name = self.vocabulary.section_name(Section::Dependency(section));
        Self::entries(self.project)
            .iter()
            .find(|form| Self::head_named(form, name))
    }

    fn entry_named<'f>(section_form: &'f Form, name: &str) -> Option<&'f Form> {
        Self::entries(section_form).iter().find(|entry| {
            entry
                .as_list()
                .and_then(|parts| parts.first())
                .and_then(DependencyReader::bare_name)
                == Some(name)
        })
    }

    fn entries(form: &Form) -> &[Form] {
        form.as_list()
            .map_or(&[], |parts| parts.get(1..).unwrap_or(&[]))
    }

    fn head_named(form: &Form, name: &str) -> bool {
        form.as_list()
            .and_then(|parts| parts.first())
            .and_then(|head| head.as_symbol())
            .is_some_and(|head| head.name() == name)
    }

    fn with_new_field(&self, field: &str) -> String {
        let name_end = Self::name_end(self.project);
        match self.comment_end_after(name_end) {
            Some(comment_end) => self.splice(
                comment_end..comment_end,
                &format!("{}{field}", Self::NEWLINE),
            ),
            None => self.splice(name_end..name_end, &format!(" {field}")),
        }
    }

    fn name_end(project: &Form) -> usize {
        Self::entries(project)
            .first()
            .expect("a loaded project form has a name")
            .span()
            .range()
            .end
    }

    fn comment_end_after(&self, position: usize) -> Option<usize> {
        let line = self.text[position..].lines().next()?;
        let commented = line
            .trim_start_matches(Self::LINE_SPACE)
            .starts_with(Self::COMMENT);
        commented.then_some(position + line.len())
    }

    fn before_close(form: &Form) -> Range<usize> {
        let close = form.span().range().end - 1;
        close..close
    }

    fn with_leading_space(&self, form: &Form) -> Range<usize> {
        let range = form.span().range();
        let start = self.text[..range.start]
            .trim_end_matches(Self::LINE_SPACE)
            .len();
        let after = &self.text[range.end..];
        let line_end = range.end + (after.len() - after.trim_start_matches(Self::LINE_SPACE).len());
        let starts_line = start == 0 || self.text[..start].ends_with(Self::NEWLINE);
        let line_break = Self::LINE_BREAKS
            .iter()
            .find(|line_break| self.text[line_end..].starts_with(*line_break))
            .map_or(0, |line_break| line_break.len());
        if starts_line && line_break > 0 {
            return start..line_end + line_break;
        }
        start..range.end
    }
    fn splice(&self, range: Range<usize>, replacement: &str) -> String {
        format!(
            "{}{replacement}{}",
            &self.text[..range.start],
            &self.text[range.end..]
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{CrateEntry, ProjectEditor};
    use crate::project::level_words::LevelWords;
    use crate::project::lint_defaults::LintDefaultEntries;
    use crate::project::section_names::SectionNames;
    use crate::project::{DependencySection, LintLevel, ProjectNames};
    use crate::reader::Reader;
    use crate::source::SourceMap;

    fn edited(text: &str, edit: impl Fn(&ProjectEditor<'_>) -> Option<String>) -> Option<String> {
        let mut sources = SourceMap::default();
        let source = sources.add("project", text);
        let forms = Reader::new(sources.file(source))
            .read()
            .expect("the text reads");
        let sections = SectionNames {
            libraries: "libraries".to_string(),
            dependencies: "dependencies".to_string(),
            dev_dependencies: "dev-dependencies".to_string(),
            lints: "lints".to_string(),
            exported_tasks: "exported-tasks".to_string(),
        };
        let levels = LevelWords::new(
            LintLevel::ALL
                .into_iter()
                .zip(["allow", "warn", "deny"])
                .map(|(level, word)| (level, word.to_string()))
                .collect(),
        );
        let vocabulary = ProjectNames::new("defproject".to_string(), sections, levels)
            .with_lint_defaults(&LintDefaultEntries::completed_notes("", "deny"))
            .expect("the lint defaults read");
        edit(&ProjectEditor::of(text, &forms, &vocabulary).expect("the text holds a project"))
    }

    fn entry(features: &[&str]) -> CrateEntry {
        CrateEntry {
            name: "fake-json".to_string(),
            version: "1.4.2".to_string(),
            features: features.iter().map(|feature| feature.to_string()).collect(),
        }
    }

    #[test]
    fn adding_to_a_project_without_the_section_creates_it() {
        let text = edited("(defproject demo)\n", |editor| {
            Some(editor.with_crate(DependencySection::Dependencies, &entry(&["derive"])))
        });
        assert_eq!(
            text.as_deref(),
            Some(
                "(defproject demo\n(dependencies (fake-json \"1.4.2\" :features (\"derive\"))))\n"
            )
        );
    }

    #[test]
    fn adding_to_a_section_appends_the_entry() {
        let text = edited(
            "(defproject demo (dependencies (other \"1.0\")))\n",
            |editor| Some(editor.with_crate(DependencySection::Dependencies, &entry(&[]))),
        );
        assert_eq!(
            text.as_deref(),
            Some("(defproject demo (dependencies (other \"1.0\") (fake-json \"1.4.2\")))\n")
        );
    }

    #[test]
    fn adding_a_listed_crate_replaces_its_entry() {
        let text = edited(
            "(defproject demo (dev-dependencies (fake-json \"1.0\")))\n",
            |editor| Some(editor.with_crate(DependencySection::DevDependencies, &entry(&[]))),
        );
        assert_eq!(
            text.as_deref(),
            Some("(defproject demo (dev-dependencies (fake-json \"1.4.2\")))\n")
        );
    }

    #[test]
    fn removing_one_of_several_entries_keeps_the_section() {
        let text = edited(
            "(defproject demo (dependencies (other \"1.0\") (fake-json \"1.4.2\")))\n",
            |editor| editor.without_crate(DependencySection::Dependencies, "fake-json"),
        );
        assert_eq!(
            text.as_deref(),
            Some("(defproject demo (dependencies (other \"1.0\")))\n")
        );
    }

    #[test]
    fn removing_the_last_entry_removes_the_section() {
        let text = edited(
            "(defproject demo (dependencies (fake-json \"1.4.2\")))\n",
            |editor| editor.without_crate(DependencySection::Dependencies, "fake-json"),
        );
        assert_eq!(text.as_deref(), Some("(defproject demo)\n"));
    }

    #[test]
    fn removing_an_entry_after_a_comment_keeps_the_comment() {
        let text = edited(
            "(defproject demo\n  (dependencies ; first\n    (other \"1.0\")\n    ; json\n    (fake-json \"1.4.2\")))\n",
            |editor| editor.without_crate(DependencySection::Dependencies, "fake-json"),
        );
        assert_eq!(
            text.as_deref(),
            Some(
                "(defproject demo\n  (dependencies ; first\n    (other \"1.0\")\n    ; json\n))\n"
            )
        );
    }

    #[test]
    fn removing_a_section_after_a_comment_keeps_the_comment() {
        let text = edited(
            "(defproject demo ; the demo\n  (dependencies (fake-json \"1.4.2\")))\n",
            |editor| editor.without_crate(DependencySection::Dependencies, "fake-json"),
        );
        assert_eq!(text.as_deref(), Some("(defproject demo ; the demo\n)\n"));
    }

    #[test]
    fn removing_the_entry_after_a_section_comment_keeps_the_comment() {
        let text = edited(
            "(defproject demo\n  (dependencies ; crates\n    (other \"1.0\")\n    (fake-json \"1.4.2\")))\n",
            |editor| editor.without_crate(DependencySection::Dependencies, "other"),
        );
        assert_eq!(
            text.as_deref(),
            Some("(defproject demo\n  (dependencies ; crates\n    (fake-json \"1.4.2\")))\n")
        );
    }

    #[test]
    fn removing_an_entry_on_its_own_line_removes_a_crlf_line() {
        let text = edited(
            "(defproject demo\r\n  (dependencies\r\n    (other \"1.0\")\r\n    (fake-json \"1.4.2\")))\r\n",
            |editor| editor.without_crate(DependencySection::Dependencies, "other"),
        );
        assert_eq!(
            text.as_deref(),
            Some("(defproject demo\r\n  (dependencies\r\n    (fake-json \"1.4.2\")))\r\n")
        );
    }

    #[test]
    fn setting_a_field_the_project_lacks_writes_it_after_the_name() {
        let text = edited(
            "(defproject demo (dependencies (other \"1.0\")))\n",
            |editor| editor.with_field("knave", "\"0.19.0\""),
        );
        assert_eq!(
            text.as_deref(),
            Some("(defproject demo :knave \"0.19.0\" (dependencies (other \"1.0\")))\n")
        );
    }

    #[test]
    fn setting_a_field_after_a_commented_name_keeps_the_comment_on_the_name() {
        let text = edited(
            "(defproject demo ; the name\n  :version \"1.0.0\")\n",
            |editor| editor.with_field("knave", "\"0.19.0\""),
        );
        assert_eq!(
            text.as_deref(),
            Some("(defproject demo ; the name\n:knave \"0.19.0\"\n  :version \"1.0.0\")\n")
        );
    }

    #[test]
    fn setting_a_listed_field_replaces_its_value() {
        let text = edited(
            "(defproject demo\n  :knave \"0.18.0\" ; pinned\n)\n",
            |editor| editor.with_field("knave", "\"0.19.0\""),
        );
        assert_eq!(
            text.as_deref(),
            Some("(defproject demo\n  :knave \"0.19.0\" ; pinned\n)\n")
        );
    }

    #[test]
    fn setting_a_field_to_its_value_changes_nothing() {
        let text = edited("(defproject demo :knave \"0.19.0\")\n", |editor| {
            editor.with_field("knave", "\"0.19.0\"")
        });
        assert_eq!(text, None);
    }

    #[test]
    fn removing_an_unlisted_crate_changes_nothing() {
        let text = edited(
            "(defproject demo (dependencies (other \"1.0\")))\n",
            |editor| editor.without_crate(DependencySection::Dependencies, "fake-json"),
        );
        assert_eq!(text, None);
        let text = edited("(defproject demo)\n", |editor| {
            editor.without_crate(DependencySection::Dependencies, "fake-json")
        });
        assert_eq!(text, None);
    }
}
