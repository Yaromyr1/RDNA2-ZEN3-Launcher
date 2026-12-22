// SPDX-License-Identifier: GPL-3.0-or-later
//! Opt-in native iFruit bridge. Home colour sentinels and ring geometry are
//! adapted from FaZeBuns/Pocket-iOS-GTA6 at a265045698f4b65c25fa03fba6066ab4d86aac9b,
//! src/larp-gpu/phone_overlay.rs (GPL-3.0-or-later). See references/.
//! Read only a bounded strip, and map it only at YAO's completed-list callback.
//! With browser handoff disabled this module never probes, paints, or consumes input.

use crate::{phone_cursor::{Cursor,cursor_velocity}, barriers, host::HostList, phone_browser_view, phone_youtube::{self,App}, resource::HostTexture};
use std::{
    sync::{Arc, Mutex, OnceLock, atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering}},
    time::{Duration, Instant},
};
use windows::{
    core::Interface,
    Win32::{
        Graphics::{Direct3D12::*, Dxgi::Common::*},
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    },
};

const W: usize = 512;
const H: usize = 1024;
const ROW: usize = W * 4;
const TOP: usize = 342;
const STRIP: usize = 444;
const TILE: usize = 96;
const TILE_LEFT: [usize;2] = [260,364];
const APPS: [App;2] = [App::Browser,App::YouTube];
const TILE_TOP: usize = 678;
const A: u32 = 0x04;
const B: u32 = 0x08;
const UP: u32 = 0x40;
const DOWN: u32 = 0x80;
const LEFT_BUTTON: u32 = 0x100;
const RIGHT: u32 = 0x200;
const LB:u32=0x400;
const RB:u32=0x800;
const MAX_AGE: Duration = Duration::from_millis(640);
static START: OnceLock<Instant> = OnceLock::new();
static NEXT_PROBE: AtomicU64 = AtomicU64::new(0);
static PROBE_BUSY: AtomicBool = AtomicBool::new(false);
static OPEN_SURFACE:AtomicUsize=AtomicUsize::new(0);

pub fn phone_input_available() -> bool { phone_youtube::configured() }
pub(crate) use phone_input_available as configured;

pub(crate) fn in_front() -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut pid)); }
    pid != 0 && pid == std::process::id()
}

struct Seen {
    surface: usize,
    sampled: Instant,
    native_focus: Option<u8>,
    settings:u8,
    tile_top:usize,
    free: [bool;2],
    votes: u8,
    background: [Arc<[u8]>;2],
}

struct State {
    seen: Option<Seen>,
    last_buttons: u32,
    consume_until_up: u32,
    hover: Option<usize>,
    hover_surface: Option<usize>,
    open: Option<(usize,Instant)>,
    cursor:Cursor,
    cursor_tick:Option<Instant>,
    pad_tick:Option<Instant>,
    neutral_since:Option<Instant>,
    stick_armed:bool,
    high_surrogate: Option<u16>,
}
impl Default for State {
    fn default()->Self { Self { seen:None,last_buttons:0,consume_until_up:0,hover:None,
        hover_surface:None,open:None,cursor:Cursor::default(),cursor_tick:None,pad_tick:None,neutral_since:None,stick_armed:false,high_surrogate:None } }
}
static STATE: OnceLock<Mutex<State>> = OnceLock::new();
fn state() -> &'static Mutex<State> { STATE.get_or_init(|| Mutex::new(State::default())) }

struct ProbePermit;
impl Drop for ProbePermit {
    fn drop(&mut self) { PROBE_BUSY.store(false, Ordering::Release); }
}
fn reserve() -> Option<ProbePermit> {
    let now = START.get_or_init(Instant::now).elapsed().as_millis() as u64;
    if now < NEXT_PROBE.load(Ordering::Relaxed) ||
        PROBE_BUSY.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed).is_err() {
        return None;
    }
    NEXT_PROBE.store(now + 180, Ordering::Relaxed);
    Some(ProbePermit)
}

