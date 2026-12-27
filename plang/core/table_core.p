
let ds: DynamicSpace = DynamicSpace.new()

struct TableCore {
    ds_index: u64
    table_start: u64
    width: u64
    height: u64
}

impl TableCore {
    fn new(width: u64, height: u64) {
        let ds_index: u64 = ds.alloc()
        ret0, ret1 = ds.get_or_panic(ds_index)
        let table_start = ret0

        self {
            ds_index: ds_index
            table_start: table_start
            width: width
            height: height
        }
    }

    fn get_row_start(row: u64) {
        if row > self.height {
            panic("Out of table")
        }

        ret0 = self.table_start + width * row
        return ret0
    }

    fn sized_copy(width: u64, height: u64) {
        let t = Table.new(width, height)
        let copy_height: u64 = self.height
        if copy_height > height {
            copy_height = height
        }
        let copy_width: u64 = self.width
        if copy_width > width {
            copy_width = width
        }

        for i in 0..copy_height {
            let read_pointer: u64 = self.get_row_start(i)
            let write_pointer: u64 = t.get_row_start(i);
            let to: u64 = start + copy_width
            loop {
                membox.data[write_pointer] = membox.data[read_pointer]

                read_pointer++
                write_pointer++
                if read_pointer == to {
                    break
                }
            }
        }

        return t
    }

    fn resize(width: u64, height: u64) {
        let t: Self = self.sized_copy(width, height)
        self.ds_index = t.ds_index
        self.table_start = t.table_start
        self.width = width
        self.height = height

        return
    }
}