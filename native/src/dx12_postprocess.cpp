#include "vitweaks_hooks.h"
#include "vitweaks_shaders_dxil.h"
#include <MinHook.h>
#include <imgui.h>
#include <imgui_impl_dx12.h>
#include <imgui_impl_win32.h>
#include <algorithm>
#include <atomic>
#include <cstring>
#include <mutex>
#include <vector>

extern IMGUI_IMPL_API LRESULT ImGui_ImplWin32_WndProcHandler(HWND hWnd, UINT msg, WPARAM wParam, LPARAM lParam);

namespace vitweaks {

namespace {
struct PostFxCBuffer {
    float texelSize[2];
    uint32_t colorMode;
    uint32_t hdrTonemapType;
    float vibrancy;
    float contrast;
    float brightness;
    float exposureEv;
    float saturation;
    float gammaMul;
    float highlights;
    float shadows;
    float temperature;
    float tint;
    float sharpening;
    float hdrEnabled;
    float hdrPeakNits;
    float hdrPaperWhiteNits;
    float hdrShoulderStart;
    float hdrBlackFloorFix;
    float hdrVignetteStrength;
    float hdrGradeStrength;
    float _pad[2];
};
static_assert(sizeof(PostFxCBuffer) == 96);

using FnPresent = HRESULT(STDMETHODCALLTYPE*)(IDXGISwapChain*, UINT, UINT);
using FnPresent1 = HRESULT(STDMETHODCALLTYPE*)(IDXGISwapChain1*, UINT, UINT, const DXGI_PRESENT_PARAMETERS*);
using FnResizeBuffers = HRESULT(STDMETHODCALLTYPE*)(IDXGISwapChain*, UINT, UINT, UINT, DXGI_FORMAT, UINT);
using FnExecuteCommandLists = void(STDMETHODCALLTYPE*)(ID3D12CommandQueue*, UINT, ID3D12CommandList* const*);
using FnSetColorSpace1 = HRESULT(STDMETHODCALLTYPE*)(IDXGISwapChain3*, DXGI_COLOR_SPACE_TYPE);

FnPresent             g_origPresent = nullptr;
FnPresent1            g_origPresent1 = nullptr;
FnResizeBuffers       g_origResizeBuffers = nullptr;
FnExecuteCommandLists g_origExecuteCommandLists = nullptr;
FnSetColorSpace1      g_origSetColorSpace1 = nullptr;

std::mutex g_dxMutex;
ID3D12Device* g_device = nullptr;
ID3D12CommandQueue* g_directQueue = nullptr;
IDXGISwapChain* g_swapChain = nullptr;
HWND g_hwnd = nullptr;
WNDPROC g_origWndProc = nullptr;

DXGI_COLOR_SPACE_TYPE g_currentColorSpace = DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709;
bool g_imguiReady = false;
bool g_postFxReady = false;
bool g_overlayVisible = false;
bool g_f4WasDown = false;
LiveVisualConfig g_localCfg = DefaultVisualConfig();

// PostFX & ImGui D3D12 resources
struct FrameCtx {
    ID3D12CommandAllocator* alloc = nullptr;
    ID3D12Resource* backBuffer = nullptr;
    D3D12_CPU_DESCRIPTOR_HANDLE rtv{};
};
std::vector<FrameCtx> g_frames;
ID3D12GraphicsCommandList* g_cmdList = nullptr;
ID3D12DescriptorHeap* g_rtvHeap = nullptr;
ID3D12DescriptorHeap* g_srvHeap = nullptr; // [0] = ImGui font, [1] = PostFX src copy
ID3D12RootSignature* g_postRootSig = nullptr;
ID3D12PipelineState* g_postPso = nullptr;
DXGI_FORMAT g_postPsoFormat = DXGI_FORMAT_UNKNOWN;
ID3D12Resource* g_copyTex = nullptr;
uint32_t g_bbWidth = 0;
uint32_t g_bbHeight = 0;
DXGI_FORMAT g_bbFormat = DXGI_FORMAT_UNKNOWN;

void ReleaseSwapResources() {
    for (auto& f : g_frames) {
        if (f.alloc) { f.alloc->Release(); f.alloc = nullptr; }
        if (f.backBuffer) { f.backBuffer->Release(); f.backBuffer = nullptr; }
    }
    g_frames.clear();
    if (g_copyTex) { g_copyTex->Release(); g_copyTex = nullptr; }
    if (g_cmdList) { g_cmdList->Release(); g_cmdList = nullptr; }
    if (g_rtvHeap) { g_rtvHeap->Release(); g_rtvHeap = nullptr; }
    if (g_postPso) { g_postPso->Release(); g_postPso = nullptr; }
    g_postPsoFormat = DXGI_FORMAT_UNKNOWN;
    if (g_imguiReady) {
        ImGui_ImplDX12_InvalidateDeviceObjects();
    }
}

bool EnsurePostFxPipeline(DXGI_FORMAT rtvFormat) {
    if (!g_device) return false;
    if (g_postPso && g_postPsoFormat == rtvFormat) return true;
    if (g_postPso) { g_postPso->Release(); g_postPso = nullptr; }

    if (!g_postRootSig) {
        D3D12_DESCRIPTOR_RANGE range{};
        range.RangeType = D3D12_DESCRIPTOR_RANGE_TYPE_SRV;
        range.NumDescriptors = 1;
        range.BaseShaderRegister = 0;
        range.RegisterSpace = 0;
        range.OffsetInDescriptorsFromTableStart = 0;

        D3D12_ROOT_PARAMETER params[2]{};
        params[0].ParameterType = D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
        params[0].Constants.ShaderRegister = 0;
        params[0].Constants.RegisterSpace = 0;
        params[0].Constants.Num32BitValues = sizeof(PostFxCBuffer) / 4;
        params[0].ShaderVisibility = D3D12_SHADER_VISIBILITY_PIXEL;

        params[1].ParameterType = D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
        params[1].DescriptorTable.NumDescriptorRanges = 1;
        params[1].DescriptorTable.pDescriptorRanges = &range;
        params[1].ShaderVisibility = D3D12_SHADER_VISIBILITY_PIXEL;

        D3D12_STATIC_SAMPLER_DESC samp{};
        samp.Filter = D3D12_FILTER_MIN_MAG_MIP_LINEAR;
        samp.AddressU = D3D12_TEXTURE_ADDRESS_MODE_CLAMP;
        samp.AddressV = D3D12_TEXTURE_ADDRESS_MODE_CLAMP;
        samp.AddressW = D3D12_TEXTURE_ADDRESS_MODE_CLAMP;
        samp.ShaderRegister = 0;
        samp.RegisterSpace = 0;
        samp.ShaderVisibility = D3D12_SHADER_VISIBILITY_PIXEL;

        D3D12_ROOT_SIGNATURE_DESC rsDesc{};
        rsDesc.NumParameters = 2;
        rsDesc.pParameters = params;
        rsDesc.NumStaticSamplers = 1;
        rsDesc.pStaticSamplers = &samp;
        rsDesc.Flags = D3D12_ROOT_SIGNATURE_FLAG_NONE;

        ID3DBlob* blob = nullptr;
        ID3DBlob* err = nullptr;
        if (FAILED(D3D12SerializeRootSignature(&rsDesc, D3D_ROOT_SIGNATURE_VERSION_1, &blob, &err))) {
            if (err) err->Release();
            return false;
        }
        HRESULT hr = g_device->CreateRootSignature(0, blob->GetBufferPointer(), blob->GetBufferSize(),
                                                   IID_PPV_ARGS(&g_postRootSig));
        blob->Release();
        if (FAILED(hr)) return false;
    }

    D3D12_GRAPHICS_PIPELINE_STATE_DESC psoDesc{};
    psoDesc.pRootSignature = g_postRootSig;
    psoDesc.VS = {shaders::kPostVsDxil, sizeof(shaders::kPostVsDxil)};
    psoDesc.PS = {shaders::kPostPsDxil, sizeof(shaders::kPostPsDxil)};
    psoDesc.BlendState.RenderTarget[0].RenderTargetWriteMask = D3D12_COLOR_WRITE_ENABLE_ALL;
    psoDesc.SampleMask = UINT_MAX;
    psoDesc.RasterizerState.FillMode = D3D12_FILL_MODE_SOLID;
    psoDesc.RasterizerState.CullMode = D3D12_CULL_MODE_NONE;
    psoDesc.PrimitiveTopologyType = D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
    psoDesc.NumRenderTargets = 1;
    psoDesc.RTVFormats[0] = rtvFormat;
    psoDesc.SampleDesc.Count = 1;

    if (FAILED(g_device->CreateGraphicsPipelineState(&psoDesc, IID_PPV_ARGS(&g_postPso)))) {
        return false;
    }
    g_postPsoFormat = rtvFormat;
    g_postFxReady = true;
    return true;
}

bool EnsureSwapResources(IDXGISwapChain* sc) {
    DXGI_SWAP_CHAIN_DESC desc{};
    if (FAILED(sc->GetDesc(&desc))) return false;
    g_hwnd = desc.OutputWindow;
    g_bbWidth = desc.BufferDesc.Width;
    g_bbHeight = desc.BufferDesc.Height;
    g_bbFormat = desc.BufferDesc.Format;

    if (!g_device) {
        if (FAILED(sc->GetDevice(IID_PPV_ARGS(&g_device)))) return false;
        PsoHooksInstall(g_device);
    }

    if (!g_srvHeap) {
        D3D12_DESCRIPTOR_HEAP_DESC srvDesc{};
        srvDesc.Type = D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV;
        srvDesc.NumDescriptors = 4;
        srvDesc.Flags = D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE;
        if (FAILED(g_device->CreateDescriptorHeap(&srvDesc, IID_PPV_ARGS(&g_srvHeap)))) return false;
    }

    if (g_frames.size() != desc.BufferCount) {
        ReleaseSwapResources();

        D3D12_DESCRIPTOR_HEAP_DESC rtvDesc{};
        rtvDesc.Type = D3D12_DESCRIPTOR_HEAP_TYPE_RTV;
        rtvDesc.NumDescriptors = desc.BufferCount;
        if (FAILED(g_device->CreateDescriptorHeap(&rtvDesc, IID_PPV_ARGS(&g_rtvHeap)))) return false;

        SIZE_T rtvInc = g_device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
        D3D12_CPU_DESCRIPTOR_HANDLE rtvCpu = g_rtvHeap->GetCPUDescriptorHandleForHeapStart();

        g_frames.resize(desc.BufferCount);
        for (UINT i = 0; i < desc.BufferCount; ++i) {
            if (FAILED(g_device->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT,
                                                        IID_PPV_ARGS(&g_frames[i].alloc)))) {
                return false;
            }
            if (FAILED(sc->GetBuffer(i, IID_PPV_ARGS(&g_frames[i].backBuffer)))) return false;
            g_frames[i].rtv = rtvCpu;
            g_device->CreateRenderTargetView(g_frames[i].backBuffer, nullptr, rtvCpu);
            rtvCpu.ptr += rtvInc;
        }

        if (FAILED(g_device->CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, g_frames[0].alloc,
                                               nullptr, IID_PPV_ARGS(&g_cmdList)))) {
            return false;
        }
        g_cmdList->Close();

