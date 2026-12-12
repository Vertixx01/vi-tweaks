use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum RuntimeComponentId {
    D3d12Agility,
    Dlss,
    DlssRr,
    Streamline,
    MfgUnlocker,
    Fsr,
    XeSs,
    OptiScaler,
}

impl RuntimeComponentId {
    pub fn folder_name(&self) -> &'static str {
        match self {
            Self::D3d12Agility => "D3D12",
            Self::Dlss => "dlss",
            Self::DlssRr => "dlss",
            Self::Streamline => "streamline",
            Self::MfgUnlocker => "mfg",
            Self::Fsr => "fsr",
            Self::XeSs => "xess",
            Self::OptiScaler => "optiscaler",
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeFileSpec {
    pub dest_rel_path: String,
    pub source_rel_path: String,
    pub sha256: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RuntimeSpec {
    pub id: RuntimeComponentId,
    pub label: String,
    pub signer: Option<String>,
    pub archive_url: Option<String>,
    pub archive_sha256: Option<String>,
    pub github_latest_api: Option<String>,
    pub base_raw_url: Option<String>,
    pub files: Vec<RuntimeFileSpec>,
}

const DLSS_BASE: &str =
    "https://github.com/NVIDIA/DLSS/raw/9981c6350dc58c0ce21f024fd65e31e851c31689";
const FSR_BASE: &str =
    "https://github.com/GPUOpen-LibrariesAndSDKs/FidelityFX-SDK/raw/7539ae8b6568ad29ed78a753404351daf3b5cca7/Kits/FidelityFX";

pub fn runtime_catalog() -> Vec<RuntimeSpec> {
    vec![
        RuntimeSpec {
            id: RuntimeComponentId::D3d12Agility,
            label: "Microsoft Direct3D 12 Agility SDK 1.620.2".into(),
            signer: Some("Microsoft Corporation".into()),
            archive_url: Some("https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/1.620.2/microsoft.direct3d.d3d12.1.620.2.nupkg".into()),
            archive_sha256: Some("70489669C2BBEAF318B62D72B0AC3E753D521387BFC848C9763791C4E920BFCC".into()),
            github_latest_api: None,
            base_raw_url: None,
            files: vec![
                RuntimeFileSpec {
                    dest_rel_path: "D3D12Core.dll".into(),
                    source_rel_path: "build/native/bin/x64/D3D12Core.dll".into(),
                    sha256: Some("70A6D47D335B4A15180544C01A35B84474522A369DC582D85FE057313A3AEAA0".into()),
                },
                RuntimeFileSpec {
                    dest_rel_path: "LICENSE.txt".into(),
                    source_rel_path: "LICENSE.txt".into(),
                    sha256: Some("C30B054818F141F016901BBB6260069BED3BDB0EE30BBAD52F389258EC1A50AF".into()),
                },
            ],
        },
        RuntimeSpec {
            id: RuntimeComponentId::Dlss,
            label: "NVIDIA DLSS 310.9.16".into(),
            signer: Some("NVIDIA Corporation".into()),
            archive_url: None,
            archive_sha256: None,
            github_latest_api: None,
            base_raw_url: Some(DLSS_BASE.into()),
            files: vec![
                RuntimeFileSpec {
                    dest_rel_path: "nvngx_dlss.dll".into(),
                    source_rel_path: "lib/Windows_x86_64/rel/nvngx_dlss.dll".into(),
                    sha256: Some("D00B5B0AB29C3CA101B70C3A5ECB3A01B7EF33766A3383A28A18623083E6123E".into()),
                },
                RuntimeFileSpec {
                    dest_rel_path: "LICENSE.txt".into(),
                    source_rel_path: "LICENSE.txt".into(),
                    sha256: Some("D4216E39EBEF5F9B50A6712EBB37BEEB5379862A67733A9999C651F21592AAF0".into()),
                },
            ],
        },
        RuntimeSpec {
            id: RuntimeComponentId::DlssRr,
            label: "NVIDIA DLSS Ray Reconstruction 310.9.16".into(),
            signer: Some("NVIDIA Corporation".into()),
            archive_url: None,
            archive_sha256: None,
            github_latest_api: None,
            base_raw_url: Some(format!("{DLSS_BASE}/lib/Windows_x86_64/rel")),
            files: vec![RuntimeFileSpec {
                dest_rel_path: "nvngx_dlssd.dll".into(),
                source_rel_path: "nvngx_dlssd.dll".into(),
                sha256: Some("B49435AE346F227FEAFE7BBE937D88277EA0EE7323975EC06488F377FDB46CEE".into()),
            }],
        },
        RuntimeSpec {
            id: RuntimeComponentId::Streamline,
            label: "NVIDIA Streamline 2.14.16".into(),
            signer: Some("NVIDIA Corporation".into()),
            archive_url: Some("https://github.com/NVIDIA-RTX/Streamline/releases/download/v2.14.16/streamline-sdk-v2.14.16.zip".into()),
            archive_sha256: Some("32041E51DB0CAB709A271B72A352281B690C2ABBD669A827809401A5DD23956B".into()),
            github_latest_api: None,
            base_raw_url: None,
            files: vec![
                RuntimeFileSpec { dest_rel_path: "sl.interposer.dll".into(), source_rel_path: "bin/x64/sl.interposer.dll".into(), sha256: Some("B1D7395AEBD7B9722841D64DCF7433680020B6A8E421F851C16D5BA0C2182EDF".into()) },
                RuntimeFileSpec { dest_rel_path: "sl.common.dll".into(), source_rel_path: "bin/x64/sl.common.dll".into(), sha256: Some("38EEA3B4209AFC455636EA372B5933D65FCC13BECEC6C84D101DCFC4D8648F75".into()) },
                RuntimeFileSpec { dest_rel_path: "sl.dlss_g.dll".into(), source_rel_path: "bin/x64/sl.dlss_g.dll".into(), sha256: Some("3ED9538DF724993BEA8A050195A6A78B9C8C8A566D5B05ADE477AAB3C390E90F".into()) },
                RuntimeFileSpec { dest_rel_path: "sl.reflex.dll".into(), source_rel_path: "bin/x64/sl.reflex.dll".into(), sha256: Some("443577E869352436FF7EC8F4D9C90418D3E95368436CE219261E0F4F07A38122".into()) },
                RuntimeFileSpec { dest_rel_path: "sl.pcl.dll".into(), source_rel_path: "bin/x64/sl.pcl.dll".into(), sha256: Some("5698C38E722318681F215C9FE68E45B9BEDD51378ACC699D8EEE26E961E57770".into()) },
                RuntimeFileSpec { dest_rel_path: "nvngx_dlssg.dll".into(), source_rel_path: "bin/x64/nvngx_dlssg.dll".into(), sha256: Some("8D59D49B36410DD6B62FEF2503A5871D347415BD85D943FA0848563A95DD50C7".into()) },
            ],
        },
        RuntimeSpec {
            id: RuntimeComponentId::MfgUnlocker,
            label: "Universal MFG-Unlocker 1.7.3 (dashdogy/MFG-Unlocker)".into(),
            signer: None,
            archive_url: Some("https://github.com/dashdogy/MFG-Unlocker/releases/download/v1.7.3/MFGUnlocker-v1.7.3.zip".into()),
            archive_sha256: Some("004A22747FD00AA0EA906B5D9A6F2F7EF35578631B7F3849DA73CBA811CD1222".into()),
            github_latest_api: None,
            base_raw_url: None,
            files: vec![RuntimeFileSpec {
                dest_rel_path: "MFGUnlocker.dll".into(),
                source_rel_path: "MFGUnlocker.dll".into(),
                sha256: Some("AE31D1D40AD47C017E7A61C94B40EE828475EBC544BF4A84711C70B7FA46DB7C".into()),
            }],
        },
        RuntimeSpec {
            id: RuntimeComponentId::Fsr,
            label: "AMD FidelityFX SDK 2.4.0".into(),
            signer: Some("Advanced Micro Devices".into()),
            archive_url: None,
            archive_sha256: None,
            github_latest_api: None,
            base_raw_url: Some(FSR_BASE.into()),
            files: vec![
                RuntimeFileSpec { dest_rel_path: "amd_fidelityfx_loader_dx12.dll".into(), source_rel_path: "signedbin/amd_fidelityfx_loader_dx12.dll".into(), sha256: Some("E2191D3C0828BE45EB8AFFD4E3EC0378F2293ADC345B772A7170EDCF3B021ECB".into()) },
                RuntimeFileSpec { dest_rel_path: "amd_fidelityfx_upscaler_dx12.dll".into(), source_rel_path: "signedbin/amd_fidelityfx_upscaler_dx12.dll".into(), sha256: Some("AAD4FCCCCB29084A655F9A4F9F613BD22C8C03FB4A0F8840148CC6543B4CCACE".into()) },
                RuntimeFileSpec { dest_rel_path: "amd_fidelityfx_framegeneration_dx12.dll".into(), source_rel_path: "signedbin/amd_fidelityfx_framegeneration_dx12.dll".into(), sha256: Some("E6843252F58B0341A0D80F6A20BC0D840643EE95BC48C22CAC08745344577BB6".into()) },
            ],
        },
        RuntimeSpec {
            id: RuntimeComponentId::XeSs,
            label: "Intel XeSS SDK 3.0.2".into(),
            signer: Some("Intel Corporation".into()),
            archive_url: Some("https://github.com/intel/xess/releases/download/v3.0.2/XeSS_SDK_3.0.2.zip".into()),
            archive_sha256: Some("88B8A373F30E33F3558A77A93E634F11B8132FC3047EA1A8EDEEAD32B8471990".into()),
            github_latest_api: None,
            base_raw_url: None,
            files: vec![
                RuntimeFileSpec { dest_rel_path: "libxess.dll".into(), source_rel_path: "bin/libxess.dll".into(), sha256: Some("251659DD84A3E84DE67C886A4186E01F3ECA49B00641906FE38BB6B807E5D5B7".into()) },
                RuntimeFileSpec { dest_rel_path: "libxess_fg.dll".into(), source_rel_path: "bin/libxess_fg.dll".into(), sha256: Some("EC5E0C65E075570C6EDE72618BB666D0BE0C2E10B2EA9762C0FE8CB8E375AB27".into()) },
                RuntimeFileSpec { dest_rel_path: "libxell.dll".into(), source_rel_path: "bin/libxell.dll".into(), sha256: Some("D2030DCD694FDA8F2EC7E044B13E6DB8F0B56D4BA9113A5EFAD334E3F3DED8C7".into()) },
            ],
        },
        RuntimeSpec {
            id: RuntimeComponentId::OptiScaler,
            label: "OptiScaler (Latest Release)".into(),
            signer: None,
            archive_url: None,
            archive_sha256: None,
            github_latest_api: Some("https://api.github.com/repos/optiscaler/OptiScaler/releases/latest".into()),
            base_raw_url: None,
            files: vec![], // Dynamic archive extraction for OptiScaler release zip/7z assets
        },
    ]
}
