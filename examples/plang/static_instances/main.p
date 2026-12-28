// Static instances in several files: order of initialization and dependencies.
//
// Instances are initialized in the order of their declarations. A file merged with
// `use` comes first, so `log` is ready when the services below are created.
//
// `log` and the methods of `Log` are defined in log.p and used here.

use "log.p"

let n_disk: str = "disk"
let n_net: str = "net"
let started: str = "main started"

struct Service {
    name: &str
    parent: i64         // address of another service, or 0
    id: i64
}

impl Service {
    fn new(name: &str, parent: &Service) {
        let count = log.count()
        Self {
            name: name
            parent: parent
            id: count + 1
        }
        log.write(name)
    }
}

let disk: Service = Service.new(n_disk, 0)
let net: Service = Service.new(n_net, &disk)

fn main() {
    log.write(started)

    // `net` holds the address of `disk`: 10 * 2 + 1
    let parent = [net.parent]
    let parent_id = [parent + 16]
    let code = [net.id]
    code *= 10
    code += parent_id
    os.exit(code)
}
