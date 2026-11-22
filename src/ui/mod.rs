pub mod floating_windows;
pub mod ribbon;
pub mod status_bar;

use crate::app::{ActiveView, ArcisState, PontoColeta};
use crate::bus::messages::AppCommand;
use crate::theme::{self, BG_SIDEBAR, BG_SUBBAR, BG_VIEWPORT};
use crate::workers::terminal_parser;
use eframe::egui::{self, Color32, RichText, Stroke, Vec2};
use std::sync::mpsc::Sender;

pub fn render_xcode_workspace(
    ui: &mut egui::Ui,
    state: &mut ArcisState,
    tx_comando: &Sender<AppCommand>,
) {
    let total_rect = ui.available_rect_before_wrap();
    ui.painter().rect_filled(total_rect, 0.0, BG_VIEWPORT);

    let qat_rect =
        egui::Rect::from_min_size(total_rect.min, Vec2::new(total_rect.width(), ribbon::QAT_H));
    let ribbon_rect = egui::Rect::from_min_size(
        egui::pos2(total_rect.min.x, qat_rect.max.y),
        Vec2::new(total_rect.width(), ribbon::RIBBON_H),
    );
    let status_rect = egui::Rect::from_min_max(
        egui::pos2(total_rect.min.x, total_rect.max.y - status_bar::STATUS_H),
        total_rect.max,
    );
    let body_rect = egui::Rect::from_min_max(
        egui::pos2(total_rect.min.x, ribbon_rect.max.y),
        egui::pos2(total_rect.max.x, status_rect.min.y),
    );

    // 1. QAT + RIBBON
    ribbon::render_qat_and_ribbon(ui, qat_rect, ribbon_rect, state, tx_comando);

    // 2. CORPO EM 3 COLUNAS
    let left_w = if state.mostrar_esquerda {
        theme::NAVIGATOR_W
    } else {
        0.0
    };
    let right_w = if state.mostrar_direita {
        theme::INSPECTOR_W
    } else {
        0.0
    };
    let center_w = (body_rect.width() - left_w - right_w).max(200.0);

    if state.mostrar_esquerda {
        let left_rect =
            egui::Rect::from_min_size(body_rect.min, Vec2::new(left_w, body_rect.height()));
        render_left_navigator(ui, left_rect, state);
    }

    let center_rect = egui::Rect::from_min_size(
        egui::pos2(body_rect.min.x + left_w, body_rect.min.y),
        Vec2::new(center_w, body_rect.height()),
    );
    render_center_views(ui, center_rect, state, tx_comando);

    if state.mostrar_direita {
        let right_rect = egui::Rect::from_min_size(
            egui::pos2(center_rect.max.x, body_rect.min.y),
            Vec2::new(right_w, body_rect.height()),
        );
        render_right_inspector(ui, right_rect, state, tx_comando);
    }

    // 3. BARRA DE STATUS
    status_bar::render_status_bar(ui, status_rect, state);

    // 4. JANELAS FLUTUANTES NÃO MODAIS
    floating_windows::render_floating_windows(ui.ctx(), state, tx_comando);
}

fn render_left_navigator(ui: &mut egui::Ui, rect: egui::Rect, state: &mut ArcisState) {
    ui.painter().rect_filled(rect, 0.0, BG_SIDEBAR);
    theme::hairline_v(ui, rect, rect.max.x);

    let filter_h = theme::FILTER_H;
    let content_rect =
        egui::Rect::from_min_max(rect.min, egui::pos2(rect.max.x, rect.max.y - filter_h));
    let filter_rect =
        egui::Rect::from_min_max(egui::pos2(rect.min.x, rect.max.y - filter_h), rect.max);

    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt("arcis_left_nav_body")
            .max_rect(content_rect.shrink(8.0)),
        |ui| {
            ui.vertical(|ui| {
                ui.label(theme::section_label("CAMADAS DO PROJETO"));
                ui.add_space(4.0);

                egui::ScrollArea::vertical()
                    .id_salt("arcis_scroll_camadas")
                    .show(ui, |ui| {
                        let filtro = state.filtro_hierarquia.to_lowercase();
                        for (i, camada) in state.camadas_ativas.iter().enumerate() {
                            if !filtro.is_empty() && !camada.to_lowercase().contains(&filtro) {
                                continue;
                            }
                            let selecionada = state.camada_selecionada == i;
                            if ui
                                .selectable_label(
                                    selecionada,
                                    RichText::new(format!("◆ {}", camada)).small(),
                                )
                                .clicked()
                            {
                                state.camada_selecionada = i;
                            }
                        }
                    });
            });
        },
    );

    theme::hairline_h(ui, filter_rect, filter_rect.min.y);
    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt("arcis_left_nav_filter")
            .max_rect(filter_rect.shrink2(Vec2::new(6.0, 3.0))),
        |ui| {
            ui.add(
                egui::TextEdit::singleline(&mut state.filtro_hierarquia)
                    .hint_text("Filtrar camadas...")
                    .desired_width(ui.available_width()),
            );
        },
    );
}

