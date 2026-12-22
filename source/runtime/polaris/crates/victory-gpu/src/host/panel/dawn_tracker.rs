//! RX 6000 compact tracker geometry on Polaris, with a red accent.
//! Counter values come from Victory's existing present sampler.
use super::{Canvas, Snapshot, dawn_font, dawn_canvas::{Align, Canvas as FontCanvas}};

pub(super) const DETAIL_W:u32 = 392;
pub(super) const DETAIL_H:u32 = 430;

const BACK:[u8;4]=[16,19,23,255];
const TILE:[u8;4]=[25,31,39,255];
const RULE:[u8;4]=[48,57,70,255];
const RED_RGBA:[u8;4]=[255,102,115,255];
const WHITE_RGBA:[u8;4]=[242,245,248,255];
const SOFT:[u8;4]=[193,201,212,255];

fn glyph_text(canvas:&mut Canvas,x:u32,y:u32,text:&str,big:u32,color:[u8;4]) {
    for (i,ch) in text.chars().enumerate() {
        if ch==' ' {continue;}
        let glyph=dawn_font::glyph(if ch.is_ascii_graphic() {ch} else {'-'});
        for (gy,row) in glyph.iter().enumerate() {
            for (gx,on) in row.iter().enumerate() {
                if *on {
                    canvas.rect(x+(i as u32*12+gx as u32)*big,y+gy as u32*big,big,big,color);
                }
            }
        }
    }
}

fn row(c:&mut Canvas,y:u32,label:&str,value:&str,ink:[u8;4]) {
    glyph_text(c,16,y,label,1,SOFT);
    let x=(DETAIL_W-16).saturating_sub(value.chars().count() as u32*12);
    glyph_text(c,x,y,value,1,ink);
}

pub(super) fn detail(s:&Snapshot)->Canvas {
    let mut c=Canvas::new(DETAIL_W,DETAIL_H,BACK);
    c.rect(0,0,3,DETAIL_H,RED_RGBA);
    c.rect(3,0,DETAIL_W-3,34,TILE);
    glyph_text(&mut c,16,8,"YAO / PERFORMANCE",1,RED_RGBA);
    let values=cells(s);
    glyph_text(&mut c,16,36,&values[0].1,2,WHITE_RGBA);
    glyph_text(&mut c,16+(values[0].1.len() as u32*2+2)*12,50,"REAL FPS",1,SOFT);
    let total_low=if crate::igpu_fg::shown_multiplier()>=2 { "--" } else { &values[3].1 };
    for (i,(label,value,ink)) in [
        ("Frame time",values[4].1.as_str(),WHITE_RGBA),
        ("FG FPS",values[1].1.as_str(),RED_RGBA),
        ("TOTAL FPS",values[2].1.as_str(),WHITE_RGBA),
        ("1% LOW (TOTAL)",total_low,WHITE_RGBA),
    ].into_iter().enumerate() {
        row(&mut c,76+i as u32*20,label,value,ink);
    }
    c.rect(16,159,DETAIL_W-32,1,RULE);
    let recent=s.history_ms.len().min(((DETAIL_W-32)/3) as usize);
    let history=&s.history_ms[s.history_ms.len()-recent..];
    let mut order=history.to_vec();
    order.sort_by(f32::total_cmp);
    let median=order.get(order.len()/2).copied().unwrap_or(0.0);
    let top=order.last().copied().unwrap_or(0.0).max(33.3);
    c.rect(16,204,DETAIL_W-32,1,RULE);
    for (i,&ms) in history.iter().enumerate() {
        let bar=(ms/top*38.0).clamp(1.0,38.0) as u32;
        let x=DETAIL_W-16-(history.len()-i) as u32*3;
        c.rect(x,204-bar,2,bar,if ms>1.5*median {[255,112,116,255]} else {RED_RGBA});
    }
    for (i,(label,value,ink)) in [
        ("1% LOW (REAL)",values[3].1.clone(),WHITE_RGBA),
        ("0.1% low","--".to_owned(),SOFT),
        ("Longest",format!("{:.1} ms",s.max_ms),SOFT),
        ("CPU usage",format!("{:.0}%",s.cpu_pct),WHITE_RGBA),
        ("GPU usage","--".to_owned(),SOFT),
        ("Bottleneck","--".to_owned(),RED_RGBA),
        ("Queue busy",format!("{}%",s.gpu_pct),WHITE_RGBA),
        ("Commit",format!("{:.1} GB",s.proc_ram_gb),WHITE_RGBA),
        ("VRAM",format!("{:.1} / {:.1} GB",s.vram_used_gb,s.vram_budget_gb),WHITE_RGBA),
        ("Shared",format!("{:.1} GB",s.vram_shared_gb),WHITE_RGBA),
    ].into_iter().enumerate() {
        row(&mut c,209+i as u32*20,label,&value,ink);
    }
    c.rect(16,415,DETAIL_W-32,6,RULE);
    if s.vram_budget_gb>0.0 {
        let fill=(s.vram_used_gb/s.vram_budget_gb).clamp(0.0,1.0);
        c.rect(16,415,(fill*f64::from(DETAIL_W-32)) as u32,6,RED_RGBA);
    }
    c
}

