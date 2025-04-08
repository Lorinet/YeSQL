use std::fs::File;
use std::io::{BufRead, BufReader, Write};
use std::iter::{Rev, Skip};
use std::path::Path;
use std::slice::Iter;
use trie::Trie;
use crate::suggestions::TokenSuggestions;

/// Wrapper around a trie containing command/input history, extended with purpose-specific functionality.
/// The trie's associated value type is a number which indicates the order of commands in the trie.
/// This is necessary for accessing the commands sequentially in time.
pub struct History {
    file: Option<File>,
    trie: Trie<usize>,
    current_index: usize,
}

impl History {
    /// Creates a history trie from an optional history file
    pub fn new(history_file: Option<&Path>) -> History {
        let file = if let Some(history_file) = history_file {
            File::options().read(true).write(true).create(true).open(history_file).ok()
        } else {
            None
        };
        let mut trie = Trie::new();
        let mut imax = 0;
        if let Some(file) = &file {
            let reader = BufReader::new(file);
            for (i, line) in reader.lines().enumerate() {
                if let Ok(line) = line {
                    trie.insert(line.as_str(), i);
                    imax = i;
                }
            }
        }
        let current_index = imax + 1;
        History {
            file,
            trie,
            current_index,
        }
    }

    /// Appends an input string to the trie, and optionally saves it to the history file, if present
    pub fn push(&mut self, line: &str) {
        if line.is_empty() {
            return;
        }
        if let Some(file) = &mut self.file {
            let _ = file.write(format!("{}\n", line).into_bytes().as_slice());
            let _ = file.flush();
        }
        let (index, inserted) = self.trie.insert(line, self.current_index);
        self.current_index += 1;
        if !inserted {
            *index = self.current_index;
        }
    }

    /// Creates a suggestions trie from the history trie, to be merged with command suggestions
    pub fn as_suggestions_trie(&self) -> Trie<Box<TokenSuggestions>> {
        let mut trie = Trie::<Box<TokenSuggestions>>::new();
        for (key, _) in self.trie.iter() {
            trie.insert(key.as_str(), Box::default());
        }
        trie
    }

    /// Returns a subtree of the history trie collected in an ordered list.
    /// Used to only get completions having specified prefix.
    pub fn subtrie_slice(&self, prefix: &str) -> HistorySlice {
        let trie = self.trie.subtrie(prefix);
        if let Some(trie) = trie {
            let mut list_pairs = trie.iter().collect::<Vec<(String, &usize)>>();
            list_pairs.sort_by(|(_, i1), (_, i2)| i1.cmp(i2));
            let list_pairs = list_pairs.into_iter().map(|(line, _)| line).collect::<Vec<String>>();
            HistorySlice::new(list_pairs)
        } else {
            HistorySlice::default()
        }
    }

    pub fn len(&self) -> usize {
        self.trie.len()
    }
}

/// Represents an ordered list of input history lines that can be iterated forwards and backwards.
pub struct HistorySlice {
    list: Vec<String>,
}

impl Default for HistorySlice {
    /// Constructs an empty HistorySlice
    fn default() -> Self {
        HistorySlice {
            list: Vec::new(),
        }
    }
}

impl HistorySlice {
    /// Constructs a HistorySlice from an ordered vector of strings
    fn new(list: Vec<String>) -> HistorySlice {
        HistorySlice {
            list
        }
    }

    /// Returns a double direction iterator over references to elements contained in the list
    pub fn iter(&self) -> HistoryIterator {
        HistoryIterator::new(self)
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }
}

pub trait ForwardBackwardIterator : Iterator {
    /// Devances the iterator and yields previous element
    fn prev(&mut self) -> Option<Self::Item>;
}

/// A double direction iterator over references to items in a HistorySlice
pub struct HistoryIterator<'a> {
    history: &'a HistorySlice,
    index: usize,
}

impl<'a> HistoryIterator<'a> {
    /// Constructs a new HistoryIterator of a HistorySlice
    fn new(history: &'a HistorySlice) -> HistoryIterator<'a> {
        HistoryIterator {
            history,
            index: 0,
        }
    }
}

impl<'a> Iterator for HistoryIterator<'a> {
    type Item = &'a str;

    /// Yields reference to the next history line (the previous input, backwards in time)
    fn next(&mut self) -> Option<Self::Item> {
        if self.history.len() == 0 {
            return None;
        }
        self.index += 1;
        if self.index >= self.history.len() {
            self.index = 0;
        }
        Some(self.history.list[self.index].as_str())
    }
}

impl<'a> ForwardBackwardIterator for HistoryIterator<'a> {
    /// Yields reference to the previous history line (the next input, forwards in time)
    fn prev(&mut self) -> Option<Self::Item> {
        if self.history.len() == 0 {
            return None;
        }
        if self.index == 0 {
            self.index = self.history.len();
        }
        self.index -= 1;
        Some(self.history.list[self.index].as_str())
    }
}