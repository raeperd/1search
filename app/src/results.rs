// The rows the engine's searches find, in the order the launcher lists them, and the row that is
// selected. The engine's events carry their search's seq, and only the latest search counts: an
// older one's events are dropped. A `run` hotkey's search gathers its rows in the background.

use crate::Event;
use crate::extensions::{Row, RowAction};

#[derive(Default)]
pub struct Results {
    /// The seq of the latest search, the list's own or a `run` hotkey's.
    seq: u64,
    searching: bool,
    rows: Vec<Row>,
    selected: usize,
    /// A `run` hotkey's search in the background, and the rows it found so far.
    running: Option<(u64, Vec<Row>)>,
}

impl Results {
    /// The seq to ask the engine with for the list's next search. The rows listed stay until that search starts.
    pub fn begin(&mut self) -> u64 {
        self.seq += 1;
        self.searching = true;
        self.seq
    }

    /// The seq to ask the engine with for a search in the background, whose rows are not listed;
    /// `handle` answers `Change::Ran` once it is done.
    pub fn begin_run(&mut self) -> u64 {
        self.seq += 1;
        self.running = Some((self.seq, Vec::new()));
        self.seq
    }

    /// Lists nothing, for a launcher that opens afresh.
    pub fn clear(&mut self) {
        self.rows.clear();
        self.selected = 0;
    }

    /// Takes in an event of a search and says what that changed; any other event comes back.
    /// `pinned` is whether the selected row's action menu is open.
    pub fn handle(&mut self, event: Event, pinned: bool) -> Change {
        if let Some((seq, rows)) = &mut self.running {
            match event {
                Event::Row(row_seq, row) if row_seq == *seq => {
                    insert(rows, row);
                    return Change::Nothing;
                }
                Event::SearchDone(done) if done == *seq => {
                    let rows = std::mem::take(rows);
                    self.running = None;
                    // A newer search cancelled this one, so its rows may be partial; a fallback is no result.
                    return Change::Ran(rows.into_iter().find(|row| !row.fallback).filter(|_| done == self.seq));
                }
                Event::SearchStarted(started) | Event::SearchError(started, _) if started == *seq => {
                    return Change::Nothing;
                }
                _ => {}
            }
        }
        match event {
            Event::SearchStarted(seq) if seq == self.seq => {
                self.rows.clear();
                self.selected = 0;
                Change::Started
            }
            Event::Row(seq, row) if seq == self.seq => {
                let index = insert(&mut self.rows, row);
                // The top row stays selected until the user moves or opens its menu; then their row stays chosen.
                if (self.selected > 0 || pinned) && index <= self.selected {
                    self.selected += 1;
                }
                Change::Row(index)
            }
            Event::SearchError(seq, message) if seq == self.seq => Change::Error(message),
            Event::SearchDone(seq) if seq == self.seq => {
                self.searching = false;
                Change::Nothing
            }
            other => Change::Other(other),
        }
    }

    /// Whether the list's search has yet to finish.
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

/// Inserts a row where the launcher lists it and returns its index. Rows without a section come
/// first, then each section in the order it first appears; within either, after every row that
/// ranks as high, so equal scores keep their arrival order.
fn insert(rows: &mut Vec<Row>, row: Row) -> usize {
    let rank = |r: &Row| (!r.fallback, r.score);
    let same = |r: &Row| r.section == row.section;
    let start = match row.section {
        Some(_) => rows.iter().position(same).unwrap_or(rows.len()),
        None => 0,
    };
    let end = start + rows[start..].iter().take_while(|r| same(r)).count();
    let index = start + rows[start..end].partition_point(|r| rank(r) >= rank(&row));
    rows.insert(index, row);
    index
}

/// What an event changed.
pub enum Change {
    /// The list's search started, so the rows of the one before are gone.
    Started,
    /// A row was listed at this index.
    Row(usize),
    /// An extension's error in the list's search.
    Error(String),
    /// The background search is done: its top row, unless it found none or a newer search cancelled it.
    Ran(Option<Row>),
    /// Nothing the launcher has to act on.
    Nothing,
    /// The event is not one of the latest search's: here it is back.
    Other(Event),
}

pub enum Entry<'a> {
    Heading(&'a str),
    Row(usize),
}
