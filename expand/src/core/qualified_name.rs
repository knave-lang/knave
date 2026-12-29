use super::ModulePath;

pub struct QualifiedName<'n>(&'n str);

impl<'n> QualifiedName<'n> {
    pub fn new(name: &'n str) -> Self {
        Self(name)
    }

    pub fn is_qualified(&self) -> bool {
        self.0.contains(ModulePath::SEPARATOR)
    }

    pub fn owner(&self) -> Option<&'n str> {
        self.0
            .rsplit_once(ModulePath::SEPARATOR)
            .map(|(owner, _)| owner)
    }

    pub fn last_segment(&self) -> Option<&'n str> {
        self.0
            .rsplit_once(ModulePath::SEPARATOR)
            .map(|(_, last_segment)| last_segment)
    }
}

#[cfg(test)]
mod tests {
    use super::QualifiedName;

    #[test]
    fn a_qualified_name_ends_in_its_last_segment() {
        let name = QualifiedName::new("text/shape/circle");
        assert_eq!(name.last_segment(), Some("circle"));
    }

    #[test]
    fn a_qualified_name_belongs_to_what_stands_before_its_last_segment() {
        let name = QualifiedName::new("text/shape/circle");
        assert_eq!(name.owner(), Some("text/shape"));
    }

    #[test]
    fn an_unqualified_name_has_no_last_segment() {
        assert_eq!(QualifiedName::new("circle").last_segment(), None);
    }

    #[test]
    fn a_name_with_a_separator_is_qualified() {
        assert!(QualifiedName::new("shape/circle").is_qualified());
    }

    #[test]
    fn a_name_without_a_separator_is_not_qualified() {
        assert!(!QualifiedName::new("circle").is_qualified());
    }
}
