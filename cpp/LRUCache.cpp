#include <iostream>
#include <list>
#include <unordered_map>
#include <chrono>
#include <cstdint>

using namespace std;

class LRUCache {
    size_t capacity;
    list<pair<int,int>> lru; // (key,value); front = LRU, back = MRU
    unordered_map<int, list<pair<int,int>>::iterator> mp;

public:
    explicit LRUCache(size_t cap) : capacity(cap) {
        mp.reserve(cap * 2);
    }

    // Returns the value for `key`, or -1 if absent. Marks the entry most-recently-used.
    int get(int key) {
        auto it = mp.find(key);
        if (it == mp.end()) return -1;
        // splice() moves the node within the same list without reallocating it,
        // so `it->second` stays valid. (erase + push_back would dangle it.)
        lru.splice(lru.end(), lru, it->second);
        return it->second->second;
    }

    void put(int key, int value) {
        auto it = mp.find(key);
        if (it != mp.end()) {
            it->second->second = value;
            lru.splice(lru.end(), lru, it->second);
            return;
        }
        if (lru.size() == capacity) {
            mp.erase(lru.front().first);
            lru.pop_front();
        }
        lru.push_back({key, value});
        mp[key] = prev(lru.end());
    }

    size_t size() const { return lru.size(); }
};

// Shared 64-bit LCG. The Rust benchmark runs this exact generator, so both
// programs execute an identical operation sequence and must agree on `checksum`.
// We return the high bits: the low bits of a power-of-two-modulus LCG have very
// short periods (bit 0 simply alternates), which skews `% 10` and `% 5000`.
static inline uint64_t next_rand(uint64_t &state) {
    state = state * 6364136223846793005ULL + 1442695040888963407ULL;
    return state >> 33;
}

static int self_test() {
    LRUCache c(2);
    c.put(1, 100);
    c.put(2, 200);
    if (c.get(1) != 100) return 1;          // 1 is now MRU, so 2 is next evicted
    c.put(3, 300);                          // evicts key 2
    if (c.get(2) != -1) return 2;
    if (c.get(1) != 100) return 3;
    if (c.get(3) != 300) return 4;
    c.put(1, 111);                          // update in place, no growth
    if (c.get(1) != 111) return 5;
    if (c.size() != 2) return 6;
    LRUCache d(1);
    d.put(7, 7);
    d.put(8, 8);
    if (d.get(7) != -1 || d.get(8) != 8) return 7;
    return 0;
}

int main() {
    if (int rc = self_test()) {
        cerr << "self_test FAILED at check " << rc << endl;
        return 1;
    }

    const int ops = 1000000;
    const int capacity = 1024;
    const int key_space = 5000;

    LRUCache cache(capacity);
    uint64_t rng = 42;
    long long hit_count = 0;

    auto start = chrono::steady_clock::now();

    for (int i = 0; i < ops; ++i) {
        if (next_rand(rng) % 10 < 7) {          // 70% get
            int key = (int)(next_rand(rng) % key_space);
            if (cache.get(key) != -1) ++hit_count;
        } else {                                 // 30% put
            int key = (int)(next_rand(rng) % key_space);
            cache.put(key, key);
        }
    }

    auto end = chrono::steady_clock::now();
    double secs = chrono::duration<double>(end - start).count();

    cout << "cpp ops=" << ops << " seconds=" << secs
         << " ops_per_sec=" << (ops / secs) << endl;
    cout << "checksum=" << hit_count << endl;
    return 0;
}
