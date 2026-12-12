#include "hooks.h"
#include "grader.h"
#include <chrono>
#include <mutex>
#include <atomic>

namespace vt {
namespace {
using Microsoft::WRL::ComPtr;
using Clock = std::chrono::steady_clock;

// Positions in the COM tables, counted from the Windows SDK headers.
constexpr size_t kExecuteCommandLists = 10, kCreateSwapChainForHwnd = 15;
constexpr size_t kPresent = 8, kResizeBuffers = 13, kPresent1 = 22, kSetColorSpace1 = 38, kResizeBuffers1 = 39;

HRESULT(STDMETHODCALLTYPE* g_present)(IDXGISwapChain*, UINT, UINT);
HRESULT(STDMETHODCALLTYPE* g_present1)(IDXGISwapChain1*, UINT, UINT, const DXGI_PRESENT_PARAMETERS*);
HRESULT(STDMETHODCALLTYPE* g_resize)(IDXGISwapChain*, UINT, UINT, UINT, DXGI_FORMAT, UINT);
HRESULT(STDMETHODCALLTYPE* g_resize1)(IDXGISwapChain3*, UINT, UINT, UINT, DXGI_FORMAT, UINT, const UINT*, IUnknown* const*);
HRESULT(STDMETHODCALLTYPE* g_color)(IDXGISwapChain3*, DXGI_COLOR_SPACE_TYPE);
HRESULT(STDMETHODCALLTYPE* g_create)(IDXGIFactory2*, IUnknown*, HWND, const DXGI_SWAP_CHAIN_DESC1*, const DXGI_SWAP_CHAIN_FULLSCREEN_DESC*,
                                     IDXGIOutput*, IDXGISwapChain1**);
void(STDMETHODCALLTYPE* g_execute)(ID3D12CommandQueue*, UINT, ID3D12CommandList* const*);

// Everything below is used under the lock. It is never destroyed: the game's threads may still be running when the
// process ends.
struct State {
    Link link;
    Grader grader;
    Config config;
    uint32_t seen = 0;
    HRESULT error = S_OK;
    bool active = false;
    Clock::time_point last{}, told{};
    // The swap chain followed: the one shown last. Compared only, never called through.
    void* chain = nullptr;
    ComPtr<ID3D12CommandQueue> queue; // the one it was made with
    void* color_of = nullptr;
    DXGI_COLOR_SPACE_TYPE color = DXGI_COLOR_SPACE_RGB_FULL_G22_NONE_P709;
    void* made = nullptr;
    ComPtr<ID3D12CommandQueue> made_with, last_direct;
    ComPtr<IDXGIAdapter3> adapter;
};
std::mutex g_lock;
State* g_state = nullptr;
// Present can call Present1 inside, and our own work runs command lists.
thread_local int t_inside = 0;
struct Inside {
    Inside() { ++t_inside; }
    ~Inside() { --t_inside; }
};

// A 10-bit picture is HDR only if the program said so; a float one is scRGB by definition.
Space SpaceOf(const State& s, void* chain, DXGI_FORMAT format) {
    if (format == DXGI_FORMAT_R16G16B16A16_FLOAT) return Space::ScRgb;
    if (s.color_of == chain && s.color == DXGI_COLOR_SPACE_RGB_FULL_G2084_NONE_P2020) return Space::Hdr10;
    return Space::Sdr;
}

void Tell(State& s, IDXGISwapChain3* chain, const DXGI_SWAP_CHAIN_DESC1& desc, Space space) {
    const auto now = Clock::now();
    if (now - s.told < std::chrono::milliseconds(500)) return;
    s.told = now;
    Status out;
    strcpy_s(out.version, "hook 2.0");
    out.pid = GetCurrentProcessId();
    HWND hwnd = nullptr;
    if (SUCCEEDED(chain->GetHwnd(&hwnd))) out.hwnd = reinterpret_cast<uint64_t>(hwnd);
    out.width = desc.Width;
    out.height = desc.Height;
    out.color_space = static_cast<uint32_t>(space) + 1;
    out.grade_active = s.active;
    out.applied_seq = s.seen;
    out.error = FAILED(s.error) ? static_cast<uint32_t>(s.error) : 0;
    ComPtr<IDXGIOutput> output;
    ComPtr<IDXGIOutput6> output6;
    DXGI_OUTPUT_DESC1 screen;
    if (space != Space::Sdr && SUCCEEDED(chain->GetContainingOutput(&output)) && SUCCEEDED(output.As(&output6)) && SUCCEEDED(output6->GetDesc1(&screen)))
        out.display_peak_nits = screen.MaxLuminance;
    if (!s.adapter && s.queue) {
        ComPtr<ID3D12Device> device;
        ComPtr<IDXGIFactory4> factory;
        if (SUCCEEDED(s.queue->GetDevice(IID_PPV_ARGS(&device))) && SUCCEEDED(CreateDXGIFactory1(IID_PPV_ARGS(&factory))))
            factory->EnumAdapterByLuid(device->GetAdapterLuid(), IID_PPV_ARGS(&s.adapter));
    }
    DXGI_QUERY_VIDEO_MEMORY_INFO own{}, shared{};
    if (s.adapter && SUCCEEDED(s.adapter->QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &own)) &&
        SUCCEEDED(s.adapter->QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_NON_LOCAL, &shared))) {
        out.vram_used_mb = static_cast<float>(own.CurrentUsage >> 20);
        out.vram_budget_mb = static_cast<float>(own.Budget >> 20);
        out.vram_shared_mb = static_cast<float>(shared.CurrentUsage >> 20);
    }
    s.link.WriteStatus(out);
}