pub(crate) struct Probe {
    readback: ID3D12Resource,
    surface: usize,
    recorded: Instant,
    _permit: ProbePermit,
}
impl Probe {
    pub(crate) fn land(self) {
        // This is called after the host has completed the submission, never in
        // recording code. A dropped/reset list instead drops the owned permit.
        if self.recorded.elapsed() > MAX_AGE { return }
        let len = ROW * STRIP;
        let mut mapped = std::ptr::null_mut::<std::ffi::c_void>();
        let range = D3D12_RANGE { Begin:0, End:len };
        let outcome = unsafe {
            if self.readback.Map(0, Some(&range), Some(&mut mapped)).is_err() || mapped.is_null() {
                return;
            }
            let bytes = std::slice::from_raw_parts(mapped.cast::<u8>(),len);
            let result = identify(bytes);
            self.readback.Unmap(0,Some(&D3D12_RANGE { Begin:0,End:0 }));
            result
        };
        let Ok(mut s) = state().try_lock() else { return };
        if s.open.is_some_and(|(surface,_)|surface!=self.surface) {return}
        if let Some((native_focus,settings,tile_top,free,background)) = outcome {
            let votes=s.seen.as_ref().filter(|prior| prior.surface==self.surface
                && prior.sampled.elapsed()<=MAX_AGE && prior.free==free && prior.settings==settings)
                .map_or(1,|prior| prior.votes.saturating_add(1));
            if votes==2 {
                tracing::info!(free=?free,focus=?native_focus,"iFruit home candidate confirmed");
            }
            s.seen=Some(Seen { surface:self.surface,sampled:Instant::now(),native_focus,
                settings,tile_top,free,votes,background });
        } else if s.seen.as_ref().is_some_and(|prior| prior.surface==self.surface) {
            s.seen=None; // call, notifications or another native view took the phone
        }
    }
}

fn identify(bytes: &[u8]) -> Option<(Option<u8>,u8,usize,[bool;2],[Arc<[u8]>;2])> {
    let at = |x:usize,y:usize| -> [f32;3] {
        let row=y.clamp(TOP,TOP+STRIP-1)-TOP;
        let i=row*ROW+4*x.min(W-1);
        [bytes[i],bytes[i+1],bytes[i+2]].map(|v| {
            let srgb=f32::from(v)/255.;
            if srgb<=0.04045 { srgb/12.92 } else { ((srgb+0.055)/1.055).powf(2.4) }
        })
    };
    // Profiles must match multiple stock icons. The private YAO capture
    // shows ten apps, settings at row 3 column 2 rather than donor row 4.
    let green=|p:[f32;3]|p[1]>1.4*p[0]+0.02 && p[1]>1.15*p[2];
    let red=|p:[f32;3]|p[0]>1.7*p[1]+0.04 && p[0]>1.7*p[2]+0.04;
    let blue=|p:[f32;3]|p[2]>1.25*p[0]+0.02 && p[1]>1.15*p[0]+0.01;
    let landmark=|x:usize,y:usize,f:fn([f32;3])->bool| {
        let mut hits=0;
        for dy in [0,8,16,24,32] {
            for dx in [0,8,16,24,32] {
                if f(at(x+dx-16,y+dy-16)) { hits+=1; }
            }
        }
        hits>=7
    };
    let (settings,tile_top,native_count)=if landmark(202,371,green)
        && landmark(310,486,red) && landmark(415,487,blue) {
        (9,560,10)
    } else if green(at(432,353)) && red(at(204,577)) {
        (13,TILE_TOP,14)
    } else { return None };
    let white = |x:f32,y:f32| -> f32 {
        let c=at(x.round().max(0.) as usize,y.round().max(0.) as usize);
        c[0].min(c[1]).min(c[2])
    };
    let mut scores=[0f32;14];
    for (idx,value) in scores[..native_count].iter_mut().enumerate() {
        let x=[99.5,203.7,307.9,412.1][idx%4];
        let y=[373.0,490.5,608.0,725.5][idx/4];
        for k in 0..24 {
            let a=(k as f32+0.5)*std::f32::consts::TAU/24.;
            let (dy,dx)=a.sin_cos();
            let ring=white(x+41.8*dx,y+46.8*dy)
                .max(white(x+43.5*dx,y+48.8*dy)).max(white(x+45.2*dx,y+50.8*dy));
            let delta=ring-white(x+52.0*dx,y+58.2*dy);
            if ring>0.36 && delta>0.08 { *value+=1.+delta; }
        }
    }
    let mut best=0;
    let mut second=0f32;
    for i in 1..native_count {
        if scores[i]>scores[best] { second=scores[best]; best=i; }
        else { second=second.max(scores[i]); }
    }
    let focused=(scores[best]>=10. && scores[best]-second>=3.).then_some(best as u8);

    // Assess each slot independently, never paint over an existing native app.
    let mut free=[false;2];
    let backgrounds=std::array::from_fn(|index| {
        let left=TILE_LEFT[index];
        // A stock app has a coherent circular edge; wallpaper can have
        // scattered branches. Keep the stricter wallpaper vote for donor layout.
        let bg=at(left+2,tile_top+2);
        let mut busy=0;
        for y in (tile_top+14..tile_top+82).step_by(10) {
            for x in (left+14..left+82).step_by(10) {
                let p=at(x,y);
                if (0..3).any(|i| (p[i]-bg[i]).abs()>0.16) { busy+=1; }
            }
        }
        let mut radial=0;
        for k in 0..24 {
            let a=k as f32*std::f32::consts::TAU/24.;
            let (dy,dx)=a.sin_cos();
            let probe=|r:f32| at((left as f32+48.+dx*r) as usize,(tile_top as f32+48.+dy*r) as usize);
            let a=probe(32.);
            let b=probe(45.);
            if (0..3).any(|i|(a[i]-b[i]).abs()>0.11) { radial+=1; }
        }
        free[index]=if settings==9 { busy<=16 && radial<=6 } else { busy<=3 };
        let mut patch=Vec::new();
        if free[index] && APPS[index].enabled() {
            patch.reserve(TILE*TILE*4);
            for y in tile_top..tile_top+TILE {
                let i=(y-TOP)*ROW+left*4;
                patch.extend_from_slice(&bytes[i..i+TILE*4]);
            }
        }
        Arc::<[u8]>::from(patch)
    });
    Some((focused,settings,tile_top,free,backgrounds))
}

