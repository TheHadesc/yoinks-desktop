<p align="center">
  <img src="yoinks.svg" width="64" alt="">
</p>

# Yoinks Desktop

A lightweight, native Windows video downloader built with Rust and GPUI. Inspired by Yoinks. Fully local, no ads, no telemetry.

Copy a video link, press **Ctrl+V**, then pick a resolution or **MP3**. Yoinks Desktop shows the available formats, estimated sizes when available, and download progress. The interface is in Turkish.

## How it works

[yt-dlp](https://github.com/yt-dlp/yt-dlp) reads the video information and downloads the media. Yoinks reuses the first lookup when you select a format. FFmpeg handles merging and audio conversion on your PC.

There is no Yoinks backend. Your PC connects directly to the source site and its media and thumbnail hosts. Setup and update checks contact GitHub.

## Download and first launch

Download [yoinks.exe for Windows x64](https://github.com/TheHadesc/yoinks-desktop/releases/latest/download/yoinks.exe) and run it from a folder you trust. The executable is unsigned. Use a current Windows 10 or 11 installation with the Windows archive tool (`tar.exe`).

Yoinks checks its per-user folder and PATH before downloading missing tools. It can also reuse yt-dlp and a matching FFmpeg/FFprobe pair beside the app, or the pair in the default Virtual Desktop Streamer directory.

- [yt-dlp](https://github.com/yt-dlp/yt-dlp/releases/latest) handles video metadata and downloads.
- [FFmpeg and FFprobe](https://github.com/yt-dlp/FFmpeg-Builds/releases/latest) handle merging and audio conversion.
- [Deno](https://github.com/denoland/deno/releases/latest) is downloaded when neither Deno 2.3+ nor Node.js 22+ is detected for [JavaScript support](https://github.com/yt-dlp/yt-dlp/wiki/EJS).

A clean first launch downloads about 276 MB with the versions tested. Package sizes change. Yoinks checks each download against the file size and SHA-256 digest published by GitHub before installing it in `%LOCALAPPDATA%\Yoinks\bin`. It does not change your system PATH or require administrator privileges. If setup fails, check your connection and click **Tekrar dene** to retry.

Only the managed yt-dlp copy gets automatic update checks. A successful check skips the next 24 hours. Other tools are reused on subsequent launches. To remove the app and its managed tools, close Yoinks and remove the executable and its per-user tools folder.

## Build on Windows x64

Install [Rust stable](https://rustup.rs/) with the MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK. The build uses the SDK resource compiler to embed ten icon sizes from [yoinks.svg](yoinks.svg).

```powershell
git clone https://github.com/TheHadesc/yoinks-desktop.git
cd yoinks-desktop
cargo build --release --locked
```

The default output is `target\release\yoinks.exe`. The source repository does not bundle executables.

## Use

1. Launch `yoinks.exe` and copy a single video URL.
2. Press **Ctrl+V** or click **Bağlantı yapıştır**.
3. Select a format. Use **Klasör seç** to change the destination for this session. The default is your Downloads folder.
4. Click **İndir** and keep the app open until the download finishes. Progress can restart for a separate audio stream.

Download only media you have permission to save. Sites may require sign-in or verification. Yoinks does not read browser cookies.

## Tests

Run `cargo test --release --locked` for offline tests. Two optional tests are available.

- `cargo test --release --locked clean_install -- --ignored` downloads the tools into a temporary directory, runs each binary and verifies that the next check reuses them.
- `cargo test --release --locked local_media -- --ignored` checks video and MP3 output. Set `YOINKS_TEST_URL` to a locally served MP4 with sound. This test runs normal dependency setup. Outputs go under `target`.

## Credits

This independent desktop project was inspired by [Yoinks](https://github.com/pablostanley/yoinks) by Pablo Stanley. The original [Yoinks wordmark](logo.svg) is used under the [upstream MIT license](LICENSE-yoinks.txt).
