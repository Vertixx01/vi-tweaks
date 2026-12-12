#include "grader.h"
#include "grade_hlsl.h"
#include <algorithm>
#include <cmath>
#include <d3dcompiler.h>
#include <string>

namespace vt {
namespace {

constexpr char kPass[] = R"(
Texture2D<float4> vt_src : register(t0);

float4 vs(uint id : SV_VertexID) : SV_Position {
    return float4(id == 1 ? 3.0 : -1.0, id == 2 ? -3.0 : 1.0, 0.0, 1.0);
}
float3 vt_at(int2 p) { return vt_src.Load(int3(clamp(p, int2(0, 0), int2(vt_size) - 1), 0)).rgb; }

float4 ps(float4 position : SV_Position) : SV_Target {
    int2 p = int2(position.xy);
    float4 was = vt_src.Load(int3(p, 0));
    float edge = vt_compare * vt_size.x;
    if (vt_compare > 0.0 && p.x < edge) return p.x + 2.0 >= edge ? float4(lerp(was.rgb, 0.6, 0.7), was.a) : was;
    float3 c = was.rgb;
    if (vt_sharpening > 0.0) c = vt_sharpen(c, vt_at(p + int2(0, -1)), vt_at(p + int2(0, 1)), vt_at(p + int2(-1, 0)), vt_at(p + int2(1, 0)));
    c = vt_grade(c, vt_space);
    if (vt_dither > 0.0) c = saturate(c + vt_noise(uint2(p)) * vt_dither);
    return float4(c, was.a);
}
)";

// In the shader's order.
struct Params {
    uint32_t width, height, space;
    float compare, exposure, contrast, brightness, saturation, vibrance, gamma, highlights, shadows, temperature, tint, sharpening;
    float dither, white, peak, rolloff, black;
};
constexpr UINT kConstants = sizeof(Params) / 4;
static_assert(kConstants == 20);

HRESULT Compile(const std::string& source, const char* entry, const char* target, ID3DBlob** out) {
    Microsoft::WRL::ComPtr<ID3DBlob> errors;
    HRESULT hr = D3DCompile(source.data(), source.size(), "vitweaks", nullptr, nullptr, entry, target, 0, 0, out, &errors);
    if (FAILED(hr) && errors) OutputDebugStringA(static_cast<const char*>(errors->GetBufferPointer()));
    return hr;
}

D3D12_RESOURCE_BARRIER Move(ID3D12Resource* r, D3D12_RESOURCE_STATES from, D3D12_RESOURCE_STATES to) {
    D3D12_RESOURCE_BARRIER b{};
    b.Type = D3D12_RESOURCE_BARRIER_TYPE_TRANSITION;
    b.Transition = {r, D3D12_RESOURCE_BARRIER_ALL_SUBRESOURCES, from, to};
    return b;
}

} // namespace

#define TRY(x) do { HRESULT hr_ = (x); if (FAILED(hr_)) return hr_; } while (0)

Config Clamp(Config c) {
    const Config d;
    auto fix = [](float& v, float low, float high, float neutral) { v = std::isfinite(v) ? std::clamp(v, low, high) : neutral; };
    fix(c.compare, 0, 1, d.compare);
    fix(c.exposure, -2, 2, d.exposure);
    fix(c.contrast, .5f, 1.5f, d.contrast);
    fix(c.brightness, -.2f, .2f, d.brightness);
    fix(c.saturation, 0, 2, d.saturation);
    fix(c.vibrance, -1, 1, d.vibrance);
    fix(c.gamma, .5f, 2, d.gamma);
    fix(c.highlights, -1, 1, d.highlights);
    fix(c.shadows, -1, 1, d.shadows);
    fix(c.temperature, -1, 1, d.temperature);
    fix(c.tint, -1, 1, d.tint);
    fix(c.sharpening, 0, 1, d.sharpening);
    fix(c.hdr_paper_white, 80, 500, d.hdr_paper_white);
    fix(c.hdr_peak, 400, 4000, d.hdr_peak);
    fix(c.hdr_rolloff, 0, 1, d.hdr_rolloff);
    fix(c.hdr_black, 0, 1, d.hdr_black);
    return c;
}

bool Changes(const Config& c, Space space) {
    if (!c.enabled) return false;
    const Config d;
    bool look = c.exposure != d.exposure || c.contrast != d.contrast || c.brightness != d.brightness || c.saturation != d.saturation ||
                c.vibrance != d.vibrance || c.gamma != d.gamma || c.highlights != d.highlights || c.shadows != d.shadows ||
                c.temperature != d.temperature || c.tint != d.tint || c.sharpening != d.sharpening;
    return look || (space != Space::Sdr && c.hdr_override);
}

