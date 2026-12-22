//! YAO's launcher-native skin for the existing painted Settings View.
//! No actions, input paths, saved state, title options or rendering paths live here.

use super::{Canvas, Control, Font, Line, Rgb, View, mix_rgb, t};
use std::ffi::OsStr;
use std::ops::Range;
use std::sync::OnceLock;

const BG: Rgb = (0x10, 0x11, 0x14);
const PANEL: Rgb = (0x19, 0x1A, 0x1E);
const CONTROL: Rgb = (0x22, 0x22, 0x28);
const LINE: Rgb = (0x34, 0x36, 0x3D);
const BRIGHT_LINE: Rgb = (0x57, 0x53, 0x5B);
const WHITE: Rgb = (0xF4, 0xF2, 0xF0);
const MUTED: Rgb = (0xB8, 0xB7, 0xBF);
const WARNING: Rgb = (0xFB, 0xD4, 0x94);
const BODY: &str = "Segoe UI";
const HEAD: &str = "Segoe UI Semibold";
const MONO: &str = "Consolas";

#[derive(Clone, Copy)]
struct Theme {
    accent: Rgb,
    action: Rgb,
    tint: Rgb,
    hero: (Rgb, Rgb),
    line: Rgb,
}

const ORANGE: Theme = Theme {
    accent: (0xFF, 0xA6, 0x57),
    action: (0xF8, 0x85, 0x32),
    tint: (0x34, 0x26, 0x1E),
    hero: ((0x2B, 0x1F, 0x21), (0x57, 0x2A, 0x24)),
    line: (0x7F, 0x55, 0x40),
};

const NEUTRAL: Theme = Theme {
    accent: (0xCC, 0xD5, 0xE4),
    action: (0xA0, 0xAD, 0xC1),
    tint: (0x25, 0x28, 0x30),
    hero: ((0x1E, 0x22, 0x29), (0x33, 0x3A, 0x48)),
    line: (0x58, 0x61, 0x73),
};

/// Orange is this Runtime99 build's default branding, not a hardware claim.
/// A caller explicitly supplying another family still gets the neutral skin.
fn settings_theme_for_family(family: Option<&OsStr>) -> Theme {
    match family {
        None => ORANGE,
        Some(value) if value == OsStr::new("rx6000") => ORANGE,
        Some(_) => NEUTRAL,
    }
}

fn theme() -> Theme {
    static ACTIVE: OnceLock<Theme> = OnceLock::new();
    *ACTIVE.get_or_init(|| settings_theme_for_family(std::env::var_os("YAO_UI_FAMILY").as_deref()))
}

#[derive(Clone, Copy)]
struct Fit {
    k: f32,
    x: f32,
    y: f32,
    text: f32,
}

impl Fit {
    fn for_output(w: u32, h: u32, text: f32) -> Option<Self> {
        if w < 64 || h < 36 { return None; }
        let (w, h) = (w as f32, h as f32);
        let k = (w / 1280.0).min(h / 720.0);
        Some(Self { k, x: (w - 1280.0 * k) / 2.0, y: (h - 720.0 * k) / 2.0, text })
    }

    fn px(self, x: f32) -> f32 { self.x + x * self.k }
    fn py(self, y: f32) -> f32 { self.y + y * self.k }

    fn font(self, face: &'static str, px: f32, weight: i32) -> Font {
        (face, (px * self.k * self.text).round().max(8.0) as u32, weight)
    }
}

#[derive(Clone, Copy)]
struct Boxf(f32, f32, f32, f32);

/// Semantic targets in the existing indexed action model. This module does
/// not capture a pointer or dispatch any action. A later compositor receipt
/// must map client coordinates to these exact painted pixels and reject stale
/// generations before an input route accepts these targets.
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hit {
    Tab(usize),
    Row(usize),
    Value(usize),
    Choice(usize),
    Hint(char),
}
#[allow(dead_code)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Wheel { Rows, Choices }

