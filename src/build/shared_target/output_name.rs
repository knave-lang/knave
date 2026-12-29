use std::path::Path;

pub struct OutputName<'n> {
    stem: &'n str,
    unit: &'n str,
}

impl<'n> OutputName<'n> {
    const UNIT_DIGITS: usize = 16;

    pub fn parse(file_name: &'n str) -> Option<Self> {
        let (stem, unit) = Self::without_extensions(file_name).rsplit_once('-')?;
        Self::is_unit(unit).then_some(Self { stem, unit })
    }

    pub fn unit_of(path: &'n Path) -> Option<&'n str> {
        path.iter()
            .rev()
            .filter_map(|part| part.to_str())
            .find_map(Self::parse)
            .map(|name| name.unit)
    }

    pub fn without_extensions(file_name: &str) -> &str {
        file_name.split('.').next().unwrap_or(file_name)
    }

    pub fn unit(&self) -> &'n str {
        self.unit
    }

    pub fn stem(&self) -> &'n str {
        self.stem
    }

    pub fn is_unit(text: &str) -> bool {
        text.len() == Self::UNIT_DIGITS && text.bytes().all(|byte| byte.is_ascii_hexdigit())
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::OutputName;

    #[test]
    fn a_unit_is_the_hash_that_ends_a_name() {
        let name = OutputName::parse("libserde_core-0265404a0478bb6b.rlib");
        assert_eq!(name.map(|name| name.unit()), Some("0265404a0478bb6b"));
    }

    #[test]
    fn a_name_without_a_whole_hash_has_no_unit() {
        for file_name in ["rmetaAbCd", "app-1437e349", "app-3dw4fop5ncnlsaaa"] {
            assert!(OutputName::parse(file_name).is_none(), "{file_name}");
        }
    }

    #[test]
    fn the_unit_of_a_path_is_its_innermost() {
        let path = Path::new("/target-0000000000000000/debug/build/zmij-f4cd7b1504cc8058/out");
        assert_eq!(OutputName::unit_of(path), Some("f4cd7b1504cc8058"));
    }
}
