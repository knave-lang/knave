pub struct AssigningTemplate<'t> {
    target: &'t str,
    value_position: usize,
}

impl<'t> AssigningTemplate<'t> {
    pub fn of(template: &'t str, argument_count: usize) -> Option<Self> {
        let value_position = argument_count.checked_sub(1)?;
        let assigned_value = format!(" = {{{value_position}}}");
        Some(Self {
            target: template.strip_suffix(assigned_value.as_str())?,
            value_position,
        })
    }

    pub fn target(&self) -> &'t str {
        self.target
    }

    pub fn value_position(&self) -> usize {
        self.value_position
    }
}

#[cfg(test)]
mod tests {
    use super::AssigningTemplate;

    #[test]
    fn a_template_that_assigns_its_last_argument_gives_the_target_and_the_value() {
        let assigning = AssigningTemplate::of("{0}[{1}] = {2}", 3).expect("an assignment");
        assert_eq!(assigning.target(), "{0}[{1}]");
        assert_eq!(assigning.value_position(), 2);
    }

    #[test]
    fn a_template_that_assigns_no_last_argument_is_no_assignment() {
        assert!(AssigningTemplate::of("{0}[{2}] = {1}", 3).is_none());
        assert!(AssigningTemplate::of("{0}.push({1})", 2).is_none());
        assert!(AssigningTemplate::of("drop_all()", 0).is_none());
    }
}