struct Zone {
    area: Boxf,
    radius: f32,
    target: Hit,
}

#[allow(dead_code)]
pub(super) struct HitMap {
    g: Fit,
    zones: Vec<Zone>,
    wheel: Option<(Boxf, Wheel)>,
}

impl Boxf {
    fn covers(self, x: f32, y: f32, radius: f32) -> bool {
        let Self(x0,y0,x1,y1)=self;
        if !(x>=x0 && x<x1 && y>=y0 && y<y1) { return false; }
        let r=radius.min((x1-x0).min(y1-y0)*0.5);
        let dx=x-x.clamp(x0+r,x1-r);
        let dy=y-y.clamp(y0+r,y1-r);
        dx*dx+dy*dy<=r*r
    }
}

#[allow(dead_code)]
impl HitMap {
    fn new(g: Fit) -> Self { Self { g, zones: Vec::new(), wheel: None } }
    fn add(&mut self,area: Boxf,radius: f32,target: Hit) {
        self.zones.push(Zone { area, radius, target });
    }
    fn modal(&mut self) {
        self.zones.clear();
        self.wheel=None;
    }
    fn reference(&self,x: f32,y: f32)->(f32,f32) { ((x-self.g.x)/self.g.k,(y-self.g.y)/self.g.k) }
    /// Inputs are actual painter-surface pixels, not raw desktop/window coords.
    pub(super) fn hit(&self,pixel_x: f32,pixel_y: f32) -> Option<Hit> {
        let (x,y)=self.reference(pixel_x,pixel_y);
        self.zones.iter().rev().find(|z|z.area.covers(x,y,z.radius)).map(|z|z.target)
    }
    pub(super) fn wheel(&self,pixel_x: f32,pixel_y: f32) -> Option<Wheel> {
        let (x,y)=self.reference(pixel_x,pixel_y);
        self.wheel.and_then(|(b,target)|b.covers(x,y,7.0).then_some(target))
    }
}


fn shell(c: &mut Canvas, g: Fit, b: Boxf, radius: f32, ink: Rgb, edge: Rgb) {
    card(c, g, b, radius, (ink, ink), edge, 1.0);
}

/// One clipped software pass. Interior pixels are opaque, while antialiasing
/// at the corner blends against the existing backdrop. No draw-time GPU work.
fn card(c: &mut Canvas, g: Fit, b: Boxf, radius: f32, fill: (Rgb, Rgb), edge: Rgb, thick: f32) {
    let Boxf(x0, y0, x1, y1) = b;
    let (x0, y0, x1, y1) = (g.px(x0), g.py(y0), g.px(x1), g.py(y1));
    let (w, h) = (c.w, c.h);
    let corner = (radius * g.k).min((x1 - x0).min(y1 - y0) / 2.0);
    let outline = (thick * g.k).max(0.75);
    let halfw = (x1 - x0) * 0.5;
    let halfh = (y1 - y0) * 0.5;
    let (mx, my) = (x0 + halfw, y0 + halfh);
    let left = (x0.floor() as i32).max(0);
    let right = (x1.ceil() as i32).min(w);
    let top = (y0.floor() as i32).max(0);
    let bottom = (y1.ceil() as i32).min(h);
    let shades: Vec<_> = (left..right).map(|x| {
        mix_rgb(fill.0, fill.1, ((x as f32 + 0.5 - x0) / (x1 - x0)).clamp(0.0, 1.0))
    }).collect();
    let pixels = c.px();
    for y in top..bottom {
        let qy = (y as f32 + 0.5 - my).abs() - (halfh - corner);
        for x in left..right {
            let qx = (x as f32 + 0.5 - mx).abs() - (halfw - corner);
            let d = if qx > 0.0 && qy > 0.0 { qx.hypot(qy) } else { qx.max(qy) } - corner;
            let coverage = (0.5 - d).clamp(0.0, 1.0);
            if coverage > 0.0 {
                let color = mix_rgb(shades[(x - left) as usize], edge, (d + outline + 0.5).clamp(0.0, 1.0));
                Canvas::put(pixels, w, h, x, y, color, coverage, true);
            }
        }
    }
}

