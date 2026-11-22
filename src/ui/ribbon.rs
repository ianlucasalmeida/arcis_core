use crate::app::{ActiveView, ArcisState, RibbonTab};
use crate::bus::messages::AppCommand;
use crate::theme;
use eframe::egui::{self, RichText, Vec2};
use std::sync::mpsc::Sender;

pub const QAT_H: f32 = 28.0;
pub const RIBBON_H: f32 = 74.0;

pub fn render_qat_and_ribbon(
    ui: &mut egui::Ui,
    qat_rect: egui::Rect,
    ribbon_rect: egui::Rect,
    state: &mut ArcisState,
    tx_comando: &Sender<AppCommand>,
) {
    // 1. QUICK ACCESS TOOLBAR (QAT) + BUSCA DE COMANDOS
    ui.painter().rect_filled(qat_rect, 0.0, theme::BG_TOOLBAR);
    theme::hairline_h(ui, qat_rect, qat_rect.max.y);

    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt("qat_bar")
            .max_rect(qat_rect.shrink2(Vec2::new(8.0, 2.0))),
        |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(
                    RichText::new("ARCIS")
                        .small()
                        .strong()
                        .color(theme::ACCENT_BLUE),
                );
                ui.separator();

                if ui
                    .small_button("▶ Load")
                    .on_hover_text("Carregar DEM padrão")
                    .clicked()
                {
                    let _ = tx_comando.send(AppCommand::ProcessarTerminal("LOAD".into()));
                }
                if ui
                    .small_button("💾 Export")
                    .on_hover_text("Exportar .md / .csv")
                    .clicked()
                {
                    let _ = tx_comando.send(AppCommand::ProcessarTerminal("EXPORT".into()));
                }
                if ui
                    .small_button("⛶ Reset Cam")
                    .on_hover_text("Resetar câmera 3D")
                    .clicked()
                {
                    state.cam_yaw = 0.6;
                    state.cam_pitch = 0.7;
                    state.cam_zoom = 1.8;
                }

                ui.add_space(10.0);

                // Busca inteligente de comandos
                let cmd_resp = ui.add(
                    egui::TextEdit::singleline(&mut state.busca_comando)
                        .hint_text("Buscar comando (ex: slope, coleta, clima, etl, stem)...")
                        .desired_width(250.0),
                );
                if cmd_resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    executar_busca_comando(state, tx_comando);
                }

                // Toggles de painéis dockados
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.toggle_value(&mut state.mostrar_direita, RichText::new("◨").small())
                        .on_hover_text("Alternar Inspetor");
                    ui.toggle_value(&mut state.mostrar_console, RichText::new("⬓").small())
                        .on_hover_text("Alternar Console");
                    ui.toggle_value(&mut state.mostrar_esquerda, RichText::new("◧").small())
                        .on_hover_text("Alternar Camadas");
                });
            });
        },
    );

    // 2. RIBBON (Abas fixas + Faixa de grupos)
    ui.painter().rect_filled(ribbon_rect, 0.0, theme::BG_SUBBAR);
    theme::hairline_h(ui, ribbon_rect, ribbon_rect.max.y);

    let tabs_rect =
        egui::Rect::from_min_size(ribbon_rect.min, Vec2::new(ribbon_rect.width(), 22.0));
    let body_rect = egui::Rect::from_min_max(
        egui::pos2(ribbon_rect.min.x, tabs_rect.max.y),
        ribbon_rect.max,
    );
    theme::hairline_h(ui, tabs_rect, tabs_rect.max.y);

    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt("ribbon_tabs")
            .max_rect(tabs_rect.shrink2(Vec2::new(8.0, 1.0))),
        |ui| {
            ui.horizontal_centered(|ui| {
                let abas = [
                    (RibbonTab::Inicio, "Início"),
                    (RibbonTab::Cad, "CAD"),
                    (RibbonTab::Gis, "GIS"),
                    (RibbonTab::Stem, "STEM"),
                    (RibbonTab::Dados, "Dados"),
                    (RibbonTab::Analise, "Análise"),
                    (RibbonTab::Inserir, "Inserir"),
                    (RibbonTab::Exibir, "Exibir"),
                    (RibbonTab::Saida, "Saída"),
                ];
                for (tab, label) in abas {
                    if ui
                        .selectable_label(state.ribbon_tab == tab, RichText::new(label).small())
                        .clicked()
                    {
                        state.ribbon_tab = tab;
                        state.modulo_ativo = label.to_uppercase();
                    }
                }
            });
        },
    );

    // Conteúdo contextual da aba selecionada
    ui.scope_builder(
        egui::UiBuilder::new()
            .id_salt("ribbon_body")
            .max_rect(body_rect.shrink2(Vec2::new(8.0, 4.0))),
        |ui| {
            ui.horizontal_centered(|ui| match state.ribbon_tab {
                RibbonTab::Gis | RibbonTab::Inicio => {
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut state.busca_gis)
                            .hint_text("Cidade ou região...")
                            .desired_width(180.0),
                    );
                    if ui
                        .add_sized([90.0, 38.0], egui::Button::new("🌍 Buscar\nDEM + Sat"))
                        .clicked()
                        || (resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)))
                    {
                        let _ = tx_comando.send(AppCommand::ProcessarTerminal(format!(
                            "GEO {}",
                            state.busca_gis.trim()
                        )));
                    }

                    ui.separator();

                    if ui
                        .add_sized([86.0, 38.0], egui::Button::new("📐 Análise\nEspacial"))
                        .clicked()
                    {
                        state.win_analise = true;
                    }
                    ui.vertical(|ui| {
                        if ui.small_button("Hipsometria (ELEV)").clicked() {
                            let _ = tx_comando.send(AppCommand::ProcessarTerminal("ELEV".into()));
                        }
                        if ui.small_button("Declividade (SLOPE)").clicked() {
                            let _ = tx_comando.send(AppCommand::ProcessarTerminal("SLOPE".into()));
                        }
                    });

                    ui.separator();

                    if ui
                        .add_sized([86.0, 38.0], egui::Button::new("📍 Coleta\nde Campo"))
                        .clicked()
                    {
                        state.win_coleta = true;
                        state.active_view = ActiveView::Mapa2D;
                    }
                    ui.vertical(|ui| {
                        if ui.small_button("Ver Tabela").clicked() {
                            state.active_view = ActiveView::TabelaAtributos;
                        }
                        if ui.small_button("Limpar Pontos").clicked() {
                            state.demarcacoes.clear();
                        }
                    });
                }
                RibbonTab::Cad => {
                    if ui
                        .add_sized([82.0, 38.0], egui::Button::new("✏ Desenho\nCAD 2D"))
                        .clicked()
                    {
                        state.active_view = ActiveView::DesenhoCad;
                    }
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            let _ = ui.small_button("Linha");
                            let _ = ui.small_button("Polilinha");
                            let _ = ui.small_button("Círculo");
                        });
                        ui.horizontal(|ui| {
                            ui.toggle_value(&mut state.snap_ativo, RichText::new("OSNAP").small());
                            ui.toggle_value(&mut state.orto_ativo, RichText::new("ORTO").small());
                        });
                    });
                }
                RibbonTab::Stem | RibbonTab::Analise => {
                    if ui
                        .add_sized([92.0, 38.0], egui::Button::new("🧪 Simulação\nSTEM"))
                        .clicked()
                    {
                        state.win_stem = true;
                    }
                    if ui
                        .add_sized([92.0, 38.0], egui::Button::new("📊 Levant.\nTopográfico"))
                        .clicked()
                    {
                        state.win_analise = true;
                    }
                }
                RibbonTab::Dados => {
                    if ui
                        .add_sized([110.0, 38.0], egui::Button::new("⚙ Pipeline\nde Dados (ETL)"))
                        .clicked()
                    {
                        state.win_etl = true;
                    }
                    ui.vertical(|ui| {
                        if ui.small_button("🌧 Extrair Chuva + Calor").clicked() {
                            let _ = tx_comando.send(AppCommand::ProcessarTerminal("CLIMA".into()));
                            state.win_etl = true;
                        }
                        if ui.small_button("🔍 Ver Qualidade & Linhagem").clicked() {
                            state.win_etl = true;
                        }
                    });
                }
                RibbonTab::Exibir => {
                    for (view, lbl) in [
                        (ActiveView::Mapa2D, "🗺 Mapa 2D"),
                        (ActiveView::Cena3D, "🏔 Cena 3D"),
                        (ActiveView::DesenhoCad, "📐 CAD 2D"),
                        (ActiveView::TabelaAtributos, "📋 Tabela"),
                    ] {
                        if ui
                            .selectable_label(state.active_view == view, RichText::new(lbl).small())
                            .clicked()
                        {
                            state.active_view = view;
                        }
                    }
                }
                RibbonTab::Saida | RibbonTab::Inserir => {
                    if ui
                        .add_sized([110.0, 38.0], egui::Button::new("📄 Exportar\n.MD + .CSV"))
                        .clicked()
                    {
                        let _ = tx_comando.send(AppCommand::ProcessarTerminal("EXPORT".into()));
                    }
                }
            });
        },
    );
}

