//! The last few of something costly to make, kept for the next time
//! they're asked for.

use std::sync::Mutex;

pub(crate) struct Recent<K, V> {
    most: usize,
    /// The latest asked for last.
    kept: Mutex<Vec<(K, V)>>,
}

impl<K: PartialEq, V: Clone> Recent<K, V> {
    /// Room for `most` of them: one more pushes out the one longest
    /// unasked for.
    pub fn new(most: usize) -> Recent<K, V> {
        Recent {
            most: most.max(1),
            kept: Mutex::new(Vec::new()),
        }
    }

    pub fn get(&self, key: &K) -> Option<V> {
        let mut kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        let at = kept.iter().position(|(k, _)| k == key)?;
        let entry = kept.remove(at);
        let value = entry.1.clone();
        kept.push(entry);
        Some(value)
    }

    pub fn put(&self, key: K, value: V) {
        let mut kept = self.kept.lock().unwrap_or_else(|e| e.into_inner());
        kept.retain(|(k, _)| *k != key);
        if kept.len() >= self.most {
            kept.remove(0);
        }
        kept.push((key, value));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_one_longest_unasked_for_goes_first() {
        let r: Recent<u32, &str> = Recent::new(2);
        r.put(1, "one");
        r.put(2, "two");
        assert_eq!(r.get(&1), Some("one"));
        r.put(3, "three");
        assert_eq!((r.get(&1), r.get(&2), r.get(&3)), (Some("one"), None, Some("three")));
    }
}