fn bounded(c: &mut Canvas, g: Fit, x: f32, mid: f32, room: f32, text: &str, font: Font, ink: Rgb) {
    let fitted = c.fitted(text, font, (room * g.k).max(0.0));
    c.text(g.px(x), g.py(mid), &fitted, font, ink);
}

fn centered(c: &mut Canvas, g: Fit, b: Boxf, text: &str, font: Font, ink: Rgb) {
    let Boxf(x0,y0,x1,y1)=b;
    let fitted=c.fitted(text,font,((x1-x0-10.0)*g.k).max(0.0));
    let left = g.px((x0+x1)*0.5) - c.width(&fitted,font)*0.5;
    c.text(left,g.py((y0+y1)*0.5),&fitted,font,ink);
}

fn visible(len: usize, at: usize, capacity: usize) -> Range<usize> {
    let size = len.min(capacity);
    let start = at.min(len.saturating_sub(1)).saturating_sub(size / 2).min(len - size);
    start..start + size
}

fn tabs(c: &mut Canvas, g: Fit, v: &View, ink: Theme,hits: &mut HitMap) {
    shell(c,g,Boxf(160.0,169.0,1120.0,220.0),12.0,PANEL,LINE);
    let f = g.font(HEAD,16.0,600);
    let number = g.font(MONO,11.0,600);
    let shown = visible(v.tabs.len(),v.tab,3);
    let cell = 948.0 / shown.len().max(1) as f32;
    for (slot,i) in shown.enumerate() {
        let x=166.0+slot as f32*cell;
        let active=i==v.tab;
        let tab=Boxf(x,174.0,x+cell-4.0,215.0);
        if active {
            shell(c,g,tab,8.0,ink.tint,ink.line);
        }
        hits.add(tab,8.0,Hit::Tab(i));
        let b=Boxf(x+12.0,182.0,x+41.0,207.0);
        shell(c,g,b,6.0,CONTROL,if active { ink.line } else { BRIGHT_LINE });
        centered(c,g,b,&format!("{:02}",i+1),number,if active { ink.accent } else { MUTED });
        bounded(c,g,x+46.0,195.0,cell-62.0,&v.tabs[i],f,if active { WHITE } else { MUTED });
    }
}

fn row_value(c: &mut Canvas,g: Fit,ink: Theme,y: f32,label: &str,value: &str,control: Control,has_choices: bool,selected: bool,dim: bool,pending: bool,status: Option<&str>,hits: &mut HitMap,row: usize) {
    let b=Boxf(177.0,y,1104.0,y+62.0);
    hits.add(b,9.0,Hit::Row(row));
    let edge=if selected { ink.accent } else { LINE };
    let body=if selected { ink.tint } else { BG };
    card(c,g,b,9.0,(body,body),edge,if selected { 2.0 } else { 1.0 });
    if selected {
        let mark=Boxf(180.0,y+13.0,184.0,y+49.0);
        shell(c,g,mark,2.0,ink.action,ink.action);
    }
    bounded(c,g,198.0,y+20.0,570.0,label,g.font(HEAD,16.0,600),if dim { MUTED } else { WHITE });
    if let Some(word)=status {
        let b=Boxf(794.0,y+17.0,905.0,y+44.0);
        shell(c,g,b,14.0,CONTROL,LINE);
        centered(c,g,b,word,g.font(HEAD,13.0,600),if pending { WARNING } else { MUTED });
    }
    let value_font=g.font(HEAD,15.0,600);
    match control {
        Control::Switch(on) => {
            let b=Boxf(1020.0,y+17.0,1084.0,y+45.0);
            shell(c,g,b,14.0,if on { ink.tint } else { CONTROL },if on { ink.line } else { BRIGHT_LINE });
            if !dim { hits.add(b,14.0,Hit::Value(row)); }
            let cx=if on { 1066.0 } else { 1037.0 };
            c.disc(g.px(cx),g.py(y+31.0),10.0*g.k,if on { ink.accent } else { MUTED });
            let word=if on { t("menu.choice.on") } else { t("menu.choice.off") };
            let word=c.fitted(word,value_font,78.0*g.k);
            c.text_right(g.px(1009.0),g.py(y+31.0),&word,value_font,if dim { MUTED } else { WHITE });
        }
        Control::Choice => {
            let input=Boxf(922.0,y+11.0,1087.0,y+50.0);
            shell(c,g,input,7.0,CONTROL,if selected { ink.line } else { BRIGHT_LINE });
            if !dim { hits.add(input,7.0,Hit::Value(row)); }
            bounded(c,g,935.0,y+31.0,126.0,value,value_font,if selected { ink.accent } else if dim { MUTED } else { WHITE });
            if has_choices && !dim {
                c.line((g.px(1070.0),g.py(y+28.0)),(g.px(1075.0),g.py(y+33.0)),1.2*g.k,MUTED);
                c.line((g.px(1075.0),g.py(y+33.0)),(g.px(1080.0),g.py(y+28.0)),1.2*g.k,MUTED);
            }
        }
    }
}

