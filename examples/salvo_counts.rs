use anyhow::{ensure,Result};
use std::{fs,collections::BTreeSet,path::PathBuf};
#[allow(dead_code)]
#[path="../src/catalog.rs"]
mod catalog;
fn main()->Result<()> {
 let root=PathBuf::from(std::env::args_os().nth(1).unwrap());
 let line=fs::read_to_string(root.join("salvo.txt"))?;
 let v:Vec<_>=line.split_whitespace().collect();
 let index=fs::read(root.join("salvo.idx"))?;
 ensure!(catalog::hash(&index)==v[4]);
 let ix:catalog::Index=serde_json::from_slice(&zstd::bulk::decompress(&index,128<<20)?)?;
 let mut folders=BTreeSet::new();
 let(mut files,mut bytes,mut profiles)=(0usize,0u64,0usize);
 for g in &ix.groups {
 for (k,_) in &g.4 {
 if let Some(m)=k.strip_prefix("mods\\"){
 folders.insert(m.split('\\').next().unwrap());files+=1;bytes+=g.1;
 }else{ensure!(k.starts_with("profiles\\TTW 3.4 - WSG SALVO 2 Test\\"));profiles+=1;}
 }}
 ensure!(profiles==13 && files>0);
 println!("{} folders, {files} files, {bytes} bytes, {profiles} profile files",folders.len());
 fs::write("src/salvo_counts.rs",format!("pub const FOLDERS: usize = {};\npub const FILES: usize = {files};\npub const BYTES: u64 = {bytes};\n",folders.len()))?;
 Ok(())
}
