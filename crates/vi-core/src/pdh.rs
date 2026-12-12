//! GPU load and memory from Windows performance counters, which work for any maker's card.
use std::collections::HashMap;
use windows::core::w;
use windows::Win32::System::Performance::{
    PdhAddEnglishCounterW, PdhCloseQuery, PdhCollectQueryData, PdhGetFormattedCounterArrayW, PdhOpenQueryW,
    PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_MORE_DATA,
};

#[derive(Debug, Default)]
pub struct GpuReading {
    pub load: Option<f32>,
    pub vram_used_mb: Option<u64>,
}

pub struct GpuCounters {
    query: isize,
    engines: isize,
    memory: isize,
}

// SAFETY: PDH handles may be used from any thread, one at a time; `poll` takes `&mut self`.
unsafe impl Send for GpuCounters {}

impl Drop for GpuCounters {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}

unsafe fn read_array(counter: isize) -> Option<Vec<(String, f64)>> {
    let (mut bytes, mut count) = (0u32, 0u32);
    if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, None) != PDH_MORE_DATA {
        return None;
    }
    // The array is followed by the names it points to, so it needs the size PDH asks for, suitably aligned.
    let mut buf = vec![0u64; (bytes as usize).div_ceil(8)];
    let items = buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W;
    if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut bytes, &mut count, Some(items)) != 0 {
        return None;
    }
    let items = std::slice::from_raw_parts(items, count as usize);
    Some(
        items
            .iter()
            .filter(|i| i.FmtValue.CStatus <= 1)
            .filter_map(|i| Some((i.szName.to_string().ok()?, i.FmtValue.Anonymous.doubleValue)))
            .collect(),
    )
}

impl GpuCounters {
    pub fn open() -> Option<Self> {
        unsafe {
            let mut query = 0isize;
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            let mut me = Self { query, engines: 0, memory: 0 };
            let a = PdhAddEnglishCounterW(query, w!("\\GPU Engine(*)\\Utilization Percentage"), 0, &mut me.engines);
            let b = PdhAddEnglishCounterW(query, w!("\\GPU Adapter Memory(*)\\Dedicated Usage"), 0, &mut me.memory);
            (a == 0 && b == 0).then_some(me)
        }
    }

    /// Load is that of the busiest engine, as Task Manager shows it. It needs two polls.
    pub fn poll(&mut self, luid: &str) -> Option<GpuReading> {
        unsafe {
            if PdhCollectQueryData(self.query) != 0 {
                return None;
            }
            let luid = luid.to_lowercase();
            let mut engines: HashMap<String, f64> = HashMap::new();
            let loads = read_array(self.engines);
            for (name, value) in loads.iter().flatten() {
                let name = name.to_lowercase();
                // pid_1234_luid_0x0_0xD1B5_phys_0_eng_0_engtype_3D: add up processes, keep engines apart.
                if let Some(at) = name.find(&luid) {
                    *engines.entry(name[at..].to_string()).or_default() += value;
                }
            }
            let load = engines.values().copied().reduce(f64::max).map(|v| v.clamp(0.0, 100.0) as f32);
            let vram_used_mb = read_array(self.memory)?
                .into_iter()
                .find(|(name, _)| name.to_lowercase().contains(&luid))
                .map(|(_, v)| (v / 1_048_576.0) as u64);
            Some(GpuReading { load, vram_used_mb })
        }
    }
}