fn key_name(key: char, pad: bool) -> &'static str {
    match (key,pad) {
        ('T',true)=>"LB / RB", ('T',false)=>"Q / E",
        ('Y',true)=>"Y", ('Y',false)=>"F",
        ('X',true)=>"X", ('X',false)=>"Space",
        ('A',true)=>"A", ('A',false)=>"Enter",
        (_,true)=>"B", (_,false)=>"Esc",
    }
}

/// Reads the existing footer actions, including resets. Leave each key box
/// visible if an unusually long localized label has to be shortened.
fn hints(c: &mut Canvas,g: Fit,v: &View,actions: &[(String,char)],right: f32,mid: f32,reserved: f32,hits: &mut HitMap) -> f32 {
    let key_font=g.font(HEAD,12.0,600);
    let word_font=g.font(BODY,14.0,400);
    let mut right=right;
    for (word,key_code) in actions.iter().rev() {
        let key=key_name(*key_code,v.pad);
        let key_w=(c.width(key,key_font)/g.k+16.0).max(30.0);
        let limit=((right-reserved)/actions.len().max(1) as f32+64.0).clamp(18.0,114.0);
        let word=c.fitted(word,word_font,limit*g.k);
        let w=c.width(&word,word_font)/g.k;
        bounded(c,g,right-w,mid,w+1.0,&word,word_font,MUTED);
        let x=right-w-9.0-key_w;
        let b=Boxf(x,mid-13.0,x+key_w,mid+13.0);
        shell(c,g,b,6.0,CONTROL,BRIGHT_LINE);
        hits.add(Boxf(b.0,b.1,right,b.3),6.0,Hit::Hint(*key_code));
        centered(c,g,b,key,key_font,WHITE);
        right=x-18.0;
    }
    right
}

/// Preserve actual notes, including fixed values and restart details. They
/// flow into the sheet below the rows rather than a separate side pane.
fn notes(c: &mut Canvas,g: Fit,v: &View,start: f32) {
    let f=g.font(BODY,14.0,400);
    let mut y=start;
    if let Some(message)=&v.foot_note {
        bounded(c,g,198.0,y,902.0,message,f,WARNING);
        y+=19.0;
    }
    for note in &v.notes {
        if y > 612.0 { break; }
        let (status,detail)=note.split_once('\t').unwrap_or(("",note.as_str()));
        let msg= if status.is_empty() { detail.to_owned() } else if detail.is_empty() { status.to_owned() } else { format!("{status}: {detail}") };
        for l in c.wrap(&msg,f,902.0*g.k) {
            if y > 612.0 { break; }
            bounded(c,g,198.0,y,902.0,&l,f,if status.is_empty() { MUTED } else { WARNING });
            y+=17.0;
        }
    }
}

