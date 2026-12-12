//! The app creates a mapping before it starts a build and passes the name in `VITWEAKS_LINK`, so settings are there
//! from the first frame. A build started some other way makes its own, named by process id, which the app can open.
//!
//! The layout is mirrored in `native/include/vitweaks_link.h`. Change both, and `VERSION`, together.
#![cfg(windows)]
use std::ffi::c_void;
use std::sync::atomic::{fence, AtomicU32, AtomicU64, Ordering};

pub const MAGIC: u32 = 0x324C_4956; // "VIL2"
pub const VERSION: u32 = 2;
pub const ENV_NAME: &str = "VITWEAKS_LINK";
pub const RING: usize = 4096;

const CONFIG_AT: usize = 64;
const STATUS_AT: usize = 256;
const RING_AT: usize = 512;
pub const SIZE: usize = RING_AT + RING * 8;

/// Picture settings. All neutral means the build must leave its picture exactly as it is.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Config {
    pub enabled: u32,
    /// Share of the picture, from the left, shown without the settings. 0 is off.
    pub compare: f32,
    pub exposure: f32,
    pub contrast: f32,
    pub brightness: f32,
    pub saturation: f32,
    pub vibrance: f32,
    pub gamma: f32,
    pub highlights: f32,
    pub shadows: f32,
    pub temperature: f32,
    pub tint: f32,
    pub sharpening: f32,
    pub hdr_paper_white: f32,
    pub hdr_peak: f32,
    pub hdr_rolloff: f32,
    pub hdr_black: f32,
    /// Set when the user wants the HDR values above used instead of the build's own.
    pub hdr_override: u32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            enabled: 0, compare: 0.0, exposure: 0.0, contrast: 1.0, brightness: 0.0, saturation: 1.0, vibrance: 0.0,
            gamma: 1.0, highlights: 0.0, shadows: 0.0, temperature: 0.0, tint: 0.0, sharpening: 0.0,
            hdr_paper_white: 203.0, hdr_peak: 1000.0, hdr_rolloff: 0.5, hdr_black: 0.0, hdr_override: 0,
        }
    }
}

pub const COLOR_UNKNOWN: u32 = 0;
pub const COLOR_SDR: u32 = 1;
pub const COLOR_HDR10: u32 = 2;
pub const COLOR_SCRGB: u32 = 3;

pub const PRODUCER_HOOK: u32 = 1;
pub const PRODUCER_BUILD: u32 = 2;

/// What the running build reports. Zero in a memory field means "not known".
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Status {
    pub producer: u32,
    pub pid: u32,
    pub hwnd: u64,
    pub width: u32,
    pub height: u32,
    pub color_space: u32,
    /// 1 while the picture settings are really being applied to frames.
    pub grade_active: u32,
    /// Sequence number of the last settings the build took in.
    pub applied_seq: u32,
    /// 0 when fine. Otherwise the HRESULT that stopped the settings from being applied.
    pub error: u32,
    pub display_peak_nits: f32,
    pub vram_used_mb: f32,
    pub vram_budget_mb: f32,
    pub vram_shared_mb: f32,
    pub version: [u8; 32],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub ms: f32,
    /// True for pictures made by frame generation.
    pub generated: bool,
}

#[repr(C)]
struct Header {
    magic: AtomicU32,
    version: AtomicU32,
    size: AtomicU32,
    _pad: u32,
    config_seq: AtomicU32,
    status_seq: AtomicU32,
    frames: AtomicU64,
}

const _: () = {
    assert!(std::mem::size_of::<Config>() == 72 && std::mem::size_of::<Config>() <= STATUS_AT - CONFIG_AT);
    assert!(std::mem::size_of::<Status>() == 88 && std::mem::size_of::<Status>() <= RING_AT - STATUS_AT);
    assert!(std::mem::size_of::<Header>() == 32);
};

type Handle = *mut c_void;
#[link(name = "kernel32")]
extern "system" {
    fn CreateFileMappingW(file: Handle, attrs: *const c_void, protect: u32, hi: u32, lo: u32, name: *const u16) -> Handle;
    fn OpenFileMappingW(access: u32, inherit: i32, name: *const u16) -> Handle;
    fn MapViewOfFile(map: Handle, access: u32, hi: u32, lo: u32, bytes: usize) -> *mut u8;
    fn UnmapViewOfFile(base: *const c_void) -> i32;
    fn CloseHandle(h: Handle) -> i32;
    fn GetLastError() -> u32;
}
const PAGE_READWRITE: u32 = 4;
const FILE_MAP_RW: u32 = 6;
const ERROR_ALREADY_EXISTS: u32 = 183;

