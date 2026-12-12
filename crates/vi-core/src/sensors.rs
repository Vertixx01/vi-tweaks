//! Live readings. NVIDIA cards are read through NVML, every other card through Windows performance counters.
use crate::hardware::{GpuInfo, GpuVendor};
use crate::pdh::GpuCounters;
use crate::sourced::{Origin, Sourced};
use serde::{Deserialize, Serialize};
use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Foundation::{FreeLibrary, FILETIME, HMODULE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

/// One reading of the PC. Every value says where it came from, or why it is missing.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SensorSnapshot {
    pub cpu_load: Sourced<f32>,
    pub cpu_temp: Sourced<f32>,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub gpu_load: Sourced<f32>,
    pub gpu_temp: Sourced<f32>,
    pub gpu_power_w: Sourced<f32>,
    pub gpu_clock_mhz: Sourced<u32>,
    pub gpu_mem_clock_mhz: Sourced<u32>,
    pub gpu_fan: Sourced<u32>,
    pub vram_used_mb: Sourced<u64>,
    pub vram_total_mb: Sourced<u64>,
}

#[repr(C)]
#[derive(Default)]
struct NvmlUtilization {
    gpu: u32,
    memory: u32,
}

#[repr(C)]
#[derive(Default)]
struct NvmlMemory {
    total: u64,
    free: u64,
    used: u64,
}

#[repr(C)]
#[derive(Default)]
struct NvmlPciInfo {
    legacy_bus_id: [u8; 16],
    domain: u32,
    bus: u32,
    device: u32,
    pci_device_id: u32,
    pci_subsystem_id: u32,
    bus_id: [u8; 32],
}

type FnNvmlDeviceGetPciInfo = unsafe extern "C" fn(*mut c_void, *mut NvmlPciInfo) -> i32;
type FnNvmlInitV2 = unsafe extern "C" fn() -> i32;
type FnNvmlShutdown = unsafe extern "C" fn() -> i32;
type FnNvmlDeviceGetCountV2 = unsafe extern "C" fn(*mut u32) -> i32;
type FnNvmlDeviceGetHandleByIndexV2 = unsafe extern "C" fn(u32, *mut *mut c_void) -> i32;
type FnNvmlDeviceGetUtilizationRates = unsafe extern "C" fn(*mut c_void, *mut NvmlUtilization) -> i32;
type FnNvmlDeviceGetTemperature = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
type FnNvmlDeviceGetPowerUsage = unsafe extern "C" fn(*mut c_void, *mut u32) -> i32;
type FnNvmlDeviceGetClockInfo = unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32;
type FnNvmlDeviceGetFanSpeed = unsafe extern "C" fn(*mut c_void, *mut u32) -> i32;
type FnNvmlDeviceGetMemoryInfo = unsafe extern "C" fn(*mut c_void, *mut NvmlMemory) -> i32;

struct NvmlSession {
    module: HMODULE,
    shutdown: FnNvmlShutdown,
    get_count: FnNvmlDeviceGetCountV2,
    get_handle: FnNvmlDeviceGetHandleByIndexV2,
    get_util: FnNvmlDeviceGetUtilizationRates,
    get_temp: FnNvmlDeviceGetTemperature,
    get_pci: Option<FnNvmlDeviceGetPciInfo>,
    get_power: Option<FnNvmlDeviceGetPowerUsage>,
    get_clock: Option<FnNvmlDeviceGetClockInfo>,
    get_fan: Option<FnNvmlDeviceGetFanSpeed>,
    get_mem: Option<FnNvmlDeviceGetMemoryInfo>,
}

unsafe impl Send for NvmlSession {}

impl Drop for NvmlSession {
    fn drop(&mut self) {
        unsafe {
            let _ = (self.shutdown)();
            let _ = FreeLibrary(self.module);
        }
    }
}

unsafe fn resolve<T: Copy>(module: HMODULE, name: &[u8]) -> Option<T> {
    debug_assert!(name.ends_with(&[0]));
    let ptr = GetProcAddress(module, PCSTR(name.as_ptr()))?;
    Some(std::mem::transmute_copy(&ptr))
}

