use async_channel::Sender;
use image::RgbaImage;
use serde_json::Value;
use std::{
    collections::BTreeMap,
    env,
    io::{BufRead, BufReader, Read, Write},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

pub struct Clip {
    pub metadata: std::sync::Arc<[u8]>,
    pub title: String,
    pub info: String,
    pub cover: Option<RgbaImage>,
    pub choices: Vec<(String, String, String)>,
}
pub enum Event {
    Ready(Clip),
    Progress(f32, String),
    Done(PathBuf),
    Failed(String),
}

fn binary() -> PathBuf {
    let exe = env::current_exe().unwrap().with_file_name("yt-dlp.exe");
    if exe.exists() {
        exe
    } else {
        PathBuf::from("yt-dlp.exe")
    }
}
fn command() -> Command {
    let mut cmd = Command::new(binary());
    cmd.env("PYTHONIOENCODING", "utf-8")
        .env("PYTHONUTF8", "1")
        .creation_flags(0x08000000)
        .stdin(Stdio::null())
        .args([
            "--ignore-config",
            "--no-plugin-dirs",
            "--no-playlist",
            "--encoding",
            "utf-8",
            "--no-warnings",
            "--socket-timeout",
            "15",
            "--js-runtimes",
            "node",
        ]);
    let ff = Path::new(r"C:\Program Files\Virtual Desktop Streamer");
    if ff.join("ffmpeg.exe").is_file() && ff.join("ffprobe.exe").is_file() {
        cmd.arg("--ffmpeg-location").arg(ff);
    }
    cmd
}
pub fn update() {
    let path = binary();
    if !path.is_absolute() {
        return;
    }
    let stamp = path.with_file_name(".update-check");
    if stamp
        .metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .is_some_and(|d| d.as_secs() < 86400)
    {
        return;
    }
    if command()
        .arg("-U")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        let _ = std::fs::write(stamp, []);
    }
}
fn size(f: &Value) -> Option<f64> {
    f["filesize"]
        .as_f64()
        .or_else(|| f["filesize_approx"].as_f64())
}
fn choices(v: &Value) -> Vec<(String, String, String)> {
    let mut heights = BTreeMap::new();
    let mut audio = None;
    for f in v["formats"].as_array().into_iter().flatten() {
        if f["has_drm"] == true || f["ext"] == "mhtml" {
            continue;
        }
        if f["vcodec"] == "none" {
            if f["acodec"] != "none" {
                audio = size(f)
            }
        } else if let Some(h) = f["height"].as_u64().filter(|h| *h > 0) {
            heights.insert(h, f);
        }
    }
    let mut list = Vec::new();
    for (h, f) in heights.into_iter().rev() {
        let bytes = if f["acodec"] == "none" {
            size(f).zip(audio).map(|(a, b)| a + b)
        } else {
            size(f)
        };
        let label = bytes
            .map(|b| format!("≈ {:.1} MB", b / 1e6))
            .unwrap_or_else(|| "Video".into());
        list.push((
            format!("{h}p"),
            label,
            format!("bv[height={h}]+ba/b[height={h}]/bv[height={h}]"),
        ));
    }
    if list.is_empty() {
        list.push(("En iyi".into(), "Orijinal".into(), "bv*+ba/b".into()))
    }
    let mb = v["duration"]
        .as_f64()
        .map(|s| format!("≈ {:.1} MB", s * 0.024))
        .unwrap_or_else(|| "192 kbps".into());
    list.push(("MP3".into(), mb, String::new()));
    list
}
fn thumbnail(url: &str) -> Option<RgbaImage> {
    let response = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .ok()?
        .get(url)
        .send()
        .ok()?
        .error_for_status()
        .ok()?;
    let mut bytes = Vec::new();
    response.take(6_000_000).read_to_end(&mut bytes).ok()?;
    let mut reader = image::ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(5000);
    limits.max_image_height = Some(5000);
    reader.limits(limits);
    Some(reader.decode().ok()?.thumbnail(480, 270).into_rgba8())
}
fn error(e: impl ToString) -> String {
    e.to_string()
}
pub fn inspect(url: &str) -> Result<Event, String> {
    let parsed = reqwest::Url::parse(url).map_err(|_| "Geçerli bir bağlantı yapıştır.")?;
    if !matches!(parsed.scheme(), "http" | "https") || url.chars().any(char::is_whitespace) {
        return Err("Tek bir HTTP veya HTTPS bağlantısı yapıştır.".into());
    }
    let out = command()
        .args(["-J", "--", url])
        .output()
        .map_err(|e| format!("yt-dlp açılamadı. {e}"))?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned());
    }
    let v: Value = serde_json::from_slice(&out.stdout).map_err(error)?;
    if v["entries"].is_array() {
        return Err("Tek bir video bağlantısı seç.".into());
    }
    let mut info = v["uploader"]
        .as_str()
        .or(v["extractor"].as_str())
        .unwrap_or_default()
        .to_owned();
    if let Some(s) = v["duration"].as_f64() {
        let s = s as u64;
        info += &format!("   •   {}:{:02}", s / 60, s % 60)
    }
    Ok(Event::Ready(Clip {
        metadata: out.stdout.into(),
        title: v["title"].as_str().unwrap_or("Video").into(),
        info,
        cover: v["thumbnail"].as_str().and_then(thumbnail),
        choices: choices(&v),
    }))
}
pub fn download(
    metadata: &[u8],
    format: &str,
    dir: &Path,
    tx: &Sender<Event>,
) -> Result<Event, String> {
    let mut cmd = command();
    if format.is_empty() {
        cmd.args([
            "-f",
            "ba/b",
            "-x",
            "--audio-format",
            "mp3",
            "--audio-quality",
            "192K",
        ]);
    } else {
        cmd.args(["-f", format, "--merge-output-format", "mp4/mkv"]);
    }
    let template = if format.is_empty() {
        "%(title).110B [%(id)s].audio.%(ext)s"
    } else {
        "%(title).110B [%(id)s].%(height|original)s.%(ext)s"
    };
    let progress =
        "download:PROG%(progress._percent_str)s|%(progress._speed_str)s  /  %(progress._eta_str)s";
    let mut child = cmd
        .args([
            "--windows-filenames",
            "--no-overwrites",
            "--newline",
            "--progress",
            "--no-simulate",
        ])
        .args([
            "--progress-template",
            progress,
            "--print",
            "after_move:FILE%(filepath)s",
        ])
        .arg("-P")
        .arg(dir)
        .args(["-o", template, "--load-info-json", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(error)?;
    let mut stderr = child.stderr.take().unwrap();
    let errors = std::thread::spawn(move || {
        let mut msg = String::new();
        let _ = stderr.read_to_string(&mut msg);
        msg
    });
    let input = child.stdin.take().unwrap().write_all(metadata);
    let mut file = None;
    for line in BufReader::new(child.stdout.take().unwrap())
        .split(b'\n')
        .map_while(Result::ok)
    {
        let decoded = String::from_utf8_lossy(&line);
        let line = decoded.trim_end();
        if let Some(path) = line.strip_prefix("FILE") {
            file = Some(PathBuf::from(path))
        }
        if let Some((p, stats)) = line.strip_prefix("PROG").and_then(|l| l.split_once('|')) {
            let percent = p
                .trim()
                .trim_end_matches('%')
                .parse::<f32>()
                .unwrap_or_default()
                .clamp(0., 100.);
            let _ = tx.send_blocking(Event::Progress(
                percent,
                format!("{}   •   {} kaldı", p.trim(), stats.trim()),
            ));
        }
    }
    let status = child.wait().map_err(error)?;
    let msg = errors.join().unwrap_or_default();
    if !status.success() {
        return Err(msg);
    }
    input.map_err(error)?;
    file.filter(|p| p.is_file())
        .map(Event::Done)
        .ok_or("Çıktı bulunamadı.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn formats() {
        let v = serde_json::json!({"formats":[{"height":720},{"height":1080,"acodec":"none","filesize":5000000},{"height":720},{"vcodec":"none","acodec":"opus","filesize":1000000},{"height":2160,"has_drm":true}]});
        let c = choices(&v);
        assert_eq!(c.len(), 3);
        assert_eq!(c[0].1, "≈ 6.0 MB");
        assert_eq!(c[1].0, "720p");
        assert!(c[2].2.is_empty());
        assert!(inspect("file:///C:/").is_err());
    }

    #[test]
    #[ignore = "requires local HTTP fixture and media tools"]
    fn local_media() {
        let url = env::var("YOINKS_TEST_URL").unwrap();
        let dir = env::current_dir()
            .unwrap()
            .join("target")
            .join(format!("media-{}", std::process::id()));
        let Event::Ready(c) = inspect(&url).unwrap() else {
            panic!()
        };
        let (tx, rx) = async_channel::unbounded();
        for f in [&c.choices[0].2, ""] {
            let Event::Done(p) = download(&c.metadata, f, &dir, &tx).unwrap() else {
                panic!()
            };
            assert_eq!(
                p.extension().unwrap(),
                if f.is_empty() { "mp3" } else { "mp4" }
            );
            assert!(p.metadata().unwrap().len() > 1000);
            println!("{}", p.display());
        }
        assert!(rx.try_recv().is_ok());
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 2);
    }
}