fn wide(name: &str) -> Vec<u16> {
    format!("Local\\VITweaks.Link.{name}").encode_utf16().chain([0]).collect()
}

/// One open mapping. Either side may hold it; each writes only its own part.
pub struct Link {
    map: Handle,
    base: *mut u8,
}

// SAFETY: the mapping is plain memory, shared fields are atomics or guarded by a sequence lock.
unsafe impl Send for Link {}
unsafe impl Sync for Link {}

impl Link {
    /// Makes a new mapping. Fails if the name is taken, so two sessions never share one.
    pub fn create(name: &str) -> std::io::Result<Self> {
        let w = wide(name);
        unsafe {
            let map = CreateFileMappingW(usize::MAX as Handle, std::ptr::null(), PAGE_READWRITE, 0, SIZE as u32, w.as_ptr());
            if map.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            if GetLastError() == ERROR_ALREADY_EXISTS {
                CloseHandle(map);
                return Err(std::io::Error::new(std::io::ErrorKind::AlreadyExists, "link name in use"));
            }
            let link = Self::view(map)?;
            let h = link.header();
            h.size.store(SIZE as u32, Ordering::Relaxed);
            h.version.store(VERSION, Ordering::Relaxed);
            h.magic.store(MAGIC, Ordering::Release);
            Ok(link)
        }
    }

    /// Opens a mapping made by the other side. Refuses one with a different layout.
    pub fn open(name: &str) -> std::io::Result<Self> {
        let w = wide(name);
        let link = unsafe {
            let map = OpenFileMappingW(FILE_MAP_RW, 0, w.as_ptr());
            if map.is_null() {
                return Err(std::io::Error::last_os_error());
            }
            Self::view(map)?
        };
        let h = link.header();
        let ok = h.magic.load(Ordering::Acquire) == MAGIC
            && h.version.load(Ordering::Relaxed) == VERSION
            && h.size.load(Ordering::Relaxed) == SIZE as u32;
        if !ok {
            return Err(std::io::Error::new(std::io::ErrorKind::InvalidData, "link version does not match"));
        }
        Ok(link)
    }

    /// For a build: the app's mapping when it started us, otherwise one of our own.
    pub fn for_build() -> std::io::Result<Self> {
        if let Ok(name) = std::env::var(ENV_NAME) {
            if let Ok(link) = Self::open(&name) {
                return Ok(link);
            }
        }
        Self::create(&std::process::id().to_string())
    }

    unsafe fn view(map: Handle) -> std::io::Result<Self> {
        let base = MapViewOfFile(map, FILE_MAP_RW, 0, 0, SIZE);
        if base.is_null() {
            let e = std::io::Error::last_os_error();
            CloseHandle(map);
            return Err(e);
        }
        Ok(Self { map, base })
    }

    fn header(&self) -> &Header {
        unsafe { &*(self.base as *const Header) }
    }

    fn write<T: Copy>(&self, seq: &AtomicU32, at: usize, value: &T) -> u32 {
        let start = seq.load(Ordering::Relaxed) | 1;
        seq.store(start, Ordering::Relaxed);
        fence(Ordering::Release);
        unsafe { std::ptr::write_volatile(self.base.add(at) as *mut T, *value) };
        let done = start.wrapping_add(1);
        seq.store(done, Ordering::Release);
        done
    }

    /// Returns the value and its sequence number, or None when nothing was written yet or a write is in progress.
    fn read<T: Copy>(&self, seq: &AtomicU32, at: usize) -> Option<(T, u32)> {
        for _ in 0..64 {
            let before = seq.load(Ordering::Acquire);
            if before == 0 {
                return None;
            }
            if before & 1 == 0 {
                let value = unsafe { std::ptr::read_volatile(self.base.add(at) as *const T) };
                fence(Ordering::Acquire);
                if seq.load(Ordering::Relaxed) == before {
                    return Some((value, before));
                }
            }
            std::hint::spin_loop();
        }
        None
    }