impl NvmlSession {
    fn try_load() -> Option<Self> {
        let candidates = ["nvml.dll", r"C:\Windows\System32\nvml.dll"];
        for path in candidates {
            let wide: Vec<u16> = OsStr::new(path).encode_wide().chain(Some(0)).collect();
            unsafe {
                let Ok(module) = LoadLibraryW(PCWSTR(wide.as_ptr())) else {
                    continue;
                };
                if module.is_invalid() {
                    continue;
                }
                let Some(init) = resolve::<FnNvmlInitV2>(module, b"nvmlInit_v2\0") else {
                    let _ = FreeLibrary(module);
                    continue;
                };
                if init() != 0 {
                    let _ = FreeLibrary(module);
                    continue;
                }
                let Some(shutdown) = resolve::<FnNvmlShutdown>(module, b"nvmlShutdown\0") else {
                    let _ = FreeLibrary(module);
                    continue;
                };
                let (Some(get_count), Some(get_handle), Some(get_util), Some(get_temp)) = (
                    resolve::<FnNvmlDeviceGetCountV2>(module, b"nvmlDeviceGetCount_v2\0"),
                    resolve::<FnNvmlDeviceGetHandleByIndexV2>(module, b"nvmlDeviceGetHandleByIndex_v2\0"),
                    resolve::<FnNvmlDeviceGetUtilizationRates>(module, b"nvmlDeviceGetUtilizationRates\0"),
                    resolve::<FnNvmlDeviceGetTemperature>(module, b"nvmlDeviceGetTemperature\0"),
                ) else {
                    let _ = shutdown();
                    let _ = FreeLibrary(module);
                    continue;
                };
                return Some(Self {
                    module,
                    shutdown,
                    get_count,
                    get_handle,
                    get_util,
                    get_temp,
                    get_pci: resolve(module, b"nvmlDeviceGetPciInfo_v3\0"),
                    get_power: resolve(module, b"nvmlDeviceGetPowerUsage\0"),
                    get_clock: resolve(module, b"nvmlDeviceGetClockInfo\0"),
                    get_fan: resolve(module, b"nvmlDeviceGetFanSpeed\0"),
                    get_mem: resolve(module, b"nvmlDeviceGetMemoryInfo\0"),
                });
            }
        }
        None
    }

    /// Finds the NVML device that is the same card DXGI reported. Returns None rather than guessing.
    unsafe fn find_device(&self, gpu: &GpuInfo) -> Option<*mut c_void> {
        let mut count = 0u32;
        if (self.get_count)(&mut count) != 0 {
            return None;
        }
        let want = (gpu.device_id << 16) | gpu.vendor_id;
        for i in 0..count {
            let mut dev: *mut c_void = std::ptr::null_mut();
            if (self.get_handle)(i, &mut dev) != 0 || dev.is_null() {
                continue;
            }
            let mut pci = NvmlPciInfo::default();
            if self.get_pci.is_some_and(|f| f(dev, &mut pci) == 0) && pci.pci_device_id == want {
                return Some(dev);
            }
        }
        None
    }

    fn poll_gpu(&self, gpu: &GpuInfo) -> Option<GpuSensorReading> {
        unsafe {
            let dev = self.find_device(gpu)?;

            let mut util = NvmlUtilization::default();
            let gpu_util_pct = if (self.get_util)(dev, &mut util) == 0 {
                Some(util.gpu as f32)
            } else {
                None
            };

            let mut temp = 0u32;
            let gpu_temp_c = if (self.get_temp)(dev, 0, &mut temp) == 0 {
                Some(temp as f32)
            } else {
                None
            };

            let gpu_power_w = self.get_power.and_then(|f| {
                let mut mw = 0u32;
                (f(dev, &mut mw) == 0).then(|| mw as f32 / 1000.0)
            });

            let gpu_clock_mhz = self.get_clock.and_then(|f| {
                let mut mhz = 0u32;
                (f(dev, 0, &mut mhz) == 0).then_some(mhz)
            });

            let gpu_mem_clock_mhz = self.get_clock.and_then(|f| {
                let mut mhz = 0u32;
                (f(dev, 2, &mut mhz) == 0).then_some(mhz)
            });

            let gpu_fan_pct = self.get_fan.and_then(|f| {
                let mut pct = 0u32;
                (f(dev, &mut pct) == 0).then_some(pct)
            });

            let (gpu_vram_used_mb, gpu_vram_total_mb) = self
                .get_mem
                .and_then(|f| {
                    let mut mem = NvmlMemory::default();
                    (f(dev, &mut mem) == 0).then_some((
                        mem.used / (1024 * 1024),
                        mem.total / (1024 * 1024),
                    ))
                })
                .map(|(u, t)| (Some(u), Some(t)))
                .unwrap_or((None, None));

            Some(GpuSensorReading {
                gpu_util_pct,
                gpu_temp_c,
                gpu_power_w,
                gpu_clock_mhz,
                gpu_mem_clock_mhz,
                gpu_fan_pct,
                gpu_vram_used_mb,
                gpu_vram_total_mb,
            })
        }
    }
}

struct GpuSensorReading {
    gpu_util_pct: Option<f32>,
    gpu_temp_c: Option<f32>,
    gpu_power_w: Option<f32>,
    gpu_clock_mhz: Option<u32>,
    gpu_mem_clock_mhz: Option<u32>,
    gpu_fan_pct: Option<u32>,
    gpu_vram_used_mb: Option<u64>,
    gpu_vram_total_mb: Option<u64>,
}

fn filetime_u64(ft: FILETIME) -> u64 {
    ((ft.dwHighDateTime as u64) << 32) | (ft.dwLowDateTime as u64)
}

/// CPU load comes from the change between two calls, so the first reading has none.
pub struct SystemSensorSampler {
    prev: Option<(u64, u64)>,
    nvml: Option<NvmlSession>,
    counters: Option<GpuCounters>,
    started: bool,
}

