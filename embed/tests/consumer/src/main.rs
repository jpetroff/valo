use valo_embed::{CallError, Engine, Module, RestrictedHost};

const PRICING: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/pricing.vlc"));

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut host = RestrictedHost::new();
    let mut calls = 0;
    {
        let app = Module::new("app").function("double", |n: i64| {
            calls += 1;
            n.saturating_mul(2)
        })?;
        let mut engine = Engine::new();
        engine.register(app)?;
        let mut instance = engine.load(&mut host, PRICING)?;

        let first: i64 = instance.call("price", (19_i64,))?;

        // A private function, and a call that fails.
        let private = instance.call::<_, i64>("helper", (1,));
        assert_eq!(private, Err(CallError::Unknown("helper".into())));
        let Err(CallError::Fault(fault)) = instance.call::<_, i64>("share", (1, 0)) else {
            panic!("1 // 0 has a result");
        };
        let at = fault.location().expect("a place in the source").to_string();
        assert_eq!((fault.code, &*at), ("R0102", "scripts/pricing.vl:6:40"));

        let second: i64 = instance.call("price", (20_i64,))?;
        assert_eq!((first, second), (42, 44));
        instance.finish()?;
    }
    assert_eq!(calls, 2);
    println!("42 and 44");
    Ok(())
}
