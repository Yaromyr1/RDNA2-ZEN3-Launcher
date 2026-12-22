// SPDX-License-Identifier: GPL-3.0-or-later
//! First source-only Browser phone bridge. Nothing starts merely by discovering
//! a texture. A verified native phone UI must explicitly select the Browser tile
//! and identify the specific render surface before these entry points are wired.

use std::{
    io::{self, Read, Write},
    os::windows::process::CommandExt,
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex, RwLock, atomic::{AtomicBool, AtomicU64, Ordering}, mpsc::{self, SyncSender}},
    thread,
    time::{Duration, Instant},
};
use windows::Win32::Graphics::Dxgi::Common::*;
use crate::phone_session_policy::{INTERACT_FOR,DISPLAY_FOR,helper_timed_out};
use crate::{phone_youtube::{App,record_region_with_cursor}, host::HostList, resource::HostTexture};

const WIDTH: u32 = 512;
const HEIGHT: u32 = 1024;
const PITCH: u32 = WIDTH * 4;
const BYTES: usize = (PITCH * HEIGHT) as usize;

struct Frame {
    bytes: Vec<u8>,
    seen: Instant,
}
struct Playback {
    child: Child,
    commands: SyncSender<Vec<u8>>,
    visible_at: Arc<AtomicU64>,
    epoch: Instant,
    latest: Arc<RwLock<Option<Arc<Frame>>>>,
    phone_surface: usize,
    ticket: u64,
    ended: Arc<AtomicBool>,
}
static GENERATION: AtomicU64 = AtomicU64::new(0);
static PLAYBACK: Mutex<Option<Playback>> = Mutex::new(None);