    pub fn write_config(&self, c: &Config) -> u32 {
        self.write(&self.header().config_seq, CONFIG_AT, c)
    }
    pub fn read_config(&self) -> Option<(Config, u32)> {
        self.read(&self.header().config_seq, CONFIG_AT)
    }
    /// Cheap check for the render thread: has anything changed since `seen`?
    pub fn config_changed(&self, seen: u32) -> bool {
        self.header().config_seq.load(Ordering::Relaxed) != seen
    }
    pub fn write_status(&self, s: &Status) {
        self.write(&self.header().status_seq, STATUS_AT, s);
    }
    pub fn read_status(&self) -> Option<Status> {
        self.read(&self.header().status_seq, STATUS_AT).map(|(s, _)| s)
    }

    fn slot(&self, n: u64) -> &AtomicU64 {
        unsafe { &*(self.base.add(RING_AT + (n as usize % RING) * 8) as *const AtomicU64) }
    }

    /// Called once per shown picture by the build, from one thread.
    pub fn push_frame(&self, f: Frame) {
        let frames = &self.header().frames;
        let n = frames.load(Ordering::Relaxed);
        self.slot(n).store(u64::from(f.ms.to_bits()) | (u64::from(f.generated) << 32), Ordering::Relaxed);
        frames.store(n + 1, Ordering::Release);
    }

    pub fn frame_count(&self) -> u64 {
        self.header().frames.load(Ordering::Acquire)
    }

    /// Frames since `cursor`, which is moved on. Returns how many were missed because the reader was too slow.
    pub fn drain_frames(&self, cursor: &mut u64, out: &mut Vec<Frame>) -> u64 {
        let end = self.frame_count();
        if *cursor > end {
            *cursor = 0;
        }
        // Keep clear of the slot being written next.
        let oldest = end.saturating_sub(RING as u64 - 64);
        let missed = oldest.saturating_sub(*cursor);
        for n in (*cursor).max(oldest)..end {
            let raw = self.slot(n).load(Ordering::Relaxed);
            out.push(Frame { ms: f32::from_bits(raw as u32), generated: raw >> 32 & 1 == 1 });
        }
        *cursor = end;
        missed
    }
}

impl Drop for Link {
    fn drop(&mut self) {
        unsafe {
            UnmapViewOfFile(self.base as *const c_void);
            CloseHandle(self.map);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(tag: &str) -> String {
        format!("test.{}.{tag}", std::process::id())
    }

    #[test]
    fn both_sides_see_each_other() {
        let app = Link::create(&name("a")).unwrap();
        assert!(Link::create(&name("a")).is_err(), "a name is used once");
        let build = Link::open(&name("a")).unwrap();
        assert!(build.read_config().is_none());
        let seq = app.write_config(&Config { exposure: 0.5, ..Default::default() });
        let (c, got) = build.read_config().unwrap();
        assert_eq!((c.exposure, got), (0.5, seq));
        assert!(!build.config_changed(seq));
        build.write_status(&Status { width: 2560, applied_seq: seq, ..Default::default() });
        assert_eq!(app.read_status().unwrap().width, 2560);
    }

    #[test]
    fn missing_app_and_version_mismatch_are_refused() {
        assert!(Link::open(&name("absent")).is_err());
        let l = Link::create(&name("v")).unwrap();
        l.header().version.store(VERSION + 1, Ordering::SeqCst);
        assert_eq!(Link::open(&name("v")).err().unwrap().kind(), std::io::ErrorKind::InvalidData);
    }

    #[test]
    fn slow_reader_is_told_how_many_frames_it_missed() {
        let l = Link::create(&name("ring")).unwrap();
        let (mut cursor, mut out) = (0, Vec::new());
        for i in 0..10 {
            l.push_frame(Frame { ms: i as f32, generated: i % 2 == 1 });
        }
        assert_eq!(l.drain_frames(&mut cursor, &mut out), 0);
        assert_eq!(out.len(), 10);
        assert!(out[3].generated && out[3].ms == 3.0);
        for _ in 0..RING + 100 {
            l.push_frame(Frame { ms: 1.0, generated: false });
        }
        out.clear();
        let missed = l.drain_frames(&mut cursor, &mut out);
        assert_eq!(missed + out.len() as u64, RING as u64 + 100);
    }

    #[test]
    fn concurrent_reads_never_see_half_a_write() {
        let l = std::sync::Arc::new(Link::create(&name("race")).unwrap());
        let w = l.clone();
        let t = std::thread::spawn(move || {
            for i in 0..50_000 {
                let v = i as f32;
                w.write_config(&Config { exposure: v, hdr_black: v, ..Default::default() });
            }
        });
        while !t.is_finished() {
            if let Some((c, _)) = l.read_config() {
                assert_eq!(c.exposure, c.hdr_black);
            }
        }
        t.join().unwrap();
    }
}