fn render_center_views(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    state: &mut ArcisState,
    tx_comando: &Sender<AppCommand>,
) {
    let console_h = if state.mostrar_console {
        theme::CONSOLE_H
    } else {
        0.0
    };
    let tabs_h = theme::BREADCRUMB_H;

    let tabs_rect = egui::Rect::from_min_size(rect.min, Vec2::new(rect.width(), tabs_h));
    let viewport_rect = egui::Rect::from_min_max(
        egui::pos2(rect.min.x, tabs_rect.max.y),
        egui::pos2(
            rect.max.x,
            (rect.max.y - console_h).max(tabs_rect.max.y + 80.0),
        ),
    );

    // Abas de Views no topo do viewport
    ui.painter().rect_filled(tabs_rect, 0.0, BG_SUBBAR);
    theme::hairline_h(ui, tabs_rect, tabs_rect.max.y);
    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt("arcis_center_view_tabs")
            .max_rect(tabs_rect.shrink2(Vec2::new(8.0, 2.0))),
        |ui| {
            ui.horizontal_centered(|ui| {
                for (view, lbl) in [
                    (ActiveView::Mapa2D, "🗺 Mapa 2D"),
                    (ActiveView::Cena3D, "🏔 Cena 3D"),
                    (ActiveView::DesenhoCad, "📐 Desenho CAD"),
                    (ActiveView::TabelaAtributos, "📋 Tabela de Atributos"),
                ] {
                    if ui
                        .selectable_label(state.active_view == view, RichText::new(lbl).small())
                        .clicked()
                    {
                        state.active_view = view;
                    }
                }
            });
        },
    );

    // Sobe a textura de satélite para a GPU assim que chegar do worker
    if let Some((w, h, rgba)) = state.sat_pending_rgba.take() {
        let color_img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        state.sat_texture = Some(ui.ctx().load_texture(
            "arcis_sat_mosaic",
            color_img,
            egui::TextureOptions::LINEAR,
        ));
    }

    ui.painter().rect_filled(viewport_rect, 0.0, BG_VIEWPORT);
    state.cursor_lat_lon = None;

    match state.active_view {
        ActiveView::Mapa2D => {
            if let (Some(tex), Some(meta)) = (&state.sat_texture, state.sat_meta) {
                let side = viewport_rect.width().min(viewport_rect.height());
                let img_rect =
                    egui::Rect::from_center_size(viewport_rect.center(), Vec2::splat(side));

                ui.painter().image(
                    tex.id(),
                    img_rect,
                    egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    Color32::WHITE,
                );

                let map_resp =
                    ui.interact(img_rect, ui.id().with("sat_map_click"), egui::Sense::click());
                let n = 2.0_f64.powi(meta.zoom as i32);

                let latlon_to_screen = |lat: f64, lon: f64| -> Option<egui::Pos2> {
                    let px_f = (lon + 180.0) / 360.0 * n;
                    let lat_rad = lat.to_radians();
                    let py_f = (1.0
                        - (lat_rad.tan() + 1.0 / lat_rad.cos()).ln() / std::f64::consts::PI)
                        / 2.0
                        * n;
                    let u = ((px_f - meta.tile_x0 as f64) / 3.0) as f32;
                    let v = ((py_f - meta.tile_y0 as f64) / 3.0) as f32;
                    if (-0.05..=1.05).contains(&u) && (-0.05..=1.05).contains(&v) {
                        Some(egui::pos2(
                            img_rect.min.x + u * img_rect.width(),
                            img_rect.min.y + v * img_rect.height(),
                        ))
                    } else {
                        None
                    }
                };

                // Desenha as Curvas de Nível (Marching Squares) sobre o mosaico de satélite
                if state.mostrar_curvas && !state.curvas_nivel.is_empty() {
                    let (min_e, max_e) = state
                        .metricas_ativas
                        .as_ref()
                        .map(|m| (m.min_elev, m.max_elev.max(m.min_elev + 1.0)))
                        .unwrap_or((0.0, 1000.0));

                    let clipped = ui.painter().with_clip_rect(img_rect);
                    for (idx, seg) in state.curvas_nivel.iter().enumerate() {
                        if let (Some(p1), Some(p2)) = (
                            latlon_to_screen(seg.lat1, seg.lon1),
                            latlon_to_screen(seg.lat2, seg.lon2),
                        ) {
                            let t = ((seg.elevacao - min_e) / (max_e - min_e)).clamp(0.0, 1.0);
                            let cor = Color32::from_rgba_unmultiplied(
                                (40.0 + 215.0 * t) as u8,
                                (230.0 - 90.0 * t) as u8,
                                (180.0 - 150.0 * t) as u8,
                                215,
                            );
                            clipped.line_segment([p1, p2], Stroke::new(1.4, cor));

                            // Rótulo de cota espaçado para manter o mapa limpo
                            if idx % 18 == 0 {
                                let mid = egui::pos2((p1.x + p2.x) * 0.5, (p1.y + p2.y) * 0.5);
                                clipped.text(
                                    mid,
                                    egui::Align2::CENTER_CENTER,
                                    format!("{:.0}m", seg.elevacao),
                                    theme::mono(9.5),
                                    Color32::from_rgb(255, 245, 200),
                                );
                            }
                        }
                    }
                }

                // Atualiza coordenadas do cursor na Barra de Status em tempo real
                if let Some(pos) = map_resp.hover_pos() {
                    let u = ((pos.x - img_rect.min.x) / img_rect.width()) as f64;
                    let v = ((pos.y - img_rect.min.y) / img_rect.height()) as f64;
                    let tx = meta.tile_x0 as f64 + u * 3.0;
                    let ty = meta.tile_y0 as f64 + v * 3.0;
                    let lon = tx / n * 360.0 - 180.0;
                    let lat = (std::f64::consts::PI * (1.0 - 2.0 * ty / n))
                        .sinh()
                        .atan()
                        .to_degrees();
                    state.cursor_lat_lon = Some((lat, lon));

                    if map_resp.clicked() {
                        state.coleta_lat = lat;
                        state.coleta_lon = lon;
                        if !state.win_coleta {
                            let id = format!("PT-{:03}", state.demarcacoes.len() + 1);
                            state.demarcacoes.push(PontoColeta {
                                id,
                                lat,
                                lon,
                                categoria: "Demarcação Rápida".into(),
                                observacao: String::new(),
                            });
                            let _ = tx_comando.send(AppCommand::ProcessarTerminal(format!(
                                "DEM {:.5} {:.5}",
                                lat, lon
                            )));
                        }
                    }
                }

                // Desenha pontos demarcados
                for pto in &state.demarcacoes {
                    if let Some(p) = latlon_to_screen(pto.lat, pto.lon) {
                        ui.painter().circle_filled(p, 5.0, theme::SYS_ORANGE);
                        ui.painter()
                            .circle_stroke(p, 8.0, Stroke::new(1.5, Color32::WHITE));
                        ui.painter().text(
                            p + Vec2::new(10.0, -6.0),
                            egui::Align2::LEFT_CENTER,
                            &pto.id,
                            theme::mono(10.5),
                            Color32::WHITE,
                        );
                    }
                }
            } else {
                ui.painter().text(
                    viewport_rect.center(),
                    egui::Align2::CENTER_CENTER,
                    "Clique em 'Buscar DEM + Sat' no Ribbon para carregar satélite e curvas de nível",
                    theme::mono(12.0),
                    theme::TEXT_MUTED,
                );
            }
        }
        ActiveView::Cena3D => {
            let vp_resp = ui.interact(
                viewport_rect,
                ui.id().with("arcis_viewport_3d"),
                egui::Sense::click_and_drag(),
            );
            if vp_resp.dragged() {
                let delta = vp_resp.drag_delta();
                state.cam_yaw += delta.x * 0.01;
                state.cam_pitch = (state.cam_pitch + delta.y * 0.01).clamp(0.1, 1.5);
            }
            if vp_resp.hovered() {
                let scroll = ui.input(|i| i.smooth_scroll_delta.y);
                if scroll.abs() > 0.0 {
                    state.cam_zoom = (state.cam_zoom - scroll * 0.003).clamp(0.6, 5.0);
                }
            }

            ui.painter()
                .add(eframe::egui_wgpu::Callback::new_paint_callback(
                    viewport_rect,
                    crate::render::wgpu_canvas::WgpuCallback {
                        vertices: state.vertices_carregados.clone(),
                        indices: state.indices_carregados.clone(),
                        yaw: state.cam_yaw,
                        pitch: state.cam_pitch,
                        zoom: state.cam_zoom,
                        opacity: state.opacidade_viewport,
                    },
                ));
        }
        ActiveView::DesenhoCad => {
            ui.painter().text(
                viewport_rect.center(),
                egui::Align2::CENTER_CENTER,
                "Canvas Vetorial CAD 2D (Fase 2 — Snapping & Entidades)",
                theme::mono(12.0),
                theme::TEXT_MUTED,
            );
        }
        ActiveView::TabelaAtributos => {
            ui.scope_builder(
                egui::UiBuilder::new()
                    .id_salt("arcis_tabela_view")
                    .max_rect(viewport_rect.shrink(12.0)),
                |ui| {
                    ui.label(theme::section_label("TABELA DE PONTOS COLETADOS"));
                    ui.add_space(6.0);
                    egui::ScrollArea::vertical()
                        .id_salt("arcis_scroll_tabela")
                        .show(ui, |ui| {
                            egui::Grid::new("tabela_pontos_grid")
                                .striped(true)
                                .num_columns(5)
                                .spacing(Vec2::new(16.0, 4.0))
                                .show(ui, |ui| {
                                    for h in
                                        ["ID", "Categoria", "Latitude", "Longitude", "Observação"]
                                    {
                                        ui.label(RichText::new(h).small().strong());
                                    }
                                    ui.end_row();
                                    for p in &state.demarcacoes {
                                        ui.label(RichText::new(&p.id).font(theme::mono(11.0)));
                                        ui.label(RichText::new(&p.categoria).small());
                                        ui.label(
                                            RichText::new(format!("{:.5}", p.lat))
                                                .font(theme::mono(11.0)),
                                        );
                                        ui.label(
                                            RichText::new(format!("{:.5}", p.lon))
                                                .font(theme::mono(11.0)),
                                        );
                                        ui.label(RichText::new(&p.observacao).small());
                                        ui.end_row();
                                    }
                                });
                        });
                },
            );
        }
    }

    if state.mostrar_console {
        let console_rect =
            egui::Rect::from_min_max(egui::pos2(rect.min.x, viewport_rect.max.y), rect.max);
        render_split_console(ui, console_rect, state, tx_comando);
    }
}

