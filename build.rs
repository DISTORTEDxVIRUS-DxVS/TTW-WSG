fn main() {
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    let res = out.join("setup.res");
    let rc = out.join("setup.rc");
    std::fs::write(
        &rc,
        r#"1 ICON "assets\\star.ico"
1 VERSIONINFO
 FILEVERSION 2,5,0,0
 PRODUCTVERSION 2,5,0,0
 BEGIN
 BLOCK "StringFileInfo" BEGIN
 BLOCK "040904b0" BEGIN
 VALUE "FileDescription", "TTW WSG Offline Setup"
 VALUE "FileVersion", "2.5.0"
 VALUE "ProductName", "TTW WSG"
 VALUE "ProductVersion", "2.5.0"
 END
 END
 BLOCK "VarFileInfo" BEGIN
 VALUE "Translation", 0x409, 1200
 END
 END"#,
    )
    .unwrap();
    assert!(std::process::Command::new("rc.exe")
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg(&rc)
        .status()
        .unwrap()
        .success());
    println!("cargo:rustc-link-arg={}", res.display());
    println!("cargo:rustc-env=SLINT_EMBED_RESOURCES=true");
}

