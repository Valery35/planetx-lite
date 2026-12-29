// PlanetX Lite - глобус PlanetX без QGIS.
// Copyright (C) 2026 ООО «Информ++». Лицензия Apache 2.0.
// SPDX-License-Identifier: Apache-2.0

//! Интерфейс, слой L6 - один код для программы и страницы.
//!
//! Программа и страница дают загрузчик тайлов своей платформы и место
//! для отчёта самопроверки, остальное общее.

#[cfg(feature = "addins")]
pub mod addins;
mod panorama;
pub mod aefcalc;
pub mod aefclass;
pub mod aefread;
pub mod ai;
pub mod analysis;
pub mod asterscenes;
pub mod app;
pub mod basemap;
pub mod buildings;
pub mod bathymetry;
pub mod card;
pub mod check;
pub mod cogread;
pub mod cogtiles;
pub mod canopy;
pub mod commands;
pub mod coords_text;
pub mod credits;
pub mod currents;
pub mod cutaway;
pub mod demos;
pub mod edition;
pub mod dots;
mod observations;
pub mod etomesto;
pub mod regional;
pub mod events;
pub mod export;
pub mod fieldmap;
pub mod foldercalc;
pub mod flight;
pub mod folderprops;
pub mod fonts;
pub mod datalayers;
pub mod tilesets;
pub mod gpkg;
pub mod geophysics;
pub mod netlinks;
pub mod overlayprops;
pub mod film;
pub mod overpass;
pub mod oam;
pub mod jaxaarea;
pub mod overture;
pub mod pairtiles;
pub mod placeprops;
pub mod glyphs;
pub mod gps;
pub mod grid;
pub mod gridheights;
pub mod isolines;
pub mod earthwork;
pub mod hydrocalc;
pub mod i18n;
pub mod identify;
pub mod jaxa;
pub mod globemenu;
mod examples;
pub mod input;
pub mod labels;
pub mod layers;
pub mod legend;
pub mod lidarnet;
pub mod live;
pub mod maps;
#[cfg(not(target_arch = "wasm32"))]
pub mod mcprelay;
#[cfg(not(target_arch = "wasm32"))]
pub mod rustgislink;
pub mod menulinks;
pub mod mapvalue;
pub mod marks;
pub mod mining;
pub mod munis;
pub mod models;
pub mod navpad;
pub mod pictures;
pub mod places;
pub mod pointcalc;
pub mod polar;
pub mod profile;
pub mod registry;
pub mod relief;
pub mod reliefcalc;
pub mod route;
pub mod rumsey;
pub mod modelsection;
pub mod section;
pub mod sky;
pub mod skysurvey;
pub mod ruler;
pub mod satellites;
pub mod search;
pub mod sentinel;
pub mod s2scenes;
pub mod objecttasks;
pub mod recognize;
pub mod spectral;
pub mod emit;
pub mod basemapread;
pub mod series;
pub mod settings;
pub mod share;
pub mod sheets;
pub mod subsurface;
pub mod theme;
pub mod thumbs;
pub mod timeline;
pub mod tool;
pub mod tours;
pub mod tracks;
pub mod vector;
pub mod viewexport;
pub mod volumecalc;
pub mod watermask;
pub mod wayback;
pub mod weather;
pub mod wiki;

pub use app::{LiteApp, Loaders, Report, ShotSink};
pub use check::Scenario;
pub use edition::Edition;