fn bad_config(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

/// Called only on an explicit native phone tile activation. The adapter must
/// supply the already attested host-resource identity, never a dimension guess.
/// Launch-config paths are not taken from web content or from input events.
#[allow(dead_code)]
pub(crate) fn open_for_phone(phone_surface: usize,app:App) -> io::Result<()> {
    let ticket=GENERATION.fetch_add(1,Ordering::AcqRel).wrapping_add(1);
    thread::Builder::new().name("yao-native-browser-start".into()).spawn(move || {
        if let Err(error)=open_session(phone_surface,ticket,app) {
            tracing::warn!(%error,"phone Browser worker did not start");
        }
    })?;
    Ok(())
}

fn open_session(phone_surface: usize,ticket:u64,app:App) -> io::Result<()> {
    if phone_surface == 0 || !app.enabled() {
        return Err(bad_config("phone disabled or surface not confirmed"));
    }
    let helper = std::env::var_os("YAO_PHONE_FIREFOX_HELPER")
        .map(PathBuf::from).ok_or_else(|| bad_config("helper not provided by launcher"))?;
    if !helper.is_absolute() || helper.file_name().and_then(|name| name.to_str()) != Some("YaoFirefoxHost.exe") {
        return Err(bad_config("unexpected phone helper path"));
    }
    if GENERATION.load(Ordering::Acquire)!=ticket { return Ok(()) }
    let mut child = Command::new(helper)
        .arg(std::process::id().to_string())
        .arg(if app==App::Browser && std::env::var("YAO_PHONE_LOCAL_QA").as_deref()==Ok("1") {"local-qa"} else if app==App::Browser {"firefox"} else {"youtube"})
        .arg(if app==App::YouTube {std::env::var("YAO_PHONE_FIREFOX_VIDEO").unwrap_or_default()} else {String::new()})
        .stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::inherit())
        .creation_flags(0x0800_0000)
        .spawn()?;
    let mut output = child.stdout.take().expect("piped stdout");
    let mut input = child.stdin.take().expect("piped stdin");
    let latest = Arc::new(RwLock::new(None));
    let receiver_pixels = Arc::clone(&latest);
    let ended=Arc::new(AtomicBool::new(false));
    let receiver_ended=Arc::clone(&ended);
    if let Err(error) = thread::Builder::new().name("yao-native-browser-frames".into()).spawn(move || {
        loop {
            let mut bytes = vec![0; BYTES];
            if output.read_exact(&mut bytes).is_err() { break }
            let Ok(mut frame) = receiver_pixels.write() else { break };
            *frame = Some(Arc::new(Frame { bytes, seen: Instant::now() }));
        }
        // Keep the last real frame briefly, but never forward input after EOF.
        receiver_ended.store(true,Ordering::Release);
        tracing::info!(ticket,"iFruit helper frame pipe ended");
    }) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    let epoch = Instant::now();
    let visible_at = Arc::new(AtomicU64::new(0));
    let writer_visible = Arc::clone(&visible_at);
    let (commands, receiver) = mpsc::sync_channel::<Vec<u8>>(96);
    if let Err(error) = thread::Builder::new().name("yao-native-browser-input".into()).spawn(move || {
        let mut last_lease = None::<Instant>;
        loop {
            if GENERATION.load(Ordering::Acquire) != ticket { break }
            let evidence = writer_visible.load(Ordering::Acquire);
            let recent = evidence != 0 &&
                (epoch.elapsed().as_millis() as u64 + 1).saturating_sub(evidence) <= 200;
            if recent && last_lease.is_none_or(|at| at.elapsed() >= Duration::from_millis(100)) {
                if input.write_all(&[1, 0, 0, 0, 0]).is_err() { break }
                last_lease = Some(Instant::now());
            }
            if !recent && last_lease.is_some_and(|at| at.elapsed() > Duration::from_millis(300)) {
                tracing::info!(ticket,"iFruit browser lost render heartbeat");
                break; // Release stdin; helper mutes and tears down on EOF.
            }
            match receiver.recv_timeout(Duration::from_millis(35)) {
                Ok(cmd) if recent && GENERATION.load(Ordering::Acquire) == ticket => {
                    if input.write_all(&cmd).is_err() { break }
                }
                Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    }) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    let old = {
        let Ok(mut slot)=PLAYBACK.lock() else {
            let _=child.kill(); let _=child.wait();
            return Err(io::Error::other("phone lock poisoned"));
        };
        if GENERATION.load(Ordering::Acquire)!=ticket {
            drop(slot);
            let _=child.kill(); let _=child.wait();
            return Ok(());
        }
        slot.replace(Playback { child, commands, latest, phone_surface, ticket, visible_at, epoch, ended })
    };
    if let Some(player)=old { stop_player(player); }
    Ok(())
}

/// Only input from the active native phone can reach the player; never block on WebView.
pub(crate) fn pointer(surface:usize, x:u16, y:u16, click:bool) {
    let Ok(slot)=PLAYBACK.try_lock() else { return };
    let Some(p)=slot.as_ref() else { return };
    if p.phone_surface != surface || p.ticket != GENERATION.load(Ordering::Acquire) { return }
    let [xl,xh]=x.to_le_bytes();
    let [yl,yh]=y.to_le_bytes();
    let _=p.commands.try_send(vec![if click { 5 } else { 4 },xl,xh,yl,yh]);
}

pub(crate) fn keyboard(surface:usize,text:&str,control:u8) {
    if text.len()>32 { return }
    let Ok(slot)=PLAYBACK.try_lock() else { return };
    let Some(p)=slot.as_ref() else { return };
    if p.phone_surface!=surface || p.ticket!=GENERATION.load(Ordering::Acquire) { return }
    let mut bytes=if control != 0 {vec![11,control,0,0,0]} else {vec![10,text.len() as u8,0,0,0]};
    if control==0 { bytes.extend_from_slice(text.as_bytes()); }
    let _=p.commands.try_send(bytes);
}

/// Feed the lease independently of frame capture, including while the helper starts.
pub(crate) fn observed(surface:usize) {
    let Ok(slot)=PLAYBACK.try_lock() else { return };
    let Some(p)=slot.as_ref() else { return };
    if p.phone_surface==surface && p.ticket==GENERATION.load(Ordering::Acquire) {
        p.visible_at.store(p.epoch.elapsed().as_millis() as u64 + 1,Ordering::Release);
    }
}

/// Call on tile back, phone dismissal or when another game UI takes input.
#[allow(dead_code)]
pub(crate) fn close() {
    let cut=GENERATION.fetch_add(1,Ordering::AcqRel);
    let _=thread::Builder::new().name("yao-native-browser-close".into()).spawn(move || {
        let session=PLAYBACK.lock().ok().and_then(|mut slot| {
            if slot.as_ref().is_some_and(|p| cut.wrapping_sub(p.ticket) < (1u64 << 63)) {
                slot.take()
            } else {
                None
            }
        });
        if let Some(player)=session { stop_player(player); }
    });
}

fn stop_player(player:Playback) {
    let Playback { mut child,commands,.. }=player;
    drop(commands);
    for _ in 0..20 {
        if child.try_wait().ok().flatten().is_some() { return }
        thread::sleep(Duration::from_millis(25));
    }
    let _=child.kill();
    let _=child.wait();
}

pub(crate) fn frame_on(surface:usize) -> bool {
    let Ok(slot)=PLAYBACK.try_lock() else { return false };
    let Some(p)=slot.as_ref() else { return false };
    if p.ticket!=GENERATION.load(Ordering::Acquire) || p.phone_surface!=surface ||
        p.ended.load(Ordering::Acquire) { return false }
    p.latest.try_read().ok().is_some_and(|slot|slot.as_ref()
        .is_some_and(|frame|frame.seen.elapsed()<INTERACT_FOR))
}

/// The renderer can be busy briefly; contention is not a dead browser.
pub(crate) fn ran_out(surface:usize,waited:Duration)->bool {
    let Ok(slot)=PLAYBACK.try_lock() else { return false };
    let Some(p)=slot.as_ref().filter(|p|p.phone_surface==surface &&
        p.ticket==GENERATION.load(Ordering::Acquire)) else {
        return waited>=crate::phone_session_policy::START_FOR
    };
    let Ok(latest)=p.latest.try_read() else { return false };
    if latest.is_none() && waited>=crate::phone_session_policy::START_FOR { return true }
    helper_timed_out(latest.as_ref().map(|f|f.seen.elapsed()),p.ended.load(Ordering::Acquire))
}

/// Paint into the already identified native phone target while that target is
/// still in RENDER_TARGET layout. Do not hook generic current targets.
#[allow(dead_code)]
pub(crate) fn record_into_phone(list:&HostList,texture:&Arc<HostTexture>,format:DXGI_FORMAT,cursor:(u16,u16)) -> bool {
    let (surface, latest, ticket) = {
        let Ok(slot) = PLAYBACK.lock() else { return false };
        let Some(player) = slot.as_ref() else { return false };
        if player.ticket!=GENERATION.load(Ordering::Acquire) { return false }
        (player.phone_surface, Arc::clone(&player.latest), player.ticket)
    };
    let frame = {
        let Ok(pixel) = latest.read() else { return false }; // held only across an Arc swap by the receiver
        let Some(frame) = pixel.as_ref() else { return false };
        if frame.seen.elapsed() > DISPLAY_FOR { return false }
        Arc::clone(frame)
    };
    // An app can be changed between reading and uploading its latest frame.
    if GENERATION.load(Ordering::Acquire)!=ticket { return false }
    record_region_with_cursor(list,texture,format,surface,0,0,WIDTH,HEIGHT,&frame.bytes,Some(cursor))
}


pub(crate) fn wheel(surface:usize,delta:i16,centered:bool) {
    let Ok(slot)=PLAYBACK.try_lock() else { return };
    let Some(p)=slot.as_ref() else { return };
    if p.phone_surface!=surface || p.ticket!=GENERATION.load(Ordering::Acquire) { return }
    let [a,b]=((32768_i32-i32::from(delta)).clamp(0,65535) as u16).to_le_bytes();
    let _=p.commands.try_send(vec![9,a,b,u8::from(centered),0]);
}
