# LRU Cache: C++ and Rust

Two implementations of an **LRU (Least Recently Used)** cache — one in C++, one in safe Rust — plus a benchmark that runs the *same* operation sequence through both so the results are actually comparable.

| Operation | Meaning |
|-----------|---------|
| `get(key)` | Return the value for `key` if present (`-1` in C++, `None` in Rust). The entry becomes most-recently-used. |
| `put(key, value)` | Insert or update. If at capacity, evict the least-recently-used entry first. |

Both are **O(1)** for `get` and `put`: a hash map for lookup, plus a doubly linked list for recency order.

---

## Results

1,000,000 mixed operations (70% `get`, 30% `put`), capacity 1024, key space 5000.

| | ops/sec (median of 5) | checksum |
|---|---|---|
| C++ (`std::list` + `unordered_map`) | **36.2 M** | 142357 |
| Rust (arena + `HashMap`) | **39.2 M** | 142357 |

Both programs print the same `checksum` (cache-hit count). That is the point of the number: both languages run an identical LCG with an identical seed, so they execute the *same* sequence of operations on the *same* keys. A checksum mismatch would mean the two caches disagree about LRU semantics.

The ~8% gap is small and within the range where build flags and allocator behavior matter. A plausible cause is memory layout: the Rust version stores nodes contiguously in a `Vec`, while `std::list` heap-allocates each node separately. Take it as "these are in the same ballpark," not as a language ranking.

Measured on an Apple Silicon (arm64) Mac, macOS 26.5.2, Apple clang 21.0.0 `-O2`, rustc 1.88.0 `--release`.

---

## C++ implementation

`cpp/LRUCache.cpp` — `std::list<pair<int,int>>` for recency order, `unordered_map<int, list::iterator>` mapping each key to its list node.

The one subtlety is moving a node to the back on access. The obvious version is wrong:

```cpp
lru.erase(it->second);                     // node is freed here
lru.push_back({key, it->second->second});  // ...then read through — use-after-free
```

`erase` destroys the node, so `it->second` dangles. It often *appears* to work, because `push_back` immediately reuses the just-freed block — but it is undefined behavior, and AddressSanitizer flags it immediately. The fix is `splice`, which relinks a node within the same list without deallocating it, and is explicitly guaranteed not to invalidate iterators:

```cpp
lru.splice(lru.end(), lru, it->second);   // move to MRU; `it->second` stays valid
return it->second->second;
```

### Build & run

```bash
cd cpp
make          # builds ./cpp
./cpp         # runs the benchmark
make test     # rebuilds with ASan + UBSan and runs the self-test
```

`make test` is the interesting one: it runs the whole benchmark under AddressSanitizer and UndefinedBehaviorSanitizer, so any iterator misuse shows up as a hard failure rather than a plausible-looking number.

---

## Rust implementation

`rust/src/main.rs` — standard library only, no `unsafe`, no external crates.

A C++-style intrusive linked list doesn't port directly: two nodes holding mutable references to each other is exactly the shared mutable aliasing the borrow checker rejects. The usual escape hatches are `Rc<RefCell<Node>>` (heap allocation per node plus runtime borrow checks) or raw pointers in `unsafe`. This uses the third option — an **arena**:

```rust
struct Node { key: i32, val: i32, prev: usize, next: usize }

struct LRUCache {
    nodes: Vec<Node>,          // all nodes live here
    map: HashMap<i32, usize>,  // key -> index into `nodes`
    free: Vec<usize>,          // slots freed by eviction, ready to reuse
    head: usize,               // LRU end
    tail: usize,               // MRU end
}
```

Nodes link to each other by `usize` index instead of by pointer. Indices are plain values, so there is no aliasing for the borrow checker to object to, and the whole structure is one owned `Vec`. Evicted slots go on a free list and get reused, so the arena stays at capacity instead of growing.

The trade-off is real and worth naming: indices are not as safe as references. A stale index won't dangle — but it can silently point at whatever now occupies that slot. The `free_list_is_bounded` and `never_exceeds_capacity_under_churn` tests exist to pin down that slot reuse behaves.

### Build & run

```bash
cd rust
cargo run --release     # runs the benchmark
cargo test              # runs the unit tests
```

---

## Tests

The Rust side has five unit tests (`cargo test`) covering eviction order, in-place update, capacity 1, value round-tripping under 10k random operations, and arena growth. The C++ side runs an equivalent self-test at startup, which is why `make test` under sanitizers is a meaningful check.

The cross-language checksum is the broadest test of the two: 1,000,000 operations, and both implementations agree on every hit.

---

## What actually differs between the two

| | C++ | Rust |
|---|---|---|
| Recency list | `std::list`, node per entry, separately heap-allocated | `Vec<Node>` arena, linked by index |
| Moving to MRU | `splice` — relinks without reallocating | index rewrite in the arena |
| Failure mode of the naive version | use-after-free that still returns the right answer most of the time | won't compile |
| Freed slots | returned to the allocator | pushed to a free list and reused |

The honest summary: C++ let the incorrect version compile and run, and it took a sanitizer to reveal the bug. Rust rejected the direct translation at compile time and forced a different data layout. That's a genuine difference, but it isn't free — the arena is more code, and it trades pointer safety for index discipline that the compiler does *not* check for you.

---

## Layout

```
cpp/
  LRUCache.cpp    implementation + self-test + benchmark
  Makefile        build, run, sanitizer test
rust/
  src/main.rs     implementation + unit tests + benchmark
  Cargo.toml      no dependencies
```