        // Intermediate SRV copy texture matching swapchain format/dimensions
        D3D12_HEAP_PROPERTIES hp{D3D12_HEAP_TYPE_DEFAULT};
        D3D12_RESOURCE_DESC td{};
        td.Dimension = D3D12_RESOURCE_DIMENSION_TEXTURE2D;
        td.Width = g_bbWidth;
        td.Height = g_bbHeight;
        td.DepthOrArraySize = 1;
        td.MipLevels = 1;
        td.Format = g_bbFormat;
        td.SampleDesc.Count = 1;
        td.Layout = D3D12_TEXTURE_LAYOUT_UNKNOWN;
        if (SUCCEEDED(g_device->CreateCommittedResource(
                &hp, D3D12_HEAP_FLAG_NONE, &td, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,
                nullptr, IID_PPV_ARGS(&g_copyTex)))) {
            SIZE_T srvInc = g_device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
            D3D12_CPU_DESCRIPTOR_HANDLE srvCpu = g_srvHeap->GetCPUDescriptorHandleForHeapStart();
            srvCpu.ptr += srvInc; // slot 1 for PostFX SRV
            D3D12_SHADER_RESOURCE_VIEW_DESC sv{};
            sv.Shader4ComponentMapping = D3D12_DEFAULT_SHADER_4_COMPONENT_MAPPING;
            sv.Format = g_bbFormat;
            sv.ViewDimension = D3D12_SRV_DIMENSION_TEXTURE2D;
            sv.Texture2D.MipLevels = 1;
            g_device->CreateShaderResourceView(g_copyTex, &sv, srvCpu);
        }
    }

