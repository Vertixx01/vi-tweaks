// Watches this process's D3D12 swap chains: times each shown picture and applies the app's picture settings.
#pragma once
namespace vt {
// False when this process has no usable D3D12 or the functions could not be hooked. Safe to call twice.
// They stay until the process ends.
bool InstallHooks();
}
