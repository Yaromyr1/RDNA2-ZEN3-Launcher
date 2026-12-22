//! Host textures for the textures the title places, cut from heaps that
//! stay.
//!
//! A committed texture is an allocation of the graphics kernel's on
//! Microsoft's runtime, and the title places textures by the thousand a
//! second while it streams: a capture of a drive had 171,774 of them in
//! 150 s at 0.31 ms each on the title's render thread, 72% of the time of
//! its long frames. A texture placed in a heap that
//! is there already asks the kernel for nothing.
//!
//! The heaps and their pieces are D3D12 Memory Allocator's (`d3d12ma/`,
//! built by `build.rs`), behind the functions here: heaps of [`block_size`]
//! bytes in two pools of the layer's, by what they may hold
//! (`d3d12ma/shim.cpp` has why the pools are the layer's and their heaps of
//! one size), and a piece taken back when the host destroys the texture
//! placed in it (the piece is the texture's private data).
//!
//! Whether a heap may be made for a texture is the budget's word
//! (`crate::cardmem::may_grow`): while the card's use with one more heap is
//! at or under the target, it may; from there a texture takes free space of
//! the heaps there are, which `crate::mips` holds free by dropping kept
//! textures. A texture that finds no room there has a heap made all the
//! same, counted: it is one the title shows. A texture larger than a heap
//! has a heap of its own, counted.
//!
//! A texture that takes 128 KiB or less at the default 64 KiB is placed
//! on 4 KiB instead where the host allows it and it then takes less
//! (`d3d12ma/shim.cpp` `on_4k`): the title streams tens of thousands of
//! textures smaller than 64 KiB, and at the default each takes that. They
//! have heaps of their own, so that their coming and going leaves the
//! larger textures' heaps whole spaces.
//! Counted with the budget's line (`crate::cardmem`).
//!
//! The layer lets a texture go only once the submissions that name
//! it have finished, so a piece is not taken again while the card may use
//! it. A piece holds what the texture before it held: the levels a
//! placement shows are uploaded before they are read
//! (`crate::texevents`).

use std::ffi::c_void;
use std::sync::OnceLock;

use windows::Win32::Graphics::Direct3D12::{D3D12_RESOURCE_DESC, D3D12_RESOURCE_STATES, ID3D12Resource};
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, IDXGIAdapter, IDXGIFactory4};
use windows::core::{HRESULT, Interface};

unsafe extern "C" {
    fn larp_r95_mode(heaps: *mut c_void, mode: u32);
    fn larp_r95_counts(output: *mut u64);
    fn larp_d3d12ma_create(device: *mut c_void, adapter: *mut c_void, block: u64, heaps: *mut *mut c_void) -> HRESULT;
    fn larp_d3d12ma_texture(
        heaps: *mut c_void,
        device: *mut c_void,
        desc: *const D3D12_RESOURCE_DESC,
        state: i32,
        grow: i32,
        existing: i32,
        tag: u64,
        split: i32,
        texture: *mut *mut c_void,
        bytes: *mut u64,
        how: *mut u32,
        saved: *mut u64,
    ) -> HRESULT;
    fn larp_d3d12ma_bytes(heaps: *mut c_void, all: *mut u64, taken: *mut u64);
    fn larp_d3d12ma_blocks(heaps: *mut c_void, count: *mut u64, bytes: *mut u64);
}

/// The size of a heap of the pools': textures of up to this are cut from
/// such heaps (the allocator's own default size for its heaps).
const BLOCK: u64 = 64 << 20;

// A sparse block cannot be returned while even one texture is still
// referenced. Narrow the allocation unit for the tuned RX 6600 streaming path.
// Pool size is fixed at creation, including while the generator resets.
fn choose_block(navi23: bool, tuned: bool) -> u64 {
    if navi23 && tuned { 16 << 20 } else { BLOCK }
}

pub(crate) fn block_size() -> u64 {
    ALLOCATOR.get().and_then(Option::as_ref).map_or(BLOCK, |a| a.1)
}

#[test]
fn compact_texture_blocks_are_scoped_to_tuned_navi23() {
    for (native, fg, mib) in [(false,false,64),(false,true,64),(true,false,64),(true,true,16)] {
        let block = choose_block(native, fg);
        assert_eq!(block, mib << 20);
        assert_eq!(block % (64 << 10), 0);
    }
}

/// The allocator and its pools (the shim's `Heaps`), kept for the run.
struct Allocator(*mut c_void, u64);
// SAFETY: D3D12 Memory Allocator's allocator is made for use from any
// thread (its own locks).
unsafe impl Send for Allocator {}
// SAFETY: as above.
unsafe impl Sync for Allocator {}