/// Only called immediately before an explicit whole-texture RT-to-read barrier.
pub(crate) fn before_shader_read(list:&HostList,texture:&Arc<HostTexture>) {
    if !configured() { return }
    if !in_front() { return }
    let desc=unsafe { texture.texture.GetDesc() };
    static DIMENSION_LOGGED:AtomicBool=AtomicBool::new(false);
    if desc.Width==W as u64 && desc.Height==H as u32 &&
        !DIMENSION_LOGGED.swap(true,Ordering::Relaxed) {
        tracing::info!(format=?desc.Format,mips=desc.MipLevels,samples=desc.SampleDesc.Count,
            "phone-size render-to-read transition");
    }
    if desc.Dimension!=D3D12_RESOURCE_DIMENSION_TEXTURE2D || desc.Width!=W as u64 ||
        desc.Height!=H as u32 || desc.DepthOrArraySize!=1 || desc.MipLevels!=1 ||
        desc.SampleDesc.Count!=1 { return }
    let format=match desc.Format {
        DXGI_FORMAT_R8G8B8A8_TYPELESS => DXGI_FORMAT_R8G8B8A8_UNORM,
        DXGI_FORMAT_R8G8B8A8_UNORM | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB => desc.Format,
        _ => return,
    };
    let surface=texture.texture.as_raw() as usize;
    let active=OPEN_SURFACE.load(Ordering::Acquire);
    if active!=0 && active!=surface {return}
    if let Some(permit)=reserve() {
        if let Some(host)=crate::host::host() {
            let heap=D3D12_HEAP_PROPERTIES { Type:D3D12_HEAP_TYPE_READBACK,..Default::default() };
            let resource=D3D12_RESOURCE_DESC {
                Dimension:D3D12_RESOURCE_DIMENSION_BUFFER, Width:(ROW*STRIP) as u64,
                Height:1,DepthOrArraySize:1,MipLevels:1,SampleDesc:DXGI_SAMPLE_DESC{Count:1,Quality:0},
                Layout:D3D12_TEXTURE_LAYOUT_ROW_MAJOR,..Default::default()
            };
            let mut buffer:Option<ID3D12Resource>=None;
            let created=unsafe { host.device.CreateCommittedResource(&heap,D3D12_HEAP_FLAG_NONE,
                &resource,D3D12_RESOURCE_STATE_COPY_DEST,None,&mut buffer) };
            if created.is_ok() {
                if let Some(readback)=buffer {
                    let [before,after]=barriers::around(&texture.texture,[0,1,0,1,0,1],
                        barriers::LAYOUT_RENDER_TARGET,barriers::ACCESS_COPY_SOURCE);
                    barriers::record_textures(&list.list,std::slice::from_ref(&before));
                    unsafe {
                        let from=D3D12_TEXTURE_COPY_LOCATION {
                            pResource:std::mem::transmute_copy(&texture.texture),Type:D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX,
                            Anonymous:D3D12_TEXTURE_COPY_LOCATION_0{SubresourceIndex:0}
                        };
                        let to=D3D12_TEXTURE_COPY_LOCATION {
                            pResource:std::mem::transmute_copy(&readback),Type:D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT,
                            Anonymous:D3D12_TEXTURE_COPY_LOCATION_0{PlacedFootprint:D3D12_PLACED_SUBRESOURCE_FOOTPRINT {
                                Offset:0,Footprint:D3D12_SUBRESOURCE_FOOTPRINT { Format:format,
                                    Width:W as u32,Height:STRIP as u32,Depth:1,RowPitch:ROW as u32 }
                            }}
                        };
                        let cut=D3D12_BOX{left:0,top:TOP as u32,front:0,right:W as u32,bottom:(TOP+STRIP) as u32,back:1};
                        list.list.CopyTextureRegion(&to,0,0,0,&from,Some(&cut));
                    }
                    barriers::record_textures(&list.list,std::slice::from_ref(&after));
                    list.hold(Box::new(Arc::clone(texture)));
                    list.keep(&readback);
                    list.defer_phone_probe(Probe { readback,surface,recorded:Instant::now(),_permit:permit });
                }
            }
        }
    }
    let (open,hover,tile_top,backgrounds)={
        // Never wait on helper creation when browsing the home screen.
        // While active, serialize the cursor snapshot with short input updates.
        let mut s = if active == surface {
            let Ok(guard) = state().lock() else { return };
            guard
        } else {
            let Ok(guard) = state().try_lock() else { return };
            guard
        };
        let Some(seen)=s.seen.as_ref().filter(|v| v.surface==surface &&
            v.votes>=2 && v.sampled.elapsed()<=MAX_AGE) else { return };
        let (tile_top, backgrounds)=(seen.tile_top,seen.background.clone());
        let cursor=s.open.filter(|(id,_)|*id==surface).map(|_| {
            let now=Instant::now();
            let dt=s.cursor_tick.replace(now).map_or(Duration::from_millis(16),|t|now.saturating_duration_since(t));
            s.cursor.step(dt)
        });
        (cursor,if s.hover_surface==Some(surface) {s.hover} else {None},tile_top,backgrounds)
    };
    if let Some(cursor)=open {
        phone_browser_view::observed(surface);
        let copied = phone_browser_view::record_into_phone(list,texture,format,cursor);
        // Aggregate recording outcomes only. No page or input details.
        static STATS: OnceLock<Mutex<(Instant,u32,u32)>> = OnceLock::new();
        if let Ok(mut stats) = STATS.get_or_init(||Mutex::new((Instant::now(),0,0))).try_lock() {
            stats.1 += u32::from(copied);
            stats.2 += u32::from(!copied);
            if stats.0.elapsed() >= Duration::from_secs(1) {
                tracing::info!(recorded=stats.1, missed=stats.2,"iFruit composite recording");
                *stats=(Instant::now(),0,0);
            }
        }
        return
    }
    for (index,back) in backgrounds.into_iter().enumerate() {
        if back.len()!=TILE*TILE*4 { continue }
        let app=APPS[index];
        let mut tile=back.to_vec();
        match app {
            App::Browser => {
                // Search-provider attribution, not a claim to be the DuckDuckGo browser.
                const DUCK:&[u8;64*64*4]=include_bytes!("phone-duckduckgo-logo.rgba");
                paint_tile_icon(&mut tile,DUCK,64);
            }
            App::YouTube => {
                // Official YouTube site favicon. The tile's sole action is to
                // open the actual service, not brand the game or launcher.
                const BADGE:&[u8;68*68*4]=include_bytes!("phone-youtube-favicon.rgba");
                paint_tile_icon(&mut tile,BADGE,68);
            }
        }
        if hover==Some(index) {
            for y in 3..TILE-3 {
                for x in 3..TILE-3 {
                    let nx=(x as f32-47.5)/45.;
                    let ny=(y as f32-47.5)/45.;
                    if (0.90..=1.0).contains(&(nx*nx+ny*ny)) {
                        let i=(y*TILE+x)*4;
                        tile[i..i+4].copy_from_slice(&[246,246,246,255]);
                    }
                }
            }
        }
        phone_youtube::record_region(list,texture,format,surface,TILE_LEFT[index] as u32,
            tile_top as u32,TILE as u32,TILE as u32,&tile);
    }
}