pub(super) fn loading(snap:&crate::pipeline::prep::PrepSnapshot)->Canvas {
    let (w,h)=(super::PREP_W,super::PREP_H);
    let mut c=Canvas::new(w,h,BACK);
    c.rect(0,0,w,3,RED_RGBA);
    glyph_text(&mut c,16,9,"YAO",1,RED_RGBA);
    c.rect(w-92,8,77,20,TILE);
    glyph_text(&mut c,w-90,9,"RX 500",1,RED_RGBA);
    glyph_text(&mut c,16,36,"Preparing the game",1,WHITE_RGBA);
    glyph_text(&mut c,16,66,"Startup pipeline queue",1,SOFT);
    c.rect(16,89,w-32,6,RULE);
    let done=snap.made.min(snap.total);
    if snap.total>0 {
        c.rect(16,89,(done*u64::from(w-32)/snap.total) as u32,6,RED_RGBA);
    }
    c.rect(16,109,208,67,TILE);
    c.rect(236,109,208,67,TILE);
    glyph_text(&mut c,23,115,"Shader cache",1,WHITE_RGBA);
    let (hits,misses)=crate::shader_cache::counts();
    let label=format!("{} hit / {} miss",hits.min(9999),misses.min(9999));
    glyph_text(&mut c,23,139,&label,1,RED_RGBA);
    glyph_text(&mut c,243,115,"Pipeline queue",1,WHITE_RGBA);
    let label=format!("{} / {} ready",done.min(9999),snap.total.min(9999));
    glyph_text(&mut c,243,139,&label,1,RED_RGBA);
    glyph_text(&mut c,16,183,"Preparing graphics",1,SOFT);
    c
}

const REF_H: f32 = 941.0;
const WIDTH: f32 = 557.0;
const HEIGHT: f32 = 55.0;
const RED: [u8; 3] = [255, 102, 115];
const INK: [u8; 3] = [242, 245, 248];
const LABEL: [u8; 3] = [193, 201, 212];

fn number(value: Option<f64>, decimals: usize) -> String {
    value.filter(|v| v.is_finite() && *v >= 0.0)
        .map_or_else(|| "--".into(), |v| format!("{v:.decimals$}"))
}

fn cells(s: &Snapshot) -> [(&'static str, String); 5] {
    let fg = crate::igpu_fg::shown_multiplier() >= 2;
    let total = if fg { crate::igpu_fg::display_fps() } else { Some(s.fps) };
    [
        ("REAL FPS", number(Some(s.fps), 0)),
        // Victory records total swap-chain output, not a synchronized insert rate.
        ("FG FPS", if fg { "--".into() } else { "OFF".into() }),
        ("TOTAL FPS", number(total, 0)),
        ("1% LOW", number(Some(s.low1_fps).filter(|n| *n > 0.0), 1)),
        ("FRAME TIME", format!("{} ms", number(Some(s.frame_ms), 1))),
    ]
}

pub(super) fn geometry(output: (u32, u32)) -> (u32, u32, f32) {
    let (width, height) = output;
    let k = (height as f32 / REF_H).max(0.5)
        .min(width.saturating_sub(16).max(1) as f32 / WIDTH)
        .min(height.saturating_sub(16).max(1) as f32 / HEIGHT);
    ((WIDTH*k).floor().max(1.0) as u32, (HEIGHT*k).floor().max(1.0) as u32, k)
}

pub(super) fn paint(s: &Snapshot, output: (u32, u32)) -> Canvas {
    let (w,h,k) = geometry(output);
    let mut canvas = FontCanvas::new(w,h);
    canvas.k=k;
    let rail = ((3.0*k).round().max(1.0) as usize).min(w as usize);
    for row in canvas.px.chunks_exact_mut(w as usize*4) {
        for texel in row.chunks_exact_mut(4).take(rail) {
            texel.copy_from_slice(&[RED[0],RED[1],RED[2],255]);
        }
    }
    let draw = |c: &mut FontCanvas,x:f32,y:f32,px:f32,weight,ink,text:&str| {
        c.text(x*k,y*k,px*k,weight,ink,1.0,Align::Left,text);
    };
    draw(&mut canvas,12.0,18.0,16.0,700,RED,"YAO");
    for (i,(x,(label,value))) in [66.0,157.0,238.0,338.0,427.0].into_iter().zip(cells(s)).enumerate() {
        let line=((x-9.0)*k).round() as usize;
        if line<w as usize {
            for y in ((10.0*k) as usize)..((46.0*k) as usize).min(h as usize) {
                let at=(y*w as usize+line)*4;
                canvas.px[at..at+4].copy_from_slice(&[27,32,40,230]);
            }
        }
        draw(&mut canvas,x,8.0,12.0,400,LABEL,label);
        draw(&mut canvas,x,23.0,20.0,600,if i==2 { RED } else { INK },&value);
    }
    let mut out=Canvas::new(w,h,[0;4]);
    for (dst, p) in out.rgba.iter_mut().zip(canvas.px.chunks_exact(4)) {
        let uncovered=0.84*(1.0-f32::from(p[3])/255.0);
        let alpha=f32::from(p[3])/255.0+uncovered;
        for (channel, bg) in [19.0,22.0,27.0].into_iter().enumerate() {
            dst[channel]=((f32::from(p[channel])+uncovered*bg)/alpha).round().clamp(0.0,255.0) as u8;
        }
        dst[3]=(alpha*255.0).round() as u8;
    }
    out
}

#[test]
fn compact_geometry_and_blank_readouts() {
    for (output, expected) in [((1280,720),(426,42)),((1920,1080),(639,63))] {
        let (w,h,_)=geometry(output);
        assert_eq!((w,h),expected);
    }
    assert_eq!(number(None,0),"--");
    assert_eq!(number(Some(f64::NAN),0),"--");
}
