pub(super) struct BracketPairs;

impl BracketPairs {
    const OPENERS: &'static str = "([{";
    const CLOSERS: &'static str = ")]}";

    pub fn closer_of(symbol: char) -> Option<char> {
        let position = Self::OPENERS.find(symbol)?;
        Self::CLOSERS[position..].chars().next()
    }

    pub fn is_closer(symbol: char) -> bool {
        Self::CLOSERS.contains(symbol)
    }
}