fn paint_tile_icon(tile:&mut[u8],image:&[u8],size:usize) {
    if size==0 || size>TILE || image.len()!=size*size*4 || tile.len()!=TILE*TILE*4 { return }
    let offset=(TILE-size)/2;
    for y in 0..size {
        for x in 0..size {
            let src=(y*size+x)*4;
            let dst=((y+offset)*TILE+x+offset)*4;
            let a=u32::from(image[src+3]);
            for k in 0..3 {
                tile[dst+k]=((u32::from(image[src+k])*a+
                    u32::from(tile[dst+k])*(255-a)+127)/255) as u8;
            }
        }
    }
}

/// Called by GameInput with combined primary-pad and mapped phone keys.
/// Route a limited pointer only while the attested browser app is open.
pub fn filter_phone_controller(buttons:u32, stick:(f32,f32),blocked:bool)->u32 {
    if !configured() { return buttons }
    let Ok(mut s)=state().try_lock() else { return buttons };
    let new=buttons&!s.last_buttons;
    s.last_buttons=buttons;
    s.consume_until_up&=buttons;
    if let Some((opened,started))=s.open {
        let valid=s.seen.as_ref().is_some_and(|v|v.surface==opened && v.votes>=2 && v.sampled.elapsed()<=MAX_AGE);
        let reason=if !valid {Some("phone surface lost")}
            else if blocked {Some("game input blocked")}
            else if !in_front() {Some("focus lost")}
            else if new&(B|0x01)!=0 {Some("user closed app")}
            else if phone_browser_view::ran_out(opened,started.elapsed()) {Some("browser frame stream ended or timed out")}
            else {None};
        if let Some(reason)=reason {
            tracing::info!(reason,"iFruit app closed");
            phone_browser_view::close();
            s.open=None;
            OPEN_SURFACE.store(0,Ordering::Release);
            s.high_surrogate=None;
            s.consume_until_up|=buttons&(A|B|UP|DOWN|LEFT_BUTTON|RIGHT|LB|RB);
            return buttons & !s.consume_until_up
        }
        let step=|p,n|i32::from(buttons&p!=0)-i32::from(buttons&n!=0);
        let now=Instant::now();
        let dt=s.pad_tick.replace(now).map_or(0.008,|t|now.saturating_duration_since(t).as_secs_f32().min(0.035));
        if !s.stick_armed {
            if stick.0.hypot(stick.1)<=0.19 {
                let neutral=*s.neutral_since.get_or_insert(now);
                s.stick_armed=now.saturating_duration_since(neutral)>=Duration::from_millis(120);
            } else { s.neutral_since=None; }
        }
        let velocity=cursor_velocity((step(RIGHT,LEFT_BUTTON),step(DOWN,UP)),
                                     if s.stick_armed {stick} else {(0.,0.)});
        s.cursor.push(velocity.0*dt,velocity.1*dt);
        if phone_browser_view::frame_on(opened) {
            if new&A!=0 {
                let (x,y)=s.cursor.step(Duration::ZERO);
                phone_browser_view::pointer(opened,x,y,true);
            }
            match new&(LB|RB) {
                LB=>phone_browser_view::wheel(opened,520,true),
                RB=>phone_browser_view::wheel(opened,-520,true),
                _=>{}
            }
        }
        s.consume_until_up|=buttons&(A|B|UP|DOWN|LEFT_BUTTON|RIGHT|LB|RB);
        return 0
    }
    let ready=s.seen.as_ref()
        .filter(|v|v.sampled.elapsed()<=MAX_AGE && v.votes>=2 && v.native_focus==Some(v.settings))
        .map(|v|(v.surface,[v.free[0] && APPS[0].enabled(),v.free[1] && APPS[1].enabled()]));
    if blocked || !in_front() || new&0x01!=0 {
        s.hover=None; s.hover_surface=None;
        return buttons & !s.consume_until_up
    }
    let Some((surface,available))=ready else {
        s.hover=None; s.hover_surface=None;
        return buttons & !s.consume_until_up
    };
    if s.hover_surface!=Some(surface) || s.hover.is_some_and(|i|!available[i]) {
        s.hover=None; s.hover_surface=None;
    }
    if let Some(index)=s.hover {
        if new&(UP|DOWN|B)!=0 {
            s.hover=None; s.hover_surface=None;
            s.consume_until_up|=new&(UP|DOWN|B);
        } else if new&LEFT_BUTTON!=0 {
            s.hover=(0..index).rev().find(|i|available[*i]);
            if s.hover.is_none() { s.hover_surface=None; }
            s.consume_until_up|=LEFT_BUTTON;
        } else if new&RIGHT!=0 {
            if let Some(next)=(index+1..2).find(|i|available[*i]) { s.hover=Some(next); }
            s.consume_until_up|=RIGHT;
        } else if new&A!=0 {
            s.consume_until_up|=A;
            s.hover=None; s.hover_surface=None;
            {
                tracing::info!(app=if APPS[index]==App::Browser {"DuckDuckGo / Firefox"} else {"YouTube"},"iFruit app selected");
                match phone_browser_view::open_for_phone(surface,APPS[index]) {
                    Ok(())=>{ s.open=Some((surface,Instant::now())); OPEN_SURFACE.store(surface,Ordering::Release); s.cursor=Cursor::default(); s.cursor_tick=None; s.pad_tick=None; s.neutral_since=None; s.stick_armed=false; s.high_surrogate=None; }
                    Err(error)=>{ tracing::warn!(%error,"Native iFruit Browser did not open"); }
                }
            }
        }
        return buttons & !(s.consume_until_up|A|RIGHT)
    }
    if new&RIGHT!=0 && buttons&A==0 {
        if let Some(first)=(0..2).find(|i|available[*i]) {
            s.hover=Some(first);
            s.hover_surface=Some(surface);
            s.consume_until_up|=RIGHT;
        }
    }
    buttons & !s.consume_until_up
}
/// Exclusive keyboard ownership is only for an open attested phone app.
pub fn native_phone_has_keyboard()->bool {
    configured() && state().try_lock().is_ok_and(|s| s.open.is_some()) && in_front()
}

