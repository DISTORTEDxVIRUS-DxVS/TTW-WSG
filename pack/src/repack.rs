use super::*;
use std::collections::{BTreeMap, HashMap};
fn chunked(data: &[u8], min: usize) -> (Vec<u8>, usize) {
    let gear: [u64; 256] = std::array::from_fn(|i| {
        let x = (i as u64 + 1).wrapping_mul(0x9e3779b97f4a7c15);
        (x ^ (x >> 33)).wrapping_mul(0xbf58476d1ce4e5b9)
    });
    let mut chunks = vec![];
    let mut refs = vec![];
    let mut seen = HashMap::new();
    let mut p = 0;
    let mut saved = 0;
    while p < data.len() {
        let mut end = (p + min).min(data.len());
        let mut rolling = 0u64;
        while end < data.len() && end - p < min * 16 {
            rolling = (rolling << 1).wrapping_add(gear[data[end] as usize]);
            end += 1;
            if rolling & ((min * 4 - 1) as u64) == 0 {
                break;
            }
        }
        let b = &data[p..end];
        let h = Sha256::digest(b);
        let id = *seen.entry(h).or_insert(chunks.len());
        if id == chunks.len() {
            let sig = b
                .iter()
                .take(24)
                .fold(0u64, |s, v| s.rotate_left(3) ^ (*v as u64));
            chunks.push((sig, id, b))
        } else {
            assert_eq!(chunks[id].2, b);
            saved += b.len()
        }
        refs.push(id);
        p = end;
    }
    if saved <= refs.len() * 8 + 4096 {
        return (vec![], 0);
    }
    chunks.sort_by_key(|x| x.0);
    let mut buf = vec![0; refs.len() * 8];
    let mut map = vec![(0, 0); chunks.len()];
    for (_, id, b) in chunks {
        map[id] = (buf.len() as u32, b.len() as u32);
        buf.extend(b)
    }
    for (i, id) in refs.into_iter().enumerate() {
        let (a, b) = map[id];
        buf[i * 8..i * 8 + 4].copy_from_slice(&a.to_le_bytes());
        buf[i * 8 + 4..i * 8 + 8].copy_from_slice(&b.to_le_bytes())
    }
    (buf, saved)
}
fn load(id: usize) -> Result<Index> {
    Ok(serde_json::from_slice(&zstd::bulk::decompress(
        &fs::read(format!("raw/{id}.idx"))?,
        128 << 20,
    )?)?)
}
fn read_at(id: usize, start: u64, len: usize) -> Result<Vec<u8>> {
    let mut f = File::open(format!("raw/{id}.bin"))?;
    f.seek(SeekFrom::Start(start))?;
    let mut data = vec![0; len];
    f.read_exact(&mut data)?;
    Ok(data)
}
fn format_id(g: &Group) -> String {
    Path::new(&g.4[0].0)
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_ascii_lowercase()
}
fn train(id: usize, idx: &Index) -> Result<Vec<u8>> {
    let mut buckets = BTreeMap::<String, Vec<&Group>>::new();
    for g in &idx.groups {
        if g.1 >= 256 {
            buckets.entry(format_id(g)).or_default().push(g)
        }
    }
    let mut samples = vec![];
    for (_, bucket) in buckets {
        for g in bucket.iter().step_by((bucket.len() / 384).max(1)).take(384) {
            samples.push(read_at(id, g.0, g.1.min(8192) as usize)?);
            if samples.len() >= 2048 {
                break;
            }
        }
        if samples.len() >= 2048 {
            break;
        }
    }
    if samples.len() < 32 {
        return Ok(vec![]);
    }
    Ok(zstd::dict::from_samples(&samples, 65536).unwrap_or_default())
}
pub fn build(id: usize, base: &Path) -> Result<()> {
    let n = name(id);
    let src = base.join(&n);
    let old = load(id)?;
    let out = format!("alt/{n}");
    let ix = format!("alt/{n}.idx");
    if Path::new(&ix).exists() {
        return Ok(());
    }
    let dict = train(id, &old)?;
    let mut idx = Index {
        dict,
        frames: vec![],
        groups: vec![],
    };
    let jobs = old.frames.chunks(2).collect::<Vec<_>>();
    let total = jobs.len();
    let count = std::sync::atomic::AtomicUsize::new(0);
    let tmp = |i: usize| format!("raw/{id}-{i}.z");
    println!("Optimizing {n} {total} blocks dict {}", idx.dict.len());
    let blocks = jobs
        .par_iter()
        .enumerate()
        .map(|(i, pair)| -> Result<(Frame, usize)> {
            let start = pair[0].start;
            let raw = pair.iter().map(|f| f.raw).sum();
            let data = read_at(id, start, raw)?;
            let kind_ext = old.groups.partition_point(|g| g.0 + g.1 <= start);
            let ext = old.groups.get(kind_ext).map(format_id).unwrap_or_default();
            let min = match ext.as_str() {
                "bsa" | "ogg" | "wav" | "mp3" => 16384,
                "dds" | "nif" => 4096,
                _ => 2048,
            };
            let (dedup, removed) = chunked(&data, min);
            let kind = if dedup.is_empty() { 1 } else { 2 };
            let input = if kind == 1 { &data } else { &dedup };
            let file = tmp(i);
            let mut desc = Frame {
                offset: 0,
                size: 0,
                start,
                raw,
                sha: String::new(),
                kind,
            };
            let check = |b: &[u8], d: &mut Frame| -> bool {
                d.size = b.len();
                d.sha = hash(b);
                decode(d, b, &idx.dict).is_ok_and(|x| x == data)
            };
            let valid = fs::read(&file).is_ok_and(|b| check(&b, &mut desc));
            if !valid {
                let compressed =
                    zstd::bulk::Compressor::with_dictionary(22, &idx.dict)?.compress(input)?;
                ensure!(check(&compressed, &mut desc), "failed {n} {i}");
                fs::write(file, compressed)?;
            }
            let done = count.fetch_add(1, std::sync::atomic::Ordering::Relaxed) + 1;
            if done % 32 == 0 || done == total {
                println!("{n} {done}/{total}")
            }
            Ok((desc, removed))
        })
        .collect::<Result<Vec<_>>>()?;
    let mut f = File::open(&src)?;
    let mut w = BufWriter::with_capacity(4 << 20, File::create(format!("{out}.tmp"))?);
    let mut offset = 0;
    let mut savings = 0;
    let mut changed = 0;
    for (i, (mut frame, removed)) in blocks.into_iter().enumerate() {
        let orig = jobs[i];
        let size = orig.iter().map(|x| x.size).sum::<usize>();
        if frame.size < size {
            let bytes = fs::read(tmp(i))?;
            ensure!(hash(&bytes) == frame.sha);
            w.write_all(&bytes)?;
            frame.offset = offset;
            offset += frame.size as u64;
            idx.frames.push(frame);
            savings += removed;
            changed += 1;
        } else {
            f.seek(SeekFrom::Start(orig[0].offset))?;
            for x in orig {
                let mut b = vec![0; x.size];
                f.read_exact(&mut b)?;
                ensure!(hash(&b) == x.sha);
                w.write_all(&b)?;
                let mut d = x.clone();
                d.offset = offset;
                idx.frames.push(d);
                offset += x.size as u64;
            }
        }
    }
    w.flush()?;
    drop(w);
    if changed == 0 {
        idx.dict.clear()
    }
    idx.groups = old.groups;
    let mut check = BufReader::new(File::open(format!("{out}.tmp"))?);
    let mut sha = Sha256::new();
    for frame in &idx.frames {
        let mut b = vec![0; frame.size];
        check.read_exact(&mut b)?;
        sha.update(&b);
        ensure!(decode(frame, &b, &idx.dict)? == read_at(id, frame.start, frame.raw)?);
    }
    drop(check);
    fs::rename(format!("{out}.tmp"), out)?;
    fs::write(format!("alt/{n}.sha"), format!("{:X}", sha.finalize()))?;
    fs::write(ix, zstd::bulk::compress(&serde_json::to_vec(&idx)?, 9)?)?;
    println!("Done {n} {offset} bytes, {changed} optimized blocks, {savings} repeated chunk bytes");
    for i in 0..total {
        fs::remove_file(tmp(i))?
    }
    Ok(())
}
#[test]
fn chunk_roundtrip() {
    let mut b = Vec::new();
    for i in 0..100000u32 {
        b.extend((i.wrapping_mul(1259761)).to_le_bytes())
    }
    let data = b.repeat(4);
    let (buf, saved) = chunked(&data, 4096);
    assert!(saved > 0);
    let z = zstd::bulk::compress(&buf, 1).unwrap();
    let f = Frame {
        offset: 0,
        size: z.len(),
        start: 0,
        raw: data.len(),
        sha: hash(&z),
        kind: 2,
    };
    assert_eq!(decode(&f, &z, &[]).unwrap(), data)
}
