use windows::Win32::Graphics::Direct3D12::{D3D12_PLACED_SUBRESOURCE_FOOTPRINT, D3D12_RESOURCE_DESC};
use std::cell::Cell;

type Value = (D3D12_PLACED_SUBRESOURCE_FOOTPRINT, u32, u64, u64);
type Entry = (D3D12_RESOURCE_DESC, u32, Value);
const SLOTS: usize = 2048;

thread_local! {
    // Allocate on first use on the threads handling texture uploads only.
    static CACHE: Box<[Cell<Option<Entry>>]> = vec![Cell::new(None); SLOTS].into_boxed_slice();
}

// No resources, mapped pointers or driver-owned objects are retained.
// A collision replaces the old result only after a successful native query.
pub(super) fn lookup(d: &D3D12_RESOURCE_DESC, sub: u32, query: impl FnOnce() -> Option<Value>) -> Option<Value> {
    let shape = (d.Width as u32).wrapping_mul(0x85eb_ca6b)
        ^ d.Height.rotate_left(9) ^ (d.Format.0 as u32).rotate_left(4)
        ^ u32::from(d.DepthOrArraySize).rotate_left(23)
        ^ u32::from(d.MipLevels).rotate_left(16);
    let id = shape.wrapping_add(sub);
    let slot = (id.wrapping_mul(0x9e37_79b9) >> (32 - SLOTS.ilog2())) as usize;
    if let Some((saved, index, value)) = CACHE.with(|cache| cache[slot].get())
        && sub == index && *d == saved
    {
        return Some(value);
    }
    let value = query()?;
    CACHE.with(|cache| cache[slot].set(Some((*d, sub, value))));
    Some(value)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stream_s1_footprint_identity_and_copy_isolation() {
        let mut d = D3D12_RESOURCE_DESC { Width: 737, Height: 119, ..Default::default() };
        let v = (D3D12_PLACED_SUBRESOURCE_FOOTPRINT::default(), 119, 737, 91400);
        let mut first = lookup(&d, 1234, || Some(v)).unwrap();
        first.0.Offset += 512;
        assert_ne!(first.0.Offset, lookup(&d, 1234, || panic!()).unwrap().0.Offset);
        assert!(lookup(&d, 1235, || None).is_none());
        d.MipLevels = 7;
        assert!(lookup(&d, 1234, || None).is_none());
        let changed = (v.0, 5, 100, 1024);
        assert_eq!(lookup(&d, 1234, || Some(changed)), Some(changed));
        d.MipLevels = 0;
        assert_eq!(lookup(&d, 1234, || Some(v)), Some(v));
    }
}
