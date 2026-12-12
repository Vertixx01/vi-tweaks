// Draws real pictures in a hidden window and reads them back. Checks work in every build type.
#include "grader.h"
#include "hooks.h"
#include <cmath>
#include <fstream>
#include <iostream>
#include <sstream>
#include <string>
#include <vector>

using Microsoft::WRL::ComPtr;
using vt::Config;
using vt::Space;

static int g_failed = 0;
#define CHECK(x) do { if (!(x)) { ++g_failed; std::cerr << "FAILED " << __FILE__ << ":" << __LINE__ << "  " #x "\n"; } } while (0)
#define MUST(x) do { HRESULT h_ = (x); if (FAILED(h_)) { std::cerr << "FAILED " << __LINE__ << "  " #x " 0x" << std::hex << h_ << "\n"; std::exit(1); } } while (0)

struct Window {
    static constexpr UINT W = 64, H = 32;
    HWND hwnd;
    ComPtr<IDXGIFactory4> factory;
    ComPtr<ID3D12Device> device;
    ComPtr<ID3D12CommandQueue> queue;
    ComPtr<IDXGISwapChain3> chain;
    ComPtr<ID3D12CommandAllocator> allocator;
    ComPtr<ID3D12GraphicsCommandList> list;
    ComPtr<ID3D12DescriptorHeap> rtv;
    ComPtr<ID3D12Fence> fence;
    UINT64 value = 0;

    explicit Window(DXGI_FORMAT format) {
        hwnd = CreateWindowW(L"STATIC", L"", WS_OVERLAPPEDWINDOW, 0, 0, W, H, nullptr, nullptr, nullptr, nullptr);
        MUST(CreateDXGIFactory1(IID_PPV_ARGS(&factory)));
        if (FAILED(D3D12CreateDevice(nullptr, D3D_FEATURE_LEVEL_11_0, IID_PPV_ARGS(&device)))) {
            ComPtr<IDXGIAdapter> software;
            MUST(factory->EnumWarpAdapter(IID_PPV_ARGS(&software)));
            MUST(D3D12CreateDevice(software.Get(), D3D_FEATURE_LEVEL_11_0, IID_PPV_ARGS(&device)));
        }
        D3D12_COMMAND_QUEUE_DESC qd{D3D12_COMMAND_LIST_TYPE_DIRECT};
        MUST(device->CreateCommandQueue(&qd, IID_PPV_ARGS(&queue)));
        DXGI_SWAP_CHAIN_DESC1 d{};
        d.Width = W, d.Height = H, d.Format = format, d.SampleDesc.Count = 1, d.BufferCount = 2;
        d.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
        d.SwapEffect = DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL; // so a shown picture can still be read
        ComPtr<IDXGISwapChain1> made;
        MUST(factory->CreateSwapChainForHwnd(queue.Get(), hwnd, &d, nullptr, nullptr, &made));
        MUST(made.As(&chain));
        MUST(device->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT, IID_PPV_ARGS(&allocator)));
        MUST(device->CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, allocator.Get(), nullptr, IID_PPV_ARGS(&list)));
        D3D12_DESCRIPTOR_HEAP_DESC hd{D3D12_DESCRIPTOR_HEAP_TYPE_RTV, 1};
        MUST(device->CreateDescriptorHeap(&hd, IID_PPV_ARGS(&rtv)));
        MUST(device->CreateFence(0, D3D12_FENCE_FLAG_NONE, IID_PPV_ARGS(&fence)));
    }
    ~Window() { Wait(); chain.Reset(); DestroyWindow(hwnd); }

    void Wait() {
        MUST(queue->Signal(fence.Get(), ++value));
        MUST(fence->SetEventOnCompletion(value, nullptr));
    }
    void Run() {
        MUST(list->Close());
        ID3D12CommandList* l[] = {list.Get()};
        queue->ExecuteCommandLists(1, l);
        Wait();
        MUST(allocator->Reset());
        MUST(list->Reset(allocator.Get(), nullptr));
    }
    void Barrier(ID3D12Resource* r, D3D12_RESOURCE_STATES a, D3D12_RESOURCE_STATES b) {
        D3D12_RESOURCE_BARRIER x{};
        x.Transition = {r, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES, a, b};
        list->ResourceBarrier(1, &x);
    }
    void Fill(const float* rgb, const float* right = nullptr) {
        ComPtr<ID3D12Resource> back;
        MUST(chain->GetBuffer(chain->GetCurrentBackBufferIndex(), IID_PPV_ARGS(&back)));
        auto at = rtv->GetCPUDescriptorHandleForHeapStart();
        device->CreateRenderTargetView(back.Get(), nullptr, at);
        Barrier(back.Get(), D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_RENDER_TARGET);
        const float c[4] = {rgb[0], rgb[1], rgb[2], 1};
        list->ClearRenderTargetView(at, c, 0, nullptr);
        if (right) {
            const float r[4] = {right[0], right[1], right[2], 1};
            const D3D12_RECT half{W / 2, 0, W, H};
            list->ClearRenderTargetView(at, r, 1, &half);
        }
        Barrier(back.Get(), D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_PRESENT);
        Run();
    }
    // The raw 4-byte pixels of a back buffer.
    std::vector<uint32_t> Read(UINT index) {
        ComPtr<ID3D12Resource> back, buffer;
        MUST(chain->GetBuffer(index, IID_PPV_ARGS(&back)));
        D3D12_RESOURCE_DESC d{};
        d.Dimension = D3D12_RESOURCE_DIMENSION_BUFFER;
        d.Width = 256 * H, d.Height = 1, d.DepthOrArraySize = 1, d.MipLevels = 1, d.SampleDesc.Count = 1;
        d.Layout = D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
        D3D12_HEAP_PROPERTIES heap{D3D12_HEAP_TYPE_READBACK};
        MUST(device->CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &d, D3D12_RESOURCE_STATE_COPY_DEST, nullptr, IID_PPV_ARGS(&buffer)));
        D3D12_TEXTURE_COPY_LOCATION to{buffer.Get(), D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT}, from{back.Get(), D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX};
        to.PlacedFootprint = {0, {back->GetDesc().Format, W, H, 1, 256}};
        Barrier(back.Get(), D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_COPY_SOURCE);
        list->CopyTextureRegion(&to, 0, 0, 0, &from, nullptr);
        Barrier(back.Get(), D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_PRESENT);
        Run();
        uint32_t* p = nullptr;
        MUST(buffer->Map(0, nullptr, reinterpret_cast<void**>(&p)));
        std::vector<uint32_t> out;
        for (UINT y = 0; y < H; ++y) out.insert(out.end(), p + y * 64, p + y * 64 + W);
        buffer->Unmap(0, nullptr);
        return out;
    }
};

