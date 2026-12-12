// Shared memory between the VI Tweaks app and a running build. Mirrors crates/vi-tweaks-link/src/lib.rs:
// change both, and the version, together.
#pragma once
#include <atomic>
#include <cstddef>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <windows.h>

namespace vt {

constexpr uint32_t kMagic = 0x324C4956; // "VIL2"
constexpr uint32_t kVersion = 2;
constexpr size_t kRing = 4096, kConfigAt = 64, kStatusAt = 256, kRingAt = 512, kSize = kRingAt + kRing * 8;

struct Config {
    uint32_t enabled = 0;
    float compare = 0, exposure = 0, contrast = 1, brightness = 0, saturation = 1, vibrance = 0, gamma = 1;
    float highlights = 0, shadows = 0, temperature = 0, tint = 0, sharpening = 0;
    float hdr_paper_white = 203, hdr_peak = 1000, hdr_rolloff = 0.5f, hdr_black = 0;
    uint32_t hdr_override = 0;
};

enum class Space : uint32_t { Sdr = 0, Hdr10 = 1, ScRgb = 2 };

struct Status {
    uint32_t producer = 1; // the hook
    uint32_t pid = 0;
    uint64_t hwnd = 0;
    uint32_t width = 0, height = 0;
    uint32_t color_space = 0; // 0 unknown, else Space + 1
    uint32_t grade_active = 0;
    uint32_t applied_seq = 0;
    uint32_t error = 0;
    float display_peak_nits = 0, vram_used_mb = 0, vram_budget_mb = 0, vram_shared_mb = 0;
    char version[32] = {};
};

struct Header {
    std::atomic<uint32_t> magic, version, size;
    uint32_t pad;
    std::atomic<uint32_t> config_seq, status_seq;
    std::atomic<uint64_t> frames;
};

static_assert(sizeof(Config) == 72 && offsetof(Config, hdr_override) == 68);
static_assert(sizeof(Status) == 88 && offsetof(Status, color_space) == 24 && offsetof(Status, version) == 56);
static_assert(sizeof(Header) == 32 && offsetof(Header, frames) == 24);
static_assert(std::atomic<uint64_t>::is_always_lock_free);

class Link {
public:
    // The app's mapping when it started us, otherwise one of our own that the app can find by process id.
    bool OpenForBuild() {
        wchar_t given[128]{};
        DWORD n = GetEnvironmentVariableW(L"VITWEAKS_LINK", given, 128);
        if (n > 0 && n < 128 && Map(given, false)) return true;
        wchar_t own[32];
        swprintf_s(own, L"%lu", GetCurrentProcessId());
        return Map(own, true);
    }

    // Returns false when nothing was sent yet or a write is in progress.
    bool ReadConfig(Config& out, uint32_t& seq) const {
        for (int i = 0; i < 64; ++i) {
            uint32_t before = head()->config_seq.load(std::memory_order_acquire);
            if (before == 0) return false;
            if ((before & 1) == 0) {
                std::memcpy(&out, base_ + kConfigAt, sizeof out);
                std::atomic_thread_fence(std::memory_order_acquire);
                if (head()->config_seq.load(std::memory_order_relaxed) == before) {
                    seq = before;
                    return true;
                }
            }
            YieldProcessor();
        }
        return false;
    }
    bool ConfigChanged(uint32_t seen) const { return head()->config_seq.load(std::memory_order_relaxed) != seen; }

    void WriteStatus(const Status& s) {
        uint32_t start = head()->status_seq.load(std::memory_order_relaxed) | 1;
        head()->status_seq.store(start, std::memory_order_relaxed);
        std::atomic_thread_fence(std::memory_order_release);
        std::memcpy(base_ + kStatusAt, &s, sizeof s);
        head()->status_seq.store(start + 1, std::memory_order_release);
    }

    void PushFrame(float ms) {
        uint64_t n = head()->frames.load(std::memory_order_relaxed);
        uint32_t bits;
        std::memcpy(&bits, &ms, 4);
        auto* slot = reinterpret_cast<std::atomic<uint64_t>*>(base_ + kRingAt) + n % kRing;
        slot->store(bits, std::memory_order_relaxed);
        head()->frames.store(n + 1, std::memory_order_release);
    }

    explicit operator bool() const { return base_ != nullptr; }
    uint8_t* base() const { return base_; }

private:
    Header* head() const { return reinterpret_cast<Header*>(base_); }

    bool Map(const wchar_t* token, bool create) {
        wchar_t name[200];
        swprintf_s(name, L"Local\\VITweaks.Link.%s", token);
        HANDLE map = create ? CreateFileMappingW(INVALID_HANDLE_VALUE, nullptr, PAGE_READWRITE, 0, kSize, name)
                            : OpenFileMappingW(FILE_MAP_READ | FILE_MAP_WRITE, FALSE, name);
        bool taken = create && map && GetLastError() == ERROR_ALREADY_EXISTS;
        auto* base = map && !taken ? static_cast<uint8_t*>(MapViewOfFile(map, FILE_MAP_READ | FILE_MAP_WRITE, 0, 0, kSize)) : nullptr;
        if (!base) {
            if (map) CloseHandle(map);
            return false;
        }
        auto* h = reinterpret_cast<Header*>(base);
        if (create) {
            h->size = static_cast<uint32_t>(kSize);
            h->version = kVersion;
            h->magic.store(kMagic, std::memory_order_release);
        } else if (h->magic.load(std::memory_order_acquire) != kMagic || h->version != kVersion || h->size != kSize) {
            UnmapViewOfFile(base);
            CloseHandle(map);
            return false;
        }
        base_ = base; // Kept, with its handle, until the process ends.
        return true;
    }

    uint8_t* base_ = nullptr;
};

} // namespace vt
