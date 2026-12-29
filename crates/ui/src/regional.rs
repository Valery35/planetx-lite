// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Региональные материалы. Запрос уходит только при открытии или обновлении.
use crate::i18n::{Lang, tr, trf};
use data::regional::{self, Entry, Filter};
use eframe::egui;

#[derive(Default)]
pub struct Catalog {
    open: bool,
    rows: Vec<Entry>,
    ask: Option<Box<dyn net::Request>>,
    failed: bool,
    bundled: bool,
    filter: Filter,
}

const TOPICS: &[(&str, &str)] = &[
    ("", "All topics"),
    ("geology", "Geology"),
    ("forestry", "Forestry"),
    ("historical-aerial", "Historical aerial imagery"),
    ("topography", "Topographic maps"),
    ("boundaries", "Administrative boundaries"),
];
const ACCESS: &[(&str, &str)] = &[
    ("", "All access types"),
    ("file", "Open file"),
    ("record", "Open record"),
    ("provider", "Open provider"),
];

fn label(key: &str, options: &[(&str, &'static str)], lang: Lang) -> &'static str {
    options.iter().find(|x| x.0 == key).map_or("", |x| tr(lang, x.1))
}

fn select(ui: &mut egui::Ui, lang: Lang, key: &mut String, options: &[(&str, &'static str)]) {
    egui::ComboBox::from_id_salt(options[0].1)
        .selected_text(label(key, options, lang))
        .show_ui(ui, |ui| {
            for &(value, text) in options {
                ui.selectable_value(key, value.to_owned(), tr(lang, text));
            }
        });
}

impl Catalog {
    pub fn open(&mut self, request: &dyn Fn(u64) -> Box<dyn net::Request>) {
        self.open = true;
        if self.rows.is_empty() && self.ask.is_none() {
            // Снимок метаданных planetx-terrain, коммит d1552daf0da45271e93c2017a40f8f8a95f3b0a7.
            self.rows = regional::parse(include_bytes!("../assets/regional-v1.json")).unwrap_or_default();
            self.bundled = !self.rows.is_empty();
            self.refresh(request);
        }
    }

    fn refresh(&mut self, request: &dyn Fn(u64) -> Box<dyn net::Request>) {
        let ask = request(regional::LIMIT);
        ask.start(regional::URL);
        self.ask = Some(ask);
        self.failed = false;
    }

    pub fn show(&mut self, ctx: &egui::Context, lang: Lang, view: [f64; 4], request: &dyn Fn(u64) -> Box<dyn net::Request>) {
        if !self.open {
            return;
        }
        if let Some(response) = self.ask.as_ref().and_then(|a| a.take()) {
            self.ask = None;
            if let Some(rows) = response.ok().and_then(|b| regional::parse(&b)) {
                self.rows = rows;
                self.bundled = false;
            } else {
                self.failed = true;
            }
        }
        if self.ask.is_some() {
            ctx.request_repaint_after(std::time::Duration::from_millis(100));
        }
        let mut open = true;
        egui::Window::new(tr(lang, "Regional catalogs"))
            .id(egui::Id::unique("planetx-regional"))
            .open(&mut open)
            .collapsible(false)
            .default_size([560., 510.])
            .show(ctx, |ui| {
                ui.horizontal_wrapped(|ui| {
                    if ui.add_enabled(self.ask.is_none(), egui::Button::new(tr(lang, "Refresh index"))).clicked() {
                        self.refresh(request);
                    }
                    if self.ask.is_some() {
                        ui.spinner();
                    }
                    if self.bundled {
                        ui.label(if self.failed {
                            tr(lang, "Update failed. Using the built-in index.")
                        } else {
                            tr(lang, "Using the built-in index while updating.")
                        });
                    } else if self.failed {
                        ui.label(if self.rows.is_empty() {
                            tr(lang, "Unable to load the catalog.")
                        } else {
                            tr(lang, "Update failed. Showing the previous catalog.")
                        });
                    }
                });
                let f = &mut self.filter;
                ui.add(
                    egui::TextEdit::singleline(&mut f.query)
                        .desired_width(f32::INFINITY)
                        .hint_text(tr(lang, "Place, title, author, report number or map sheet")),
                );
                ui.horizontal_wrapped(|ui| {
                    select(ui, lang, &mut f.topic, TOPICS);
                    select(ui, lang, &mut f.access, ACCESS);
                    if ui.button(tr(lang, "Reset")).clicked() {
                        *f = Filter::default();
                    }
                });
                ui.horizontal_wrapped(|ui| {
                    ui.label(tr(lang, "Year"));
                    ui.add(egui::TextEdit::singleline(&mut f.year).char_limit(4).desired_width(52.));
                    ui.label(tr(lang, "Scale"));
                    ui.label("1:");
                    ui.add(egui::TextEdit::singleline(&mut f.scale).char_limit(14).desired_width(90.));
                });
                ui.checkbox(&mut f.in_view, tr(lang, "Only places in the current view"));
                if f.in_view {
                    ui.label(tr(lang, "Uses known place points only. Map coverage may differ."));
                    ui.add(egui::Hyperlink::from_label_and_url("GeoNames (CC BY 4.0)", "https://www.geonames.org/").open_in_new_tab(true));
                }
                if self.rows.is_empty() {
                    return;
                }
                let results = f.results(&self.rows, view);
                ui.label(trf(lang, "Materials found: {count}", &[("count", &results.len().to_string())]));
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    for r in results {
                        ui.separator();
                        ui.strong(&r.title);
                        let mut details = vec![r.region.clone()];
                        if let Some((a, b)) = r.period {
                            details.push(if a == b { a.to_string() } else { format!("{a}–{b}") });
                        }
                        if let Some(n) = r.scale {
                            details.push(format!("1:{n}"));
                        }
                        if !r.report.is_empty() {
                            details.push(format!("№ {}", r.report));
                        }
                        if !r.author.is_empty() {
                            details.push(r.author.clone());
                        }
                        ui.label(details.join(", "));
                        if !r.note.is_empty() {
                            ui.label(&r.note);
                        }
                        ui.horizontal_wrapped(|ui| {
                            ui.add(egui::Hyperlink::from_label_and_url(label(&r.access, ACCESS, lang), &r.url).open_in_new_tab(true));
                            ui.label(tr(lang, "Source"));
                            ui.add(egui::Hyperlink::from_label_and_url(&r.source, &r.source_url).open_in_new_tab(true));
                        });
                    }
                });
            });
        self.open = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Reply(Vec<u8>, net::Stats);
    impl net::Request for Reply {
        fn start(&self, url: &str) {
            assert_eq!(url, regional::URL);
        }
        fn take(&self) -> Option<Result<Vec<u8>, String>> {
            Some(Ok(self.0.clone()))
        }
        fn stats(&self) -> &net::Stats {
            &self.1
        }
    }

    #[test]
    fn regional_offline_first_open() {
        let request = |_| -> Box<dyn net::Request> { Box::new(Reply(Vec::new(), net::Stats::default())) };
        let mut catalog = Catalog::default();
        catalog.open(&request);
        let view = [57.70, 56.55, 57.85, 56.68];
        let ctx = egui::Context::default();
        let mut out = ctx.run_pass(egui::RawInput::default(), |ctx| catalog.show(ctx, Lang::EN, view, &request));
        out.textures_delta.clear();
        assert!(catalog.bundled && catalog.failed);
        catalog.filter.in_view = true;
        for q in ["Красноуфимск", "Krasnoufimsk"] {
            catalog.filter.query = q.to_owned();
            assert_eq!(catalog.filter.results(&catalog.rows, view).len(), 4);
        }
        catalog.filter.query = "O 40 XXXIV".into();
        assert!(catalog.filter.results(&catalog.rows, view).iter().any(|r| r.report == "100341"));
    }

    #[test]
    fn regional_cached_window_survives_bad_refresh() {
        let ctx = egui::Context::default();
        let calls = Cell::new(0);
        let request = |limit| -> Box<dyn net::Request> {
            assert_eq!(limit, regional::LIMIT);
            calls.set(calls.get() + 1);
            let bytes = if calls.get() == 1 {
                serde_json::json!({"version":1,"sources":[{"id":"s","url":"https://example.org/","name":"Source"}],
                "items":[{"id":"r","source_id":"s","access":"provider","url":"https://example.org/info",
                "title":"Test catalog","region":"Ural","topic":"geology","tokens":["test"]}]})
                .to_string()
                .into_bytes()
            } else {
                b"{}".to_vec()
            };
            Box::new(Reply(bytes, net::Stats::default()))
        };
        let mut catalog = Catalog::default();
        let frame = |w: &mut Catalog| {
            let mut out = ctx.run_pass(egui::RawInput::default(), |ctx| w.show(ctx, Lang::RU, [-180., -90., 180., 90.], &request));
            out.textures_delta.clear();
            out.shapes
        };
        catalog.open(&request);
        frame(&mut catalog);
        catalog.filter.query = "test".into();
        catalog.open = false;
        catalog.open(&request);
        assert_eq!(calls.get(), 1);
        let shapes = frame(&mut catalog);
        assert!(
            shapes
                .iter()
                .any(|s| matches!(&s.shape,egui::Shape::Text(t) if t.galley.text()=="Test catalog"))
        );
        catalog.refresh(&request);
        frame(&mut catalog);
        assert!(catalog.failed);
        assert_eq!(catalog.rows.len(), 1);
        assert_eq!(catalog.filter.query, "test");
    }
}