fn modal(c: &mut Canvas,g: Fit,v: &View,ink: Theme,hits: &mut HitMap) {
    if v.ask_reset {
        hits.modal();
        let b=Boxf(323.0,206.0,957.0,507.0);
        shell(c,g,b,12.0,PANEL,ink.line);
        bounded(c,g,351.0,249.0,568.0,&v.words.reset_title,g.font(HEAD,28.0,600),WHITE);
        let f=g.font(BODY,17.0,400);
        for (i,line) in c.wrap(&v.words.reset_text,f,565.0*g.k).iter().take(5).enumerate() {
            bounded(c,g,351.0,308.0+25.0*i as f32,565.0,line,f,MUTED);
        }
        let buttons=[(v.words.yes.clone(),'A'),(v.words.no.clone(),'B')];
        hints(c,g,v,&buttons,924.0,468.0,350.0,hits);
    } else if let Some(choice)=v.choosing {
        hits.modal();
        let b=Boxf(625.0,260.0,1104.0,625.0);
        shell(c,g,b,12.0,PANEL,ink.line);
        bounded(c,g,649.0,291.0,426.0,&v.help_title,g.font(HEAD,22.0,600),WHITE);
        bounded(c,g,650.0,324.0,310.0,&v.words.options,g.font(BODY,14.0,400),MUTED);
        let shown=visible(v.options.len(),choice,5);
        if !shown.is_empty() {
            hits.wheel=Some((Boxf(644.0,342.0,1085.0,337.0+shown.len() as f32*42.0),Wheel::Choices));
        }
        for (n,i) in shown.enumerate() {
            let y=342.0+n as f32*42.0;
            let picked=i==choice;
            let (value,current)=&v.options[i];
            let option=Boxf(644.0,y,1085.0,y+37.0);
            shell(c,g,option,7.0,if picked { ink.tint } else { BG },if picked { ink.accent } else { LINE });
            hits.add(option,7.0,Hit::Choice(i));
            if *current {
                c.disc(g.px(656.0),g.py(y+18.0),3.0*g.k,ink.accent);
            }
            bounded(c,g,669.0,y+18.0,398.0,value,g.font(HEAD,15.0,600),if picked { WHITE } else { MUTED });
        }
        let select=&v.words.buttons[3..5];
        hints(c,g,v,select,1067.0,590.0,648.0,hits);
    }
}

pub(super) fn paint(v: &View,w: u32,h: u32) -> Option<(u32,u32,Vec<[u8;4]>)> {
    let (w,h,pixels,_)=paint_with_hits(v,w,h)?;
    Some((w,h,pixels))
}

type PaintedWithHits = (u32,u32,Vec<[u8;4]>,HitMap);

