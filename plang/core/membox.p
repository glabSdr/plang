
struct Membox {
    length: u64
    size: u64
    data: [u8; MEMBOX_SIZE]
}

impl Membox {
    fn new() {
        Self {
            length: 0
            size: MEMBOX_SIZE
            data: [0; MEMBOX_SIZE]
        }
    }
}

impl Membox {
    fn is_it_possible_to_alloc_or_panic (size: u64) {
        if self.length + size > self.size {
            panic("Out of dynamic space!")
        }

        return
    }


    fn alloc(size: u64) {
        is_it_possible_to_alloc_or_panic(size)
        ret0 = self.length
        self.length += size

        return ret0
    }

    // Copy `count` bytes inside of `data`. The areas must not overlap.
    fn copy(to: u64, from: u64, count: u64) {
        loop {
            if count == 0 {
                break
            }
            self.data[to] = self.data[from]
            to++
            from++
            count--
        }
    }

    fn is_it_possible_to_free_or_panic (start: u64, size: u64) {
        if start + size > self.length {
            panic("Out of dynamic space!")
        }

        return
    }

    fn free(start: u64, size: u64) {
        is_it_possible_to_free_or_panic(start, size)

        // Move the data after the block to its place.
        let to: u64 = start
        let from: u64 = start + size
        loop {
            if from >= self.length {
                break
            }
            self.data[to] = self.data[from]
            to++
            from++
        }

        // Clear the space that became free at the end.
        loop {
            if to >= self.length {
                break
            }
            self.data[to] = 0
            to++
        }

        self.length -= size
        return
    }
}