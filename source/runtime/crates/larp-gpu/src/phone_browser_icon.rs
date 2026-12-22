// SPDX-License-Identifier: GPL-3.0-or-later
//! Read the actual Mozilla Firefox executable icon from the same standard install locations as the helper.
use std::{
    os::windows::ffi::OsStrExt,
    path::Path,
    ptr,
    sync::{Arc,Mutex,OnceLock},
    thread,
    time::{Duration,Instant},
};
use windows::{
    core::PCWSTR,
    Win32::{
        Graphics::Gdi::*,
        Storage::FileSystem::GetDriveTypeW,
        UI::{
            Shell::ExtractIconExW,
            WindowsAndMessaging::{DestroyIcon,DrawIconEx,DI_NORMAL,HICON},
        },
    },
};

pub(crate) const SIZE:usize=58;
type Image=Arc<[u8]>;
#[derive(Default)]
struct Cache { image:Option<Image>, refreshed:Option<Instant>, pending:bool }
static CACHE:OnceLock<Mutex<Cache>>=OnceLock::new();

pub(crate) fn current()->Option<Image> {
    let cache=CACHE.get_or_init(||Mutex::new(Cache::default()));
    let mut slot=cache.try_lock().ok()?;
    if !slot.pending && slot.refreshed.is_none_or(|t|t.elapsed()>Duration::from_secs(10)) {
        slot.pending=true;
        slot.refreshed=Some(Instant::now());
        if thread::Builder::new().name("yao-browser-icon".into()).spawn(move || {
            let result=extract();
            if let Ok(mut slot)=cache.lock() {
                slot.pending=false;
                slot.image=result;
            }
        }).is_err() { slot.pending=false; }
    }
    slot.image.clone()
}

fn extract()->Option<Image> {
    let app=["ProgramW6432","ProgramFiles","ProgramFiles(x86)"].into_iter()
        .filter_map(|key|std::env::var_os(key))
        .map(|root|Path::new(&root).join("Mozilla Firefox").join("firefox.exe"))
        .find(|p|p.is_file())?;
    // Refuse UNC, device paths and non-fixed drives before touching the file.
    let fixed=|s:&str| -> bool {
        let a=s.as_bytes();
        if a.len()<3 || !a[0].is_ascii_alphabetic() || a[1]!=b':' || a[2]!=b'\\' { return false }
        let drive=[u16::from(a[0]),b':' as u16,b'\\' as u16,0];
        unsafe { GetDriveTypeW(PCWSTR(drive.as_ptr()))==3 }
    };
    if !fixed(app.to_str()?) { return None }
    let resolved=app.canonicalize().ok()?;
    let normalized=resolved.to_str()?;
    if !fixed(normalized.strip_prefix(r"\\?\").unwrap_or(normalized)) { return None }
    let wide:Vec<_>=resolved.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
    let mut icon=HICON::default();
    let got=unsafe { ExtractIconExW(PCWSTR(wide.as_ptr()),0,Some(&mut icon),None,1) };
    if icon.0.is_null() { return None }
    let image=if got==1 { raster(icon) } else { None };
    let _=unsafe { DestroyIcon(icon) };
    image
}

fn raster(icon:HICON)->Option<Image> {
    const LEN:usize=SIZE*SIZE*4;
    unsafe {
        let dc=CreateCompatibleDC(None);
        if dc.0.is_null() { return None }
        let info=BITMAPINFO{bmiHeader:BITMAPINFOHEADER {
            biSize:std::mem::size_of::<BITMAPINFOHEADER>() as u32,biWidth:SIZE as i32,
            biHeight:-(SIZE as i32),biPlanes:1,biBitCount:32,biCompression:BI_RGB.0,
            ..Default::default()
        },..Default::default()};
        let mut bits=ptr::null_mut();
        let bitmap=match CreateDIBSection(Some(dc),&info,DIB_RGB_COLORS,&mut bits,None,0) {
            Ok(b)=>b,
            Err(_)=>{ let _=DeleteDC(dc); return None }
        };
        let object=HGDIOBJ(bitmap.0);
        let prior=SelectObject(dc,object);
        let result=(|| {
            if prior.0.is_null() || prior.0 as isize == -1 || bits.is_null() { return None }
            let pixels=bits.cast::<u8>();
            let draw=|fill:u8| {
                ptr::write_bytes(pixels,fill,LEN);
                DrawIconEx(dc,0,0,icon,SIZE as i32,SIZE as i32,0,None,DI_NORMAL).ok()?;
                if !GdiFlush().as_bool() { return None }
                Some(std::slice::from_raw_parts(pixels,LEN).to_vec())
            };
            let dark=draw(0)?;
            let light=draw(255)?;
            let mut rgba=vec![0u8;LEN];
            for ((dest,b),w) in rgba.chunks_exact_mut(4).zip(dark.chunks_exact(4)).zip(light.chunks_exact(4)) {
                let k=(u16::from(w[0].saturating_sub(b[0]))+
                    u16::from(w[1].saturating_sub(b[1]))+u16::from(w[2].saturating_sub(b[2])))/3;
                let a=255-k;
                if a==0 { continue }
                for ch in 0..3 { dest[ch]=((u16::from(b[2-ch])*255+a/2)/a).min(255) as u8; }
                dest[3]=a as u8;
            }
            (rgba.iter().skip(3).step_by(4).any(|a|*a>=128)).then(||Arc::from(rgba))
        })();
        if !prior.0.is_null() && prior.0 as isize != -1 { let _=SelectObject(dc,prior); }
        let _=DeleteDC(dc);
        let _=DeleteObject(object);
        result
    }
}

