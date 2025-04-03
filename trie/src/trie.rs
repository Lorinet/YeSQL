use std::hash::Hash;
use std::rc::Rc;
use std::cell::RefCell;
use std::ops::Deref;
use std::str::Chars;
use crate::hash_table::{HashEntry, HashTable};

/// A trie (prefix tree) is a tree data structure used for storage of string keys and retrieval of their associated values.
/// This implementation uses hash tables to map characters to nodes, which are `Trie<V>` instances by themselves
#[derive(Debug, Clone)]
pub struct Trie<V>
    where V: Clone {
    value: Option<V>,
    kids: HashTable<char, Trie<V>>,
    size: usize,
}

impl<V> Default for Trie<V>
    where V: Clone {
    fn default() -> Self {
        Trie {
            value: None,
            kids: HashTable::default(),
            size: 0,
        }
    }
}

impl<V> Trie<V> where V: Clone {
    pub fn new() -> Trie<V> {
        Self::default()
    }

    /// Insert a key/value pair into the trie
    pub fn insert(&mut self, key: &str, value: V) -> (&mut V, bool) {
        let (reference, newly_added) = self.insert_iterative(key, value);
        let unsafe_reference = unsafe {
            (reference as *mut V).as_mut().unwrap()
        };
        if newly_added {
            self.size += 1;
        }
        (unsafe_reference, newly_added)
    }

    /// Traverse the trie using the key and add necessary nodes
    fn insert_iterative(&mut self, key: &str, value: V) -> (&mut V, bool) {
        let mut increase = true;
        let mut node = self;
        for (i, character) in key.chars().enumerate() {
            let (trie, was_present) = node.kids.entry(character);
            node = trie;
            if i == key.len() - 1 && was_present {
                increase = false;
            }
        }
        node.value = Some(value);
        (node.value.as_mut().unwrap(), increase)
    }

    /// Delete key/value pair from trie
    pub fn delete(&mut self, key: &str) -> Option<V> {
        let val = self.delete_recursive(&mut key.chars()).1;
        if val.is_some() {
            self.size -= 1;
        }
        val
    }

    /// Recursively find and delete nodes associated with key
    fn delete_recursive(&mut self, iter: &mut Chars) -> (bool, Option<V>) {
        let char = iter.next();
        if let Some(char) = char {
            let (last, bring) = self.kids[char].delete_recursive(iter);
            let taken = self.kids.remove(char);
            if last {
                if let Some(node) = taken {
                    (false, node.value)
                } else {
                    (false, None)
                }
            } else {
                (false, bring)
            }
        } else {
            (true, None)
        }
    }

    /// Find and retrieve reference to value associated with key
    /// If key is not found in the trie, returns `None`
    pub fn find(&self, key: &str) -> Option<&V> {
        let mut node = self;
        for character in key.chars() {
            if let Some(new_node) = node.kids.find(character) {
                node = new_node;
            } else {
                return None;
            }
        }
        node.value.as_ref()
    }

    /// Find and retrieve mutable reference to value associated with key
    /// If key is not found in the trie, returns `None`
    pub fn find_mut(&mut self, key: &str) -> Option<&mut V> {
        let mut node = self;
        for character in key.chars() {
            if let Some(new_node) = node.kids.find_mut(character) {
                node = new_node;
            } else {
                return None;
            }
        }
        node.value.as_mut()
    }

    /// Get reference to a subtree of a given prefix contained in the trie
    pub fn subtrie(&self, key: &str) -> Option<&Trie<V>> {
        let mut node = self;
        for character in key.chars() {
            if let Some(new_node) = node.kids.find(character) {
                node = new_node;
            } else {
                return None;
            }
        }
        Some(node)
    }

    /// Merge a trie with self
    pub fn merge(&mut self, other: Trie<V>) {
        for (key, value) in other.iter() {
            self.insert(key.as_str(), value.clone());
        }
    }

    /// Count of keys stored in trie
    pub fn len(&self) -> usize {
        self.size
    }

    /// Get iterator over elements in trie
    pub fn iter(&self) -> TrieIterator<V> {
        TrieIterator::new(self)
    }
}

/// Iterator over elements in trie
pub struct TrieIterator<'a, V>
    where V: Clone {
    trie: &'a Trie<V>,
    iterators: Vec<Box<dyn Iterator<Item = &'a crate::hash_table::HashEntry<char, Trie<V>>> + 'a>>,
    word: String,
}

impl<'a, V> TrieIterator<'a, V>
    where V: Clone {
    /// Constructs a `TrieIterator` over given trie
    fn new(trie: &'a Trie<V>) -> TrieIterator<'a, V> {
        TrieIterator {
            trie,
            iterators: vec![Box::new(trie.kids.iter())],
            word: String::new(),
        }
    }
}

impl<'a, V> Iterator for TrieIterator<'a, V>
    where V: Clone {
    type Item = (String, &'a V);

    /// Consumes and returns one (key, value reference) pair from the iterator
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(iter) = self.iterators.iter_mut().last() {
                let next = iter.next();
                if let Some(next) = next {
                    self.word += next.key().to_string().as_str();
                    self.iterators.push(Box::new(next.value().kids.iter()));
                    if let Some(value) = &next.value().value {
                        return Some((self.word.clone(), value));
                    }
                } else {
                    self.iterators.pop();
                    if self.word.len() > 0 {
                        self.word.remove(self.word.len() - 1);
                    }
                }
            } else {
                return None;
            }
        }
        return None;
    }
}
