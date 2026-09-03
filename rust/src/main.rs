use std::collections::HashMap;
use std::time::Instant;

const OPS: usize = 1_000_000;
const CAPACITY: usize = 1024;
const KEY_SPACE: u64 = 5000;

const NIL: usize = usize::MAX;

struct Node {
    key: i32,
    val: i32,
    prev: usize,
    next: usize,
}

/// LRU cache with O(1) `get` and `put`.
///
/// Rust's borrow checker makes C++-style intrusive linked lists (raw `next`/`prev`
/// pointers) awkward, since two nodes pointing at each other is shared mutable
/// aliasing. The standard workaround is an arena: nodes live in a `Vec` and link
/// to each other by index instead of by pointer. Indices are plain `usize`, so the
/// borrow checker is satisfied and there is no `unsafe`, no `Rc`, and no `RefCell`.
struct LRUCache {
    cap: usize,
    map: HashMap<i32, usize>,
    nodes: Vec<Node>,
    free: Vec<usize>,
    head: usize, // LRU end
    tail: usize, // MRU end
}

impl LRUCache {
    fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "capacity must be non-zero");
        LRUCache {
            cap: capacity,
            map: HashMap::with_capacity(capacity * 2),
            nodes: Vec::with_capacity(capacity),
            free: Vec::new(),
            head: NIL,
            tail: NIL,
        }
    }

    fn unlink(&mut self, i: usize) {
        let (p, n) = (self.nodes[i].prev, self.nodes[i].next);
        if p != NIL { self.nodes[p].next = n } else { self.head = n }
        if n != NIL { self.nodes[n].prev = p } else { self.tail = p }
    }

    fn push_back(&mut self, i: usize) {
        self.nodes[i].prev = self.tail;
        self.nodes[i].next = NIL;
        if self.tail != NIL {
            let t = self.tail;
            self.nodes[t].next = i;
        } else {
            self.head = i;
        }
        self.tail = i;
    }

    /// Returns the value for `key`, or `None` if absent. Marks it most-recently-used.
    fn get(&mut self, key: i32) -> Option<i32> {
        let i = *self.map.get(&key)?;
        self.unlink(i);
        self.push_back(i);
        Some(self.nodes[i].val)
    }

    fn put(&mut self, key: i32, val: i32) {
        if let Some(&i) = self.map.get(&key) {
            self.nodes[i].val = val;
            self.unlink(i);
            self.push_back(i);
            return;
        }
        if self.map.len() == self.cap {
            let old = self.head;
            let old_key = self.nodes[old].key;
            self.unlink(old);
            self.map.remove(&old_key);
            self.free.push(old);
        }
        let i = match self.free.pop() {
            Some(f) => {
                self.nodes[f] = Node { key, val, prev: NIL, next: NIL };
                f
            }
            None => {
                self.nodes.push(Node { key, val, prev: NIL, next: NIL });
                self.nodes.len() - 1
            }
        };
        self.push_back(i);
        self.map.insert(key, i);
    }

    fn len(&self) -> usize {
        self.map.len()
    }
}

/// Shared 64-bit LCG, identical to the one in `cpp/LRUCache.cpp`, so both
/// benchmarks execute the same operation sequence and must agree on `checksum`.
/// We return the high bits: the low bits of a power-of-two-modulus LCG have very
/// short periods (bit 0 simply alternates), which skews `% 10` and `% 5000`.
fn next_rand(state: &mut u64) -> u64 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    *state >> 33
}

fn main() {
    let mut cache = LRUCache::new(CAPACITY);
    let mut rng: u64 = 42;
    let mut hit_count: u64 = 0;

    let start = Instant::now();

    for _ in 0..OPS {
        if next_rand(&mut rng) % 10 < 7 {
            // 70% get
            let key = (next_rand(&mut rng) % KEY_SPACE) as i32;
            if cache.get(key).is_some() {
                hit_count += 1;
            }
        } else {
            // 30% put
            let key = (next_rand(&mut rng) % KEY_SPACE) as i32;
            cache.put(key, key);
        }
    }

    let secs = start.elapsed().as_secs_f64();

    println!(
        "rust ops={} seconds={:.7} ops_per_sec={}",
        OPS,
        secs,
        (OPS as f64) / secs
    );
    println!("checksum={}", hit_count);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evicts_least_recently_used() {
        let mut c = LRUCache::new(2);
        c.put(1, 100);
        c.put(2, 200);
        assert_eq!(c.get(1), Some(100)); // 1 becomes MRU, so 2 is evicted next
        c.put(3, 300);
        assert_eq!(c.get(2), None);
        assert_eq!(c.get(1), Some(100));
        assert_eq!(c.get(3), Some(300));
        assert_eq!(c.len(), 2);
    }

    #[test]
    fn update_in_place_does_not_grow() {
        let mut c = LRUCache::new(2);
        c.put(1, 100);
        c.put(1, 111);
        assert_eq!(c.get(1), Some(111));
        assert_eq!(c.len(), 1);
    }

    #[test]
    fn capacity_one() {
        let mut c = LRUCache::new(1);
        c.put(7, 7);
        c.put(8, 8);
        assert_eq!(c.get(7), None);
        assert_eq!(c.get(8), Some(8));
    }

    #[test]
    fn never_exceeds_capacity_under_churn() {
        let mut c = LRUCache::new(8);
        let mut rng: u64 = 1;
        for _ in 0..10_000 {
            let k = (next_rand(&mut rng) % 64) as i32;
            if next_rand(&mut rng) % 2 == 0 {
                c.put(k, k * 2);
                assert_eq!(c.get(k), Some(k * 2));
            } else {
                if let Some(v) = c.get(k) {
                    assert_eq!(v, k * 2, "value must round-trip");
                }
            }
            assert!(c.len() <= 8, "capacity exceeded: {}", c.len());
        }
    }

    #[test]
    fn free_list_is_bounded() {
        // Slot reuse must keep the arena at capacity, not grow it forever.
        let mut c = LRUCache::new(4);
        for k in 0..1000 {
            c.put(k, k);
        }
        assert_eq!(c.len(), 4);
        assert!(c.nodes.len() <= 4, "arena grew to {}", c.nodes.len());
    }
}
