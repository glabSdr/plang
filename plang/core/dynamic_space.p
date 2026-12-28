use "./membox.p"

let membox: Membox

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

    fn alloc(size: u64) {
        let addr = membox.alloc(size)
        let ret0 = self.first_free;
        self.map[ret0] = addr

        self.first_free += 1

        return ret0
    }
}
//    fn is_it_possible_to_get (i: i64) {
//        if i > DynamicSpaceMaxNumber {
//            panic("Out of dynamic space max number")
//        }
//
//        return
//    }
//
//    fn get_or_panic(i: u64) {
//        is_it_possible_to_get(i)
//        ret0 = self.map[i]
//        if ret0 == -1 {
//            panic("Tried to get free area")
//        }
//
//        ret1 = self.sizes[i]
//        return ret0, ret1
//    }
//
//    fn remove_or_panic(i64) {
//        is_it_possible_to_get(i)
//        ret0 = self.map[i]
//        if ret0 == -1 {
//            panic("Tried to get free area")
//        }
//        self.map[i] = -1
//
//        ret1 = self.sizes[i]
//        self.sizes[i] = 0
//
//        return ret0, ret1
//    }
//
//    fn free(i: u64) {
//        l1, l2 remove_or_panic();
//        let size: i64 = l2
//        membox.free(l1, l2)
//
//        i++
//        loop {
//            if self.map[i] == -1 {
//                continue
//            }
//
//            self.map[i] -= size
//
//            i++
//            if i == self.first_free {
//                break
//            }
//        }
//    }
//}