/// Receives Windows-translated text from the foreground game HWND (not the
/// GameInput held-key snapshot, whose code points are deliberately zero).
pub fn native_phone_char(unit:u16)->bool {
    if !configured() || !in_front() { return false }
    let Ok(mut s)=state().try_lock() else { return false };
    let Some((surface,_))=s.open else { return false };
    if !phone_browser_view::frame_on(surface) { return true }
    if (0xd800..=0xdbff).contains(&unit) {
        s.high_surrogate=Some(unit);
        return true
    }
    let lead=s.high_surrogate.take();
    match unit {
        8|9|13=>phone_browser_view::keyboard(surface,"",unit as u8),
        _=>{
            let codepoint=if (0xdc00..=0xdfff).contains(&unit) {
                let Some(high)=lead else { return true };
                0x10000+((u32::from(high)-0xd800)<<10)+(u32::from(unit)-0xdc00)
            } else { u32::from(unit) };
            if let Some(c)=char::from_u32(codepoint).filter(|c|!c.is_control()) {
                let mut bytes=[0u8;4];
                phone_browser_view::keyboard(surface,c.encode_utf8(&mut bytes),0);
            }
        }
    }
    true
}

pub fn native_phone_edit()->bool {
    if !configured() || !in_front() { return false }
    let Ok(s)=state().try_lock() else { return false };
    let Some((surface,_))=s.open else { return false };
    if phone_browser_view::frame_on(surface) { phone_browser_view::keyboard(surface,"",117); }
    true
}

/// Relative deltas and clicks stay with the currently foreground iFruit app.
pub fn native_phone_mouse(dx:i32,dy:i32,click:bool,wheel:i16) {
    if !configured() || !in_front() { return }
    let Ok(mut s)=state().try_lock() else { return };
    let Some((surface,_))=s.open else { return };
    if !s.seen.as_ref().is_some_and(|v|v.surface==surface && v.sampled.elapsed()<=MAX_AGE) {
        return
    }
    s.cursor.push(dx as f32*0.74,dy as f32*0.74);
    if (click || wheel!=0) && phone_browser_view::frame_on(surface) {
        let (x,y)=s.cursor.step(Duration::ZERO);
        phone_browser_view::pointer(surface,x,y,click);
        if wheel!=0 && y>=72 { phone_browser_view::wheel(surface,wheel,false); }
    }
}

/// Explicit keyboard scroll chords route a wheel gesture without moving the visible arrow.
pub fn native_phone_page(up:bool)->bool {
    if !configured() || !in_front() { return false }
    let Ok(s)=state().try_lock() else { return false };
    let Some((surface,_))=s.open else { return false };
    if phone_browser_view::frame_on(surface) {
        phone_browser_view::wheel(surface,if up {520}else{-520},true);
    }
    true
}
