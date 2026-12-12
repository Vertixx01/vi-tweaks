//! Read-only check of what detection makes of the installs on this PC: `cargo run -p vi-core --example scan_local`.
fn main() {
    let t = std::time::Instant::now();
    let r = vi_core::discover_workspace(&[], &Default::default());
    println!("{} games, {} builds in {:?}", r.games.len(), r.builds.len(), t.elapsed());
    for g in &r.games {
        println!("GAME {} ({} issues)", g.game_dir.display(), g.issues.len());
    }
    for b in &r.builds {
        println!("\n{} [{}] {:?} {}", b.name, b.id, b.confidence, b.version.as_deref().unwrap_or("no version"));
        println!("  {}\n  data: {:?} ({})\n  settings: {:?}", b.exe_path.display(), b.paths.data, b.paths.found_by, b.paths.settings);
        for e in &b.evidence {
            println!("  +{} {}: {}", e.weight, e.family, e.detail);
        }
        let c: Vec<_> = b.components.iter().map(|c| format!("{} {}", c.id, c.version.as_deref().unwrap_or("?"))).collect();
        println!("  components: {}\n  variables: {}", c.join(", "), b.variables.iter().cloned().collect::<Vec<_>>().join(" "));
    }
}