    EnsurePostFxPipeline(g_bbFormat);

    if (!g_imguiReady && g_hwnd && g_srvHeap) {
        IMGUI_CHECKVERSION();
        ImGui::CreateContext();
        ImGuiIO& io = ImGui::GetIO();
        io.IniFilename = nullptr;
        ImGui::StyleColorsDark();
        if (!g_origWndProc) {
            g_origWndProc = reinterpret_cast<WNDPROC>(SetWindowLongPtrW(
                g_hwnd, GWLP_WNDPROC,
                reinterpret_cast<LONG_PTR>(+[](HWND h, UINT msg, WPARAM wp, LPARAM lp) -> LRESULT {
                    if (g_overlayVisible && ImGui_ImplWin32_WndProcHandler(h, msg, wp, lp)) {
                        return 1;
                    }
                    return CallWindowProcW(g_origWndProc, h, msg, wp, lp);
                })));
        }
        ImGui_ImplWin32_Init(g_hwnd);
        ImGui_ImplDX12_Init(
            g_device, static_cast<int>(desc.BufferCount), g_bbFormat, g_srvHeap,
            g_srvHeap->GetCPUDescriptorHandleForHeapStart(),
            g_srvHeap->GetGPUDescriptorHandleForHeapStart());
        g_imguiReady = true;
    } else if (g_imguiReady) {
        ImGui_ImplDX12_CreateDeviceObjects();
    }

