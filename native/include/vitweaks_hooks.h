#pragma once
#include <cstdint>
#include <d3d12.h>
#include <dxgi1_6.h>
#include <windows.h>
#include "vitweaks_ipc.h"

namespace vitweaks {

// Shared IPC synchronization
void IpcInit();
void IpcShutdown();
void IpcReadConfig(LiveVisualConfig& outCfg);
void IpcWriteConfigOverride(const LiveVisualConfig& cfg);
void IpcPublishTelemetry(const LiveTelemetrySnapshot& snap);

// Performance & VRAM counter
void PerfOnPresent(IDXGISwapChain* swapChain, HWND hwnd, uint32_t width, uint32_t height,
                   bool isHdr10, bool isScRgb, LiveTelemetrySnapshot& outSnap);

// Borderless window hook/watcher
bool BorderlessEnsure(HWND hwnd, bool wantBorderless, int32_t targetMonitorIdx);
bool BorderlessIsActive(HWND hwnd);

// PSO & Shader bytecode hook (pre-UI composite detection + runtime swap)
void PsoHooksInstall(ID3D12Device* device);
void PsoHooksUninstall();
void PsoHooksGetStats(uint32_t& compiledCount, uint32_t& swappedCount,
                      bool& preUiActive, bool& pqActive, bool& uiActive);
uint64_t ComputeFnv1a64(const void* data, size_t len);
bool CheckDxbcChunkHashes(const void* bytecode, size_t len, uint64_t& outIsg1, uint64_t& outOsg1);

// Main DX12 SwapChain & PostFX + ImGui overlay lifecycle
bool Dx12HooksInstall();
void Dx12HooksUninstall();

} // namespace vitweaks
