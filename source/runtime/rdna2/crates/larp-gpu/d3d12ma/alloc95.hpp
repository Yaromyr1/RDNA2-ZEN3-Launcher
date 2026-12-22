#pragma once
#include <atomic>
#include <memory>
#include <new>

// Private probe. Only for GetResourceAllocationInfo(0, 1, desc) on a device
// held by texheap's process-lifetime allocator. Do not use for a node mask,
// resource array, newer descriptor or device recreated in place.
namespace r95 {
using Desc = D3D12_RESOURCE_DESC;
using Info = D3D12_RESOURCE_ALLOCATION_INFO;
enum Mode : unsigned { Off = 0, Verify = 1, On = 2 };
struct Entry {
    Desc key;
    Info value;
};
struct Cache {
    const void* owner;
    Entry entries[256];
    unsigned char next[128];
};
static_assert(sizeof(Cache) < 24 * 1024);
static bool same(const Desc& a, const Desc& b) {
    return a.Dimension == b.Dimension && a.Alignment == b.Alignment &&
        a.Width == b.Width && a.Height == b.Height && a.DepthOrArraySize == b.DepthOrArraySize &&
        a.MipLevels == b.MipLevels && a.Format == b.Format &&
        a.SampleDesc.Count == b.SampleDesc.Count && a.SampleDesc.Quality == b.SampleDesc.Quality &&
        a.Layout == b.Layout && a.Flags == b.Flags;
}
// Hash collisions only replace a slot. Do not hash descriptor padding.
static unsigned index(const Desc& d) {
    UINT64 x = d.Width * 0x9e3779b97f4a7c15ull + d.Height;
    x ^= d.Alignment ^ (UINT64(d.MipLevels) << 24) ^ (UINT64(d.DepthOrArraySize) << 32);
    x ^= (UINT64(d.Format) << 8) ^ (UINT64(d.Flags) << 39) ^ (UINT64(d.Dimension) << 42);
    x ^= (UINT64(d.SampleDesc.Count) << 16) ^ (UINT64(d.SampleDesc.Quality) << 20) ^ UINT64(d.Layout);
    x = (x ^ (x >> 27)) * 0x94d049bb133111ebull;
    return unsigned(x >> 57);
}
// The shim only asks for the default or for 4 KiB. Keep refused requests
// retryable, including silent promotion to another alignment.
static bool usable(const Desc& d, Info info) {
    return info.SizeInBytes != 0 && info.SizeInBytes != UINT64_MAX && info.Alignment != 0 &&
        (info.Alignment & (info.Alignment - 1)) == 0 && info.SizeInBytes % info.Alignment == 0 &&
        (d.Alignment == 0 || d.Alignment == info.Alignment);
}
struct Audit {
    // For default and 4 KiB separately: lookups, exact matches, mismatch,
    // uncacheable answer. Each is cumulative and sampled independently.
    std::atomic<UINT64> n[8] = {};
};
template<class Query>
static Info query(Cache* cache, const void* device, unsigned mode, Audit& audit, const Desc& d, Query fresh) {
    if (!cache || !device || (mode != Verify && mode != On)) return fresh();
    if (cache->owner != device) {
        for (auto& e : cache->entries) e.value.SizeInBytes = 0;
        cache->owner = device;
    }
    const auto bucket = index(d);
    auto* lanes = cache->entries + 2 * bucket;
    const bool left = lanes[0].value.SizeInBytes && same(d, lanes[0].key);
    const bool right = !left && lanes[1].value.SizeInBytes && same(d, lanes[1].key);
    const bool hit = left || right;
    // Two ways avoid systematic collisions between whole and 4 KiB layouts.
    auto& next = cache->next[bucket];
    const unsigned which = left ? 0 : right ? 1 : !lanes[0].value.SizeInBytes ? 0 :
        !lanes[1].value.SizeInBytes ? 1 : next;
    Entry& entry = lanes[which];
    if (hit && mode == On) return entry.value;
    const Info previous = hit ? entry.value : Info{};
    const Info value = fresh();
    const bool keep = usable(d, value);
    if (mode == Verify) {
        auto* n = audit.n + (d.Alignment ? 4 : 0);
        n[0].fetch_add(1, std::memory_order_relaxed);
        if (hit) {
            n[1].fetch_add(1, std::memory_order_relaxed);
            if (previous.SizeInBytes != value.SizeInBytes || previous.Alignment != value.Alignment)
                n[2].fetch_add(1, std::memory_order_relaxed);
        }
        if (!keep) n[3].fetch_add(1, std::memory_order_relaxed);
    }
    // A callback that re-entered for a different device invalidated our cache.
    if (cache->owner == device) {
        if (keep) { entry.key = d; entry.value = value; if (!hit) next = 1 - which; }
        else if (hit) entry.value.SizeInBytes = 0;
    }
    return value;
}
static Audit totals;
static Cache* local() {
    static thread_local std::unique_ptr<Cache> cache(new (std::nothrow) Cache{});
    return cache.get();
}
} // namespace r95
