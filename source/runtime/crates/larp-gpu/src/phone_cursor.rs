//! iFruit pointer movement is independent of the browser's screenshot cadence.
use std::time::Duration;

#[derive(Clone, Copy)]
pub(crate) struct Cursor {
    target: [f32; 2],
    drawn: [f32; 2],
}
impl Default for Cursor {
    fn default() -> Self { Self { target:[256.,220.], drawn:[256.,220.] } }
}
impl Cursor {
    pub(crate) fn push(&mut self, dx:f32,dy:f32) {
        if !dx.is_finite() || !dy.is_finite() { return }
        self.target[0]=(self.target[0]+dx).clamp(0.,511.);
        self.target[1]=(self.target[1]+dy).clamp(0.,1023.);
    }
    pub(crate) fn step(&mut self,dt:Duration)->(u16,u16) {
        let a=1.-(-dt.as_secs_f32().min(0.050)/0.014).exp();
        for i in 0..2 {
            let d=self.target[i]-self.drawn[i];
            self.drawn[i]+=if d.abs()<0.5 {d} else {d*a};
        }
        (self.drawn[0].round() as u16,self.drawn[1].round() as u16)
    }
}
/// Stick dead zone suppresses drift; cubic-ish response makes fine adjustments
/// possible while still traversing the full phone quickly. D-pad stays digital.
pub(crate) fn cursor_velocity(digital:(i32,i32),stick:(f32,f32))->(f32,f32) {
    let (x,y)=(digital.0 as f32,digital.1 as f32);
    let d=x.hypot(y);
    if d>0. {return (x*275./d,y*275./d)}
    let (x,y)=(stick.0,-stick.1);
    let mag=x.hypot(y);
    if !mag.is_finite() || mag<=0.19 {return (0.,0.)}
    let f=((mag.min(1.)-0.19)/0.81).clamp(0.,1.);
    let speed=560.*(0.22*f+0.78*f*f);
    (speed*x/mag,speed*y/mag)
}

const ARROW:[&[u8];21]=[
    b"#",b"##",b"#o#",b"#oo#",b"#ooo#",b"#oooo#",b"#ooooo#",b"#oooooo#",
    b"#ooooooo#",b"#oooooooo#",b"#ooooooooo#",b"#oooooooooo#",
    b"#ooooooooooo#",b"#oooooo######",b"#ooo#oo#",b"#oo##oo#",
    b"#o#  #oo#",b"##   #oo#",b"#     #oo#",b"      #o#",b"       ##",
];
pub(crate) fn paint_arrow(data:&mut[u8], pitch:usize,w:usize,h:usize,x:usize,y:usize) {
    if pitch<w.saturating_mul(4) || data.len()<pitch.saturating_mul(h) {return}
    for (dy,row) in ARROW.iter().enumerate().take(h.saturating_sub(y)) {
        for (dx,pixel) in row.iter().enumerate().take(w.saturating_sub(x)) {
            let color= match pixel {b'#'=>[10,12,16,255],b'o'=>[255,255,255,255],_=>continue};
            let offset=(y+dy)*pitch+(x+dx)*4;
            data[offset..offset+4].copy_from_slice(&color);
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cursor_moves_each_render_step_and_settles_at_target() {
        let mut c=Cursor::default();
        c.push(100.,-40.);
        let a=c.step(Duration::from_millis(8));
        let b=c.step(Duration::from_millis(8));
        assert!(256<a.0 && a.0<b.0 && b.0<356);
        for _ in 0..8 { c.step(Duration::from_millis(16)); }
        assert_eq!(c.step(Duration::ZERO),(356,180));
    }
    #[test]
    fn stick_rejects_drift_and_correctly_points_up() {
        assert_eq!(cursor_velocity((0,0),(0.1,-0.1)),(0.,0.));
        assert_eq!(cursor_velocity((0,0),(0.,1.)),(0.,-560.));
        let slow=cursor_velocity((0,0),(0.,0.25)).1.abs();
        assert!(slow>0. && slow<20.);
        let diagonal=cursor_velocity((1,1),(0.,0.));
        assert!((diagonal.0.hypot(diagonal.1)-275.).abs()<0.01);
    }
    #[test]
    fn large_raw_movement_and_arrow_at_corner_stay_in_bounds() {
        let mut c=Cursor::default();
        c.push(10000.,10000.);
        for _ in 0..12 { c.step(Duration::from_millis(16)); }
        assert_eq!(c.step(Duration::ZERO),(511,1023));
        let mut frame=vec![9;16*16*4];
        paint_arrow(&mut frame,64,16,16,15,15);
        assert_eq!(frame[frame.len()-4..],[10,12,16,255]);
        assert!(frame[..frame.len()-4].iter().all(|p|*p==9));
    }
}
