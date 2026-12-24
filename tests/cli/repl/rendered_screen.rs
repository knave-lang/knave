pub struct RenderedScreen {
    rows: Vec<Vec<char>>,
    row: usize,
    column: usize,
}

impl RenderedScreen {
    pub const ESCAPE: char = '\u{1b}';

    pub fn of(session: &str) -> String {
        let mut screen = Self {
            rows: vec![Vec::new()],
            row: 0,
            column: 0,
        };
        let mut characters = session.chars();
        while let Some(character) = characters.next() {
            screen.apply(character, &mut characters);
        }
        screen.text()
    }

    pub fn apply(&mut self, character: char, rest: &mut std::str::Chars) {
        match character {
            Self::ESCAPE => self.apply_sequence(rest),
            '\r' => self.column = 0,
            '\n' => self.move_down(),
            _ => self.write(character),
        }
    }

    fn apply_sequence(&mut self, rest: &mut std::str::Chars) {
        rest.next();
        let mut parameters = String::new();
        for character in rest.by_ref() {
            if character.is_ascii_alphabetic() {
                return self.apply_final(character, parameters.parse().unwrap_or(1));
            }
            parameters.push(character);
        }
    }

    fn apply_final(&mut self, last: char, count: usize) {
        match last {
            'A' => self.row = self.row.saturating_sub(count),
            'C' => self.column += count,
            'D' => self.column = self.column.saturating_sub(count),
            'K' => self.rows[self.row].truncate(self.column),
            _ => {}
        }
    }

    fn move_down(&mut self) {
        self.row += 1;
        if self.row == self.rows.len() {
            self.rows.push(Vec::new());
        }
    }

    pub fn write(&mut self, character: char) {
        let row = &mut self.rows[self.row];
        if row.len() <= self.column {
            row.resize(self.column, ' ');
            row.push(character);
        } else {
            row[self.column] = character;
        }
        self.column += 1;
    }

    pub fn text(&self) -> String {
        let rows: Vec<String> = self.rows.iter().map(|row| row.iter().collect()).collect();
        rows.join("\n")
    }
}