static void Channels(uint32_t v, bool ten, int* out) {
    for (int i = 0; i < 3; ++i) out[i] = ten ? v >> (10 * i) & 1023 : v >> (8 * i) & 255;
}

// The reference results from crates/vi-core/src/grade.rs. Half a step of dither is allowed for.
static void AgreesWithTheReference(const char* path) {
    std::ifstream file(path);
    CHECK(file.good());
    Window sdr(DXGI_FORMAT_R8G8B8A8_UNORM), hdr(DXGI_FORMAT_R10G10B10A2_UNORM);
    vt::Grader on_sdr, on_hdr;
    int count = 0;
    for (std::string line; std::getline(file, line);) {
        if (line.empty() || line[0] == '#') continue;
        std::istringstream in(line);
        float v[23];
        for (float& f : v) in >> f;
        const bool ten = v[0] == 1;
        Window& w = ten ? hdr : sdr;
        Config c;
        c.enabled = 1;
        c.exposure = v[1], c.contrast = v[2], c.brightness = v[3], c.saturation = v[4], c.vibrance = v[5], c.gamma = v[6];
        c.highlights = v[7], c.shadows = v[8], c.temperature = v[9], c.tint = v[10];
        if (v[14] > 0) c.hdr_override = 1, c.hdr_paper_white = v[13], c.hdr_peak = v[14], c.hdr_rolloff = v[15], c.hdr_black = v[16];
        w.Fill(v + 17);
        MUST((ten ? on_hdr : on_sdr).Apply(w.chain.Get(), w.queue.Get(), c, ten ? Space::Hdr10 : Space::Sdr));
        int got[3];
        Channels(w.Read(w.chain->GetCurrentBackBufferIndex())[500], ten, got);
        for (int i = 0; i < 3; ++i)
            if (std::abs(got[i] - v[20 + i] * (ten ? 1023 : 255)) > 2.1) {
                ++g_failed;
                std::cerr << "FAILED case " << line << "\n  channel " << i << " is " << got[i] << "\n";
            }
        ++count;
    }
    CHECK(count > 50);
    std::cout << count << " reference colours checked\n";
}