    return true;
}

void DrawOverlayUi(const LiveTelemetrySnapshot& snap, LiveVisualConfig& cfg) {
    ImGui_ImplDX12_NewFrame();
    ImGui_ImplWin32_NewFrame();
    ImGui::NewFrame();

    // Compact corner telemetry pill / full HUD
    if (cfg.perf_hud_mode > 0) {
        const float pad = 14.0f;
        ImVec2 pos(pad, pad);
        ImVec2 pivot(0.0f, 0.0f);
        auto disp = ImGui::GetIO().DisplaySize;
        if (cfg.perf_hud_corner == 1) { pos = ImVec2(disp.x - pad, pad); pivot = ImVec2(1.0f, 0.0f); }
        else if (cfg.perf_hud_corner == 2) { pos = ImVec2(pad, disp.y - pad); pivot = ImVec2(0.0f, 1.0f); }
        else if (cfg.perf_hud_corner == 3) { pos = ImVec2(disp.x - pad, disp.y - pad); pivot = ImVec2(1.0f, 1.0f); }

        ImGui::SetNextWindowPos(pos, ImGuiCond_Always, pivot);
        ImGui::SetNextWindowBgAlpha(0.74f);
        ImGuiWindowFlags flags = ImGuiWindowFlags_NoDecoration | ImGuiWindowFlags_AlwaysAutoResize |
                                 ImGuiWindowFlags_NoSavedSettings | ImGuiWindowFlags_NoFocusOnAppearing |
                                 ImGuiWindowFlags_NoNav | ImGuiWindowFlags_NoMove;
        if (ImGui::Begin("##VITweaksHUD", nullptr, flags)) {
            ImGui::Text("VI Tweaks  |  %.1f FPS (1%%: %.1f)  |  %.2f ms",
                        snap.fps_avg, snap.fps_1_low, snap.frametime_ms);
            if (cfg.perf_hud_mode >= 2) {
                ImGui::Text("VRAM %.0f / %.0f MB (Spill %.0f MB) | RAM %.0f MB | Hitches %llu",
                            snap.vram_used_mb, snap.vram_budget_mb, snap.shared_vram_mb,
                            snap.ram_working_set_mb, static_cast<unsigned long long>(snap.hitch_count));
                ImGui::Text("%s | %ux%u | PSO %u (Swapped %u)",
                            snap.is_hdr10 ? "HDR10" : (snap.is_scrgb ? "scRGB" : "SDR"),
                            snap.swapchain_width, snap.swapchain_height,
                            snap.pso_compiled_count, snap.pso_swapped_count);
            }
        }
        ImGui::End();
    }

    if (g_overlayVisible) {
        ImGui::SetNextWindowSize(ImVec2(420, 520), ImGuiCond_FirstUseEver);
        if (ImGui::Begin("VI Tweaks — Live Color, HDR & Window", &g_overlayVisible)) {
            bool changed = false;
            bool fx = cfg.postfx_enabled != 0;
            if (ImGui::Checkbox("Enable Color / HDR Post-FX", &fx)) { cfg.postfx_enabled = fx ? 1 : 0; changed = true; }
            bool bl = cfg.borderless_requested != 0;
            if (ImGui::Checkbox("Borderless Fullscreen", &bl)) { cfg.borderless_requested = bl ? 1 : 0; changed = true; }

            ImGui::Separator();
            ImGui::TextUnformatted("Color & Overlay Effects");
            changed |= ImGui::SliderFloat("Vibrancy", &cfg.vibrancy, -0.5f, 1.5f, "%.2f");
            changed |= ImGui::SliderFloat("Contrast", &cfg.contrast, 0.5f, 1.8f, "%.2f");
            changed |= ImGui::SliderFloat("Brightness", &cfg.brightness, -0.4f, 0.4f, "%.2f");
            changed |= ImGui::SliderFloat("Exposure (EV)", &cfg.exposure_ev, -2.0f, 2.0f, "%.2f");
            changed |= ImGui::SliderFloat("Saturation", &cfg.saturation, 0.0f, 2.0f, "%.2f");
            changed |= ImGui::SliderFloat("Sharpening", &cfg.sharpening, 0.0f, 1.5f, "%.2f");
            changed |= ImGui::SliderFloat("Temperature", &cfg.temperature, -0.8f, 0.8f, "%.2f");

            ImGui::Separator();
            ImGui::TextUnformatted("HDR Calibration");
            const char* tmNames[] = {"Vanilla+", "RenoDRT", "ACES", "DICE", "Reinhard", "Neutwo", "ExpRolloff"};
            int tm = static_cast<int>(cfg.hdr_tonemap_type);
            if (ImGui::Combo("Tone Mapper", &tm, tmNames, 7)) {
                cfg.hdr_tonemap_type = static_cast<uint32_t>(tm);
                changed = true;
            }
            changed |= ImGui::SliderFloat("Peak Nits", &cfg.hdr_peak_nits, 200.0f, 4000.0f, "%.0f");
            changed |= ImGui::SliderFloat("Paper White", &cfg.hdr_paper_white_nits, 80.0f, 500.0f, "%.0f");
            changed |= ImGui::SliderFloat("Black Floor Fix", &cfg.hdr_black_floor_fix, 0.0f, 1.0f, "%.2f");
            changed |= ImGui::SliderFloat("Vignette", &cfg.hdr_vignette_strength, 0.0f, 1.2f, "%.2f");

            int hudMode = static_cast<int>(cfg.perf_hud_mode);
            const char* hudModes[] = {"Hidden", "Compact Pill", "Full Telemetry"};
            if (ImGui::Combo("Perf HUD", &hudMode, hudModes, 3)) {
                cfg.perf_hud_mode = static_cast<uint32_t>(hudMode);
                changed = true;
            }

            if (changed) {
                IpcWriteConfigOverride(cfg);
            }
        }
        ImGui::End();
    }

    ImGui::Render();
}

