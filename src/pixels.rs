pub const WIDTH: usize = 1024;
pub const HEIGHT: usize = 1536;
pub const SIZE: usize = WIDTH * HEIGHT * 3;
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i32 + b as i32 - c as i32;
    let da = (p - a as i32).abs();
    let db = (p - b as i32).abs();
    let dc = (p - c as i32).abs();
    if da <= db && da <= dc {
        a
    } else if db <= dc {
        b
    } else {
        c
    }
}
fn pred(v: &[u8], i: usize) -> u8 {
    let stride = WIDTH * 3;
    let left = i % stride >= 3;
    let up = i >= stride;
    paeth(
        if left { v[i - 3] } else { 0 },
        if up { v[i - stride] } else { 0 },
        if left && up { v[i - stride - 3] } else { 0 },
    )
}
pub fn decode(bytes: &[u8]) -> Vec<u8> {
    let mut v = zstd::bulk::decompress(bytes, SIZE).expect("Invalid embedded image");
    assert_eq!(v.len(), SIZE);
    for i in 0..SIZE {
        v[i] = v[i].wrapping_add(pred(&v, i));
    }
    for rgb in v.chunks_exact_mut(3) {
        rgb[0] = rgb[0].wrapping_add(rgb[1]);
        rgb[2] = rgb[2].wrapping_add(rgb[1]);
    }
    v
}
#[cfg(feature = "artwork")]
pub fn encode(mut v: Vec<u8>) -> Vec<u8> {
    assert_eq!(v.len(), SIZE);
    for rgb in v.chunks_exact_mut(3) {
        rgb[0] = rgb[0].wrapping_sub(rgb[1]);
        rgb[2] = rgb[2].wrapping_sub(rgb[1]);
    }
    for i in (0..SIZE).rev() {
        v[i] = v[i].wrapping_sub(pred(&v, i));
    }
    zstd::bulk::compress(&v, 22).unwrap()
}
