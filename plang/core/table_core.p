use "./dynamic_space.p"

let space: DynamicSpace = DynamicSpace.new()

// A table of bytes in dynamic memory. It keeps only the index of its block, because
// the address of a block changes when another block is freed.
struct TableCore {
    space_index: u64
    width: u64
    height: u64
    exists: u64
}

impl TableCore {
    fn new(width: u64, height: u64) {
        let size: u64 = width * height
        let index: u64 = space.alloc(size)
        Self {
            space_index: index
            width: width
            height: height
            exists: 1
        }
    }

    // Free the block. The addresses of other blocks may change.
    fn destroy() {
        self.exists_or_panic()
        space.free(self.space_index)
    }

    // A destroyed table is filled with zeros, and 0 is the index of another block.
    fn exists_or_panic() {
        if self.exists == 0 {
            panic("Table is destroyed")
        }
    }

    // Returns the position of a row in `membox.data`, valid until the next `free`.
    fn get_row_start(row: u64) {
        if row >= self.height {
            panic("Out of table")
        }

        space.get_or_panic(self.space_index)
        let start: u64 = ret0
        ret0 = row * self.width
        ret0 += start
        return ret0
    }

    // Copy the first `count` bytes of a row to the same row of another table.
    fn copy_row(target: &Self, row: u64, count: u64) {
        let from: u64 = self.get_row_start(row)
        target.write_row(row, from, count)
    }

    // Copy `count` bytes at the position `from` to the beginning of a row.
    fn write_row(row: u64, from: u64, count: u64) {
        let to: u64 = self.get_row_start(row)
        membox.copy(to, from, count)
    }

    // Returns a pointer to a copy with another size. Rows and columns that do not fit are
    // cut off, new ones are filled with zeros. There is only one `sized_table`: the next
    // call overwrites it, so its fields have to be copied before.
    fn sized_copy(width: u64, height: u64) {
        let sized_table: Self = Self.new(width, height)

        // From here on, `width` and `height` are the size of the area to copy.
        if width > self.width {
            mov width, self.width
        }
        if height > self.height {
            mov height, self.height
        }
        loop {
            if height == 0 {
                break
            }
            height--
            self.copy_row(sized_table, height, width)
        }

        return sized_table
    }

    // For a moment, the old and the new table are both in memory.
    fn resize(width: u64, height: u64) {
        self.exists_or_panic()
        let resized: Self = self.sized_copy(width, height)
        let old_index: u64 = self.space_index
        self.space_index = resized.space_index
        self.width = width
        self.height = height

        space.free(old_index)
    }
}