void ExecutePostAndOverlay(IDXGISwapChain* sc) {
    if (!g_directQueue || !EnsureSwapResources(sc)) return;

    auto* sc3 = static_cast<IDXGISwapChain3*>(nullptr);
    UINT bbIdx = 0;
    if (SUCCEEDED(sc->QueryInterface(IID_PPV_ARGS(&sc3))) && sc3) {
        bbIdx = sc3->GetCurrentBackBufferIndex();
        sc3->Release();
    }
    if (bbIdx >= g_frames.size()) return;

    IpcReadConfig(g_localCfg);

    uint32_t vk = g_localCfg.overlay_hotkey_vk ? g_localCfg.overlay_hotkey_vk : VK_F4;
    bool down = (GetAsyncKeyState(static_cast<int>(vk)) & 0x8000) != 0;
    if (down && !g_f4WasDown) {
        g_overlayVisible = !g_overlayVisible;
    }
    g_f4WasDown = down;

    bool borderless = BorderlessEnsure(g_hwnd, g_localCfg.borderless_requested != 0, g_localCfg.target_monitor_index);

    bool isHdr10 = (g_currentColorSpace == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020) ||
                   (g_bbFormat == DXGI_FORMAT_R10G10B10A2_UNORM && g_localCfg.hdr_enabled);
    bool isScRgb = (g_bbFormat == DXGI_FORMAT_R16G16B16A16_FLOAT);

    LiveTelemetrySnapshot snap{};
    PerfOnPresent(sc, g_hwnd, g_bbWidth, g_bbHeight, isHdr10, isScRgb, snap);
    uint32_t psoC = 0, psoS = 0;
    bool preUi = false, pq = false, ui = false;
    PsoHooksGetStats(psoC, psoS, preUi, pq, ui);
    snap.pso_compiled_count = psoC;
    snap.pso_swapped_count = psoS;
    snap.pre_ui_composite_active = preUi ? 1u : 0u;
    snap.pq_hook_active = pq ? 1u : 0u;
    snap.ui_hook_active = ui ? 1u : 0u;
    snap.borderless_active = borderless ? 1u : 0u;
    IpcPublishTelemetry(snap);

    bool needPostFx = (g_localCfg.postfx_enabled != 0) && g_postFxReady && g_copyTex;
    bool needImGui = g_imguiReady && (g_overlayVisible || g_localCfg.perf_hud_mode > 0);
    if (!needPostFx && !needImGui) return;

    FrameCtx& fc = g_frames[bbIdx];
    fc.alloc->Reset();
    g_cmdList->Reset(fc.alloc, nullptr);

    D3D12_RESOURCE_BARRIER b{};
    b.Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    b.Transition.Subresource = D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES;

    if (needPostFx) {
        // Copy backbuffer -> g_copyTex
        D3D12_RESOURCE_BARRIER preCopy[2]{};
        preCopy[0].Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
        preCopy[0].Transition = {fc.backBuffer, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                                 D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_COPY_SOURCE};
        preCopy[1].Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
        preCopy[1].Transition = {g_copyTex, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                                 D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST};
        g_cmdList->ResourceBarrier(2, preCopy);
        g_cmdList->CopyResource(g_copyTex, fc.backBuffer);

        D3D12_RESOURCE_BARRIER postCopy[2]{};
        postCopy[0].Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
        postCopy[0].Transition = {g_copyTex, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                                  D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE};
        postCopy[1].Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
        postCopy[1].Transition = {fc.backBuffer, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                                  D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET};
        g_cmdList->ResourceBarrier(2, postCopy);

        D3D12_VIEWPORT vp{0.0f, 0.0f, static_cast<float>(g_bbWidth), static_cast<float>(g_bbHeight), 0.0f, 1.0f};
        D3D12_RECT scissor{0, 0, static_cast<LONG>(g_bbWidth), static_cast<LONG>(g_bbHeight)};
        g_cmdList->RSSetViewports(1, &vp);
        g_cmdList->RSSetScissorRects(1, &scissor);
        g_cmdList->OMSetRenderTargets(1, &fc.rtv, FALSE, nullptr);
        g_cmdList->SetDescriptorHeaps(1, &g_srvHeap);
        g_cmdList->SetGraphicsRootSignature(g_postRootSig);
        g_cmdList->SetPipelineState(g_postPso);

        PostFxCBuffer cb{};
        cb.texelSize[0] = g_bbWidth > 0 ? 1.0f / static_cast<float>(g_bbWidth) : 0.0f;
        cb.texelSize[1] = g_bbHeight > 0 ? 1.0f / static_cast<float>(g_bbHeight) : 0.0f;
        cb.colorMode = isScRgb ? 2u : (isHdr10 ? 1u : 0u);
        cb.hdrTonemapType = g_localCfg.hdr_tonemap_type;
        cb.vibrancy = g_localCfg.vibrancy;
        cb.contrast = g_localCfg.contrast;
        cb.brightness = g_localCfg.brightness;
        cb.exposureEv = g_localCfg.exposure_ev;
        cb.saturation = g_localCfg.saturation;
        cb.gammaMul = g_localCfg.gamma;
        cb.highlights = g_localCfg.highlights;
        cb.shadows = g_localCfg.shadows;
        cb.temperature = g_localCfg.temperature;
        cb.tint = g_localCfg.tint;
        cb.sharpening = g_localCfg.sharpening;
        cb.hdrEnabled = g_localCfg.hdr_enabled ? 1.0f : 0.0f;
        cb.hdrPeakNits = g_localCfg.hdr_peak_nits;
        cb.hdrPaperWhiteNits = g_localCfg.hdr_paper_white_nits;
        cb.hdrShoulderStart = g_localCfg.hdr_shoulder_start;
        cb.hdrBlackFloorFix = g_localCfg.hdr_black_floor_fix;
        cb.hdrVignetteStrength = g_localCfg.hdr_vignette_strength;
        cb.hdrGradeStrength = g_localCfg.hdr_color_grade_strength;

        g_cmdList->SetGraphicsRoot32BitConstants(0, sizeof(cb) / 4, &cb, 0);
        SIZE_T srvInc = g_device->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV);
        D3D12_GPU_DESCRIPTOR_HANDLE srvGpu = g_srvHeap->GetGPUDescriptorHandleForHeapStart();
        srvGpu.ptr += srvInc;
        g_cmdList->SetGraphicsRootDescriptorTable(1, srvGpu);
        g_cmdList->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        g_cmdList->DrawInstanced(3, 1, 0, 0);
    } else {
        b.Transition = {fc.backBuffer, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                        D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_RENDER_TARGET};
        g_cmdList->ResourceBarrier(1, &b);
        g_cmdList->OMSetRenderTargets(1, &fc.rtv, FALSE, nullptr);
    }

    if (needImGui) {
        DrawOverlayUi(snap, g_localCfg);
        g_cmdList->SetDescriptorHeaps(1, &g_srvHeap);
        ImGui_ImplDX12_RenderDrawData(ImGui::GetDrawData(), g_cmdList);
    }

    b.Transition = {fc.backBuffer, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES,
                    D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_PRESENT};
    g_cmdList->ResourceBarrier(1, &b);
    g_cmdList->Close();

    ID3D12CommandList* lists[] = {g_cmdList};
    g_origExecuteCommandLists(g_directQueue, 1, lists);
}