void BeforePresent(IDXGISwapChain* shown, UINT flags) {
    if (t_inside || (flags & DXGI_PRESENT_TEST)) return;
    Inside inside;
    std::lock_guard lock(g_lock);
    State& s = *g_state;
    ComPtr<IDXGISwapChain3> chain;
    DXGI_SWAP_CHAIN_DESC1 desc{};
    if (FAILED(shown->QueryInterface(IID_PPV_ARGS(&chain))) || FAILED(chain->GetDesc1(&desc))) return;
    if (s.chain != shown) {
        s.chain = shown;
        s.queue = s.made == shown ? s.made_with : nullptr;
        s.last = {};
    }
    // A swap chain made before we were here: the direct queue used last is the best that can be known.
    if (!s.queue) s.queue = s.last_direct;

    if (s.link.ConfigChanged(s.seen)) {
        Config c;
        uint32_t seq;
        if (s.link.ReadConfig(c, seq)) s.config = Clamp(c), s.seen = seq;
    }
    const Space space = SpaceOf(s, shown, desc.Format);
    s.active = false;
    if (SUCCEEDED(s.error) && s.queue && Changes(s.config, space)) {
        s.error = s.grader.Apply(chain.Get(), s.queue.Get(), s.config, space);
        s.active = SUCCEEDED(s.error);
    }
    Tell(s, chain.Get(), desc, space);
}

void AfterPresent(IDXGISwapChain* shown, UINT flags, HRESULT result) {
    if (t_inside || (flags & DXGI_PRESENT_TEST) || FAILED(result)) return;
    std::lock_guard lock(g_lock);
    State& s = *g_state;
    if (s.chain != shown) return;
    const auto now = Clock::now();
    if (s.last != Clock::time_point{}) s.link.PushFrame(std::chrono::duration<float, std::milli>(now - s.last).count());
    s.last = now;
}

HRESULT STDMETHODCALLTYPE Present(IDXGISwapChain* self, UINT sync, UINT flags) {
    BeforePresent(self, flags);
    HRESULT hr;
    {
        Inside inside;
        hr = g_present(self, sync, flags);
    }
    AfterPresent(self, flags, hr);
    return hr;
}
HRESULT STDMETHODCALLTYPE Present1(IDXGISwapChain1* self, UINT sync, UINT flags, const DXGI_PRESENT_PARAMETERS* p) {
    BeforePresent(self, flags);
    HRESULT hr;
    {
        Inside inside;
        hr = g_present1(self, sync, flags, p);
    }
    AfterPresent(self, flags, hr);
    return hr;
}

void BeforeResize() {
    if (t_inside) return;
    std::lock_guard lock(g_lock);
    g_state->grader.WaitIdle();
}
HRESULT STDMETHODCALLTYPE Resize(IDXGISwapChain* self, UINT n, UINT w, UINT h, DXGI_FORMAT f, UINT flags) {
    BeforeResize();
    Inside inside;
    return g_resize(self, n, w, h, f, flags);
}
HRESULT STDMETHODCALLTYPE Resize1(IDXGISwapChain3* self, UINT n, UINT w, UINT h, DXGI_FORMAT f, UINT flags, const UINT* masks, IUnknown* const* queues) {
    BeforeResize();
    Inside inside;
    return g_resize1(self, n, w, h, f, flags, masks, queues);
}

HRESULT STDMETHODCALLTYPE SetColorSpace1(IDXGISwapChain3* self, DXGI_COLOR_SPACE_TYPE space) {
    const HRESULT hr = g_color(self, space);
    if (SUCCEEDED(hr) && !t_inside) {
        std::lock_guard lock(g_lock);
        g_state->color_of = static_cast<IDXGISwapChain*>(self);
        g_state->color = space;
    }
    return hr;
}

HRESULT STDMETHODCALLTYPE CreateForHwnd(IDXGIFactory2* self, IUnknown* device, HWND hwnd, const DXGI_SWAP_CHAIN_DESC1* desc,
                                        const DXGI_SWAP_CHAIN_FULLSCREEN_DESC* full, IDXGIOutput* output, IDXGISwapChain1** out) {
    const HRESULT hr = g_create(self, device, hwnd, desc, full, output, out);
    // For D3D12 the "device" is the queue the swap chain presents from.
    ComPtr<ID3D12CommandQueue> queue;
    if (SUCCEEDED(hr) && !t_inside && out && *out && device && SUCCEEDED(device->QueryInterface(IID_PPV_ARGS(&queue)))) {
        std::lock_guard lock(g_lock);
        State& s = *g_state;
        s.made = static_cast<IDXGISwapChain*>(*out);
        s.made_with = queue;
        // A new one can have the address of one that is gone.
        if (s.chain == s.made) s.chain = nullptr;
        if (s.color_of == s.made) s.color_of = nullptr;
    }
    return hr;
}