fn render_split_console(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    state: &mut ArcisState,
    tx_comando: &Sender<AppCommand>,
) {
    ui.painter().rect_filled(rect, 0.0, theme::BG_CONSOLE);
    theme::hairline_h(ui, rect, rect.min.y);

    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt("arcis_console_area")
            .max_rect(rect.shrink(8.0)),
        |ui| {
            ui.vertical(|ui| {
                let log_h = (ui.available_height() - 26.0).max(40.0);
                egui::ScrollArea::vertical()
                    .id_salt("arcis_scroll_console")
                    .max_height(log_h)
                    .stick_to_bottom(true)
                    .show(ui, |ui| {
                        for log in &state.historico_terminal {
                            let cor = if log.starts_with('>') {
                                theme::SYS_GREEN
                            } else if log.contains("[ERRO]") || log.contains("HTTP") {
                                theme::SYS_ORANGE
                            } else {
                                theme::TEXT_PRIMARY
                            };
                            ui.label(RichText::new(log).font(theme::mono(11.0)).color(cor));
                        }
                    });

                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new("(arcis)")
                            .font(theme::mono(11.0))
                            .color(theme::ACCENT_BLUE),
                    );
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut state.input_terminal)
                            .font(theme::mono(11.0))
                            .desired_width(ui.available_width()),
                    );
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        let cmd = terminal_parser::limpar_input(&state.input_terminal);
                        if !cmd.is_empty() {
                            let _ = tx_comando.send(AppCommand::ProcessarTerminal(cmd));
                            state.input_terminal.clear();
                        }
                        resp.request_focus();
                    }
                });
            });
        },
    );
}