void STDMETHODCALLTYPE HookedExecuteCommandLists(
    ID3D12CommandQueue* self, UINT numLists, ID3D12CommandList* const* ppLists) {
    if (!g_directQueue && self) {
        D3D12_COMMAND_QUEUE_DESC qd = self->GetDesc();
        if (qd.Type == D3D12_COMMAND_LIST_TYPE_DIRECT) {
            g_directQueue = self;
        }
    }
    g_origExecuteCommandLists(self, numLists, ppLists);
}

HRESULT STDMETHODCALLTYPE HookedSetColorSpace1(
    IDXGISwapChain3* self, DXGI_COLOR_SPACE_TYPE colorSpace) {
    g_currentColorSpace = colorSpace;
    return g_origSetColorSpace1(self, colorSpace);
}

HRESULT STDMETHODCALLTYPE HookedPresent(IDXGISwapChain* self, UINT syncInterval, UINT flags) {
    {
        std::lock_guard lock(g_dxMutex);
        g_swapChain = self;
        ExecutePostAndOverlay(self);
    }
    return g_origPresent(self, syncInterval, flags);
}

HRESULT STDMETHODCALLTYPE HookedPresent1(
    IDXGISwapChain1* self, UINT syncInterval, UINT flags, const DXGI_PRESENT_PARAMETERS* params) {
    {
        std::lock_guard lock(g_dxMutex);
        g_swapChain = self;
        ExecutePostAndOverlay(self);
    }
    return g_origPresent1(self, syncInterval, flags, params);
}

