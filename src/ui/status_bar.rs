use crate::app::{ActiveView, ArcisState};
use crate::theme;
use eframe::egui::{self, RichText, Vec2};

pub const STATUS_H: f32 = 22.0;

pub fn render_status_bar(ui: &mut egui::Ui, rect: egui::Rect, state: &ArcisState) {
    ui.painter().rect_filled(rect, 0.0, theme::BG_TOOLBAR);
    theme::hairline_h(ui, rect, rect.min.y);

    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt("arcis_status_bar")
            .max_rect(rect.shrink2(Vec2::new(8.0, 2.0))),
        |ui| {
            ui.horizontal_centered(|ui| {
                let coords = match state.cursor_lat_lon {
                    Some((lat, lon)) => format!("Lat: {:.5}  Lon: {:.5}", lat, lon),
                    None => "Lat: —  Lon: —".into(),
                };
                ui.label(
                    RichText::new(coords)
                        .font(theme::mono(10.5))
                        .color(theme::TEXT_PRIMARY),
                );
                ui.separator();
                ui.label(
                    RichText::new("SRC: SIRGAS 2000 (EPSG:31985)")
                        .small()
                        .color(theme::TEXT_MUTED),
                );
                ui.separator();

                let snap_txt = if state.snap_ativo {
                    "OSNAP: ON"
                } else {
                    "OSNAP: OFF"
                };
                ui.label(
                    RichText::new(snap_txt).small().color(if state.snap_ativo {
                        theme::SYS_GREEN
                    } else {
                        theme::TEXT_MUTED
                    }),
                );

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let view_lbl = match state.active_view {
                        ActiveView::Mapa2D => "View: Mapa 2D",
                        ActiveView::Cena3D => "View: Cena 3D (WGPU)",
                        ActiveView::DesenhoCad => "View: Desenho CAD",
                        ActiveView::TabelaAtributos => "View: Tabela de Atributos",
                    };
                    ui.label(
                        RichText::new(format!(
                            "{} • {} vértices • {} curvas • {} pontos",
                            view_lbl,
                            state.vertices_carregados.len(),
                            state.curvas_nivel.len(),
                            state.demarcacoes.len()
                        ))
                        .small()
                        .color(theme::TEXT_MUTED),
                    );
                });
            });
        },
    );
}