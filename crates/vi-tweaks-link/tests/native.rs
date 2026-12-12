//! The native hook, a real process of another language, over a link made here. Build `native/` first.
#![cfg(windows)]
use vi_tweaks_link::{Link, ENV_NAME, PRODUCER_HOOK};

#[test]
fn the_native_hook_reports_through_our_link() {
    let native = concat!(env!("CARGO_MANIFEST_DIR"), "/../../native/build/Release/vitweaks_native_tests.exe");
    if !std::path::Path::new(native).exists() {
        eprintln!("skipped: the native tests are not built");
        return;
    }
    let token = format!("native-test-{}", std::process::id());
    let link = Link::create(&token).unwrap();
    let cases = concat!(env!("CARGO_MANIFEST_DIR"), "/../../shaders/grade-cases.txt");
    let run = std::process::Command::new(native).arg(cases).env(ENV_NAME, &token).output().unwrap();
    assert!(run.status.success(), "{}", String::from_utf8_lossy(&run.stderr));

    let s = link.read_status().expect("a status");
    assert_eq!((s.producer, s.width, s.height, s.error), (PRODUCER_HOOK, 64, 32, 0));
    assert!(s.version.starts_with(b"hook 2.0\0"));
    assert!(s.vram_budget_mb > 0.0);
    let (mut cursor, mut frames) = (0, Vec::new());
    link.drain_frames(&mut cursor, &mut frames);
    assert!(frames.len() > 5 && frames.iter().all(|f| f.ms > 0.0 && !f.generated));
}