HRESULT STDMETHODCALLTYPE HookedResizeBuffers(
    IDXGISwapChain* self, UINT bufferCount, UINT w, UINT h, DXGI_FORMAT fmt, UINT flags) {
    {
        std::lock_guard lock(g_dxMutex);
        ReleaseSwapResources();
    }
    return g_origResizeBuffers(self, bufferCount, w, h, fmt, flags);
}
} // namespace

bool Dx12HooksInstall() {
    if (MH_Initialize() != MH_OK && MH_Initialize() != MH_ERROR_ALREADY_INITIALIZED) {
        return false;
    }

    WNDCLASSEXW wc{sizeof(WNDCLASSEXW), CS_CLASSDC, DefWindowProcW, 0, 0,
                   GetModuleHandleW(nullptr), nullptr, nullptr, nullptr, nullptr,
                   L"VITweaksDummyDX12", nullptr};
    RegisterClassExW(&wc);
    HWND dummyHwnd = CreateWindowExW(0, wc.lpszClassName, L"", WS_OVERLAPPEDWINDOW,
                                     0, 0, 64, 64, nullptr, nullptr, wc.hInstance, nullptr);

    IDXGIFactory4* fac = nullptr;
    ID3D12Device* dev = nullptr;
    ID3D12CommandQueue* queue = nullptr;
    IDXGISwapChain1* sc1 = nullptr;
    IDXGISwapChain3* sc3 = nullptr;
    bool ok = false;

    if (SUCCEEDED(CreateDXGIFactory1(IID_PPV_ARGS(&fac))) &&
        SUCCEEDED(D3D12CreateDevice(nullptr, D3D_FEATURE_LEVEL_11_0, IID_PPV_ARGS(&dev)))) {
        D3D12_COMMAND_QUEUE_DESC qd{};
        qd.Type = D3D12_COMMAND_LIST_TYPE_DIRECT;
        if (SUCCEEDED(dev->CreateCommandQueue(&qd, IID_PPV_ARGS(&queue)))) {
            DXGI_SWAP_CHAIN_DESC1 sd{};
            sd.Width = 64;
            sd.Height = 64;
            sd.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
            sd.SampleDesc.Count = 1;
            sd.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
            sd.BufferCount = 2;
            sd.SwapEffect = DXGI_SWAP_EFFECT_FLIP_DISCARD;

            if (SUCCEEDED(fac->CreateSwapChainForHwnd(queue, dummyHwnd, &sd, nullptr, nullptr, &sc1))) {
                void** qVt = *reinterpret_cast<void***>(queue);
                void** scVt = *reinterpret_cast<void***>(sc1);

                MH_CreateHook(qVt[10], reinterpret_cast<void*>(&HookedExecuteCommandLists),
                              reinterpret_cast<void**>(&g_origExecuteCommandLists));
                MH_CreateHook(scVt[8], reinterpret_cast<void*>(&HookedPresent),
                              reinterpret_cast<void**>(&g_origPresent));
                MH_CreateHook(scVt[13], reinterpret_cast<void*>(&HookedResizeBuffers),
                              reinterpret_cast<void**>(&g_origResizeBuffers));
                MH_CreateHook(scVt[22], reinterpret_cast<void*>(&HookedPresent1),
                              reinterpret_cast<void**>(&g_origPresent1));

                if (SUCCEEDED(sc1->QueryInterface(IID_PPV_ARGS(&sc3))) && sc3) {
                    void** sc3Vt = *reinterpret_cast<void***>(sc3);
                    MH_CreateHook(sc3Vt[37], reinterpret_cast<void*>(&HookedSetColorSpace1),
                                  reinterpret_cast<void**>(&g_origSetColorSpace1));
                    sc3->Release();
                }

                MH_EnableHook(MH_ALL_HOOKS);
                ok = true;
            }
        }
    }

    if (sc1) sc1->Release();
    if (queue) queue->Release();
    if (dev) dev->Release();
    if (fac) fac->Release();
    if (dummyHwnd) DestroyWindow(dummyHwnd);
    UnregisterClassW(wc.lpszClassName, wc.hInstance);
    return ok;
}

void Dx12HooksUninstall() {
    if (g_hwnd && g_origWndProc) {
        SetWindowLongPtrW(g_hwnd, GWLP_WNDPROC, reinterpret_cast<LONG_PTR>(g_origWndProc));
        g_origWndProc = nullptr;
    }
    MH_DisableHook(MH_ALL_HOOKS);
    ReleaseSwapResources();
    if (g_postRootSig) { g_postRootSig->Release(); g_postRootSig = nullptr; }
    if (g_srvHeap) { g_srvHeap->Release(); g_srvHeap = nullptr; }
    if (g_imguiReady) {
        ImGui_ImplDX12_Shutdown();
        ImGui_ImplWin32_Shutdown();
        ImGui::DestroyContext();
        g_imguiReady = false;
    }
    MH_Uninitialize();
}

} // namespace vitweaks
