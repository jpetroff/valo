use valo_vm::{host::StdHost, portable::program_from, vm::Vm};

const PRICING: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pricing.vlc"));

fn main() {
    let program = program_from(PRICING).expect("the bytes read back");
    let mut host = StdHost::new();
    Vm::new(&mut host, Default::default())
        .run(&program)
        .expect("it runs");
    valo_vm::host::Host::flush(&mut host).expect("flushed");
}