// The caller attaches this map to the painted revision. Hit targets only
// become eligible with a matching native presentation and viewport receipt.
pub(super) fn paint_with_hits(v: &View,w: u32,h: u32) -> Option<PaintedWithHits> {
    let g=Fit::for_output(w,h,v.text)?;
    let mut hits=HitMap::new(g);
    let mut c=Canvas::new(w,h,v.chinese)?;
    let ink=theme();
    let alpha=(255.0*(1.0-f32::from(v.see.min(100))/100.0)).round().clamp(1.0,255.0) as u8;
    for p in c.px().chunks_exact_mut(4) { p.copy_from_slice(&[BG.2,BG.1,BG.0,alpha]); }
    card(&mut c,g,Boxf(160.0,50.0,1120.0,157.0),12.0,ink.hero,ink.line,1.0);
    shell(&mut c,g,Boxf(173.0,70.0,177.0,134.0),2.0,ink.accent,ink.accent);
    bounded(&mut c,g,184.0,70.0,288.0,"IN-GAME CONFIGURATION",g.font(MONO,12.0,600),ink.accent);
    bounded(&mut c,g,183.0,112.0,759.0,&v.title,g.font(HEAD,39.0,700),WHITE);
    let badge=Boxf(988.0,92.0,1094.0,122.0);
    shell(&mut c,g,badge,15.0,ink.tint,ink.line);
    centered(&mut c,g,badge,"IN-GAME",g.font(HEAD,13.0,600),ink.accent);
    tabs(&mut c,g,v,ink,&mut hits);
    shell(&mut c,g,Boxf(160.0,233.0,1120.0,623.0),12.0,PANEL,LINE);

    let section=v.lines.iter().take(v.picked.saturating_add(1)).filter_map(|l| match l {
        Line::Heading(title)=>Some(title.as_str()), _=>None,
    }).last().unwrap_or(v.title.as_str());
    bounded(&mut c,g,183.0,265.0,818.0,section,g.font(HEAD,22.0,600),WHITE);
    if let Some(tab)=v.tabs.get(v.tab) {
        bounded(&mut c,g,183.0,292.0,818.0,tab,g.font(BODY,14.0,400),MUTED);
    }

    let rows: Vec<_>=v.lines.iter().enumerate().filter(|(_,l)|matches!(l,Line::Row { .. })).collect();
    let picked=rows.iter().position(|(i,_)|*i==v.picked).unwrap_or(0);
    let note_count=v.notes.len()+usize::from(v.foot_note.is_some());
    let cap=if note_count>=4 { 2 } else if note_count>1 { 3 } else { 4 };
    let shown=visible(rows.len(),picked,cap);
    let visible_count=shown.len();
    if visible_count!=0 {
        hits.wheel=Some((Boxf(177.0,312.0,1104.0,303.0+71.0*visible_count as f32),Wheel::Rows));
    }
    for (n, at) in shown.enumerate() {
        let (_,line)=rows[at];
        let Line::Row { label,value,values,control,dim,pending }=line else { continue };
        let selected=at==picked;
        let y=312.0+71.0*n as f32;
        let selected_status=v.notes.iter().find_map(|note| {
            note.split_once('\t').and_then(|(status,_)| (!status.is_empty()).then_some(status))
        });
        let status=if *pending { Some(t("menu.when.start")) } else if selected { selected_status } else { None };
        row_value(&mut c,g,ink,y,label,value,*control,values.len()>1,selected,*dim,*pending,status,&mut hits,at);
        if selected {
            bounded(&mut c,g,198.0,y+45.0,581.0,&v.help_text,g.font(BODY,14.0,400),MUTED);
        }
    }
    if note_count==0 {
        let page = if rows.is_empty() { String::new() } else { format!("{} / {}",picked+1,rows.len()) };
        bounded(&mut c,g,183.0,603.0,150.0,&page,g.font(BODY,13.0,400),MUTED);
    } else {
        notes(&mut c,g,v,318.0+71.0*visible_count as f32);
    }

    shell(&mut c,g,Boxf(160.0,636.0,1120.0,681.0),10.0,PANEL,LINE);
    hints(&mut c,g,v,&v.words.buttons,1092.0,659.0,165.0,&mut hits);
    modal(&mut c,g,v,ink,&mut hits);
    Some((w,h,c.finish(),hits))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn runtime99_brand_is_orange_by_default_without_inventing_a_hardware_label() {
        assert_eq!(settings_theme_for_family(None).accent, ORANGE.accent);
        assert_eq!(settings_theme_for_family(Some(OsStr::new("rx6000"))).accent, ORANGE.accent);
        assert_eq!(settings_theme_for_family(Some(OsStr::new("rx500"))).accent, NEUTRAL.accent);
    }

    #[test]
    fn modal_and_tab_window_keep_focus_visible_without_paging_state() {
        assert_eq!(visible(0,99,3),0..0);
        for (count,cap) in [(4,3),(13,3),(12,4),(48,5)] {
            for at in 0..count {
                let r=visible(count,at,cap);
                assert!(r.contains(&at));
                assert_eq!(r.len(),cap);
                assert!(r.end<=count);
            }
        }
    }
}
