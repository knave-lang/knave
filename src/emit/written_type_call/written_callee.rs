use crate::emit::identifier::Identifier;

pub(super) struct WrittenCallee<'t> {
    path: &'t str,
    turbofish: Option<&'t str>,
}

impl<'t> WrittenCallee<'t> {
    const TURBOFISH_START: &'static str = "::<";
    const INFERRED_TYPE: &'static str = "_";

    pub(super) fn of(callee: &'t str) -> Self {
        let written = callee
            .strip_suffix('>')
            .and_then(|callee| callee.split_once(Self::TURBOFISH_START));
        match written {
            Some((path, turbofish)) => Self {
                path,
                turbofish: Some(turbofish),
            },
            None => Self {
                path: callee,
                turbofish: None,
            },
        }
    }

    pub(super) fn path(&self) -> &'t str {
        self.path
    }

    pub(super) fn type_arguments(&self) -> Vec<&'t str> {
        self.turbofish
            .map_or_else(Vec::new, |turbofish| turbofish.split(',').collect())
    }

    pub(super) fn writes_every_type(&self) -> bool {
        self.turbofish.is_some_and(Self::is_written)
    }

    pub(super) fn is_written(ty: &str) -> bool {
        Identifier::all_in(ty).all(|identifier| identifier != Self::INFERRED_TYPE)
    }
}

#[cfg(test)]
mod tests {
    use super::WrittenCallee;

    #[test]
    fn a_callee_without_a_turbofish_writes_no_type() {
        let callee = WrittenCallee::of("to_string");
        assert_eq!(callee.path(), "to_string");
        assert!(callee.type_arguments().is_empty());
        assert!(!callee.writes_every_type());
    }

    #[test]
    fn a_turbofish_holds_the_type_arguments() {
        let callee = WrittenCallee::of("collect::<Vec<{a}>>");
        assert_eq!(callee.path(), "collect");
        assert_eq!(callee.type_arguments(), ["Vec<{a}>"]);
        assert_eq!(
            WrittenCallee::of("convert::<{to}, _>").type_arguments(),
            ["{to}", " _"]
        );
    }

    #[test]
    fn a_turbofish_with_an_inferred_part_does_not_write_every_type() {
        assert!(WrittenCallee::of("sum::<{a}>").writes_every_type());
        assert!(!WrittenCallee::of("sum::<_>").writes_every_type());
        assert!(!WrittenCallee::of("collect::<Map<{a}, _>>").writes_every_type());
    }
}