use std::sync::atomic::AtomicU64;
static FIT: AtomicU64 = AtomicU64::new(0);
static REFUSED: AtomicU64 = AtomicU64::new(0);
static BYTES: AtomicU64 = AtomicU64::new(0);

fn runtime95_mode() -> u32 {
    static MODE: OnceLock<u32> = OnceLock::new();
    *MODE.get_or_init(|| match std::env::var("YAO_RUNTIME95_ALLOC").as_deref() {
        Ok("verify") => 1,
        Ok("on") => 2,
        _ => 0,
    })
}

pub(crate) fn q44_stats(frame: u64) {
    if runtime95_mode() == 1 {
        let mut counts = [0u64; 8];
        // SAFETY: the shim fills eight u64 counter snapshots.
        unsafe { larp_r95_counts(counts.as_mut_ptr()) };
        tracing::warn!(frame, whole = counts[0], hits = counts[1], mismatch = counts[2],
            refused = counts[3], small = counts[4], small_hits = counts[5],
            small_mismatch = counts[6], small_refused = counts[7], "Runtime95 allocation info");
    }
    use std::sync::atomic::Ordering::Relaxed;
    if let Some([blocks, pooled, _]) = blocks() {
        tracing::warn!(frame, blocks, pooled_mb=pooled>>20, fit=FIT.load(Relaxed),
            refused=REFUSED.load(Relaxed), fit_mb=BYTES.load(Relaxed)>>20, "Q44 placement");
    }
}

static ALLOCATOR: OnceLock<Option<Allocator>> = OnceLock::new();

fn allocator(host: &crate::host::Host) -> Option<&'static Allocator> {
    ALLOCATOR
        .get_or_init(|| {
            // SAFETY: plain queries and object creation; the allocator
            // holds the device and the adapter it is given.
            let block = choose_block(host.is_native_navi23(), crate::squeeze::tuned_streaming());
            let made = unsafe {
                (|| -> windows::core::Result<Allocator> {
                    let adapter: IDXGIAdapter = CreateDXGIFactory2::<IDXGIFactory4>(DXGI_CREATE_FACTORY_FLAGS(0))?
                        .EnumAdapterByLuid(host.device.GetAdapterLuid())?;
                    let mut allocator = std::ptr::null_mut();
                    larp_d3d12ma_create(host.device.as_raw(), adapter.as_raw(), block, &mut allocator).ok()?;
                    let mode = runtime95_mode();
                    if mode != 0 {
                        larp_r95_mode(allocator, mode);
                        tracing::warn!(mode, "Runtime95 allocation info active");
                    }
                    Ok(Allocator(allocator, block))
                })()
            };
            match made {
                Ok(allocator) => {
                    tracing::info!(
                        "placed textures: host textures cut from D3D12 Memory Allocator's heaps of {} MB in the \
                         layer's pools, a heap made while the card's budget allows",
                        block >> 20
                    );
                    if block != BLOCK {
                        tracing::info!(target: "larp_gpu::dlssfg", block_mib=block >> 20, "Adaptive FG texture pools");
                    }
                    Some(allocator)
                }
                Err(e) => {
                    tracing::error!(error = %e, "placed textures: no allocator for their host textures: none is made");
                    None
                }
            }
        })
        .as_ref()
}

