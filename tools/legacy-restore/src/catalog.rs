use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
#[derive(Serialize, Deserialize, Default, Clone)]
pub struct Index {
    pub frames: Vec<Frame>,
    pub groups: Vec<Group>,
    pub dict: Vec<u8>,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Frame {
    pub offset: u64,
    pub size: usize,
    pub start: u64,
    pub raw: usize,
    pub sha: String,
    pub kind: u8,
}
#[derive(Serialize, Deserialize, Clone)]
pub struct Group(
    pub u64,
    pub u64,
    pub String,
    pub bool,
    pub Vec<(String, Option<u64>)>,
);
pub fn hash(b: &[u8]) -> String {
    format!("{:X}", Sha256::digest(b))
}
pub fn decode(block: &Frame, bytes: &[u8], dict: &[u8]) -> Result<Vec<u8>> {
    ensure!(
        bytes.len() == block.size && hash(bytes) == block.sha,
        "Corrupt block at byte {}",
        block.offset
    );
    let v = if block.kind == 0 {
        zstd::bulk::decompress(bytes, block.raw)?
    } else {
        let data = zstd::bulk::Decompressor::with_dictionary(dict)?
            .decompress(bytes, block.raw + (1 << 20))?;
        if block.kind == 1 {
            data
        } else {
            let mut out = Vec::with_capacity(block.raw);
            let mut i = 0;
            while out.len() < block.raw {
                ensure!(i + 8 <= data.len());
                let p = u32::from_le_bytes(data[i..i + 4].try_into()?) as usize;
                let n = u32::from_le_bytes(data[i + 4..i + 8].try_into()?) as usize;
                i += 8;
                ensure!(n > 0 && p + n <= data.len() && out.len() + n <= block.raw);
                out.extend_from_slice(&data[p..p + n]);
            }
            out
        }
    };
    ensure!(v.len() == block.raw);
    Ok(v)
}
