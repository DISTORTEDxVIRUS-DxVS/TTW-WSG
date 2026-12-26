use super::*;
use slint::{ComponentHandle, ModelRc, SharedString, VecModel};
slint::slint! {
import { ComboBox, CheckBox } from "std-widgets.slint";
component Action inherits Rectangle {
 in property<string> label;
 in property<bool> primary;
 in property<bool> active:true;
 callback invoke();
 min-height:34px; min-width:88px;
 border-radius:4px; border-width:1px; border-color:primary?#ffc06a:#967544;
 background:pad.pressed?#b8833f:pad.has-hover?(primary?#ffcf87:#524129):(primary?#f4ae51:#29251f);
 opacity:active?1:0.48;
 Text {text:parent.label; color:parent.primary?#20190f:#ffcb82;font-weight:650;font-size:14px;horizontal-alignment:center;vertical-alignment:center;}
 pad:=TouchArea{enabled:parent.active;clicked=>{parent.invoke();}}
}
component Location inherits VerticalLayout{
 in property<string> label;
 in-out property<string> value;
 in property<bool> active;
 callback pick();
 spacing:4px;
 Text{text:parent.label;font-size:12px;color:#d8b884;font-weight:600;}
 HorizontalLayout{spacing:8px;
 Rectangle{background:#121716;border-color:edit.has-focus?#f9ba5b:#534b39;border-width:1px;border-radius:4px;horizontal-stretch:1;
 edit:=TextInput{x:10px;width:parent.width - 20px;height:parent.height;text<=>root.value;single-line:true;vertical-alignment:center;color:#ffebca;font-size:14px;enabled:root.active;}}
 Action{label:"Browse";active:root.active;invoke=>{root.pick();}}
 }
}
export component AppWindow inherits Window{ in property<image> background-art;
 title:"TTW WSG   /   Offline Setup   •   2.7.0";
 background:#1d211f;preferred-width:960px;preferred-height:824px;min-width:870px;min-height:660px;
 in property<string> resource-info;
in property<string> file-info;
in property<float> phase;
in property<float> extracted;
in property<float> checked-share;
in property<bool> installing;
in property<[float]> graph;
out property<bool> deep:verifybox.checked;
in-out property<string> source;
 in-out property<string> mo;
 in-out property<string> game;
 in-out property<string> bundle;
 in-out property<string> status:"Choose two new destination folders. Full Repair hashes all files. Quick Repair trusts unchanged file metadata.";
 in-out property<string> time:"READY";
 in-out property<float> progress;
 in-out property<bool> busy;
 in property<[string]> modes;
 out property<string> mode:res.current-value;
 out property<bool> windowed:win.checked;
 out property<int> jobs:threads.current-index;
 callback browse(int);callback start(int);callback pause();callback refresh(bool);callback launch(bool);callback tools(int);pure callback space(string)->string;
 out property<bool> salvo:variant-picker.current-index == 1;
 out property<bool> cache:cachebox.checked;
 HorizontalLayout{
 Rectangle{width:198px;clip:true;
 Image{source:root.background-art;image-fit:cover;}
 Rectangle{background:@linear-gradient(180deg,#171c19aa,#16191500 36%,#11171333 60%,#111713ff);}
 Text{x:20px;y:26px;text:"MOJAVE   /   2281";font-size:13px;font-weight:700;color:#ffe2a6;}
 VerticalLayout{padding:20px;spacing:4px;
 Rectangle{vertical-stretch:1;}
 Text{text:"TTW";font-size:50px;font-weight:900;color:#ffcb79;}
 Text{text:"WSG";font-size:50px;font-weight:900;color:#ffcb79;}
 Text{text:"OFFLINE    /    2.7.0";font-size:13px;color:#ffdfa2;font-weight:700;}
 }}
 VerticalLayout{padding:14px;spacing:5px;horizontal-stretch:4;
 HorizontalLayout{spacing:7px;
 Text{text:"Deployment";font-weight:750;font-size:26px;color:#ffdb9d;horizontal-stretch:1;}
 Action{label:"Hardware";min-width:94px;active:!root.busy;invoke=>{root.tools(0);}}
 Action{label:"Shortcut";active:!root.busy;invoke=>{root.tools(1);}}
 Action{label:"Launcher";active:!root.busy;invoke=>{root.launch(true);}}
 Action{label:"Open MO2";primary:true;min-width:100px;active:!root.busy;invoke=>{root.launch(false);}}}
 HorizontalLayout{spacing:8px;
 Text{text:"PROFILE";color:#d8b884;font-weight:600;vertical-alignment:center;}
 variant-picker:=ComboBox{model:["Original WSG","SALVO 2"];enabled:!root.busy;current-index:0;min-width:158px;}
 Text{text:root.salvo ? "Installs both profiles • opens SALVO 2" : "Standard textures • opens WSG";font-size:12px;color:#ffdfa2;vertical-alignment:center;horizontal-stretch:1;overflow:elide;}}
 Location{label:"CLEAN FALLOUT NEW VEGAS";value<=>root.source;active:!root.busy;pick=>{root.browse(0);}}
 Location{label:"OFFLINE ARCHIVES";value<=>root.bundle;active:!root.busy;pick=>{root.browse(1);}}
 Location{label:(root.salvo ? "PORTABLE MOD ORGANIZER 2   /   146 GiB" : "PORTABLE MOD ORGANIZER 2   /   95 GiB") + root.space(root.mo);value<=>root.mo;active:!root.busy;pick=>{root.browse(2);}}
 Location{label:"DEPLOYED GAME   /   25 GiB" + root.space(root.game);value<=>root.game;active:!root.busy;pick=>{root.browse(3);}}
 HorizontalLayout{spacing:10px;
 res:=ComboBox{model:root.modes;current-index:0;enabled:!root.busy;}
 win:=CheckBox{text:"Windowed";enabled:!root.busy;toggled=>{root.refresh(self.checked);res.current-index=0;}}
 threads:=ComboBox{model:["Auto","Quiet","Balanced","Maximum"];enabled:!root.busy;current-index:0;}}
 HorizontalLayout{spacing:8px;
 cachebox:=CheckBox{text:"Smart TTW cache (up to 16 GiB)";enabled:!root.busy;}
 Action{label:"Health check";min-width:108px;active:!root.busy;invoke=>{root.start(5);}}
 Action{label:"Repair mods";min-width:106px;active:!root.busy;invoke=>{root.start(3);}}
 Action{label:"Reset config";min-width:105px;active:!root.busy;invoke=>{root.start(4);}}}
 Rectangle{height:1px;background:#524939;}
 HorizontalLayout{spacing:6px;
 verifybox:=CheckBox{text:"Verify after install";enabled:!root.busy;}
 Action{label:"Verify files";min-width:104px;active:!root.busy;invoke=>{root.start(7);}}
 Action{label:"Update mods";min-width:110px;active:!root.busy;invoke=>{root.start(6);}}}
 Text{text:root.time;color:#ffbb60;font-size:14px;font-weight:600;}
 Rectangle{height:10px;background:#0f1311;border-radius:5px;
 Rectangle{x:0px;y:0px;height:parent.height;width:parent.width * root.progress;background:#ffbc5b;border-radius:5px;}}
 HorizontalLayout{height:30px;spacing:10px;
 Text{text:root.resource-info;color:#ffdb9d;font-size:12px;vertical-alignment:center;horizontal-stretch:1;}
 Rectangle{width:192px;background:#121716;
 for v[i] in root.graph: Rectangle{x:i * 4px;y:parent.height - self.height;height:parent.height * v;width:3px;background:#ffca73;}
 }}
 HorizontalLayout{height:16px;spacing:6px;
 visible:root.installing;
 Text{text:"Extract";font-size:12px;color:#ffe2a6;}
 Rectangle{background:#101614;horizontal-stretch:1;Rectangle{x:0px;height:parent.height;width:parent.width * root.extracted;background:#ce9048;}}
 Text{text:"SHA-256";font-size:12px;color:#ffe2a6;}
 Rectangle{background:#101614;horizontal-stretch:1;Rectangle{x:0px;height:parent.height;width:parent.width * root.checked-share;background:#89b9a2;}}}
 Rectangle{height:4px;background:#101614;Rectangle{width:parent.width * root.phase;height:parent.height;background:#89b9a2;}}
 Text{text:root.file-info;color:#c6d9cb;font-size:12px;overflow:elide;}
 Text{text:root.status;wrap:word-wrap;color:#e6ddc7;font-size:14px;min-height:44px;vertical-stretch:1;overflow:elide;}
 HorizontalLayout{spacing:9px;
 Action{label:"Pause";active:root.busy;invoke=>{root.pause();}}
 Action{label:"Full Repair";active:!root.busy;horizontal-stretch:1;invoke=>{root.start(1);}}
 Action{label:"Quick Repair";min-width:104px;active:!root.busy;horizontal-stretch:1;invoke=>{root.start(2);}}
 Action{label:"Install / Resume";primary:true;active:!root.busy;horizontal-stretch:2;invoke=>{root.start(0);}}
 }
 }}
}}
fn modes(window: bool) -> ModelRc<SharedString> {
    ModelRc::new(VecModel::from(
        win::modes(window)
            .into_iter()
            .map(SharedString::from)
            .collect::<Vec<_>>(),
    ))
}
pub fn show() {
    let ui = AppWindow::new().unwrap();
    let rgb = pixels::decode(include_bytes!("../assets/mojave.rgb.zst"));
    ui.set_background_art(slint::Image::from_rgb8(slint::SharedPixelBuffer::<
        slint::Rgb8Pixel,
    >::clone_from_slice(
        &rgb,
        pixels::WIDTH as u32,
        pixels::HEIGHT as u32,
    )));
    drop(rgb);
    let here = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_owned();
    let dir = if here.join(TTW).exists() {
        here
    } else {
        ["TTW WSG v2.5.0", "TTW WSG v2.4.0"]
            .iter()
            .map(|name| here.parent().unwrap_or(&here).join(name))
            .find(|p| p.join(TTW).is_file())
            .unwrap_or(here)
    };
    ui.set_bundle(dir.display().to_string().into());
    ui.set_modes(modes(false));
    ui.on_space(|s| system::space(s.as_str()).into());
    let weak = ui.as_weak();
    thread::spawn(move || {
        if let Some(path) = system::steam() {
            let _ = weak.upgrade_in_event_loop(move |u| {
                if !u.get_busy() && u.get_source().is_empty() {
                    u.set_source(path.display().to_string().into())
                }
            });
        }
    });
    let weak = ui.as_weak();
    ui.on_tools(move |i| {
        let u = weak.unwrap();
        if i == 0 {
            let info =
                system::hardware([u.get_bundle(), u.get_mo(), u.get_game()].map(|s| s.to_string()));
            rfd::MessageDialog::new()
                .set_title("TTW WSG • Hardware")
                .set_description(info)
                .show();
        } else {
            u.set_status(
                match system::shortcut(Path::new(u.get_mo().as_str()), u.get_salvo()) {
                    Ok(_) => "Desktop shortcut created.".into(),
                    Err(e) => e.to_string().into(),
                },
            )
        }
    });
    let weak = ui.as_weak();
    ui.on_refresh(move |w| weak.unwrap().set_modes(modes(w)));
    let weak = ui.as_weak();
    ui.on_browse(move |i| {
        if let Some(mut p) = rfd::FileDialog::new()
            .set_title(if i >= 2 {
                "Choose parent folder or an installed WSG folder"
            } else {
                "Choose folder"
            })
            .pick_folder()
        {
            if i >= 2
                && !(i == 2 && p.join("WSG-deployment.txt").is_file()
                    || i == 3 && p.join("WSG-owner.txt").is_file())
            {
                p.push(if i == 2 {
                    "TTW WSG MO2"
                } else {
                    "TTW WSG Game"
                })
            }
            let s = p.display().to_string().into();
            let u = weak.unwrap();
            match i {
                0 => u.set_source(s),
                1 => u.set_bundle(s),
                2 => u.set_mo(s),
                _ => u.set_game(s),
            }
        }
    });
    let weak = ui.as_weak();
    ui.on_launch(move |launcher| {
        let u = weak.unwrap();
        let mo = PathBuf::from(u.get_mo().as_str());
        if !mo.is_absolute() || !mo.join("WSG-deployment.txt").is_file() {
            u.set_status("Select your installed v2 MO2 folder first.".into());
            return;
        }
        let mut cmd = std::process::Command::new(mo.join("ModOrganizer.exe"));
        let alt = u.get_salvo();
        if !mo.join(variant::profile(alt)).join("modlist.txt").is_file() {
            u.set_status(
                "Profile missing. Install SALVO 2 into fresh folders for both profiles.".into(),
            );
            return;
        }
        cmd.current_dir(mo).arg("--profile").arg(variant::name(alt));
        if launcher {
            cmd.arg("moshortcut://:Fallout Launcher");
        }
        if let Err(e) = cmd.spawn() {
            u.set_status(e.to_string().into())
        }
    });
    ui.on_pause(|| STOP.store(true, Relaxed));
    let timer = slint::Timer::default();
    let weak = ui.as_weak();
    ui.on_start(move |fix| {
        let u = weak.unwrap();
        if u.get_busy() {
            return;
        }
        let paths =
            [u.get_source(), u.get_mo(), u.get_game(), u.get_bundle()].map(|v| v.to_string());
        if fix==3||fix==4||fix==6{
          let msg=if fix==6{"Apply changed bundled mod files? Conflicting local edits will stop the update."}else if fix==3{"Restore missing or edited bundled mod files to their installed versions? Extra files stay in place."}else{"Reset launcher, plugin paths and profile display settings to the installation snapshot?"};
          if rfd::MessageDialog::new().set_title("Close MO2 and the game first").set_description(format!("{msg} Local saves and replaced files will be backed up beside MO2.")).set_buttons(rfd::MessageButtons::YesNo).show()!=rfd::MessageDialogResult::Yes{return}
        }
        variant::SELECTED.store(u.get_salvo(),Relaxed);
        let ssd=u.get_cache();
indexed::DEEP.store(u.get_deep(),Relaxed);
u.set_phase(0.);u.set_file_info("".into());u.set_resource_info("".into());indexed::FILE.lock().unwrap().clear();
        let mode = u.get_mode().to_string();
        let window = u.get_windowed();
        let workers =
            [Mode::Auto, Mode::Quiet, Mode::Balanced, Mode::Maximum][u.get_jobs().max(0) as usize];
        STOP.store(false, Relaxed);
        engine::CREDIT.store(0, Relaxed);
        DONE.store(0, Relaxed);
        TOTAL.store(1, Relaxed);
        u.set_busy(true);
        u.set_progress(0.);
        u.set_status(if fix==5 {"Checking dependencies and paths…".into()}else if fix==3{"Checking installed mods…".into()}else if fix==4{"Restoring configuration…".into()}else if fix != 0 {
            "Scanning deployed files…".into()
        } else {
            "Checking folders and archives…".into()
        });
        let start = Instant::now();
        let full=fix==0 && u.get_deep();
        u.set_installing(full);u.set_extracted(0.);u.set_checked_share(0.);
        let historical=if fix==0 {system::median(&system::history_key(&paths,workers,ssd))}else{None};
        let tick = weak.clone();
        let mut rate = perf::Rate::default();let mut mon=stats::Monitor::default();
        timer.start(
            slint::TimerMode::Repeated,
            Duration::from_millis(300),
            move || {
                let u = tick.unwrap();
                if !u.get_busy() {
                    return;
                }
                let t = start.elapsed().as_secs();
                let done = DONE.load(Relaxed).saturating_add(engine::CREDIT.load(Relaxed));
                let total = TOTAL.load(Relaxed).max(1);
                let f = (done as f64 / total as f64).min(1.);
                u.set_progress((0.995 * f) as f32);
                let mut eta = rate.eta(start.elapsed().as_secs_f64(), done, total);
                if let Some(prior)=historical.filter(|v|*v>t && f<0.75 && !indexed::RECOVER.load(Relaxed) && !eta.is_empty()){
                    let left=prior-t;eta=format!("   /   ~{}:{:02} left (history)",left/60,left%60);
                }
                let phase=indexed::STEP.load(Relaxed);let steps=indexed::STEPS.load(Relaxed).max(1);
                u.set_phase((phase as f32/steps as f32).min(1.));
                let file=indexed::FILE.lock().unwrap().clone();
                let files=engine::FILES.load(Relaxed);
                let label=if full && files>0 {
                    let extracted=engine::EXTRACTED.load(Relaxed);
                    let checked=engine::CHECKED.load(Relaxed);
                    u.set_extracted((extracted as f32/files as f32).min(1.));
                    u.set_checked_share((checked as f32/files as f32).min(1.));
                    format!("{} left to extract • {} left to verify",files.saturating_sub(extracted),files.saturating_sub(checked))
                } else {format!("Stage {phase}/{steps}")};
                u.set_file_info(format!("{label}   •   {file}").into());
                if let Some(s)=mon.poll(start.elapsed().as_secs_f64(),rate.speed){
                u.set_resource_info(s.into());let max=mon.history.iter().copied().fold(1f32,f32::max);
                u.set_graph(ModelRc::new(VecModel::from(mon.history.iter().map(|x|x/max).collect::<Vec<f32>>())))}
                let speed=if engine::CREDIT.load(Relaxed)>0{String::new()}else if total>1000000{format!("   /   {:.1} MB/s",rate.speed/1000000.)}else{String::new()};
                u.set_time(
                    format!(
                        "{:.1}%   /   {:02}:{:02} elapsed{speed}{eta}",
                        99.5 * f,
                        t / 60,
                        t % 60
                    )
                    .into(),
                );
            },
        );
        let handle = weak.clone();
        thread::spawn(move || {
            let result = system::run(paths, fix, mode, window, workers,ssd, |s| {
                let _ = handle.upgrade_in_event_loop(move |u| u.set_status(s.into()));
            });
            let _ = handle.upgrade_in_event_loop(move |u| {
                u.set_busy(false);
                match result {
                    Ok(msg) => {
                        u.set_extracted(1.);u.set_checked_share(1.);u.set_progress(1.);u.set_phase(1.);u.set_file_info(format!("{} files written   •   Run report in TTW WSG / Logs",indexed::RESTORED.load(Relaxed)).into());
                        u.set_time(
                            format!("100%   /   Complete in {} s", start.elapsed().as_secs())
                                .into(),
                        );
                        let msg=if full {format!("{msg} • {} checked • {} restored",engine::CHECKED.load(Relaxed),engine::FIXED.load(Relaxed))}else{msg};
                        u.set_status(msg.into())
                    }
                    Err(e) => {
                        let msg = format!("{e:#}");
                        if STOP.load(Relaxed){u.set_time("Paused • use Install / Resume with the same paths".into());u.set_status(msg.into());return}u.set_time("Stopped".into());
                        u.set_status(msg.clone().into());
                        rfd::MessageDialog::new()
                            .set_title("TTW WSG")
                            .set_description(msg)
                            .show();
                    }
                }
            });
        });
    });
    ui.window().on_close_requested({
        let weak = ui.as_weak();
        move || {
            if weak.unwrap().get_busy() {
                STOP.store(true, Relaxed);
                slint::CloseRequestResponse::KeepWindowShown
            } else {
                slint::CloseRequestResponse::HideWindow
            }
        }
    });
    ui.run().unwrap()
}

#[cfg(test)]
#[test]
fn progress_grows_from_left() {
    use slint::platform::{
        software_renderer::{MinimalSoftwareWindow, RepaintBufferType},
        Platform, WindowAdapter,
    };
    use std::rc::Rc;
    struct Headless(Rc<MinimalSoftwareWindow>);
    impl Platform for Headless {
        fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
            Ok(self.0.clone())
        }
    }
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let ui = AppWindow::new().unwrap();
    let rgb = pixels::decode(include_bytes!("../assets/mojave.rgb.zst"));
    ui.set_background_art(slint::Image::from_rgb8(slint::SharedPixelBuffer::<
        slint::Rgb8Pixel,
    >::clone_from_slice(
        &rgb,
        pixels::WIDTH as u32,
        pixels::HEIGHT as u32,
    )));
    drop(rgb);
    ui.set_busy(true);
    ui.show().unwrap();
    for (w, h) in [(960, 722), (870, 660), (1200, 800), (1720, 696)] {
        ui.set_installing(true);
        window.set_size(slint::PhysicalSize::new(w, h));
        slint::platform::update_timers_and_animations();
        let mut full = (0, 0);
        let mut bars = [(0usize, 0usize); 2];
        for percent in [100, 0, 10, 25, 50, 75, 99] {
            ui.set_progress(percent as f32 / 100.);
            ui.set_extracted(percent as f32 / 100.);
            ui.set_checked_share(percent as f32 / 100.);
            ui.set_file_info(if percent == 50 {
                "Very long file name".repeat(15).into()
            } else {
                "File".into()
            });
            let snap = ui.window().take_snapshot().unwrap();
            for (i, (r, g, b)) in [(206, 144, 72), (137, 185, 162)].into_iter().enumerate() {
                let hit =
                    snap.as_slice()
                        .chunks_exact(w as usize)
                        .map(|line| {
                            let mut xs = line.iter().enumerate().filter_map(|(x, p)| {
                                (p.r == r && p.g == g && p.b == b).then_some(x)
                            });
                            xs.next().map_or((0, 0), |x| (x, xs.count() + 1))
                        })
                        .max_by_key(|v| v.1)
                        .unwrap();
                if percent == 100 {
                    bars[i] = hit;
                    assert!(hit.1 > 100);
                }
                if percent >= 10 {
                    assert_eq!(hit.0, bars[i].0);
                }
                assert!(hit.1.abs_diff(bars[i].1 * percent / 100) <= 2);
            }
            let row =
                snap.as_slice()
                    .chunks_exact(w as usize)
                    .map(|r| {
                        let mut xs = r.iter().enumerate().filter_map(|(x, p)| {
                            (p.r == 255 && p.g == 188 && p.b == 91).then_some(x)
                        });
                        match xs.next() {
                            Some(x) => (x, 1 + xs.count()),
                            None => (0, 0),
                        }
                    })
                    .max_by_key(|r| r.1)
                    .unwrap();
            println!("{w}x{h} {percent}% left={} fill={}", row.0, row.1);
            if percent == 100 {
                full = row;
                assert!(row.1 > 400);
            }
            if percent != 0 {
                assert_eq!(row.0, full.0);
            }
            assert!(row.1.abs_diff(full.1 * percent / 100) <= 2);
        }
    }
    ui.hide().unwrap();
}