fn executar_busca_comando(state: &mut ArcisState, tx: &Sender<AppCommand>) {
    let q = state.busca_comando.trim().to_lowercase();
    if q.contains("slope") || q.contains("decliv") {
        let _ = tx.send(AppCommand::ProcessarTerminal("SLOPE".into()));
    } else if q.contains("elev") || q.contains("hipso") {
        let _ = tx.send(AppCommand::ProcessarTerminal("ELEV".into()));
    } else if q.contains("export") || q.contains("relat") {
        let _ = tx.send(AppCommand::ProcessarTerminal("EXPORT".into()));
    } else if q.contains("clima") || q.contains("chuva") || q.contains("calor") {
        let _ = tx.send(AppCommand::ProcessarTerminal("CLIMA".into()));
        state.win_etl = true;
    } else if q.contains("etl") || q.contains("pipeline") {
        state.win_etl = true;
    } else if q.contains("coleta") || q.contains("ponto") {
        state.win_coleta = true;
    } else if q.contains("analis") {
        state.win_analise = true;
    } else if q.contains("stem") || q.contains("simul") {
        state.win_stem = true;
    } else if !q.is_empty() {
        let _ = tx.send(AppCommand::ProcessarTerminal(
            state.busca_comando.trim().into(),
        ));
    }
    state.busca_comando.clear();
}