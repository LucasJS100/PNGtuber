// Embute o ícone no .exe quando compila para Windows.
// - Toolchain GNU (MinGW): usa o windres.
// - Toolchain MSVC (padrão do rustup no Windows): usa o rc.exe do Windows SDK, se estiver no PATH.
// Sem nenhum dos dois o programa compila normalmente, só fica sem ícone.
fn main() {
    println!("cargo:rerun-if-changed=icon.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let run = |cmd: &str, args: &[&std::ffi::OsStr]| std::process::Command::new(cmd).args(args).status().map(|s| s.success()).unwrap_or(false);
    let ok = if std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        let res = out_dir.join("icon.res");
        let fo = format!("/fo{}", res.display());
        let ok = run("rc", &["/nologo".as_ref(), fo.as_ref(), "icon.rc".as_ref()]);
        if ok {
            println!("cargo:rustc-link-arg-bins={}", res.display());
        }
        ok
    } else {
        let obj = out_dir.join("icon.o");
        let windres = std::env::var("WINDRES").unwrap_or_else(|_| {
            if cfg!(windows) { "windres".into() } else { "x86_64-w64-mingw32-windres".into() }
        });
        let ok = run(&windres, &["icon.rc".as_ref(), "-O".as_ref(), "coff".as_ref(), "-o".as_ref(), obj.as_os_str()]);
        if ok {
            println!("cargo:rustc-link-arg-bins={}", obj.display());
        }
        ok
    };
    if !ok {
        println!("cargo:warning=ferramenta de recursos (rc/windres) não encontrada; o .exe fica sem ícone");
    }
}
