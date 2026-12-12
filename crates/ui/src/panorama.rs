// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Общая панорама Lite и RustPlanetX. В Rust ключи не поступают.
use crate::i18n::Lang;
use eframe::egui;

#[derive(Default)]
pub(crate) struct Viewer {
    requested: Option<(f64, f64)>,
    #[cfg(not(any(target_os = "windows", target_os = "macos", target_arch = "wasm32")))]
    helper: Option<std::process::Child>,
    #[cfg(any(target_os = "windows", target_os = "macos"))]
    child: Option<wry::WebView>,
}

fn document(lat: f64, lon: f64, lang: Lang) -> String {
    include_str!("panorama.html")
        .replace("__LAT__", &format!("{lat:.8}"))
        .replace("__LON__", &format!("{lon:.8}"))
        .replace("__LANG__", if lang == Lang::RU { "ru" } else { "en" })
}

/// Отдаём только одну страницу, без ключей, только на этом компьютере.
/// WebView сама передаёт адрес localhost при обращении к API.
#[cfg(not(target_arch = "wasm32"))]
fn local_page(html: String) -> Result<String, ()> {
    use std::hash::{BuildHasher, RandomState};
    use std::time::{Duration, Instant};
    use tiny_http::{Header, Method, Response, Server};
    let server = Server::http(("127.0.0.1", 0)).map_err(|_| ())?;
    let host = format!(
        "localhost:{}",
        server.server_addr().to_ip().ok_or(())?.port()
    );
    let path = format!(
        "/{:016x}{:016x}",
        RandomState::new().hash_one(0),
        RandomState::new().hash_one(1)
    );
    let url = format!("http://{host}{path}");
    let mut response = Response::from_string(html);
    for (name, value) in [
        ("Content-Type", "text/html; charset=utf-8"),
        ("Cache-Control", "no-store"),
        ("Referrer-Policy", "origin"),
        ("X-Frame-Options", "DENY"),
    ] {
        response.add_header(Header::from_bytes(name, value).map_err(|_| ())?);
    }
    std::thread::Builder::new()
        .spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(30);
            while let Some(left) = deadline.checked_duration_since(Instant::now()) {
                let Ok(Some(req)) = server.recv_timeout(left) else {
                    break;
                };
                if req.method() == &Method::Get
                    && req.url() == path
                    && req
                        .headers()
                        .iter()
                        .any(|h| h.field.equiv("Host") && h.value.as_str() == host)
                {
                    let _ = req.respond(response);
                    break;
                }
                let _ = req.respond(Response::empty(404));
            }
        })
        .map_err(|_| ())?;
    Ok(url)
}

impl Viewer {
    pub fn request(&mut self, lat: f64, lon: f64) {
        if (-90.0..=90.0).contains(&lat) && (-180.0..=180.0).contains(&lon) {
            self.requested = Some((lat, lon));
        }
    }

