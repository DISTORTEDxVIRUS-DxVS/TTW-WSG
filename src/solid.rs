use super::*;
type Record = (u64, String, bool, Vec<(String, Option<u64>)>);
pub fn timestamp(t: Option<u64>) -> Option<u64> {
    t.and_then(|v| {
        if v >> 63 == 1 {
            win::dos_timestamp((v >> 16) as u16, v as u16)
        } else {
            Some(v)
        }
    })
}
fn create(path: &Path) -> Result<File> {
    fs::create_dir_all(path.parent().context("Invalid destination")?)?;
    match File::create_new(path) {
        Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
            fs::remove_file(path)?;
            Ok(File::create_new(path)?)
        }
        v => Ok(v?),
    }
}
pub fn decode(
    input: impl Read,
    dest: &Path,
    data: bool,
    filter: Option<&Table>,
    writer: &mut pipeline::Output,
) -> Result<Table> {
    let mut decoder = zstd::Decoder::new(input)?;
    decoder.window_log_max(25)?;
    let mut r = BufReader::with_capacity(1048576, decoder);
    let mut magic = [0; 8];
    r.read_exact(&mut magic)?;
    ensure!(&magic == b"WSG230\r\n", "Wrong archive version");
    let mut table = Table::new();
    let mut header = Vec::new();
    loop {
        if STOP.load(Relaxed) {
            bail!("Paused")
        }
        let mut n = [0; 4];
        r.read_exact(&mut n)?;
        let n = u32::from_le_bytes(n) as usize;
        if n == 0 {
            break;
        }
        ensure!(n < 16 << 20, "Invalid record");
        header.resize(n, 0);
        r.read_exact(&mut header)?;
        let (len, sha, dir, names): Record = serde_json::from_slice(&header)?;
        ensure!(
            !names.is_empty() && sha.len() == 64 && (!dir || len == 0),
            "Malformed record"
        );
        let mut take = (&mut r).take(len);
        let mut first: Option<PathBuf> = None;
        let mut flushed = false;
        for (name, t) in names {
            let key = clean(Path::new(&name))?;
            ensure!(
                key == name
                    && !key.to_lowercase().starts_with(".wsg-")
                    && (!data || key == "Data" || key.starts_with("Data\\")),
                "Unexpected path {key}"
            );
            if filter.is_some_and(|f| !f.contains_key(&key)) {
                continue;
            }
            let path = dest.join(&key);
            if dir {
                fs::create_dir_all(path)?;
                continue;
            }
            ensure!(!table.contains_key(&key), "Repeated path {key}");
            let file = create(&path).with_context(|| key.clone())?;
            let actual = if let Some(base) = &first {
                if !flushed {
                    writer.flush_queue()?;
                    flushed = true
                }
                let mut source = File::open(base)?;
                writer.copy(file, &mut source, timestamp(t), true)?
            } else {
                first = Some(path);
                writer.copy(file, &mut take, timestamp(t), true)?
            };
            ensure!(actual == sha, "File checksum failed for {key}");
            table.insert(key, actual);
        }
        if first.is_none() {
            io::copy(&mut take, &mut io::sink())?;
        }
        ensure!(take.limit() == 0, "Incomplete file");
    }
    ensure!(r.read(&mut [0])? == 0, "Unexpected trailing data");
    Ok(table)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn sample(p: &Path, paths: &[&str], content: &[u8], hash: &str) -> Result<()> {
        let header = serde_json::to_vec(&(
            content.len(),
            hash,
            false,
            paths
                .iter()
                .map(|s| (s, Some(1234567890u64)))
                .collect::<Vec<_>>(),
        ))?;
        let mut w = File::create(p)?;
        let mut raw = b"WSG230\r\n".to_vec();
        raw.extend((header.len() as u32).to_le_bytes());
        raw.extend(header);
        raw.extend(content);
        raw.extend([0; 4]);
        for block in raw.chunks(73) {
            w.write_all(&zstd::bulk::compress(block, 1)?)?;
        }
        Ok(())
    }
    #[test]
    fn solid_streams() -> Result<()> {
        let dir = std::env::temp_dir().join(format!("solid-{}", std::process::id()));
        fs::create_dir(&dir)?;
        let z = dir.join(TTW);
        let dst = dir.join("out");
        let hash = format!("{:X}", Sha256::digest(b"sample"));
        sample(&z, &[r"Data\a", r"Data\b"], b"sample", &hash)?;
        let h = digest(&z)?;
        for m in [Mode::Auto, Mode::Quiet, Mode::Maximum, Mode::Balanced] {
            let table = extract_mode(&z, &dst, &h, None, m)?;
            assert_eq!(table.len(), 2);
            fs::write(dst.join("Data/a"), b"changed")?;
            assert_eq!(fs::read(dst.join("Data/b"))?, b"sample");
            fs::remove_file(dst.join("Data/b"))?;
            let want = Table::from([(r"Data\b".into(), hash.clone())]);
            assert_eq!(extract(&z, &dst, &h, Some(&want))?, want);
            assert_eq!(fs::read(dst.join("Data/a"))?, b"changed");
            assert_eq!(fs::read(dst.join("Data/b"))?, b"sample");
        }
        assert!(extract(&z, &dst, "BAD", None).is_err());
        fs::remove_dir_all(dir)?;
        Ok(())
    }
    #[test]
    fn reject_bad_records() -> Result<()> {
        let d = std::env::temp_dir().join(format!("bad-solid-{}", std::process::id()));
        fs::create_dir(&d)?;
        let p = d.join(TTW);
        for name in [r"Data\a", r"..\escape", r"other\file"] {
            sample(&p, &[name], b"wrong", &"0".repeat(64))?;
            assert!(extract(&p, &d, &digest(&p)?, None).is_err());
        }
        fs::remove_dir_all(d)?;
        Ok(())
    }
}