void STDMETHODCALLTYPE ExecuteCommandLists(ID3D12CommandQueue* self, UINT count, ID3D12CommandList* const* lists) {
    static std::atomic<ID3D12CommandQueue*> known{nullptr};
    if (!t_inside && known.load(std::memory_order_relaxed) != self && self->GetDesc().Type == D3D12_COMMAND_LIST_TYPE_DIRECT) {
        std::lock_guard lock(g_lock);
        g_state->last_direct = self;
        known.store(self, std::memory_order_relaxed);
    }
    g_execute(self, count, lists);
}

// The entry in the COM table is replaced, not the function's code: overlays such as RivaTuner rewrite the first bytes
// of these functions while the game runs, which would silently undo a patch there. Both work together this way.
template <class T> bool Hook(void* object, size_t at, T* ours, T** original) {
    void** entry = *static_cast<void***>(object) + at;
    *original = reinterpret_cast<T*>(*entry);
    DWORD was;
    if (!VirtualProtect(entry, sizeof *entry, PAGE_READWRITE, &was)) return false;
    InterlockedExchangePointer(entry, reinterpret_cast<void*>(ours));
    VirtualProtect(entry, sizeof *entry, was, &was);
    return true;
}

} // namespace

bool InstallHooks() {
    static std::mutex once;
    std::lock_guard lock(once);
    if (g_state) return true;

    // Throwaway objects, only to learn where the functions are.
    WNDCLASSW wc{};
    wc.lpfnWndProc = DefWindowProcW;
    wc.hInstance = GetModuleHandleW(nullptr);
    wc.lpszClassName = L"VITweaksProbe";
    RegisterClassW(&wc);
    HWND hwnd = CreateWindowW(wc.lpszClassName, L"", WS_OVERLAPPED, 0, 0, 16, 16, nullptr, nullptr, wc.hInstance, nullptr);
    ComPtr<IDXGIFactory4> factory;
    ComPtr<ID3D12Device> device;
    ComPtr<ID3D12CommandQueue> queue;
    ComPtr<IDXGISwapChain1> chain;
    ComPtr<IDXGISwapChain3> chain3;
    D3D12_COMMAND_QUEUE_DESC qd{D3D12_COMMAND_LIST_TYPE_DIRECT};
    DXGI_SWAP_CHAIN_DESC1 sd{};
    sd.Width = sd.Height = 16;
    sd.Format = DXGI_FORMAT_R8G8B8A8_UNORM;
    sd.SampleDesc.Count = 1;
    sd.BufferUsage = DXGI_USAGE_RENDER_TARGET_OUTPUT;
    sd.BufferCount = 2;
    sd.SwapEffect = DXGI_SWAP_EFFECT_FLIP_DISCARD;
    bool ok = hwnd && SUCCEEDED(CreateDXGIFactory1(IID_PPV_ARGS(&factory))) &&
              SUCCEEDED(D3D12CreateDevice(nullptr, D3D_FEATURE_LEVEL_11_0, IID_PPV_ARGS(&device))) &&
              SUCCEEDED(device->CreateCommandQueue(&qd, IID_PPV_ARGS(&queue))) &&
              SUCCEEDED(factory->CreateSwapChainForHwnd(queue.Get(), hwnd, &sd, nullptr, nullptr, &chain)) && SUCCEEDED(chain.As(&chain3));
    if (ok) {
        auto* state = new State;
        ok = state->link.OpenForBuild();
        if (ok) {
            // Every original is known before its replacement can run, and the state is there before any of them.
            g_state = state;
            ok = Hook(queue.Get(), kExecuteCommandLists, &ExecuteCommandLists, &g_execute) &&
                 Hook(factory.Get(), kCreateSwapChainForHwnd, &CreateForHwnd, &g_create) &&
                 Hook(chain3.Get(), kSetColorSpace1, &SetColorSpace1, &g_color) && Hook(chain3.Get(), kResizeBuffers, &Resize, &g_resize) &&
                 Hook(chain3.Get(), kResizeBuffers1, &Resize1, &g_resize1) && Hook(chain3.Get(), kPresent, &Present, &g_present) &&
                 Hook(chain3.Get(), kPresent1, &Present1, &g_present1);
        } else {
            delete state;
        }
    }
    chain3.Reset(), chain.Reset(), queue.Reset(), device.Reset(), factory.Reset();
    if (hwnd) DestroyWindow(hwnd);
    UnregisterClassW(wc.lpszClassName, wc.hInstance);
    return ok;
}

} // namespace vt