    #[cfg(any(target_os = "windows", target_os = "macos"))]
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        frame: &eframe::Frame,
        lang: Lang,
        earth: bool,
    ) -> Result<(), ()> {
        use wry::dpi::{PhysicalPosition, PhysicalSize};
        if !earth {
            *self = Self::default();
        }
        let point = self.requested.take();
        if self.child.is_none() && point.is_none() {
            return Ok(());
        }
        let mut close = false;
        let rect = egui::Panel::right("planetx-panoramas")
            .resizable(true)
            .default_size(540.0)
            .min_size(300.0)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    close = ui.button("✕").clicked();
                    ui.strong(crate::i18n::tr(lang, "Panoramas"));
                });
                ui.available_rect_before_wrap()
            })
            .inner;
        if close {
            self.child = None;
            return Ok(());
        }
        let scale = ui.ctx().pixels_per_point();
        let bounds = wry::Rect {
            position: PhysicalPosition::new(
                (rect.left() * scale) as i32,
                (rect.top() * scale) as i32,
            )
            .into(),
            size: PhysicalSize::new(
                (rect.width() * scale) as u32,
                (rect.height() * scale) as u32,
            )
            .into(),
        };
        if let Some(view) = &self.child {
            view.set_bounds(bounds).map_err(|_| ())?;
            if let Some((lat, lon)) = point {
                view.evaluate_script(&format!("window.movePanorama({lat},{lon})"))
                    .map_err(|_| ())?;
            }
        } else if let Some((lat, lon)) = point {
            self.child = Some(
                wry::WebViewBuilder::new()
                    .with_incognito(true)
                    .with_bounds(bounds)
                    .with_url(local_page(document(lat, lon, lang))?)
                    .build_as_child(frame)
                    .map_err(|_| ())?,
            );
        }
        Ok(())
    }

    #[cfg(target_arch = "wasm32")]
    pub fn draw(
        &mut self,
        _: &mut egui::Ui,
        _: &eframe::Frame,
        lang: Lang,
        earth: bool,
    ) -> Result<(), ()> {
        use wasm_bindgen::{JsCast, JsValue};
        if earth && self.requested.is_none() {
            return Ok(());
        }
        let doc = web_sys::window().and_then(|w| w.document()).ok_or(())?;
        let existing = doc.get_element_by_id("planetx-pano");
        if !earth {
            if let Some(el) = existing {
                el.remove();
            }
            self.requested = None;
            return Ok(());
        }
        let (lat, lon) = self.requested.take().ok_or(())?;
        if let Some(el) = existing {
            let win =
                js_sys::Reflect::get(&el, &JsValue::from_str("contentWindow")).map_err(|_| ())?;
            let move_to =
                js_sys::Reflect::get(&win, &JsValue::from_str("movePanorama")).map_err(|_| ())?;
            if let Some(f) = move_to.dyn_ref::<js_sys::Function>() {
                f.call2(&win, &lat.into(), &lon.into()).map_err(|_| ())?;
                return Ok(());
            }
            el.remove();
        }
        let el = doc.create_element("iframe").map_err(|_| ())?;
        el.set_id("planetx-pano");
        el.set_attribute("title", crate::i18n::tr(lang, "Panoramas"))
            .map_err(|_| ())?;
        el.set_attribute("style","position:fixed;right:0;top:0;width:min(540px,100vw);height:100%;border:0;z-index:2147483646").map_err(|_| ())?;
        el.set_attribute("srcdoc", &document(lat, lon, lang))
            .map_err(|_| ())?;
        doc.body().ok_or(())?.append_child(&el).map_err(|_| ())?;
        Ok(())
    }

    #[cfg(not(any(target_os = "windows", target_os = "macos", target_arch = "wasm32")))]
    pub fn draw(
        &mut self,
        ui: &mut egui::Ui,
        _: &eframe::Frame,
        lang: Lang,
        earth: bool,
    ) -> Result<(), ()> {
        use std::{
            io::Write,
            process::{Command, Stdio},
        };
        if let Some(child) = self.helper.as_mut() {
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs(1));
            if let Some(status) = child.try_wait().map_err(|_| ())? {
                self.helper = None;
                if !status.success() {
                    return Err(());
                }
            }
        }
        if let Some((lat, lon)) = self.requested.take().filter(|_| earth) {
            // Отдельный цикл GTK, чтобы WebKit не конкурировал с циклом winit.
            let mut child = Command::new("python3")
                .args(["-I", "-c", include_str!("panorama_linux.py")])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .spawn()
                .map_err(|_| ())?;
            child
                .stdin
                .take()
                .ok_or(())?
                .write_all(local_page(document(lat, lon, lang))?.as_bytes())
                .map_err(|_| ())?;
            if let Some(mut old) = self.helper.replace(child) {
                std::thread::spawn(move || {
                    let _ = old.wait();
                });
            }
        }
        Ok(())
    }
}
