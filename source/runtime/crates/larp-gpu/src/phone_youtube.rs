// SPDX-License-Identifier: GPL-3.0-or-later
//! Local tile paint; there is no desktop browser fallback.
use std::sync::{Arc,OnceLock};
use windows::{Win32::Graphics::{Direct3D12::*,Dxgi::Common::*},core::Interface};
use crate::{barriers,host::HostList,resource::HostTexture};
const WIDTH:u32=512;
const HEIGHT:u32=1024;
#[derive(Clone,Copy,PartialEq,Eq)]
pub(crate) enum App { Browser,YouTube }
impl App {
    pub(crate) fn enabled(self)->bool {
        static FLAGS:OnceLock<(bool,bool)>=OnceLock::new();
        let &(firefox,youtube)=FLAGS.get_or_init(|| {
            let trusted=std::env::var_os("YAO_PHONE_FIREFOX_HELPER")
                .map(std::path::PathBuf::from)
                .is_some_and(|p|p.is_absolute() && p.file_name().and_then(|n|n.to_str())==Some("YaoFirefoxHost.exe") && p.is_file());
            let video=std::env::var("YAO_PHONE_FIREFOX_VIDEO").unwrap_or_default();
            let valid=video.is_empty() || video.len()==11 && video.bytes().all(|b|b.is_ascii_alphanumeric() || b==b'-' || b==b'_');
            (trusted && std::env::var("YAO_PHONE_FIREFOX_BROWSER").as_deref()==Ok("1"),
             trusted && valid && std::env::var("YAO_PHONE_FIREFOX_YOUTUBE").as_deref()==Ok("1"))
        });
        if self==Self::Browser {firefox} else {youtube}

    }
}
pub(crate) fn configured()->bool { App::Browser.enabled() || App::YouTube.enabled() }
/// Same layout-safe copy for a bounded approved tile, using padded upload rows.
pub(crate) fn record_region(list:&HostList,texture:&Arc<HostTexture>,format:DXGI_FORMAT,surface:usize,
    x:u32,y:u32,w:u32,h:u32,bytes:&[u8]) -> bool {
    record_region_with_cursor(list,texture,format,surface,x,y,w,h,bytes,None)
}

pub(crate) fn record_region_with_cursor(list:&HostList,texture:&Arc<HostTexture>,format:DXGI_FORMAT,surface:usize,
    x:u32,y:u32,w:u32,h:u32,bytes:&[u8],cursor:Option<(u16,u16)>) -> bool
{
    if w==0 || h==0 || x.checked_add(w).is_none_or(|n|n>WIDTH) ||
        y.checked_add(h).is_none_or(|n|n>HEIGHT) || bytes.len()!=(w*h*4) as usize { return false }
    if texture.texture.as_raw() as usize != surface { return false }
    if !matches!(format, DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB) { return false }
    let Some(host) = crate::host::host() else { return false };
    let row=w*4;
    let pitch=(row+255)&!255;
    let Some((upload, ptr)) = list.upload(host,u64::from(pitch)*u64::from(h)) else { return false };
    for y in 0..h as usize {
        unsafe { std::ptr::copy_nonoverlapping(bytes.as_ptr().add(y*row as usize),
            ptr.add(y*pitch as usize),row as usize); }
    }
    if let Some((cx,cy))=cursor {
        // Patch the same upload copy; no extra resource, barrier or GPU copy.
        let data=unsafe {std::slice::from_raw_parts_mut(ptr,(pitch*h) as usize)};
        crate::phone_cursor::paint_arrow(data,pitch as usize,w as usize,h as usize,cx as usize,cy as usize);
    }
    let [before, after] = barriers::around(&texture.texture, [0, 1, 0, 1, 0, 1],
        barriers::LAYOUT_RENDER_TARGET, barriers::ACCESS_COPY_DEST);
    barriers::record_textures(&list.list, std::slice::from_ref(&before));
    // Borrow the COM references for the FFI call. The list retains the upload
    // allocation and the Arc below until the recorded work retires.
    unsafe {
        let src = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(&upload),
            Type: D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 {
                PlacedFootprint: D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                    Offset: 0,
                    Footprint: D3D12_SUBRESOURCE_FOOTPRINT { Format: format, Width: w,
                        Height: h, Depth: 1, RowPitch: pitch },
                },
            },
        };
        let dst = D3D12_TEXTURE_COPY_LOCATION {
            pResource: std::mem::transmute_copy(&texture.texture),
            Type: D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
            Anonymous: D3D12_TEXTURE_COPY_LOCATION_0 { SubresourceIndex: 0 },
        };
        list.list.CopyTextureRegion(&dst, x, y, 0, &src, None);
    }
    barriers::record_textures(&list.list, std::slice::from_ref(&after));
    list.hold(Box::new(Arc::clone(texture)));
    true
}
