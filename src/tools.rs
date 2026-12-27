use anyhow::{Context, Result, ensure};
use reqwest::blocking::Client;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::{
    env, fs,
    io::{Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};
use tempfile::NamedTempFile;

#[derive(Clone)]
pub struct Tools {
    pub yt: PathBuf,
    pub ff: PathBuf,
    pub runtime: String,
    pub managed: bool,
}
const YT: &str = "yt-dlp.exe";
const FF: &str = "ffmpeg-master-latest-win64-gpl.zip";
const DENO: &str = "deno-x86_64-pc-windows-msvc.zip";

fn fetch(dir: &Path, repo: &str, asset: &str, status: &impl Fn(String)) -> Result<NamedTempFile> {
    fs::create_dir_all(dir)?;
    let client = Client::builder()
        .https_only(true)
        .user_agent("Yoinks-Desktop")
        .connect_timeout(Duration::from_secs(15))
        .timeout(Duration::from_secs(600))
        .build()?;
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let release: Value = serde_json::from_reader(client.get(url).send()?.error_for_status()?)?;
    let item = release["assets"]
        .as_array()
        .context("Sürüm bulunamadı")?
        .iter()
        .find(|v| v["name"] == asset)
        .context("Windows paketi bulunamadı")?;
    let digest = item["digest"]
        .as_str()
        .and_then(|s| s.strip_prefix("sha256:"))
        .context("SHA-256 bulunamadı")?;
    let total = item["size"].as_u64().context("Paket boyutu yok")?;
    ensure!(
        (1..=512_000_000).contains(&total),
        "Beklenmeyen paket boyutu"
    );
    let url = item["browser_download_url"]
        .as_str()
        .context("Adres bulunamadı")?;
    ensure!(
        url.starts_with(&format!("https://github.com/{repo}/releases/download/")),
        "Geçersiz indirme adresi"
    );
    let mut data = client.get(url).send()?.error_for_status()?;
    let mut temp = NamedTempFile::new_in(dir)?;
    let mut hash = Sha256::new();
    let mut buf = [0; 65536];
    let mut bytes = 0;
    let mut previous = 0;
    loop {
        let n = data.read(&mut buf)?;
        if n == 0 {
            break;
        }
        bytes += n as u64;
        ensure!(bytes <= total, "Paket beklenenden büyük");
        hash.update(&buf[..n]);
        temp.write_all(&buf[..n])?;
        let percent = bytes * 100 / total;
        if percent != previous {
            status(format!(
                "{repo} indiriliyor   %{percent}  •  {} MB",
                total / 1_000_000
            ));
            previous = percent;
        }
    }
    ensure!(
        total == bytes && format!("{:x}", hash.finalize()) == digest,
        "Paket doğrulanamadı"
    );
    temp.flush()?;
    Ok(temp)
}

fn unpack(archive: &Path, dir: &Path, name: &str, entry: &str) -> Result<()> {
    let dest = dir.join(name);
    if dest.is_file() {
        return Ok(());
    }
    let temp = NamedTempFile::new_in(dir)?;
    let tar = PathBuf::from(env::var_os("SystemRoot").context("Windows dizini bulunamadı")?)
        .join("System32/tar.exe");
    let result = Command::new(tar)
        .creation_flags(0x08000000)
        .arg("-xOf")
        .arg(archive)
        .arg(entry)
        .stdout(Stdio::from(temp.as_file().try_clone()?))
        .output()
        .context("Windows tar.exe çalıştırılamadı")?;
    ensure!(
        result.status.success() && temp.as_file().metadata()?.len() > 0,
        "{name} çıkarılamadı: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    temp.persist_noclobber(dest)?;
    Ok(())
}

fn supported(path: &Path, minimum: (u32, u32)) -> bool {
    if !path.is_file() {
        return false;
    }
    let Ok(out) = Command::new(path)
        .creation_flags(0x08000000)
        .arg("--version")
        .output()
    else {
        return false;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut parts = text
        .trim_start_matches("deno ")
        .trim_start_matches('v')
        .split('.');
    let mut number = || parts.next()?.parse::<u32>().ok();
    matches!((number(),number()),(Some(a),Some(b)) if out.status.success() && (a,b)>=minimum)
}

pub fn prepare(status: impl Fn(String)) -> Result<Tools> {
    let dir = PathBuf::from(env::var_os("LOCALAPPDATA").context("LocalAppData bulunamadı")?)
        .join("Yoinks/bin");
    let app = env::current_exe()?.parent().unwrap().to_owned();
    let mut dirs = vec![dir.clone()];
    dirs.extend(
        env::split_paths(&env::var_os("PATH").unwrap_or_default()).filter(|p| p.is_absolute()),
    );
    let fallback = Path::new(r"C:\Program Files\Virtual Desktop Streamer");
    resolve(&dir, &app, &dirs, fallback, status)
}

fn resolve(
    dir: &Path,
    app: &Path,
    dirs: &[PathBuf],
    fallback: &Path,
    status: impl Fn(String),
) -> Result<Tools> {
    let yt = if let Some(p) = dirs
        .iter()
        .map(|p| p.join(YT))
        .chain([app.join(YT)])
        .find(|p| p.is_file())
    {
        p
    } else {
        status("yt-dlp hazırlanıyor…".into());
        let file = fetch(dir, "yt-dlp/yt-dlp", YT, &status).context("yt-dlp indirilemedi")?;
        file.persist_noclobber(dir.join(YT))?;
        dir.join(YT)
    };
    let ff = if let Some(p) = dirs
        .iter()
        .map(|p| p.as_path())
        .chain([app, fallback])
        .find(|p| p.join("ffmpeg.exe").is_file() && p.join("ffprobe.exe").is_file())
    {
        p.to_owned()
    } else {
        status("FFmpeg hazırlanıyor…".into());
        let archive =
            fetch(dir, "yt-dlp/FFmpeg-Builds", FF, &status).context("FFmpeg indirilemedi")?;
        status("FFmpeg ve FFprobe çıkarılıyor…".into());
        for name in ["ffmpeg.exe", "ffprobe.exe"] {
            unpack(archive.path(), dir, name, &format!("*/bin/{name}"))?;
        }
        dir.to_owned()
    };
    let runtime = if let Some(p) = dirs
        .iter()
        .map(|d| d.join("deno.exe"))
        .find(|p| supported(p, (2, 3)))
    {
        format!("deno:{}", p.display())
    } else if let Some(p) = dirs
        .iter()
        .map(|d| d.join("node.exe"))
        .find(|p| supported(p, (22, 0)))
    {
        format!("node:{}", p.display())
    } else {
        status("Deno hazırlanıyor…".into());
        let archive = fetch(dir, "denoland/deno", DENO, &status).context("Deno indirilemedi")?;
        unpack(archive.path(), dir, "deno.exe", "deno.exe")?;
        let path = dir.join("deno.exe");
        ensure!(supported(&path, (2, 3)), "Deno çalıştırılamadı");
        format!("deno:{}", path.display())
    };
    Ok(Tools {
        managed: yt == dir.join(YT),
        yt,
        ff,
        runtime,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unpack_never_replaces_an_existing_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("ffmpeg.exe");
        fs::write(&path, b"existing").unwrap();
        unpack(Path::new("absent.zip"), dir.path(), "ffmpeg.exe", "unused").unwrap();
        assert_eq!(fs::read(path).unwrap(), b"existing");
    }
    #[test]
    #[ignore = "Downloads official Windows binaries into an isolated temporary folder"]
    fn clean_install() {
        let tmp = tempfile::tempdir().unwrap();
        let dir = tmp.path();
        let dirs = [dir.to_owned()];
        let tools = resolve(dir, dir, &dirs, dir, |s| {
            if s.contains("%100") {
                println!("{s}")
            }
        })
        .unwrap();
        for (name, arg) in [
            (YT, "--version"),
            ("ffmpeg.exe", "-version"),
            ("ffprobe.exe", "-version"),
            ("deno.exe", "--version"),
        ] {
            let result = Command::new(dir.join(name)).arg(arg).output().unwrap();
            assert!(result.status.success(), "{name}");
            println!(
                "{}",
                String::from_utf8_lossy(&result.stdout)
                    .lines()
                    .next()
                    .unwrap()
            );
        }
        let again = resolve(dir, dir, &dirs, dir, |_| panic!("unexpected download")).unwrap();
        assert_eq!(tools.runtime, again.runtime);
    }
}