static void SettingsAreMadeSafe() {
    Config c;
    CHECK(!vt::Changes(c, Space::Sdr));
    c.enabled = 1;
    CHECK(!vt::Changes(c, Space::Sdr) && !vt::Changes(c, Space::Hdr10));
    c.hdr_override = 1;
    CHECK(!vt::Changes(c, Space::Sdr) && vt::Changes(c, Space::Hdr10));
    c.exposure = NAN, c.gamma = 0, c.contrast = 50;
    c = vt::Clamp(c);
    CHECK(c.exposure == 0 && c.gamma == .5f && c.contrast == 1.5f);
}

// What the app would do, through its side of the mapping.
static void Send(uint8_t* base, const Config& c) {
    auto* h = reinterpret_cast<vt::Header*>(base);
    const uint32_t start = h->config_seq.load() | 1;
    h->config_seq = start;
    std::memcpy(base + vt::kConfigAt, &c, sizeof c);
    h->config_seq = start + 1;
}

static void HooksWork() {
    Window early(DXGI_FORMAT_R8G8B8A8_UNORM); // made before the hooks, as when we are loaded late
    CHECK(vt::InstallHooks());
    CHECK(vt::InstallHooks());
    wchar_t name[128], token[64];
    if (!GetEnvironmentVariableW(L"VITWEAKS_LINK", token, 64)) swprintf_s(token, L"%lu", GetCurrentProcessId());
    swprintf_s(name, L"Local\\VITweaks.Link.%s", token);
    HANDLE map = OpenFileMappingW(FILE_MAP_WRITE | FILE_MAP_READ, FALSE, name);
    auto* base = static_cast<uint8_t*>(MapViewOfFile(map, FILE_MAP_WRITE | FILE_MAP_READ, 0, 0, vt::kSize));
    if (!base) { CHECK(false && "no mapping"); return; }
    auto* head = reinterpret_cast<vt::Header*>(base);
    auto* status = reinterpret_cast<vt::Status*>(base + vt::kStatusAt);

    const float grey[3] = {100 / 255.f, 100 / 255.f, 100 / 255.f};
    auto show = [&](Window& w, const float* rgb) {
        w.Fill(rgb);
        const UINT index = w.chain->GetCurrentBackBufferIndex();
        MUST(w.chain->Present(0, 0));
        int c[3];
        Channels(w.Read(index)[500], false, c);
        return c[0];
    };

    CHECK(show(early, grey) == 100);
    Config c;
    c.enabled = 1, c.exposure = 1;
    Send(base, c);
    CHECK(show(early, grey) > 120);
    const uint64_t frames = head->frames;
    CHECK(show(early, grey) > 120);
    CHECK(head->frames == frames + 1);
    MUST(early.chain->Present(0, DXGI_PRESENT_TEST));
    CHECK(head->frames == frames + 1);

    // Off again gives the exact picture back.
    c.enabled = 0;
    Send(base, c);
    CHECK(show(early, grey) == 100);

    // Remaking the buffers needs everything of ours to be finished.
    c.enabled = 1;
    Send(base, c);
    show(early, grey);
    MUST(early.chain->ResizeBuffers(3, Window::W, Window::H, DXGI_FORMAT_R8G8B8A8_UNORM, 0));
    CHECK(show(early, grey) > 120);

    // A 10-bit picture is ordinary until the program says HDR. Asking whether HDR works must not count.
    {
        Window ten(DXGI_FORMAT_R10G10B10A2_UNORM);
        UINT support = 0;
        ten.chain->CheckColorSpaceSupport(DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020, &support);
        Sleep(550);
        show(ten, grey);
        CHECK(status->color_space == 2 - 1 && status->width == Window::W && status->applied_seq == head->config_seq);
        CHECK(status->grade_active == 1 && status->error == 0);
        if (support && SUCCEEDED(ten.chain->SetColorSpace1(DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020))) {
            Sleep(550);
            show(ten, grey);
            CHECK(status->color_space == 2);
            std::cout << "HDR10 detection checked\n";
        } else {
            std::cout << "HDR10 detection NOT checked: this display does not offer it\n";
        }
    }
}

int main(int argc, char** argv) {
    SettingsAreMadeSafe();
    AgreesWithTheReference(argc > 1 ? argv[1] : "../shaders/grade-cases.txt");
    HooksWork();
    std::cout << (g_failed ? "FAILED\n" : "all native checks passed\n");
    return g_failed ? 1 : 0;
}
