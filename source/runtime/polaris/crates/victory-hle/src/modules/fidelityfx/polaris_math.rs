// Series S host provider. Layout and sequence match YAO's FFX query handlers.
use std::sync::OnceLock;
pub(super) fn host_enabled() -> bool {
    static ACTIVE: OnceLock<bool> = OnceLock::new();
    *ACTIVE.get_or_init(|| std::env::var("YAO_POLARIS_FSR_HOST").as_deref()==Ok("1"))
}
#[repr(C)]
struct Phase { header:[u64;2], render:u32, display:u32, out:*mut i32 }
#[repr(C)]
struct Offset { header:[u64;2], index:i32, count:i32, x:*mut f32, y:*mut f32 }
const _: () = assert!(size_of::<Phase>()==32 && size_of::<Offset>()==40);
fn halton(mut index:u32, base:u32)->f32 {
    let (mut value,mut weight)=(0.,1.);
    while index>0 { weight/=base as f32; value+=(index%base) as f32*weight; index/=base; }
    value-0.5
}
pub(super) unsafe fn jitter_query(ptr:*const u8,kind:u64)->u32 {
    if kind==0x1_0004 {
        let q=unsafe{ptr.cast::<Phase>().read_unaligned()};
        if q.out.is_null(){return 6;}
        let ratio=if q.render==0 || q.display==0 {1.5} else {q.display as f32/q.render as f32};
        unsafe { q.out.write_unaligned(((8.*ratio.powi(2)) as i32).clamp(1,256)); }
    } else {
        let q=unsafe{ptr.cast::<Offset>().read_unaligned()};
        if q.x.is_null() || q.y.is_null() || q.count<=0 {return 6;}
        let n=q.index.rem_euclid(q.count) as u32+1;
        unsafe {q.x.write_unaligned(halton(n,2)); q.y.write_unaligned(halton(n,3));}
    }
    0
}
#[test]
fn profiles() {
    for (w,expected) in [(1280,18),(1114,23),(960,32),(0,18)] {
        let mut count=0;
        let q=Phase{header:[0;2],render:w,display:1920,out:&mut count};
        assert_eq!(unsafe{jitter_query((&raw const q).cast(),0x10004)},0);
        assert_eq!(count,expected);
        for index in -1..count+1 {
            let (mut x,mut y)=(2.,2.);
            let o=Offset{header:[0;2],index,count,x:&mut x,y:&mut y};
            assert_eq!(unsafe{jitter_query((&raw const o).cast(),0x10005)},0);
            assert!(x.abs()<=0.5 && y.abs()<=0.5);
        }
    }
}
