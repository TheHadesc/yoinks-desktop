<p align="center">
  <img src="yoinks.svg" width="64" alt="">
</p>

# Yoinks Desktop

A lightweight, native Windows video downloader built with Rust and GPUI. Inspired by Yoinks. Fully local, no ads, no telemetry.

Copy a video link, press **Ctrl+V**, then pick a resolution or **MP3**. Yoinks Desktop shows the available formats, estimated sizes when available, and download progress. The interface is in Turkish.

## How it works

[yt-dlp](https://github.com/yt-dlp/yt-dlp) reads the video information and downloads the media. Yoinks reuses the first lookup when you select a format. FFmpeg handles merging and audio conversion on your PC.

There is no Yoinks backend. Your PC connects directly to the source site and its media and thumbnail hosts. When yt-dlp.exe is next to the app, Yoinks also runs its built-in update check on launch, skipping checks for 24 hours after a successful one. A copy on PATH is left unchanged.

## Build on Windows x64

Install [Rust stable](https://rustup.rs/) with the MSVC toolchain, Visual Studio C++ Build Tools and the Windows SDK. The build uses the SDK resource compiler to embed ten icon sizes from [yoinks.svg](yoinks.svg).

```powershell
git clone https://github.com/TheHadesc/yoinks-desktop.git
cd yoinks-desktop
cargo build --release --locked
```

The default output is `target\release\yoinks.exe`. The source repository does not bundle executables.

- Download the official [yt-dlp.exe for Windows x64](https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe) alongside the app, or make it available on PATH.
- Make [FFmpeg and FFprobe](https://ffmpeg.org/download.html) available on PATH for MP3 conversion and merging separate audio and video streams. If both are present in the default Virtual Desktop Streamer directory, this build uses those copies first.
- For YouTube, see [yt-dlp's JavaScript runtime guide](https://github.com/yt-dlp/yt-dlp/wiki/EJS). Yoinks enables Node.js support.

## Use

1. Launch `yoinks.exe` and copy a single video URL.
2. Press **Ctrl+V** or click **Bağlantı yapıştır**.
3. Select a format. Use **Klasör seç** to change the destination for this session. The default is your Downloads folder.
4. Click **İndir** and keep the app open until the download finishes. Progress can restart for a separate audio stream.

Download only media you have permission to save. Sites may require sign-in or verification. Yoinks does not read browser cookies.

## Tests

Run `cargo test --release --locked` for the format selection test. For the optional end-to-end test, make yt-dlp, FFmpeg and FFprobe available on PATH and serve a short MP4 with audio on localhost. Set `YOINKS_TEST_URL` to its direct HTTP URL, then run `cargo test --release --locked -- --include-ignored`. Test files go under `target`.

## Credits

This independent desktop project was inspired by [Yoinks](https://github.com/pablostanley/yoinks) by Pablo Stanley. The original [Yoinks wordmark](logo.svg) is used under the [upstream MIT license](LICENSE-yoinks.txt).