fn render_right_inspector(
    ui: &mut egui::Ui,
    rect: egui::Rect,
    state: &mut ArcisState,
    tx_comando: &Sender<AppCommand>,
) {
    ui.painter().rect_filled(rect, 0.0, BG_SIDEBAR);
    theme::hairline_v(ui, rect, rect.min.x);

    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt("arcis_right_inspector")
            .max_rect(rect.shrink(theme::PANEL_PAD)),
        |ui| {
            ui.vertical(|ui| {
                ui.label(theme::section_label("PROPRIEDADES & TOOLBOX"));
                ui.add_space(6.0);

                ui.horizontal(|ui| {
                    ui.label(RichText::new("Opacidade 3D").small().color(theme::TEXT_MUTED));
                    ui.add(
                        egui::Slider::new(&mut state.opacidade_viewport, 0.0..=1.0)
                            .show_value(false),
                    );
                });
                ui.checkbox(&mut state.mostrar_curvas, "Curvas de Nível 2D");

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(6.0);

                ui.label(theme::section_label("JANELAS FLUTUANTES"));
                ui.add_space(4.0);
                ui.toggle_value(&mut state.win_analise, "📐 Análise Espacial");
                ui.toggle_value(&mut state.win_coleta, "📍 Coleta de Campo");
                ui.toggle_value(&mut state.win_stem, "🧪 Simulação STEM");
                ui.toggle_value(&mut state.win_etl, "⚙ Pipeline ETL");

                ui.add_space(10.0);
                ui.separator();
                ui.add_space(6.0);

                if let Some(m) = &state.metricas_ativas {
                    ui.label(theme::section_label("RESUMO TOPOGRÁFICO"));
                    egui::Grid::new("right_summary_grid")
                        .num_columns(2)
                        .spacing(Vec2::new(8.0, 4.0))
                        .show(ui, |ui| {
                            ui.label(RichText::new("Área").small().color(theme::TEXT_MUTED));
                            ui.label(RichText::new(format!("{:.2} km²", m.area_km2)).small());
                            ui.end_row();
                            ui.label(RichText::new("Min / Máx").small().color(theme::TEXT_MUTED));
                            ui.label(
                                RichText::new(format!("{:.1}m / {:.1}m", m.min_elev, m.max_elev))
                                    .small(),
                            );
                            ui.end_row();
                            ui.label(RichText::new("Decliv. Máx").small().color(theme::TEXT_MUTED));
                            ui.label(
                                RichText::new(format!("{:.2}°", m.declividade_max_graus)).small(),
                            );
                            ui.end_row();
                            ui.label(RichText::new("Curvas 2D").small().color(theme::TEXT_MUTED));
                            ui.label(
                                RichText::new(format!("{} seg.", state.curvas_nivel.len())).small(),
                            );
                            ui.end_row();
                        });
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        if ui.button("Export .md/.csv").clicked() {
                            let _ = tx_comando.send(AppCommand::ProcessarTerminal("EXPORT".into()));
                        }
                        if ui.button("GeoJSON").clicked() {
                            let _ = tx_comando
                                .send(AppCommand::ProcessarTerminal("EXPORT_GEOJSON".into()));
                        }
                    });
                }
            });
        },
    );
}