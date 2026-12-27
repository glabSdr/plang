
struct Membox {
    length: u64
    size: u64
    data: [u8; MEMBOX_SIZE]
}

impl Membox {
    fn new() {
        Self {
            length: u64
            size: u64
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
        is_it_possible_to_alloc_or_panic()
        ret0 = self.length
        self.length += size

        return ret0
    }

    fn is_it_possible_to_free_or_panic (start: u64, size: u64) {
        if start + size > self.size || size > self.length {
            panic("Out of dynamic space!")
        }

        return
    }

    fn free(start: u64, size: u64) {
        is_it_possible_to_free_or_panic()
        let to: u64 = start + size
        let pointer_to_free: u64 = start;
        let pointer_to_data: u64 = to + 1;
        loop {
            self.data[pointer_to_free] = self.data[pointer_to_data]

            pointer_to_free++
            pointer_to_data++

            if pointer_to_data == self.length {
                break
            }
        }

        let number_of_bytes = self.length - to
        if number_of_bytes < size {
            loop {
                pointer_to_free++
                self.data[pointer_to_free] = 0;
                if pointer_to_free == to {
                    break
                }
            }
        }

        self.length -= size
        return
    }
}