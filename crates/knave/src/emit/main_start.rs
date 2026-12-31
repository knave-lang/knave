use super::fragment::Fragment;

pub struct MainStart<'a> {
    body: &'a mut Vec<Fragment>,
}

impl<'a> MainStart<'a> {
    pub fn of(entry_item: &'a mut [Fragment]) -> Self {
        let body = entry_item
            .iter_mut()
            .rev()
            .find_map(Self::function_body)
            .expect("the entry item holds the main function");
        Self { body }
    }

    pub fn run_first(self, call: &str) {
        self.body
            .splice(0..0, [Fragment::Newline, Fragment::Text(call.to_string())]);
    }

    fn function_body(fragment: &'a mut Fragment) -> Option<&'a mut Vec<Fragment>> {
        let Fragment::Spanned(_, children) = fragment else {
            return None;
        };
        match children.as_mut_slice() {
            [Fragment::Text(_), Fragment::Grouped(_, body), ..] => Some(body),
            _ => None,
        }
    }
}
