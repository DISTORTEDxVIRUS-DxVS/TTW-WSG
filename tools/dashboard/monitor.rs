use std::{env, fs::File, io::{self,Read,Seek,SeekFrom,Write}, path::Path, thread, time::{Duration,Instant}};
const REFRESH:u64=5;
#[link(name="kernel32")]
unsafe extern "system" {
    fn OpenProcess(access:u32,inherit:i32,id:u32)->isize;
    fn WaitForSingleObject(h:isize,ms:u32)->u32;
    fn CloseHandle(h:isize)->i32;
}
fn last(path:&str)->Option<String>{
    let mut f=File::open(path).ok()?;
    let len=f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(16384))).ok()?;
    let mut data=Vec::new();
    f.take(16384).read_to_end(&mut data).ok()?;
    String::from_utf8_lossy(&data).lines().rev().find(|s|!s.trim().is_empty())
      .map(|s|s.trim().trim_start_matches('\u{feff}').to_string())
}
fn clean(s:&str)->String {
    s.chars().filter(|c| !c.is_control()).take(240).collect()
}
fn progress(done:u64,total:u64,unit:&str)->String {
    if total==0 {return if done==0 {String::new()} else {format!("{done} {unit}")}}
    let fraction=(done as f64/total as f64).min(1.);
    let bars=(40.*fraction) as usize;
    format!("[{}{}] {:5.1}%   {done} / {total} {unit}","=".repeat(bars)," ".repeat(40-bars),100.*fraction)
}
fn main(){
    let a:Vec<_>=env::args().collect();
    let (mode,path,name)=(&a[1],&a[2],&a[3]);
    let id=a[4].parse::<u32>().unwrap_or(0);
    let owner=if id==0 {0} else {unsafe{OpenProcess(0x100000,0,id)}};
    let start=Instant::now();
    let mut state=String::from("RUNNING");
    let mut info=String::from("Waiting for first update");
    let mut bar=String::new();
    let mut extra=String::new();
    loop {
        if let Some(line)=last(path){
            let v:Vec<_>=line.split('|').collect();
            let n=|i:usize|v.get(i).and_then(|s|s.parse::<u64>().ok()).unwrap_or(0);
            match mode.as_str(){
                "task" if v.len()==6=>{
                    state=v[0].into();
                    bar=progress(n(1),n(2),v[3]);
                    info=v[4].into();
                    extra=last(v[5]).unwrap_or_default();
                },
                "cleanup" if v.len()==7=>{
                    state=v[0].into();info=v[6].into();
                    bar=progress(n(1),n(2),"files");
                    extra=format!("{:.2} / {:.2} GiB removed    {:.2} GiB free",n(3) as f64/1073741824.,n(4) as f64/1073741824.,n(5) as f64/1073741824.);
                },
                "log"=>{
                    info=line.clone();
                    if let Some(s)=["DONE","FAILED","PAUSED"].iter().find(|s|line.starts_with(**s)){state=s.to_string();}
                },
                _=>{}
            }
        }
        if mode=="audit"{
            let live=Path::new(path);
            let mut entries=vec![live.join("activity.log"),live.join("build280.log")];
            if let Ok(d)=live.join("../Runs").read_dir(){
                if let Some(p)=d.flatten().filter(|e|e.file_name().to_string_lossy().contains("-Audit-")).map(|e|e.path().join("status280.txt")).filter(|p|p.is_file()).max(){entries.push(p);}
            }
            let msgs:Vec<_>=entries.iter().filter_map(|p|last(&p.to_string_lossy())).collect();
            extra=msgs.join("  /  ");
        }
        let end=matches!(state.as_str(),"DONE"|"FAILED"|"PAUSED"|"STOPPED");
        if !end && id!=0 && (owner==0 || unsafe{WaitForSingleObject(owner,0)}!=258){
            state="STOPPED".into();info="Task ended without a completion record. Check the log.".into();
        }
        let seconds=start.elapsed().as_secs();
        let frame=format!("{}\t{}\t{:02}:{:02}:{:02}\t{}\t{}\t{}\t{}s\n",
            clean(name),clean(&state),seconds/3600,seconds/60%60,seconds%60,
            clean(&bar),clean(&info),clean(&extra),REFRESH);
        let mut out=io::stdout().lock();
        if out.write_all(frame.as_bytes()).and_then(|_|out.flush()).is_err()||end||state=="STOPPED"{break}
        drop(out);
        thread::sleep(Duration::from_secs(REFRESH));
    }
    if owner!=0 {unsafe{CloseHandle(owner);}}
}
