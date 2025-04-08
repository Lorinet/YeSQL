use std::fmt::Debug;
use std::{hash, ops, vec};
use std::hash::{Hash, Hasher};
use std::iter::Chain;

//trait Key = PartialEq + Clone + Hash;
//trait Value = Clone + Default;

/// Represents a key/value pair in the hash table
#[derive(Default, Debug, Clone)]
pub struct HashEntry<K, V>
    where
K: PartialEq + Clone + Hash,
V: Clone + Default,
{
    key: K,
    value: V,
}

impl<K, V> HashEntry<K, V>
    where
K: PartialEq + Clone + Hash,
V: Clone + Default,{
    /// Constructs an instance from a key and a value
    pub fn new(key: K, value: V) -> Self {
        HashEntry {
            key,
            value,
        }
    }

    /// Returns reference to key
    pub fn key(&self) -> &K {
        &self.key
    }

    /// Returns reference to value
    pub fn value(&self) -> &V {
        &self.value
    }

    /// Returns mutable reference to value
    pub fn value_mut(&mut self) -> &mut V {
        &mut self.value
    }
}

/// Dynamic hash table data structure.
/// This implementation uses vectors as bucket lists
#[derive(Debug, Clone)]
pub struct HashTable<K, V>
where
    K: PartialEq + Clone + Hash,
    V: Clone + Default, {
    capacity: usize,
    bloat: usize,
    entries: Vec<Vec<HashEntry<K, V>>>,
}

impl<K, V> Default for HashTable<K, V>
where
    K: PartialEq + Clone + Hash,
    V: Clone + Default, {
    /// Creates a hash table with default capacity of 10
    fn default() -> Self {
        Self::new(10)
    }
}

impl<K, V> HashTable<K, V>
where
    K: PartialEq + Clone + Hash,
    V: Clone + Default, {
    /// Creates a hash table with given capacity
    pub fn new(capacity: usize) -> HashTable<K, V> {
        HashTable {
            capacity,
            bloat: 0,
            entries: vec![Vec::new(); capacity],
        }
    }

    /// Returns an iterator yielding references to all entries in hash table
    pub fn iter(&self) -> impl Iterator<Item = &HashEntry<K, V>> + '_
    {
        let mut iter = self.entries.iter().flat_map(|vec| vec.iter());
        iter
    }

    /// Returns an iterator yielding mutable references to all entries in hash table
    pub fn into_iter(self) -> impl Iterator<Item = HashEntry<K, V>> {
        let mut iter = self.entries.into_iter().flat_map(|vec| vec.into_iter());
        iter
    }

    /// Returns true if the hash table contains no elements, false if it does
    pub fn is_empty(&self) -> bool {
        for vec in &self.entries {
            if !vec.is_empty() {
                return false;
            }
        }
        true
    }

    /// Calculates the hash number of given key
    fn key_hash(&self, key: K) -> usize {
        let mut hasher = hash::DefaultHasher::new();
        key.hash(&mut hasher);
        (hasher.finish() % self.capacity as u64) as usize
    }

    /// Inserts key/value pair into the hash table
    pub fn insert(&mut self, key: K, value: V) -> &mut V {
        if self.find_mut(key.clone()).is_some() {
            let bind = self.find_mut(key.clone()).unwrap();
            *bind = value;
            bind
        } else {
            let entry = HashEntry::new(key.clone(), value);
            let hash = self.key_hash(key.clone());
            if self.entries[hash].len() == 0 {
                self.bloat += 1;
            }
            self.entries[hash].push(entry);
            if self.expand_if_bloated() {
                self.find_mut(key.clone()).unwrap()
            } else {
                self.entries[hash].last_mut().unwrap().value_mut()
            }
        }
    }

    /// If key is found in the hash table, updates the associated value and returns (mutable reference to value, true).
    /// If the key is not found, it inserts the key/value pair and returns (mutable reference to value, false).
    pub fn entry(&mut self, key: K) -> (&mut V, bool) {
        if self.find_mut(key.clone()).is_some() {
            (self.find_mut(key.clone()).unwrap(), true)
        } else {
            (self.insert(key.clone(), V::default()), false)
        }
    }

    /// Finds and retrieves reference to the associated value of key.
    /// If the key is not found in the hash table, returns `None`.
    pub fn find(&self, key: K) -> Option<&V> {
        let v = &self.entries[self.key_hash(key.clone())];
        for entry in v {
            if entry.key == key {
                return Some(&entry.value);
            }
        }
        None
    }

    /// Finds and retrieves mutable reference to the associated value of key.
    /// If the key is not found in the hash table, returns `None`.
    pub fn find_mut(&mut self, key: K) -> Option<&mut V> {
        let hash = self.key_hash(key.clone());
        let v = &mut self.entries[hash];
        for entry in v {
            if entry.key == key {
                return Some(&mut entry.value);
            }
        }
        None
    }

    /// Removes key/value pair associated with key from the hash table, if present.
    /// If the key is found, takes out and returns the associated value (`Some(value)`).
    /// If the key is not found in the hash table, returns `None`.
    pub fn remove(&mut self, key: K) -> Option<V> {
        let hash = self.key_hash(key.clone());
        let v = &mut self.entries[hash];
        let pos = v.iter().position(|item| item.key == key.clone());
        if let Some(pos) = pos {
            Some(v.remove(pos).value)
        } else {
            None
        }
    }

    /// Checks the bloatedness level of the hash table, and if it surpasses 75%, constructs a new instance
    /// with doubled capacity, transfers all elements to it, and replaces `self` with the new table, discarding
    /// the old one.
    fn expand_if_bloated(&mut self) -> bool {
        if self.bloat >= (self.capacity as f64 * 0.75) as usize {
            let new_caps = self.capacity * 2;
            let mut newtable = HashTable::<K, V>::new(new_caps);
            for entry in self.iter().cloned() {
                newtable.insert(entry.key, entry.value);
            }
            *self = newtable;
            true
        } else {
            false
        }
    }
}

impl<K, V> ops::Index<K> for HashTable<K, V>
where
    K: PartialEq + Clone + Hash,
    V: Clone + Default, {
    type Output = V;

    fn index(&self, index: K) -> &Self::Output {
        if let Some(entry) = self.find(index) {
            entry
        } else {
            panic!("Key not found in hash table!")
        }
    }
}

impl<K, V> ops::IndexMut<K> for HashTable<K, V>
where
    K: PartialEq + Clone + Hash,
    V: Clone + Default, {
    fn index_mut(&mut self, index: K) -> &mut Self::Output {
        if let Some(entry) = self.find_mut(index) {
            entry
        } else {
            panic!("Key not found in hash table!")
        }
    }
}
