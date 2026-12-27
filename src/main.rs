#![windows_subsystem = "windows"]
mod media;
mod tools;
use gpui::{ImageSource, prelude::*, *};
use gpui_platform_windows::WindowsPlatform;
use media::{Clip, Event};
use std::{path::PathBuf, process::Command, rc::Rc, sync::Arc};

const BG: u32 = 0x101117;
const PANEL: u32 = 0x1c1e28;
const DIM: u32 = 0xa9afc2;
const GREEN: u32 = 0xbafa76;

fn picture(mut rgba: image::RgbaImage) -> Arc<RenderImage> {
    for pixel in rgba.chunks_exact_mut(4) {
        pixel.swap(0, 2)
    }
    Arc::new(RenderImage::new(smallvec::smallvec![image::Frame::new(
        rgba
    )]))
}
fn logo(svg: &[u8]) -> Arc<RenderImage> {
    let tree = resvg::usvg::Tree::from_data(svg, &Default::default()).unwrap();
    let size = tree.size().to_int_size();
    let (w, h) = (size.width() * 2, size.height() * 2);
    let mut pix = resvg::tiny_skia::Pixmap::new(w, h).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(2., 2.),
        &mut pix.as_mut(),
    );
    picture(image::RgbaImage::from_raw(w, h, pix.take_demultiplied()).unwrap())
}
fn row() -> Div {
    div().flex().items_center().gap_3()
}
fn button(id: &'static str, label: &str, primary: bool) -> Stateful<Div> {
    row()
        .id(id)
        .justify_center()
        .h(px(42.))
        .px_4()
        .rounded_lg()
        .cursor_pointer()
        .bg(rgb(if primary { GREEN } else { PANEL }))
        .text_color(rgb(if primary { BG } else { 0xe6edf3 }))
        .font_weight(FontWeight::SEMIBOLD)
        .hover(move |s| s.bg(rgb(if primary { 0xd1ffa5 } else { 0x313445 })))
        .child(label.to_owned())
}
struct Yoinks {
    tools: Option<tools::Tools>,
    focus: FocusHandle,
    logo: Arc<RenderImage>,
    icon: Arc<RenderImage>,
    url: String,
    dir: PathBuf,
    clip: Option<Clip>,
    cover: Option<Arc<RenderImage>>,
    selected: usize,
    busy: bool,
    percent: f32,
    message: String,
    done: Option<PathBuf>,
    failed: bool,
}
impl Yoinks {
    fn paste(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        if self.tools.is_none() {
            self.run(cx);
            return;
        }
        self.url = cx
            .read_from_clipboard()
            .and_then(|c| c.text())
            .unwrap_or_default()
            .trim()
            .into();
        self.clip = None;
        self.cover = None;
        self.done = None;
        self.selected = 0;
        self.run(cx);
    }
    fn run(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let tools = self.tools.clone();
        let url = self.url.clone();
        let format = self
            .clip
            .as_ref()
            .map(|c| (c.metadata.clone(), c.choices[self.selected].2.clone()));
        let dir = self.dir.clone();
        self.done = None;
        self.busy = true;
        self.failed = false;
        self.percent = 0.;
        self.message = if tools.is_none() {
            "Araçlar kontrol ediliyor…"
        } else if format.is_some() {
            "İndirme başlıyor…"
        } else {
            "Video bilgileri alınıyor…"
        }
        .into();
        cx.notify();
        let (tx, rx) = async_channel::unbounded();
        std::thread::spawn(move || {
            let result = match (tools, format) {
                (None, _) => tools::prepare(|msg| {
                    let _ = tx.send_blocking(Event::Progress(0., msg));
                })
                .map(Event::Prepared)
                .map_err(|e| format!("{e:#}")),
                (Some(tools), Some((info, f))) => media::download(&tools, &info, &f, &dir, &tx),
                (Some(tools), None) => media::inspect(&tools, &url),
            };
            let _ = tx.send_blocking(result.unwrap_or_else(Event::Failed));
        });
        cx.spawn(async move |this, cx| {
            while let Ok(event) = rx.recv().await {
                if this
                    .update(cx, |s, cx| {
                        s.busy = false;
                        match event {
                            Event::Prepared(tools) => {
                                s.tools = Some(tools.clone());
                                s.message.clear();
                                std::thread::spawn(move || media::update(&tools));
                            }
                            Event::Ready(mut clip) => {
                                s.cover = clip.cover.take().map(picture);
                                s.clip = Some(clip);
                                s.message.clear()
                            }
                            Event::Progress(p, t) => {
                                s.busy = true;
                                s.percent = p;
                                s.message = t
                            }
                            Event::Done(path) => {
                                s.message = "İndirme tamamlandı".into();
                                s.done = Some(path)
                            }
                            Event::Failed(e) => {
                                s.failed = true;
                                s.message = e
                                    .lines()
                                    .find(|s| !s.is_empty())
                                    .unwrap_or("İşlem başarısız. Bağlantıyı kontrol et.")
                                    .chars()
                                    .take(135)
                                    .collect()
                            }
                        }
                        cx.notify()
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
    }
    fn folder(&mut self, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some("Klasörü seç".into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(mut paths))) = paths.await
                && let Some(p) = paths.pop()
            {
                let _ = this.update(cx, |s, cx| {
                    s.dir = p;
                    cx.notify()
                });
            }
        })
        .detach();
    }
}
impl Render for Yoinks {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut body = div().flex().flex_col().flex_1().justify_center().gap_4();
        if let Some(c) = &self.clip {
            body = body.child(
                row()
                    .when_some(self.cover.clone(), |r, img_data| {
                        r.child(
                            img(ImageSource::Render(img_data))
                                .w(px(120.))
                                .h(px(68.))
                                .object_fit(ObjectFit::Cover)
                                .rounded_md(),
                        )
                    })
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(
                                div()
                                    .truncate()
                                    .text_lg()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(c.title.clone()),
                            )
                            .child(div().truncate().text_color(rgb(DIM)).child(c.info.clone())),
                    ),
            );
            let mut grid = div()
                .id("choices")
                .flex()
                .flex_wrap()
                .gap_2()
                .max_h(px(155.))
                .overflow_y_scroll();
            for (i, (name, desc, _)) in c.choices.iter().enumerate() {
                let active = i == self.selected;
                grid = grid.child(
                    div()
                        .id(("choice", i))
                        .w(px(117.))
                        .h(px(65.))
                        .px_3()
                        .py_2()
                        .rounded_lg()
                        .bg(rgb(if active { 0x223022 } else { PANEL }))
                        .border_1()
                        .border_color(rgb(if active { GREEN } else { PANEL }))
                        .cursor_pointer()
                        .hover(|s| s.border_color(rgb(GREEN)))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if !s.busy {
                                s.selected = i;
                                s.done = None;
                                s.message.clear();
                                cx.notify()
                            }
                        }))
                        .child(
                            div()
                                .font_weight(FontWeight::BOLD)
                                .text_color(rgb(if active { GREEN } else { 0xffffff }))
                                .child(name.clone()),
                        )
                        .child(div().text_xs().text_color(rgb(DIM)).child(desc.clone())),
                );
            }
            body = body.child(grid);
            if self.busy {
                body = body.child(
                    div()
                        .w_full()
                        .h(px(5.))
                        .rounded_full()
                        .bg(rgb(PANEL))
                        .child(
                            div()
                                .h_full()
                                .w(relative(self.percent / 100.))
                                .bg(rgb(GREEN)),
                        ),
                );
            } else if let Some(path) = self.done.clone() {
                body = body.child(button("show", "Dosyayı klasörde göster", true).on_click(
                    move |_, _, _| {
                        let _ = Command::new("explorer.exe")
                            .arg("/select,")
                            .arg(&path)
                            .spawn();
                    },
                ));
            } else {
                body = body.child(
                    button(
                        "download",
                        &format!("{} indir", c.choices[self.selected].0),
                        true,
                    )
                    .on_click(cx.listener(|s, _, _, cx| s.run(cx))),
                );
            }
        } else {
            body = body
                .items_center()
                .child(
                    img(ImageSource::Render(self.logo.clone()))
                        .w(px(200.))
                        .h(px(50.)),
                )
                .child(
                    div()
                        .text_color(rgb(DIM))
                        .child("Bağlantıyı kopyala, kaliteni seç ve indir."),
                )
                .child(
                    button(
                        "paste",
                        if self.tools.is_none() {
                            if self.busy {
                                "Hazırlanıyor…"
                            } else {
                                "Tekrar dene"
                            }
                        } else if self.busy {
                            "Bağlantı inceleniyor…"
                        } else {
                            "Bağlantı yapıştır    Ctrl + V"
                        },
                        true,
                    )
                    .on_click(cx.listener(|s, _, _, cx| s.paste(cx))),
                );
        }
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(rgb(BG))
            .text_color(rgb(0xf0f2fa))
            .font_family("Segoe UI")
            .text_size(px(14.))
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|s, e: &KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                if k.modifiers.control && k.key == "v" {
                    s.paste(cx)
                } else if k.key == "enter" && s.clip.is_some() && s.done.is_none() {
                    s.run(cx)
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(48.))
                    .flex_shrink_0()
                    .pl(px(20.))
                    .pr(px(8.))
                    .gap_1()
                    .child(
                        row()
                            .flex_1()
                            .h_full()
                            .gap_2()
                            .window_control_area(WindowControlArea::Drag)
                            .child(img(ImageSource::Render(self.icon.clone())).size(px(20.)))
                            .child(div().font_weight(FontWeight::SEMIBOLD).child("Yoinks")),
                    )
                    .when(self.clip.is_some() && !self.busy, |r| {
                        r.child(
                            div()
                                .id("new")
                                .px_3()
                                .py_1()
                                .rounded_md()
                                .text_color(rgb(GREEN))
                                .cursor_pointer()
                                .hover(|s| s.bg(rgb(PANEL)))
                                .child("+ Yeni bağlantı")
                                .on_click(cx.listener(|s, _, _, cx| {
                                    s.clip = None;
                                    s.cover = None;
                                    s.message.clear();
                                    s.done = None;
                                    cx.notify()
                                })),
                        )
                    })
                    .children(
                        [
                            ("min", "Küçült", WindowControlArea::Min, "\u{e921}"),
                            ("close", "Kapat", WindowControlArea::Close, "\u{e8bb}"),
                        ]
                        .into_iter()
                        .map(|(id, label, area, glyph)| {
                            row()
                                .id(id)
                                .role(Role::Button)
                                .aria_label(label)
                                .window_control_area(area)
                                .justify_center()
                                .w(px(39.))
                                .h(px(32.))
                                .rounded_md()
                                .font_family("Segoe MDL2 Assets")
                                .text_size(px(12.))
                                .hover(move |s| {
                                    s.bg(rgb(if id == "close" { 0xc42b35 } else { 0x292c39 }))
                                })
                                .child(glyph)
                        }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .px(px(26.))
                    .pb(px(24.))
                    .child(body)
                    .when(!self.message.is_empty(), |d| {
                        d.child(
                            div()
                                .text_sm()
                                .mb_3()
                                .text_color(rgb(if self.failed { 0xff9d97 } else { GREEN }))
                                .child(self.message.clone()),
                        )
                    })
                    .child(
                        row()
                            .border_t_1()
                            .border_color(rgb(0x2b2e3c))
                            .pt_3()
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_color(rgb(DIM))
                                    .truncate()
                                    .child(self.dir.display().to_string()),
                            )
                            .child(
                                button("folder", "Klasör seç", false)
                                    .on_click(cx.listener(|s, _, _, cx| s.folder(cx))),
                            ),
                    ),
            )
    }
}
fn main() {
    Application::with_platform(Rc::new(WindowsPlatform::new(false).unwrap())).run(|cx| {
        let bounds = Bounds::centered(None, size(px(560.), px(560.)), cx);
        let task = cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("Yoinks".into()),
                    appears_transparent: true,
                    ..Default::default()
                }),
                is_resizable: false,
                ..Default::default()
            },
            |window, cx| {
                cx.new(|cx| {
                    let focus = cx.focus_handle();
                    window.focus(&focus, cx);
                    let mut app = Yoinks {
                        tools: None,
                        focus,
                        logo: logo(include_bytes!("../logo.svg")),
                        icon: logo(include_bytes!("../yoinks.svg")),
                        dir: PathBuf::from(std::env::var_os("USERPROFILE").unwrap())
                            .join("Downloads"),
                        url: String::new(),
                        clip: None,
                        cover: None,
                        selected: 0,
                        busy: false,
                        percent: 0.,
                        message: String::new(),
                        done: None,
                        failed: false,
                    };
                    app.run(cx);
                    app
                })
            },
        );
        cx.spawn(async move |_| {
            task.await.unwrap();
        })
        .detach();
    });
}
