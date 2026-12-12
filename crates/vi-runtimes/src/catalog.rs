//! Libraries VI Tweaks can fetch. Every entry is pinned to one version and one SHA-256 per file.
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct LibraryFile {
    pub name: &'static str,
    /// Path inside the archive, or after the base address.
    #[serde(skip)]
    pub source: &'static str,
    #[serde(skip)]
    pub sha256: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Source {
    Zip { url: &'static str, sha256: &'static str },
    /// Each file on its own, from a fixed commit.
    Files { base: &'static str },
}

#[derive(Debug, Clone, Serialize)]
pub struct Library {
    pub id: &'static str,
    pub label: &'static str,
    pub version: &'static str,
    pub publisher: &'static str,
    /// Name the Authenticode certificate must carry. None means the files are not signed.
    pub signer: Option<&'static str>,
    pub about: &'static str,
    pub caution: Option<&'static str>,
    /// Card makers this works on. Empty means any.
    pub vendors: &'static [&'static str],
    /// Folder beside the build's executable.
    pub folder: &'static str,
    pub source: Source,
    pub files: Vec<LibraryFile>,
}

const fn file(name: &'static str, source: &'static str, sha256: &'static str) -> LibraryFile {
    LibraryFile { name, source, sha256 }
}

const DLSS: &str = "https://github.com/NVIDIA/DLSS/raw/9981c6350dc58c0ce21f024fd65e31e851c31689";
const FSR: &str = "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/raw/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX";

pub fn catalog() -> Vec<Library> {
    vec![
        Library {
            id: "dlss",
            label: "DLSS Super Resolution",
            version: "310.9.16",
            publisher: "NVIDIA",
            signer: Some("NVIDIA Corporation"),
            about: "Upscales the picture from a lower render size on GeForce RTX cards.",
            caution: None,
            vendors: &["nvidia"],
            folder: "dlss",
            source: Source::Files { base: DLSS },
            files: vec![
                file("nvngx_dlss.dll", "lib/Windows_x86_64/rel/nvngx_dlss.dll", "D00B5B0AB29C3CA101B70C3A5ECB3A01B7EF33766A3383A28A18623083E6123E"),
                file("LICENSE.txt", "LICENSE.txt", "D4216E39EBEF5F9B50A6712EBB37BEEB5379862A67733A9999C651F21592AAF0"),
            ],
        },
        Library {
            id: "dlss-rr",
            label: "DLSS Ray Reconstruction",
            version: "310.9.16",
            publisher: "NVIDIA",
            signer: Some("NVIDIA Corporation"),
            about: "Cleans up ray-traced reflections and shadows on GeForce RTX cards.",
            caution: None,
            vendors: &["nvidia"],
            folder: "dlss",
            source: Source::Files { base: DLSS },
            files: vec![
                file("nvngx_dlssd.dll", "lib/Windows_x86_64/rel/nvngx_dlssd.dll", "B49435AE346F227FEAFE7BBE937D88277EA0EE7323975EC06488F377FDB46CEE"),
            ],
        },
        Library {
            id: "streamline",
            label: "Streamline with DLSS Frame Generation",
            version: "2.14.16",
            publisher: "NVIDIA",
            signer: Some("NVIDIA Corporation"),
            about: "Carries DLSS Frame Generation and Reflex. Frame generation itself needs an RTX 40 card or newer.",
            caution: None,
            vendors: &["nvidia"],
            folder: "streamline",
            source: Source::Zip { url: "https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip", sha256: "32041E51DB0CAB709A271B72A352281B690C2ABBD669A827809401A5DD23956B" },
            files: vec![
                file("sl.interposer.dll", "bin/x64/sl.interposer.dll", "B1D7395AEBD7B9722841D64DCF7433680020B6A8E421F851C16D5BA0C2182EDF"),
                file("sl.common.dll", "bin/x64/sl.common.dll", "38EEA3B4209AFC455636EA372B5933D65FCC13BECEC6C84D101DCFC4D8648F75"),
                file("sl.dlss_g.dll", "bin/x64/sl.dlss_g.dll", "3ED9538DF724993BEA8A050195A6A78B9C8C8A566D5B05ADE477AAB3C390E90F"),
                file("sl.reflex.dll", "bin/x64/sl.reflex.dll", "443577E869352436FF7EC8F4D9C90418D3E95368436CE219261E0F4F07A38122"),
                file("sl.pcl.dll", "bin/x64/sl.pcl.dll", "5698C38E722318681F215C9FE68E45B9BEDD51378ACC699D8EEE26E961E57770"),
                file("nvngx_dlssg.dll", "bin/x64/nvngx_dlssg.dll", "8D59D49B36410DD6B62FEF2503A5871D347415BD85D943FA0848563A95DD50C7"),
            ],
        },
        Library {
            id: "fsr",
            label: "FidelityFX SDK (FSR)",
            version: "2.4.0",
            publisher: "AMD",
            signer: Some("Advanced Micro Devices"),
            about: "FSR upscaling and frame generation. Frame generation works on any card that runs the game.",
            caution: None,
            vendors: &[],
            folder: "fsr",
            source: Source::Files { base: FSR },
            files: vec![
                file("amd_fidelityfx_loader_dx12.dll", "signedbin/amd_fidelityfx_loader_dx12.dll", "E2191D3C0828BE45EB8AFFD4E3EC0378F2293ADC345B772A7170EDCF3B021ECB"),
                file("amd_fidelityfx_upscaler_dx12.dll", "signedbin/amd_fidelityfx_upscaler_dx12.dll", "AAD4FCCCCB29084A655F9A4F9F613BD22C8C03FB4A0F8840148CC6543B4CCACE"),
                file("amd_fidelityfx_framegeneration_dx12.dll", "signedbin/amd_fidelityfx_framegeneration_dx12.dll", "E6843252F58B0341A0D80F6A20BC0D840643EE95BC48C22CAC08745344577BB6"),
            ],
        },
        Library {
            id: "xess",
            label: "XeSS SDK",
            version: "3.0.2",
            publisher: "Intel",
            signer: Some("Intel Corporation"),
            about: "XeSS upscaling and frame generation.",
            caution: None,
            vendors: &[],
            folder: "xess",
            source: Source::Zip { url: "https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip", sha256: "88B8A373F30E33F3558A77A93E634F11B8132FC3047EA1A8EDEEAD32B8471990" },
            files: vec![
                file("libxess.dll", "bin/libxess.dll", "251659DD84A3E84DE67C886A4186E01F3ECA49B00641906FE38BB6B807E5D5B7"),
                file("libxess_fg.dll", "bin/libxess_fg.dll", "EC5E0C65E075570C6EDE72618BB666D0BE0C2E10B2EA9762C0FE8CB8E375AB27"),
                file("libxell.dll", "bin/libxell.dll", "D2030DCD694FDA8F2EC7E044B13E6DB8F0B56D4BA9113A5EFAD334E3F3DED8C7"),
            ],
        },
        Library {
            id: "agility",
            label: "Direct3D 12 Agility runtime",
            version: "1.620.2",
            publisher: "Microsoft",
            signer: Some("Microsoft Corporation"),
            about: "A newer Direct3D 12 runtime than the one in Windows.",
            caution: Some("Must match the version the build was made for. A mismatch can stop it from starting."),
            vendors: &[],
            folder: "D3D12",
            source: Source::Zip { url: "https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg", sha256: "70489669C2BBEAF318B62D72B0AC3E753D521387BFC848C9763791C4E920BFCC" },
            files: vec![
                file("D3D12Core.dll", "build/native/bin/x64/D3D12Core.dll", "70A6D47D335B4A15180544C01A35B84474522A369DC582D85FE057313A3AEAA0"),
                file("LICENSE.txt", "LICENSE.txt", "C30B054818F141F016901BBB6260069BED3BDB0EE30BBAD52F389258EC1A50AF"),
            ],
        },
        Library {
            id: "mfg",
            label: "MFG Unlocker",
            version: "1.7.3",
            publisher: "dashdogy (community)",
            signer: None,
            about: "Community add-on that offers DLSS Frame Generation on cards NVIDIA does not support.",
            caution: Some("Made by the community and not signed, so Windows cannot confirm who built it. NVIDIA does not support this, and it may not work on your card."),
            vendors: &["nvidia"],
            folder: "mfg",
            source: Source::Zip { url: "https://github.com/dashdogy/MFG-Unlocker/releases/download/v1.7.3/MFGUnlocker-v1.7.3.zip", sha256: "004A22747FD00AA0EA906B5D9A6F2F7EF35578631B7F3849DA73CBA811CD1222" },
            files: vec![
                file("MFGUnlocker.dll", "MFGUnlocker.dll", "AE31D1D40AD47C017E7A61C94B40EE828475EBC544BF4A84711C70B7FA46DB7C"),
            ],
        },
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_download_is_pinned_and_https() {
        for l in catalog() {
            let (url, hash) = match l.source {
                Source::Zip { url, sha256 } => (url, sha256),
                Source::Files { base } => (base, l.files[0].sha256),
            };
            assert!(url.starts_with("https://"), "{}", l.id);
            assert!(hash.len() == 64 && l.files.iter().all(|f| f.sha256.len() == 64), "{}", l.id);
            assert!(l.signer.is_some() || l.caution.is_some(), "unsigned files need a caution: {}", l.id);
            assert!(!l.files.is_empty());
        }
    }
}