impl Default for SystemSensorSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemSensorSampler {
    pub fn new() -> Self {
        Self { prev: None, nvml: None, counters: None, started: false }
    }

    fn sample_cpu(&mut self) -> Option<f32> {
        let (mut idle, mut kernel, mut user) = (FILETIME::default(), FILETIME::default(), FILETIME::default());
        unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).ok()? };
        // Kernel time already includes idle time.
        let now = (filetime_u64(idle), filetime_u64(kernel) + filetime_u64(user));
        let before = self.prev.replace(now)?;
        let total = now.1.saturating_sub(before.1);
        let idle = now.0.saturating_sub(before.0);
        (total > 0).then(|| (total.saturating_sub(idle) as f64 / total as f64 * 100.0).clamp(0.0, 100.0) as f32)
    }

    pub fn poll(&mut self, gpu: Option<&GpuInfo>) -> SensorSnapshot {
        let cpu = self.sample_cpu();
        let mut mem = MEMORYSTATUSEX { dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut mem);
        }
        let ram_total_mb = mem.ullTotalPhys >> 20;
        if !self.started {
            self.started = true;
            if gpu.is_some_and(|g| g.vendor == GpuVendor::Nvidia) {
                self.nvml = NvmlSession::try_load();
            }
            self.counters = GpuCounters::open();
        }
        let nv = gpu.and_then(|g| self.nvml.as_ref()?.poll_gpu(g));
        let counted = if nv.is_none() { gpu.and_then(|g| self.counters.as_mut()?.poll(&g.luid)) } else { None };

        const M: Origin = Origin::Measured;
        let why = match gpu {
            None => "No graphics card was found",
            Some(g) if g.vendor == GpuVendor::Nvidia => "The NVIDIA driver did not report this",
            Some(_) => "Windows does not report this for this card",
        };
        let pick = |f: fn(&GpuSensorReading) -> Option<f32>| Sourced::from_option(nv.as_ref().and_then(f), M, why);
        let pick_u = |f: fn(&GpuSensorReading) -> Option<u32>| Sourced::from_option(nv.as_ref().and_then(f), M, why);
        SensorSnapshot {
            cpu_load: Sourced::from_option(cpu, M, "Needs a second reading"),
            cpu_temp: Sourced::unavailable("Windows has no reliable way to read this without installing a driver"),
            ram_used_mb: ram_total_mb.saturating_sub(mem.ullAvailPhys >> 20),
            ram_total_mb,
            gpu_load: Sourced::from_option(nv.as_ref().and_then(|r| r.gpu_util_pct).or(counted.as_ref().and_then(|c| c.load)), M, why),
            gpu_temp: pick(|r| r.gpu_temp_c),
            gpu_power_w: pick(|r| r.gpu_power_w),
            gpu_clock_mhz: pick_u(|r| r.gpu_clock_mhz),
            gpu_mem_clock_mhz: pick_u(|r| r.gpu_mem_clock_mhz),
            gpu_fan: pick_u(|r| r.gpu_fan_pct),
            vram_used_mb: Sourced::from_option(nv.as_ref().and_then(|r| r.gpu_vram_used_mb).or(counted.and_then(|c| c.vram_used_mb)), M, why),
            vram_total_mb: Sourced::from_option(nv.as_ref().and_then(|r| r.gpu_vram_total_mb).or(gpu.map(|g| g.dedicated_vram_mb)).filter(|mb| *mb > 0), M, why),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_values_carry_a_reason() {
        let mut s = SystemSensorSampler::new();
        let first = s.poll(None);
        assert!(first.ram_total_mb > 0 && first.cpu_load.value().is_none());
        std::thread::sleep(std::time::Duration::from_millis(60));
        let second = s.poll(None);
        assert!(second.cpu_load.value().is_some_and(|v| (0.0..=100.0).contains(v)));
        assert!(matches!(second.gpu_load, Sourced::Unavailable { reason } if !reason.is_empty()));
        assert!(second.cpu_temp.value().is_none());
    }

    #[test]
    fn reads_the_real_card_on_this_pc() {
        let hw = crate::probe_hardware().unwrap();
        let Some(gpu) = hw.gpus.get(hw.primary_gpu_index) else { return };
        let mut s = SystemSensorSampler::new();
        s.poll(Some(gpu));
        std::thread::sleep(std::time::Duration::from_millis(120));
        let r = s.poll(Some(gpu));
        if gpu.dedicated_vram_mb == 0 {
            // A virtual adapter, as on a build server. It has nothing to read, and that must not look like zero.
            assert!(r.vram_total_mb.value().is_none(), "{r:?}");
            return;
        }
        assert!(r.vram_used_mb.value().is_some() && r.gpu_load.value().is_some(), "{r:?}");
        // The vendor-neutral path has to work on every card, this one included.
        let mut c = GpuCounters::open().expect("performance counters");
        c.poll(&gpu.luid);
        std::thread::sleep(std::time::Duration::from_millis(120));
        let counted = c.poll(&gpu.luid).expect("counters for this card");
        assert!(counted.vram_used_mb.is_some_and(|v| v > 0), "{counted:?}");
    }
}