bool Grader::WaitFor(uint64_t value) {
    // With no event the call itself waits. A removed device sets the fence to its last value, so this cannot hang.
    return fence_->GetCompletedValue() >= value || SUCCEEDED(fence_->SetEventOnCompletion(value, nullptr));
}

void Grader::WaitIdle() {
    if (fence_ && sent_) WaitFor(sent_);
}

void Grader::Reset() {
    WaitIdle();
    device_.Reset(), root_.Reset(), pipeline_.Reset(), views_.Reset(), targets_.Reset(), copy_.Reset(), fence_.Reset();
    for (Slot& s : slots_) s = {};
    sent_ = 0, next_ = 0, format_ = DXGI_FORMAT_UNKNOWN, width_ = 0, height_ = 0;
}

HRESULT Grader::Create(ID3D12Device* device, DXGI_FORMAT format) {
    Reset();
    D3D12_DESCRIPTOR_RANGE range{D3D12_DESCRIPTOR_RANGE_TYPE_SRV, 1, 0, 0, 0};
    D3D12_ROOT_PARAMETER params[2]{};
    params[0].ParameterType = D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;
    params[0].Constants = {0, 0, kConstants};
    params[1].ParameterType = D3D12_ROOT_PARAMETER_TYPE_DESCRIPTOR_TABLE;
    params[1].DescriptorTable = {1, &range};
    D3D12_ROOT_SIGNATURE_DESC desc{2, params, 0, nullptr, D3D12_ROOT_SIGNATURE_FLAG_NONE};
    Ptr<ID3DBlob> blob, vs, ps;
    TRY(D3D12SerializeRootSignature(&desc, D3D_ROOT_SIGNATURE_VERSION_1, &blob, nullptr));
    TRY(device->CreateRootSignature(0, blob->GetBufferPointer(), blob->GetBufferSize(), IID_PPV_ARGS(&root_)));

    const std::string source = std::string(kGradeHlsl) + kPass;
    TRY(Compile(source, "vs", "vs_5_1", &vs));
    TRY(Compile(source, "ps", "ps_5_1", &ps));
    D3D12_GRAPHICS_PIPELINE_STATE_DESC p{};
    p.pRootSignature = root_.Get();
    p.VS = {vs->GetBufferPointer(), vs->GetBufferSize()};
    p.PS = {ps->GetBufferPointer(), ps->GetBufferSize()};
    p.BlendState.RenderTarget[0].RenderTargetWriteMask = D3D12_COLOR_WRITE_ENABLE_ALL;
    p.SampleMask = UINT_MAX;
    p.RasterizerState.FillMode = D3D12_FILL_MODE_SOLID;
    p.RasterizerState.CullMode = D3D12_CULL_MODE_NONE;
    p.PrimitiveTopologyType = D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
    p.NumRenderTargets = 1;
    p.RTVFormats[0] = format;
    p.SampleDesc = {1, 0};
    TRY(device->CreateGraphicsPipelineState(&p, IID_PPV_ARGS(&pipeline_)));

    D3D12_DESCRIPTOR_HEAP_DESC views{D3D12_DESCRIPTOR_HEAP_TYPE_CBV_SRV_UAV, 1, D3D12_DESCRIPTOR_HEAP_FLAG_SHADER_VISIBLE, 0};
    TRY(device->CreateDescriptorHeap(&views, IID_PPV_ARGS(&views_)));
    D3D12_DESCRIPTOR_HEAP_DESC targets{D3D12_DESCRIPTOR_HEAP_TYPE_RTV, kSlots, D3D12_DESCRIPTOR_HEAP_FLAG_NONE, 0};
    TRY(device->CreateDescriptorHeap(&targets, IID_PPV_ARGS(&targets_)));
    for (Slot& s : slots_) {
        TRY(device->CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT, IID_PPV_ARGS(&s.allocator)));
        TRY(device->CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, s.allocator.Get(), nullptr, IID_PPV_ARGS(&s.list)));
        TRY(s.list->Close());
    }
    TRY(device->CreateFence(0, D3D12_FENCE_FLAG_NONE, IID_PPV_ARGS(&fence_)));
    device_ = device;
    format_ = format;
    return S_OK;
}

HRESULT Grader::MakeCopy(const D3D12_RESOURCE_DESC& like) {
    WaitIdle();
    copy_.Reset();
    D3D12_RESOURCE_DESC d = like;
    d.Flags = D3D12_RESOURCE_FLAG_NONE;
    D3D12_HEAP_PROPERTIES heap{D3D12_HEAP_TYPE_DEFAULT};
    TRY(device_->CreateCommittedResource(&heap, D3D12_HEAP_FLAG_NONE, &d, D3D12_RESOURCE_STATE_COPY_DEST, nullptr, IID_PPV_ARGS(&copy_)));
    device_->CreateShaderResourceView(copy_.Get(), nullptr, views_->GetCPUDescriptorHandleForHeapStart());
    width_ = d.Width;
    height_ = d.Height;
    return S_OK;
}

