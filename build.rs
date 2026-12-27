use std::{env, path::PathBuf, process::Command};

use image::{
    ExtendedColorType,
    codecs::ico::{IcoEncoder, IcoFrame},
};
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg,
};

fn make_icon(path: &std::path::Path) {
    let tree = usvg::Tree::from_data(include_bytes!("yoinks.svg"), &Default::default()).unwrap();
    let frames = [16, 20, 24, 32, 40, 48, 64, 96, 128, 256].map(|size| {
        let mut canvas = Pixmap::new(size, size).unwrap();
        let scale = size as f32 / tree.size().width();
        resvg::render(
            &tree,
            Transform::from_scale(scale, scale),
            &mut canvas.as_mut(),
        );
        let pixels = canvas.take_demultiplied();
        IcoFrame::as_png(&pixels, size, size, ExtendedColorType::Rgba8).unwrap()
    });
    IcoEncoder::new(std::fs::File::create(path).unwrap())
        .encode_images(&frames)
        .unwrap();
}
fn main() {
    for file in ["yoinks.manifest", "yoinks.rc", "yoinks.svg"] {
        println!("cargo:rerun-if-changed={file}");
    }
    let res = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("yoinks.res");
    make_icon(&res.with_extension("ico"));
    let sdk = PathBuf::from(env::var_os("ProgramFiles(x86)").unwrap()).join(r"Windows Kits\10\bin");
    let rc = std::fs::read_dir(sdk)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path().join(r"x64\rc.exe"))
        .filter(|path| path.is_file())
        .max()
        .unwrap_or_else(|| "rc.exe".into());
    let status = Command::new(rc)
        .args(["/nologo", "/I"])
        .arg(res.parent().unwrap())
        .arg("/fo")
        .arg(&res)
        .arg("yoinks.rc")
        .status()
        .expect("Windows SDK rc.exe bulunamadı");
    assert!(status.success(), "Simge derlenemedi");
    println!("cargo:rustc-link-arg={}", res.display());
    println!("cargo:rustc-link-arg=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg=/MANIFESTINPUT:{}/yoinks.manifest",
        env!("CARGO_MANIFEST_DIR")
    );
}
