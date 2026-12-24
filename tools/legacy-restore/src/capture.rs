use super::*;
use std::collections::HashMap;
#[derive(Deserialize)]
struct Index {
    frames: Vec<Frame>,
    groups: Vec<(u64, u64, String, bool, Vec<(String, Option<u64>)>)>,
}
#[derive(Deserialize)]
struct Frame {
    raw: u64,
}
fn num(w: &mut impl Write, n: u64) -> Result<()> {
    w.write_all(&n.to_le_bytes())?;
    Ok(())
}
fn literal(w: &mut impl Write, b: &[u8]) -> Result<()> {
    w.write_all(&[0])?;
    num(w, b.len() as u64)?;
    w.write_all(b)?;
    Ok(())
}
fn copy(w: &mut impl Write, kind: u8, pos: u64, len: u64) -> Result<()> {
    w.write_all(&[kind])?;
    num(w, len)?;
    num(w, pos)
}
fn make_tar(src: &Path, out: &Path, hashes: &HashMap<String, (u64, u64)>) -> Result<()> {
    let mut r = BufReader::with_capacity(
        2 << 20,
        zstd::Decoder::new(BufReader::with_capacity(4 << 20, File::open(src)?))?,
    );
    let mut w = BufWriter::new(File::create(out)?);
    let mut count = 0;
    while !r.fill_buf()?.is_empty() {
        let mut h = [0; 512];
        r.read_exact(&mut h)?;
        literal(&mut w, &h)?;
        if h == [0; 512] {
            continue;
        }
        let len = u64::from_str_radix(
            std::str::from_utf8(&h[124..136])?.trim_matches(['\0', ' ']),
            8,
        )?;
        if len == 0 {
            continue;
        }
        if h[156] == 0 || h[156] == b'0' {
            let mut dig = Sha256::new();
            ensure!(io::copy(&mut (&mut r).take(len), &mut dig)? == len);
            let key = format!("{:X}", dig.finalize());
            let &(pos, n) = hashes
                .get(&key)
                .with_context(|| format!("No match for {key} {len}"))?;
            ensure!(n == len);
            copy(&mut w, 1, pos, n)?;
            count += 1;
        } else {
            ensure!(len < 16 << 20);
            let mut v = vec![0; len as usize];
            r.read_exact(&mut v)?;
            literal(&mut w, &v)?;
        }
        let mut pad = vec![0; ((512 - len % 512) % 512) as usize];
        r.read_exact(&mut pad)?;
        if !pad.is_empty() {
            literal(&mut w, &pad)?
        }
    }
    w.write_all(&[255])?;
    w.flush()?;
    println!("Tar {} members", count);
    Ok(())
}
fn word(h: &[u8], i: usize) -> usize {
    u16::from_le_bytes(h[i..i + 2].try_into().unwrap()) as usize
}
fn long(h: &[u8], i: usize) -> u64 {
    u32::from_le_bytes(h[i..i + 4].try_into().unwrap()) as u64
}
fn make_zip(src: &Path, out: &Path, paths: &HashMap<String, (u64, u64)>) -> Result<()> {
    let mut r = BufReader::with_capacity(4 << 20, File::open(src)?);
    let mut w = BufWriter::new(File::create(out)?);
    let mut count = 0;
    loop {
        let mut h = vec![0; 30];
        r.read_exact(&mut h)?;
        if &h[..4] == b"PK\x01\x02" {
            r.read_to_end(&mut h)?;
            literal(&mut w, &h)?;
            break;
        }
        ensure!(&h[..4] == b"PK\x03\x04" && word(&h, 6) & 9 == 0);
        let n = word(&h, 26);
        h.resize(30 + n + word(&h, 28), 0);
        r.read_exact(&mut h[30..])?;
        let name = String::from_utf8_lossy(&h[30..30 + n]).replace('/', "\\");
        literal(&mut w, &h)?;
        let size = long(&h, 18);
        if size == 0 {
            ensure!(long(&h, 22) == 0);
            continue;
        }
        if let Some(&(pos, len)) = paths.get(&name) {
            ensure!(len == long(&h, 22) && matches!(word(&h, 8), 0 | 8));
            copy(&mut w, if word(&h, 8) == 8 { 2 } else { 1 }, pos, len)?;
            num(&mut w, size)?;
            ensure!(io::copy(&mut (&mut r).take(size), &mut io::sink())? == size);
            count += 1;
        } else {
            ensure!(size < 16 << 20, "No match {name}");
            let mut v = vec![0; size as usize];
            r.read_exact(&mut v)?;
            literal(&mut w, &v)?;
        }
    }
    w.write_all(&[255])?;
    w.flush()?;
    println!("Zip {} members", count);
    Ok(())
}
pub fn run(base: &Path, idx: &Path, first: usize, last: usize) -> Result<()> {
    let mut hashes = HashMap::new();
    let mut paths = HashMap::new();
    let mut start = 0;
    for i in 0..18 {
        let index: Index = serde_json::from_slice(&zstd::decode_all(File::open(
            idx.join(format!("{i}.idx")),
        )?)?)?;
        for (pos, n, h, dir, names) in index.groups {
            if dir {
                continue;
            }
            hashes.insert(h, (start + pos, n));
            for (k, _) in names {
                paths.insert(k, (start + pos, n));
            }
        }
        start += index.frames.iter().map(|f| f.raw).sum::<u64>();
    }
    println!("{start} bytes {} entries", paths.len());
    for i in first..=last {
        let file = old(i);
        let dst = PathBuf::from(format!("recipes/{file}.rec"));
        if dst.exists() {
            continue;
        }
        let tmp = dst.with_extension("partial");
        println!("Reading {file}");
        if file.ends_with(".zip") {
            make_zip(&base.join(&file), &tmp, &paths)?
        } else {
            make_tar(&base.join(&file), &tmp, &hashes)?
        }
        fs::rename(tmp, dst)?;
    }
    Ok(())
}