/// A host texture of `desc` (the host's layout) in `state`, placed in a
/// piece of a heap of the allocator's (module comment: whether one may be
/// made for it). `None`, said once, if the allocator or the host refuses
/// it.
#[track_caller]
pub(crate) fn texture(
    host: &crate::host::Host,
    desc: *const D3D12_RESOURCE_DESC,
    state: D3D12_RESOURCE_STATES,
    encoded: u64,
    existing: bool,
) -> Option<ID3D12Resource> {
    let allocator = allocator(host)?;
    let mut texture = std::ptr::null_mut();
    let (mut bytes, mut how, mut saved) = (0u64, 0u32, 0u64);
    let grow = !existing && crate::cardmem::may_grow(allocator.1);
    // Opaque allocator metadata only. No addresses, no dereference. Identity
    // persists across maps even when a later texture reuses the same offset.
    static MODE: OnceLock<(bool, u32)> = OnceLock::new();
    let class = (encoded & 3) as u32;
    let &(track, separate) = MODE.get_or_init(|| {
        let separate = match std::env::var("YAO_Q41_CLASS").as_deref() {
            Ok("event") => 1,
            Ok("loaded") => 2,
            Ok("mip") => 3,
            _ => 0,
        };
        let separate = if host.is_native_navi23() { separate } else { 0 };
        let track = std::env::var_os("YAO_Q39_HEAPS").is_some();
        if track || separate != 0 {
            tracing::warn!(track, separate, "Q41 texture allocation policy");
        }
        (track, separate)
    });
    let tag = if track { encoded } else { 0 };
    // SAFETY: the allocator and the device are live; `desc` is a whole
    // description the caller holds; the out pointers are ours.
    let made = unsafe {
        larp_d3d12ma_texture(
            allocator.0,
            host.device.as_raw(),
            desc,
            state.0,
            grow.into(),
            existing.into(),
            tag,
            if separate == 0 { 0 } else if class == separate { 1 } else { -1 },
            &mut texture,
            &mut bytes,
            &mut how,
            &mut saved,
        )
    };
    if existing {
        use std::sync::atomic::Ordering::Relaxed;
        if made.is_err() || texture.is_null() {
            REFUSED.fetch_add(1, Relaxed);
            return None;
        }
        debug_assert_eq!(how & 3, 0);
        FIT.fetch_add(1, Relaxed);
        BYTES.fetch_add(bytes, Relaxed);
    }
    if made.is_err() || texture.is_null() {
        static SAID: std::sync::Once = std::sync::Once::new();
        SAID.call_once(|| {
            tracing::error!(
                error = %windows::core::Error::from(made),
                bytes,
                "placed textures: a host texture could not be placed in a heap: none is made (said once)"
            );
        });
        return None;
    }
    match how & 3 {
        1 => crate::cardmem::add(crate::cardmem::PAST_TARGET, 1),
        2 => crate::cardmem::add(crate::cardmem::OWN_HEAP, 1),
        _ => {}
    }
    crate::cardmem::add(crate::cardmem::PLACED, 1);
    if how & 4 != 0 {
        crate::cardmem::add(crate::cardmem::PLACED_SMALL, 1);
        crate::cardmem::add(crate::cardmem::PLACED_SMALL_SAVED, saved);
    }
    crate::made::at("texture placed in a heap", bytes);
    // SAFETY: a reference the call gave us.
    Some(unsafe { ID3D12Resource::from_raw(texture) })
}

/// The bytes of the heaps on the card and, of them, those in pieces taken
/// (the allocator's own counts); `None` before the first texture. A piece
/// given back is free space of its heap, for the next texture: the heap
/// itself goes back to the system only when it is empty, so letting
/// textures go lowers the second figure and, as a rule, not the card's
/// memory in use.
pub(crate) fn bytes() -> Option<[u64; 2]> {
    let allocator = ALLOCATOR.get()?.as_ref()?;
    let (mut heaps, mut taken) = (0u64, 0u64);
    // SAFETY: the allocator is live for the run; the out pointers are ours.
    unsafe { larp_d3d12ma_bytes(allocator.0, &mut heaps, &mut taken) };
    Some([heaps, taken])
}

/// The pools' heaps, their count and bytes, and the bytes of all the
/// allocator's heaps (the rest are heaps of one texture); `None` before
/// the first texture. A pass over the heaps: for a line, not a frame.
pub(crate) fn blocks() -> Option<[u64; 3]> {
    let allocator = ALLOCATOR.get()?.as_ref()?;
    let (mut count, mut pooled, mut all, mut taken) = (0u64, 0u64, 0u64, 0u64);
    // SAFETY: the allocator is live for the run; the out pointers are ours.
    unsafe {
        larp_d3d12ma_blocks(allocator.0, &mut count, &mut pooled);
        larp_d3d12ma_bytes(allocator.0, &mut all, &mut taken);
    }
    Some([count, pooled, all])
}

/// Copy the allocator's detailed map on the diagnostic worker only.
pub(crate) fn snapshot() -> Option<String> {
    unsafe extern "C" {
        fn yao_q39_map(heaps: *mut c_void, len: *mut usize) -> *mut u16;
        fn yao_q39_free(heaps: *mut c_void, data: *mut u16);
    }
    let alloc = ALLOCATOR.get()?.as_ref()?;
    let mut len = 0;
    // SAFETY: the global allocator lives for the process. The shim gives us
    // a private WCHAR buffer and its length, released by the same allocator.
    unsafe {
        let data = yao_q39_map(alloc.0, &mut len);
        if data.is_null() {
            return None;
        }
        let result = String::from_utf16(std::slice::from_raw_parts(data, len)).ok();
        yao_q39_free(alloc.0, data);
        result
    }
}
