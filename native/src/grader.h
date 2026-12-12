// Applies the picture settings to a swap chain's back buffer, just before it is shown.
#pragma once
#include "vitweaks_link.h"
#include <d3d12.h>
#include <dxgi1_6.h>
#include <wrl/client.h>

namespace vt {

// Makes every value safe to use; anything that is not a number becomes neutral.
Config Clamp(Config c);
// Whether the settings change anything on an output of this kind. If not, the picture is left exactly as it is.
bool Changes(const Config& c, Space space);

class Grader {
public:
    Grader() = default;
    ~Grader() { WaitIdle(); }
    Grader(const Grader&) = delete;
    // Runs on `queue`, the one the swap chain presents from. Failure leaves the picture as it was.
    HRESULT Apply(IDXGISwapChain3* chain, ID3D12CommandQueue* queue, const Config& c, Space space);
    // Nothing of ours uses the back buffers after this. Needed before they are remade.
    void WaitIdle();

private:
    template <class T> using Ptr = Microsoft::WRL::ComPtr<T>;
    static constexpr UINT kSlots = 4;
    struct Slot {
        Ptr<ID3D12CommandAllocator> allocator;
        Ptr<ID3D12GraphicsCommandList> list;
        uint64_t sent = 0;
    };

    HRESULT Create(ID3D12Device* device, DXGI_FORMAT format);
    void Reset();
    HRESULT MakeCopy(const D3D12_RESOURCE_DESC& like);
    bool WaitFor(uint64_t value);

    Ptr<ID3D12Device> device_;
    Ptr<ID3D12RootSignature> root_;
    Ptr<ID3D12PipelineState> pipeline_;
    Ptr<ID3D12DescriptorHeap> views_, targets_;
    Ptr<ID3D12Resource> copy_;
    Ptr<ID3D12Fence> fence_;
    Slot slots_[kSlots];
    uint64_t sent_ = 0;
    UINT next_ = 0;
    DXGI_FORMAT format_ = DXGI_FORMAT_UNKNOWN;
    UINT64 width_ = 0;
    UINT height_ = 0;
};

} // namespace vt
