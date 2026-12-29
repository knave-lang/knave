pub enum Keys<'a> {
    AtPrompt(&'a str),
    AtPromptAfter(&'a str, &'a str),
    AfterOutput(&'a str, &'a str),
    BytesAtPrompt(&'a [u8]),
}

impl Keys<'_> {
    pub const END_OF_INPUT: &'static str = "\u{4}";
    pub const INTERRUPT: &'static str = "\u{3}";
    pub const LEFT: &'static str = "\u{1b}[D";
    pub const PASTE_START: &'static str = "\u{1b}[200~";
    pub const PASTE_END: &'static str = "\u{1b}[201~";
}
