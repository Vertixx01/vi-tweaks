use anyhow::Result;
use serde::{Deserialize, Serialize};
use windows::core::Interface;
use windows::Win32::Graphics::Direct3D::D3D_FEATURE_LEVEL_12_2;
use windows::Win32::Graphics::Direct3D12::{
    D3D12CreateDevice, D3D12_FEATURE_D3D12_OPTIONS5, D3D12_FEATURE_D3D12_OPTIONS7,
    D3D12_FEATURE_DATA_D3D12_OPTIONS5, D3D12_FEATURE_DATA_D3D12_OPTIONS7,
    D3D12_MESH_SHADER_TIER_NOT_SUPPORTED, D3D12_RAYTRACING_TIER_1_1, ID3D12Device,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709, DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020,
    DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709, DXGI_COLOR_SPACE_TYPE,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE,
    DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE, IDXGIAdapter1, IDXGIAdapter4,
    IDXGIFactory6, IDXGIOutput6,
};
use windows::Win32::Graphics::Gdi::{
    EnumDisplaySettingsW, DEVMODEW, ENUM_CURRENT_SETTINGS,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum GpuVendor {
    Nvidia,
    Amd,
    Intel,
    Other,
}

impl GpuVendor {
    pub fn from_pci_id(id: u32) -> Self {
        match id {
            0x10DE => Self::Nvidia,
            0x1002 => Self::Amd,
            0x8086 => Self::Intel,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum VramTier {
    /// <= 9.0 GiB dedicated VRAM (e.g., RTX 3070 Ti 8 GB, RX 6600 8 GB)
    Tier8Gb,
    /// 9.1 - 11.0 GiB dedicated VRAM (e.g., RTX 3080 10 GB, RX 6700 XT 12 GB-class cards report ~12k)
    Tier10Gb,
    /// 11.1 - 14.0 GiB dedicated VRAM (e.g., RTX 3060 12 GB, RTX 4070 12 GB)
    Tier12Gb,
    /// > 14.0 GiB dedicated VRAM (e.g., RTX 4080/4090, RX 7900/9070 XT)
    Tier16GbPlus,
}

impl VramTier {
    pub fn from_vram_mb(vram_mb: u64) -> Self {
        if vram_mb <= 9216 {
            Self::Tier8Gb
        } else if vram_mb <= 11264 {
            Self::Tier10Gb
        } else if vram_mb <= 14336 {
            Self::Tier12Gb
        } else {
            Self::Tier16GbPlus
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Tier8Gb => "8 GB Class (Series S / Tight VRAM)",
            Self::Tier10Gb => "10 GB Class (Balanced, watchdog streaming)",
            Self::Tier12Gb => "12 GB Class (Balanced Series X)",
            Self::Tier16GbPlus => "16 GB+ Class (Full Series X / High RT)",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GpuInfo {
    pub index: u32,
    pub name: String,
    pub vendor: GpuVendor,
    pub vendor_id: u32,
    pub device_id: u32,
    pub dedicated_vram_mb: u64,
    pub shared_system_mb: u64,
    pub vram_tier: VramTier,
    pub supports_dx12_2: bool,
    pub supports_mesh_shaders: bool,
    pub supports_dxr_1_1: bool,
    pub recommended_adapter: bool,
    #[serde(default)]
    pub driver_version: String,
    #[serde(default)]
    pub architecture_hint: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DisplayInfo {
    pub index: u32,
    pub device_name: String,
    pub left: i32,
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub refresh_hz: u32,
    pub hdr_active: bool,
    #[serde(default)]
    pub scrgb_active: bool,
    #[serde(default)]
    pub color_space_label: String,
    pub min_luminance_nits: f32,
    pub max_luminance_nits: f32,
    pub max_full_frame_nits: f32,
    pub bits_per_color: u32,
    #[serde(default)]
    pub red_primary: [f32; 2],
    #[serde(default)]
    pub green_primary: [f32; 2],
    #[serde(default)]
    pub blue_primary: [f32; 2],
    #[serde(default)]
    pub white_point: [f32; 2],
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HardwareReport {
    pub gpus: Vec<GpuInfo>,
    pub primary_gpu_index: usize,
    pub displays: Vec<DisplayInfo>,
    pub system_ram_mb: u64,
    pub available_ram_mb: u64,
    pub commit_limit_mb: u64,
    pub logical_cores: usize,
    #[serde(default)]
    pub cpu_name: String,
    #[serde(default)]
    pub windows_version: String,
    #[serde(default)]
    pub os_build: String,
}

fn utf16_to_string(buf: &[u16]) -> String {
    let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    String::from_utf16_lossy(&buf[..end]).trim().to_string()
}

fn color_space_description(cs: DXGI_COLOR_SPACE_TYPE) -> (&'static str, bool, bool) {
    if cs == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020 {
        ("HDR10 (BT.2020 PQ / ST.2084)", true, false)
    } else if cs == DXGI_COLOR_SPACE_RGB_FULL_G10_NONE_P709 {
        ("scRGB (BT.709 Linear 16-bit)", true, true)
    } else if cs == DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709 {
        ("SDR (BT.709 Gamma 2.2)", false, false)
    } else {
        ("Other / Custom DXGI Colorspace", false, false)
    }
}

fn infer_gpu_architecture(vendor: GpuVendor, name: &str) -> String {
    let u = name.to_ascii_uppercase();
    match vendor {
        GpuVendor::Nvidia => {
            if u.contains("RTX 50") {
                "NVIDIA Blackwell (PCI heuristic)".into()
            } else if u.contains("RTX 40") {
                "NVIDIA Ada Lovelace (PCI heuristic)".into()
            } else if u.contains("RTX 30") {
                "NVIDIA Ampere (PCI heuristic)".into()
            } else if u.contains("RTX 20") || u.contains("GTX 16") {
                "NVIDIA Turing (PCI heuristic)".into()
            } else {
                "NVIDIA GeForce".into()
            }
        }
        GpuVendor::Amd => {
            if u.contains("RX 90") {
                "AMD RDNA 4 (PCI heuristic)".into()
            } else if u.contains("RX 7") {
                "AMD RDNA 3 (PCI heuristic)".into()
            } else if u.contains("RX 6") {
                "AMD RDNA 2 (PCI heuristic)".into()
            } else {
                "AMD Radeon".into()
            }
        }
        GpuVendor::Intel => {
            if u.contains("ARC") {
                "Intel Arc Xe".into()
            } else {
                "Intel Integrated Graphics".into()
            }
        }
        GpuVendor::Other => "Unknown GPU Architecture".into(),
    }
}

fn probe_d3d12_features(adapter: &IDXGIAdapter1) -> (bool, bool, bool) {
    unsafe {
        let mut device: Option<ID3D12Device> = None;
        if D3D12CreateDevice(adapter, D3D_FEATURE_LEVEL_12_2, &mut device).is_ok() {
            if let Some(dev) = device {
                let mut opt5 = D3D12_FEATURE_DATA_D3D12_OPTIONS5::default();
                let dxr11 = dev
                    .CheckFeatureSupport(
                        D3D12_FEATURE_D3D12_OPTIONS5,
                        &mut opt5 as *mut _ as *mut _,
                        std::mem::size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS5>() as u32,
                    )
                    .is_ok()
                    && opt5.RaytracingTier.0 >= D3D12_RAYTRACING_TIER_1_1.0;

                let mut opt7 = D3D12_FEATURE_DATA_D3D12_OPTIONS7::default();
                let mesh = dev
                    .CheckFeatureSupport(
                        D3D12_FEATURE_D3D12_OPTIONS7,
                        &mut opt7 as *mut _ as *mut _,
                        std::mem::size_of::<D3D12_FEATURE_DATA_D3D12_OPTIONS7>() as u32,
                    )
                    .is_ok()
                    && opt7.MeshShaderTier != D3D12_MESH_SHADER_TIER_NOT_SUPPORTED;

                return (true, mesh, dxr11);
            }
        }
        (false, false, false)
    }
}

fn reg_read_string(root: windows::Win32::System::Registry::HKEY, path: &str, value: &str) -> Option<String> {
    use windows::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, KEY_READ,
    };
    let wide_path: Vec<u16> = path.encode_utf16().chain(std::iter::once(0)).collect();
    let wide_value: Vec<u16> = value.encode_utf16().chain(std::iter::once(0)).collect();
    unsafe {
        let mut key = windows::Win32::System::Registry::HKEY::default();
        if RegOpenKeyExW(
            root,
            windows::core::PCWSTR(wide_path.as_ptr()),
            0,
            KEY_READ,
            &mut key,
        )
        .is_err()
        {
            return None;
        }
        let mut size: u32 = 0;
        let q1 = RegQueryValueExW(
            key,
            windows::core::PCWSTR(wide_value.as_ptr()),
            None,
            None,
            None,
            Some(&mut size),
        );
        if q1.is_err() || size == 0 {
            let _ = RegCloseKey(key);
            return None;
        }
        let mut buf = vec![0u8; size as usize];
        let mut ty = windows::Win32::System::Registry::REG_SZ;
        let q2 = RegQueryValueExW(
            key,
            windows::core::PCWSTR(wide_value.as_ptr()),
            None,
            Some(&mut ty),
            Some(buf.as_mut_ptr()),
            Some(&mut size),
        );
        let _ = RegCloseKey(key);
        if q2.is_err() {
            return None;
        }
        let units: Vec<u16> = buf
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&u| u != 0)
            .collect();
        Some(String::from_utf16_lossy(&units).trim().to_string())
    }
}

fn cpu_name() -> String {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    reg_read_string(
        HKEY_LOCAL_MACHINE,
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .unwrap_or_default()
}

fn windows_identity() -> (String, String) {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    let base = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build = reg_read_string(HKEY_LOCAL_MACHINE, base, "CurrentBuildNumber").unwrap_or_default();
    let display = reg_read_string(HKEY_LOCAL_MACHINE, base, "DisplayVersion").unwrap_or_default();
    let ubr = reg_read_string(HKEY_LOCAL_MACHINE, base, "UBR").unwrap_or_default();
    let build_num: u32 = build.parse().unwrap_or(0);
    let family = if build_num >= 22000 { "Windows 11" } else if build_num > 0 { "Windows 10" } else { "Windows" };
    let label = if display.is_empty() {
        family.to_string()
    } else {
        format!("{family} {display}")
    };
    let os_build = if ubr.is_empty() {
        build.clone()
    } else {
        format!("{build}.{ubr}")
    };
    (label, os_build)
}

fn driver_version_for(vendor_id: u32, device_id: u32) -> String {
    use windows::Win32::System::Registry::HKEY_LOCAL_MACHINE;
    let class = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let want = format!("PCI\\VEN_{vendor_id:04X}&DEV_{device_id:04X}");
    for i in 0..12 {
        let sub = format!("{class}\\{i:04}");
        if let Some(matching) = reg_read_string(HKEY_LOCAL_MACHINE, &sub, "MatchingDeviceId") {
            if matching.to_ascii_uppercase().contains(&want) {
                if let Some(v) = reg_read_string(HKEY_LOCAL_MACHINE, &sub, "DriverVersion") {
                    return v;
                }
            }
        }
    }
    String::new()
}

pub fn probe_hardware() -> Result<HardwareReport> {
    let mut mem = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    unsafe {
        let _ = GlobalMemoryStatusEx(&mut mem);
    }

    let logical_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(8);

    let mut gpus: Vec<GpuInfo> = Vec::new();
    let mut seen_keys: Vec<(u32, u32, String)> = Vec::new();
    let mut displays = Vec::new();

    unsafe {
        let factory: IDXGIFactory6 = CreateDXGIFactory1()?;
        let mut idx = 0u32;
        loop {
            let adapter_res: windows::core::Result<IDXGIAdapter4> =
                factory.EnumAdapterByGpuPreference(idx, DXGI_GPU_PREFERENCE_HIGH_PERFORMANCE);
            let Ok(adapter4) = adapter_res else {
                break;
            };
            let adapter1: IDXGIAdapter1 = adapter4.cast()?;
            if let Ok(desc) = adapter1.GetDesc1() {
                let name = utf16_to_string(&desc.Description);
                let hw_key = (desc.VendorId, desc.DeviceId, name.clone());
                let is_new_hw = !seen_keys.contains(&hw_key);
                if is_new_hw && (desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) == 0 {
                    seen_keys.push(hw_key);
                    let vram_mb = (desc.DedicatedVideoMemory as u64) / (1024 * 1024);
                    let shared_mb = (desc.SharedSystemMemory as u64) / (1024 * 1024);
                    let vendor = GpuVendor::from_pci_id(desc.VendorId);
                    let (dx12_2, mesh, dxr11) = probe_d3d12_features(&adapter1);
                    let arch = infer_gpu_architecture(vendor, &name);
                    gpus.push(GpuInfo {
                        index: gpus.len() as u32,
                        name,
                        vendor,
                        vendor_id: desc.VendorId,
                        device_id: desc.DeviceId,
                        dedicated_vram_mb: vram_mb,
                        shared_system_mb: shared_mb,
                        vram_tier: VramTier::from_vram_mb(vram_mb),
                        supports_dx12_2: dx12_2,
                        supports_mesh_shaders: mesh,
                        supports_dxr_1_1: dxr11,
                        recommended_adapter: false,
                        driver_version: driver_version_for(desc.VendorId, desc.DeviceId),
                        architecture_hint: arch,
                    });
                } else if !is_new_hw {
                    // Still check outputs on duplicate enumeration handle if any
                }
            }

            // Enumerate connected displays on this adapter
            let mut out_idx = 0u32;
            while let Ok(output) = adapter1.EnumOutputs(out_idx) {
                if let Ok(output6) = output.cast::<IDXGIOutput6>() {
                    if let Ok(od) = output6.GetDesc1() {
                        if od.AttachedToDesktop.as_bool() {
                        let dev_name = utf16_to_string(&od.DeviceName);
                        let mut devmode = DEVMODEW {
                            dmSize: std::mem::size_of::<DEVMODEW>() as u16,
                            ..Default::default()
                        };
                        let refresh_hz = if EnumDisplaySettingsW(
                            windows::core::PCWSTR(od.DeviceName.as_ptr()),
                            ENUM_CURRENT_SETTINGS,
                            &mut devmode,
                        )
                        .as_bool()
                        {
                            devmode.dmDisplayFrequency
                        } else {
                            60
                        };
                        let disp_idx = displays.len() as u32;
                        let (cs_label, hdr_active, scrgb_active) =
                            color_space_description(od.ColorSpace);
                        displays.push(DisplayInfo {
                            index: disp_idx,
                            device_name: dev_name,
                            left: od.DesktopCoordinates.left,
                            top: od.DesktopCoordinates.top,
                            width: od.DesktopCoordinates.right - od.DesktopCoordinates.left,
                            height: od.DesktopCoordinates.bottom - od.DesktopCoordinates.top,
                            refresh_hz,
                            hdr_active,
                            scrgb_active,
                            color_space_label: cs_label.to_string(),
                            min_luminance_nits: od.MinLuminance,
                            max_luminance_nits: od.MaxLuminance,
                            max_full_frame_nits: od.MaxFullFrameLuminance,
                            bits_per_color: od.BitsPerColor,
                            red_primary: od.RedPrimary,
                            green_primary: od.GreenPrimary,
                            blue_primary: od.BluePrimary,
                            white_point: od.WhitePoint,
                        });
                        }
                    }
                }
                out_idx += 1;
            }
            idx += 1;
        }
    }

    let primary_gpu_index = gpus
        .iter()
        .enumerate()
        .max_by_key(|(_, g)| (g.supports_dx12_2 as u64, g.dedicated_vram_mb))
        .map(|(i, _)| i)
        .unwrap_or(0);
    if let Some(gpu) = gpus.get_mut(primary_gpu_index) {
        gpu.recommended_adapter = true;
    }

    let (windows_version, os_build) = windows_identity();
    Ok(HardwareReport {
        gpus,
        primary_gpu_index,
        displays,
        system_ram_mb: mem.ullTotalPhys / (1024 * 1024),
        available_ram_mb: mem.ullAvailPhys / (1024 * 1024),
        commit_limit_mb: mem.ullTotalPageFile / (1024 * 1024),
        logical_cores,
        cpu_name: cpu_name(),
        windows_version,
        os_build,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vram_tier_classification_matches_hardware_bands() {
        assert_eq!(VramTier::from_vram_mb(8192), VramTier::Tier8Gb);
        assert_eq!(VramTier::from_vram_mb(8019), VramTier::Tier8Gb);
        assert_eq!(VramTier::from_vram_mb(10240), VramTier::Tier10Gb);
        assert_eq!(VramTier::from_vram_mb(12288), VramTier::Tier12Gb);
        assert_eq!(VramTier::from_vram_mb(16384), VramTier::Tier16GbPlus);
    }

    #[test]
    fn probe_hardware_succeeds_on_host() {
        let report = probe_hardware().expect("DXGI probe should succeed on Windows");
        assert!(!report.gpus.is_empty(), "expected at least one DXGI adapter");
        assert!(report.system_ram_mb > 0);
    }
}
