use "./membox.p"

let membox: Membox = Membox.new()

struct DynamicSpace {
    map: [i64; DynamicSpaceMaxNumber]
    sizes: [i64; DynamicSpaceMaxNumber]
    length: i64
    first_free: i64
}

impl DynamicSpace {
    fn new() {
        Self {
            map: [-1; DynamicSpaceMaxNumber]
            sizes: [0; DynamicSpaceMaxNumber]
            first_free: 0
        }
    }

    // Returns the index of the block. `first_free` is the lowest free index.
    fn alloc(size: u64) {
        is_it_possible_to_get(self.first_free)
        let addr = membox.alloc(size)
        let index: i64 = self.first_free
        self.map[index] = addr
        self.sizes[index] = size

        // Find the next free index.
        let next: i64 = index + 1
        loop {
            if next >= DynamicSpaceMaxNumber {
                break
            }
            if self.map[next] == -1 {
                break
            }
            next++
        }
        self.first_free = next

        return index
    }

    fn is_it_possible_to_get (i: i64) {
        if i >= DynamicSpaceMaxNumber {
            panic("Out of dynamic space max number")
        }

        return
    }

    // Returns the address of the block in `membox.data` and its size. The address is
    // valid only until the next `free`, so keep the index and ask again.
    fn get_or_panic(i: i64) {
        is_it_possible_to_get(i)
        ret0 = self.map[i]
        if ret0 == -1 {
            panic("Tried to get free area")
        }
        ret1 = self.sizes[i]

        return ret0, ret1
    }

    fn remove_or_panic(i: i64) {
        is_it_possible_to_get(i)
        ret0 = self.map[i]
        if ret0 == -1 {
            panic("Tried to get free area")
        }
        self.map[i] = -1

        ret1 = self.sizes[i]
        self.sizes[i] = 0

        if i < self.first_free {
            self.first_free = i
        }

        return ret0, ret1
    }

    fn free(i: u64) {
        remove_or_panic(i)
        let start: u64 = ret0
        let size: u64 = ret1

        // Blocks with higher addresses move down by `size`. Their indexes may be lower,
        // because indexes are used again. A free index holds -1 and is skipped.
        for k in 0..DynamicSpaceMaxNumber {
            if self.map[k] > start {
                self.map[k] -= size
            }
        }

        // Last, because locals are not kept across calls.
        membox.free(start, size)
    }
}
