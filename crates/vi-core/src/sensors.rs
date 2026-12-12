use serde::{Deserialize, Serialize};
use std::ffi::{c_void, OsStr};
use std::os::windows::ffi::OsStrExt;
use windows::core::{PCSTR, PCWSTR};
use windows::Win32::Foundation::{FreeLibrary, FILETIME, HMODULE};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::Win32::System::Threading::GetSystemTimes;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareSensorSnapshot {
    pub cpu_usage_pct: Option<f32>,
    pub ram_used_mb: u64,
    pub ram_total_mb: u64,
    pub ram_used_pct: f32,
    pub gpu_provider: Option<String>,
    pub gpu_util_pct: Option<f32>,
    pub gpu_temp_c: Option<f32>,
    pub gpu_power_w: Option<f32>,
    pub gpu_clock_mhz: Option<u32>,
    pub gpu_mem_clock_mhz: Option<u32>,
    pub gpu_fan_pct: Option<u32>,
    pub gpu_vram_used_mb: Option<u64>,
    pub gpu_vram_total_mb: Option<u64>,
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
                    get_power: resolve(module, b"nvmlDeviceGetPowerUsage\0"),
                    get_clock: resolve(module, b"nvmlDeviceGetClockInfo\0"),
                    get_fan: resolve(module, b"nvmlDeviceGetFanSpeed\0"),
                    get_mem: resolve(module, b"nvmlDeviceGetMemoryInfo\0"),
                });
            }
        }
        None
    }

    fn poll_gpu(&self, adapter_index: u32) -> Option<GpuSensorReading> {
        unsafe {
            let mut count = 0u32;
            if (self.get_count)(&mut count) != 0 || count == 0 {
                return None;
            }
            let target = adapter_index.min(count - 1);
            let mut dev: *mut c_void = std::ptr::null_mut();
            if (self.get_handle)(target, &mut dev) != 0 || dev.is_null() {
                return None;
            }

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

/// Stateful host OS + NVML hardware sensor sampler.
/// CPU load uses the delta between successive `GetSystemTimes` calls;
/// GPU sensors are read dynamically from `nvml.dll` when available and remain `None` otherwise.
pub struct SystemSensorSampler {
    prev_idle: u64,
    prev_kernel: u64,
    prev_user: u64,
    has_prev_cpu: bool,
    nvml: Option<NvmlSession>,
    nvml_attempted: bool,
}

impl Default for SystemSensorSampler {
    fn default() -> Self {
        Self::new()
    }
}

impl SystemSensorSampler {
    pub fn new() -> Self {
        let mut s = Self {
            prev_idle: 0,
            prev_kernel: 0,
            prev_user: 0,
            has_prev_cpu: false,
            nvml: None,
            nvml_attempted: false,
        };
        let _ = s.sample_cpu_pct();
        s
    }

    fn sample_cpu_pct(&mut self) -> Option<f32> {
        let mut idle = FILETIME::default();
        let mut kernel = FILETIME::default();
        let mut user = FILETIME::default();
        unsafe {
            if GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)).is_err() {
                return None;
            }
        }
        let i = filetime_u64(idle);
        let k = filetime_u64(kernel);
        let u = filetime_u64(user);
        if !self.has_prev_cpu {
            self.prev_idle = i;
            self.prev_kernel = k;
            self.prev_user = u;
            self.has_prev_cpu = true;
            return None;
        }
        let di = i.saturating_sub(self.prev_idle);
        let dk = k.saturating_sub(self.prev_kernel);
        let du = u.saturating_sub(self.prev_user);
        self.prev_idle = i;
        self.prev_kernel = k;
        self.prev_user = u;
        let total = dk.saturating_add(du);
        if total == 0 {
            return None;
        }
        let busy = total.saturating_sub(di);
        Some(((busy as f64 / total as f64) * 100.0).clamp(0.0, 100.0) as f32)
    }

    pub fn poll(&mut self) -> HardwareSensorSnapshot {
        let cpu_usage_pct = self.sample_cpu_pct();

        let mut mem = MEMORYSTATUSEX {
            dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
            ..Default::default()
        };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut mem);
        }
        let ram_total_mb = mem.ullTotalPhys / (1024 * 1024);
        let ram_avail_mb = mem.ullAvailPhys / (1024 * 1024);
        let ram_used_mb = ram_total_mb.saturating_sub(ram_avail_mb);
        let ram_used_pct = if ram_total_mb > 0 {
            ((ram_used_mb as f64 / ram_total_mb as f64) * 100.0) as f32
        } else {
            0.0
        };

        if !self.nvml_attempted {
            self.nvml_attempted = true;
            self.nvml = NvmlSession::try_load();
        }

        let gpu_reading = self.nvml.as_ref().and_then(|n| n.poll_gpu(0));
        let gpu_provider = self.nvml.as_ref().map(|_| "NVIDIA NVML".to_string());

        HardwareSensorSnapshot {
            cpu_usage_pct,
            ram_used_mb,
            ram_total_mb,
            ram_used_pct,
            gpu_provider,
            gpu_util_pct: gpu_reading.as_ref().and_then(|r| r.gpu_util_pct),
            gpu_temp_c: gpu_reading.as_ref().and_then(|r| r.gpu_temp_c),
            gpu_power_w: gpu_reading.as_ref().and_then(|r| r.gpu_power_w),
            gpu_clock_mhz: gpu_reading.as_ref().and_then(|r| r.gpu_clock_mhz),
            gpu_mem_clock_mhz: gpu_reading.as_ref().and_then(|r| r.gpu_mem_clock_mhz),
            gpu_fan_pct: gpu_reading.as_ref().and_then(|r| r.gpu_fan_pct),
            gpu_vram_used_mb: gpu_reading.as_ref().and_then(|r| r.gpu_vram_used_mb),
            gpu_vram_total_mb: gpu_reading.as_ref().and_then(|r| r.gpu_vram_total_mb),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampler_polls_ram_and_cpu_cleanly() {
        let mut sampler = SystemSensorSampler::new();
        std::thread::sleep(std::time::Duration::from_millis(40));
        let snap = sampler.poll();
        assert!(snap.ram_total_mb > 0);
        assert!(snap.ram_used_mb <= snap.ram_total_mb);
        if let Some(cpu) = snap.cpu_usage_pct {
            assert!((0.0..=100.0).contains(&cpu));
        }
        if snap.gpu_provider.is_some() {
            assert!(snap.gpu_temp_c.is_some());
        }
    }
}
