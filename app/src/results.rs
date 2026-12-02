// The rows of one search, in the order the launcher lists them, and the row that is selected.
// The engine's events carry their search's seq, and a `Results` takes only those of its own.

use crate::Event;
use crate::extensions::{Row, RowAction};

#[derive(Default)]
pub struct Results {
    seq: u64,
    searching: bool,
    rows: Vec<Row>,
    selected: usize,
}

impl Results {
    /// Follows search `seq` from now on. The rows of the search before stay until this one starts.
    pub fn search(&mut self, seq: u64) {
        self.seq = seq;
        self.searching = true;
    }

    /// Takes an event of its search and says what that changed; any other event comes back.
    /// `pinned` is whether the selected row's action menu is open.
    pub fn take(&mut self, event: Event, pinned: bool) -> Change {
        match event {
            Event::SearchStarted(seq) if seq == self.seq => {
                self.rows.clear();
                self.selected = 0;
                Change::Started
            }
            Event::Row(seq, row) if seq == self.seq => {
                // Rows without a section come first, then each section in the order it first appears;
                // within either, after every row that ranks as high, so equal scores keep their arrival order.
                let rank = |r: &Row| (!r.fallback, r.score);
                let same = |r: &Row| r.section == row.section;
                let start = match row.section {
                    Some(_) => self.rows.iter().position(same).unwrap_or(self.rows.len()),
                    None => 0,
                };
                let end = start + self.rows[start..].iter().take_while(|r| same(r)).count();
                let index = start + self.rows[start..end].partition_point(|r| rank(r) >= rank(&row));
                self.rows.insert(index, row);
                // The top row stays selected until the user moves or opens its menu; then their row stays chosen.
                if (self.selected > 0 || pinned) && index <= self.selected {
                    self.selected += 1;
                }
                Change::Row(index)
            }
            Event::SearchError(seq, message) if seq == self.seq => Change::Error(message),
            Event::SearchDone(seq) if seq == self.seq => {
                self.searching = false;
                Change::Done
            }
            other => Change::Other(other),
        }
    }

    pub fn seq(&self) -> u64 {
        self.seq
    }

    /// Whether its search has yet to finish.
    pub fn searching(&self) -> bool {
        self.searching
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn selected(&self) -> usize {
        self.selected
    }

    pub fn select(&mut self, index: usize) {
        self.selected = index;
    }

    /// The selected row's extra actions, when it has any.
    pub fn actions(&self) -> Option<&[RowAction]> {
        self.rows.get(self.selected).map(|row| row.actions.as_slice()).filter(|actions| !actions.is_empty())
    }

    /// The list as drawn: the rows, with a heading above the first row of each section. Headings are not selectable.
    pub fn entries(&self) -> Vec<Entry<'_>> {
        let mut entries = Vec::new();
        for (index, row) in self.rows.iter().enumerate() {
            if let Some(section) =
                row.section.as_deref().filter(|s| index == 0 || self.rows[index - 1].section.as_deref() != Some(s))
            {
                entries.push(Entry::Heading(section));
            }
            entries.push(Entry::Row(index));
        }
        entries
    }
}

/// What an event changed in a search's rows.
pub enum Change {
    /// The search started, so the rows of the one before are gone.
    Started,
    /// A row was listed at this index.
    Row(usize),
    /// An extension's error in the search.
    Error(String),
    Done,
    /// Nothing: the event is not one of this search's.
    Other(Event),
}

pub enum Entry<'a> {
    Heading(&'a str),
    Row(usize),
}