HRESULT Grader::Apply(IDXGISwapChain3* chain, ID3D12CommandQueue* queue, const Config& c, Space space) {
    Ptr<ID3D12Resource> back;
    Ptr<ID3D12Device> device;
    TRY(chain->GetBuffer(chain->GetCurrentBackBufferIndex(), IID_PPV_ARGS(&back)));
    TRY(queue->GetDevice(IID_PPV_ARGS(&device)));
    const D3D12_RESOURCE_DESC desc = back->GetDesc();
    if (!(desc.Flags & D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET) || desc.SampleDesc.Count != 1) return DXGI_ERROR_UNSUPPORTED;
    if (device != device_ || desc.Format != format_) TRY(Create(device.Get(), desc.Format));
    if (!copy_ || desc.Width != width_ || desc.Height != height_) TRY(MakeCopy(desc));

    const UINT index = next_;
    Slot& slot = slots_[index];
    if (!WaitFor(slot.sent)) return device_->GetDeviceRemovedReason();
    TRY(slot.allocator->Reset());
    TRY(slot.list->Reset(slot.allocator.Get(), pipeline_.Get()));
    ID3D12GraphicsCommandList* l = slot.list.Get();

    D3D12_RESOURCE_BARRIER before[] = {Move(back.Get(), D3D12_RESOURCE_STATE_PRESENT, D3D12_RESOURCE_STATE_COPY_SOURCE)};
    l->ResourceBarrier(1, before);
    l->CopyResource(copy_.Get(), back.Get());
    D3D12_RESOURCE_BARRIER draw[] = {
        Move(back.Get(), D3D12_RESOURCE_STATE_COPY_SOURCE, D3D12_RESOURCE_STATE_RENDER_TARGET),
        Move(copy_.Get(), D3D12_RESOURCE_STATE_COPY_DEST, D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE)};
    l->ResourceBarrier(2, draw);

    D3D12_CPU_DESCRIPTOR_HANDLE target = targets_->GetCPUDescriptorHandleForHeapStart();
    target.ptr += static_cast<SIZE_T>(index) * device_->GetDescriptorHandleIncrementSize(D3D12_DESCRIPTOR_HEAP_TYPE_RTV);
    device_->CreateRenderTargetView(back.Get(), nullptr, target);
    const bool own = c.hdr_override != 0;
    const float step = desc.Format == DXGI_FORMAT_R8G8B8A8_UNORM || desc.Format == DXGI_FORMAT_B8G8R8A8_UNORM ? 1 / 255.f
                     : desc.Format == DXGI_FORMAT_R10G10B10A2_UNORM                                            ? 1 / 1023.f
                                                                                                               : 0.f;
    const Params params{static_cast<uint32_t>(desc.Width), desc.Height, static_cast<uint32_t>(space), c.compare, c.exposure, c.contrast,
                        c.brightness, c.saturation, c.vibrance, c.gamma, c.highlights, c.shadows, c.temperature, c.tint, c.sharpening, step,
                        // With no HDR values asked for, white stays where it is and the top is left alone.
                        own ? c.hdr_paper_white : 203.f, own ? c.hdr_peak : 0.f, own ? c.hdr_rolloff : .5f, own ? c.hdr_black : 0.f};
    ID3D12DescriptorHeap* heaps[] = {views_.Get()};
    l->SetDescriptorHeaps(1, heaps);
    l->SetGraphicsRootSignature(root_.Get());
    l->SetGraphicsRoot32BitConstants(0, kConstants, &params, 0);
    l->SetGraphicsRootDescriptorTable(1, views_->GetGPUDescriptorHandleForHeapStart());
    const D3D12_VIEWPORT port{0, 0, static_cast<float>(desc.Width), static_cast<float>(desc.Height), 0, 1};
    const D3D12_RECT all{0, 0, static_cast<LONG>(desc.Width), static_cast<LONG>(desc.Height)};
    l->RSSetViewports(1, &port);
    l->RSSetScissorRects(1, &all);
    l->OMSetRenderTargets(1, &target, FALSE, nullptr);
    l->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
    l->DrawInstanced(3, 1, 0, 0);
    D3D12_RESOURCE_BARRIER after[] = {Move(back.Get(), D3D12_RESOURCE_STATE_RENDER_TARGET, D3D12_RESOURCE_STATE_PRESENT),
                                      Move(copy_.Get(), D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE, D3D12_RESOURCE_STATE_COPY_DEST)};
    l->ResourceBarrier(2, after);
    TRY(l->Close());
    ID3D12CommandList* lists[] = {l};
    queue->ExecuteCommandLists(1, lists);
    TRY(queue->Signal(fence_.Get(), ++sent_));
    slot.sent = sent_;
    next_ = (index + 1) % kSlots;
    return S_OK;
}

} // namespace vt
