//! Read-only: which options each installed build really offers.
fn main() {
    for b in vi_core::discover_workspace(&[], &Default::default()).builds {
        let s = vi_adapters::build_settings(&b).unwrap();
        let set: Vec<_> = s.options.iter().filter(|o| o.current != "default").map(|o| format!("{}={}", o.def.key, o.current)).collect();
        println!("{}: {} options ({:?}), {} undocumented, hook {:?}, preload {}\n   {}", b.name, s.options.len(), s.source, s.undocumented.len(),
            vi_adapters::hook_support(&b), vi_adapters::build_preload_plan(&b, std::path::Path::new("x")).is_ok(), set.join(" "));
        for u in &s.undocumented { println!("   ? {u:?}"); }
    }
}
