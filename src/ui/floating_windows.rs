use crate::app::{ActiveView, ArcisState, PontoColeta};
use crate::bus::messages::AppCommand;
use crate::theme;
use eframe::egui::{self, RichText, Vec2};
use std::sync::mpsc::Sender;

pub fn render_floating_windows(
    ctx: &egui::Context,
    state: &mut ArcisState,
    tx_comando: &Sender<AppCommand>,
) {
    // 1. JANELA FLUTUANTE: ANÁLISE ESPACIAL & TOPOGRÁFICA
    egui::Window::new("Análise Espacial — Topografia & Curvas de Nível")
        .open(&mut state.win_analise)
        .default_width(340.0)
        .resizable(true)
        .show(ctx, |ui| {
            ui.label(theme::section_label("MODO DE RENDERIZAÇÃO GPU"));
            ui.horizontal(|ui| {
                if ui.button("Hipsometria (Elevação)").clicked() {
                    let _ = tx_comando.send(AppCommand::ProcessarTerminal("ELEV".into()));
                    state.active_view = ActiveView::Cena3D;
                }
                if ui.button("Mapa de Declividade").clicked() {
                    let _ = tx_comando.send(AppCommand::ProcessarTerminal("SLOPE".into()));
                    state.active_view = ActiveView::Cena3D;
                }
            });

            ui.add_space(6.0);
            ui.separator();
            ui.label(theme::section_label("CURVAS DE NÍVEL (MARCHING SQUARES)"));
            ui.checkbox(&mut state.mostrar_curvas, "Exibir curvas sobre o satélite 2D");
            ui.add(
                egui::Slider::new(&mut state.intervalo_curvas_m, 2.0..=50.0)
                    .step_by(1.0)
                    .text("Equidistância (m)"),
            );
            ui.horizontal(|ui| {
                if ui.button("Recalcular Curvas").clicked() {
                    let _ = tx_comando.send(AppCommand::ProcessarTerminal(format!(
                        "CONTOUR {:.0}",
                        state.intervalo_curvas_m
                    )));
                    state.active_view = ActiveView::Mapa2D;
                }
                if ui.button("Exportar GeoJSON").clicked() {
                    let _ = tx_comando.send(AppCommand::ProcessarTerminal("EXPORT_GEOJSON".into()));
                }
            });

            ui.add_space(6.0);
            ui.separator();

            if let Some(m) = &state.metricas_ativas {
                ui.label(theme::section_label("RESULTADOS DO LEVANTAMENTO"));
                egui::Grid::new("win_analise_grid")
                    .num_columns(2)
                    .spacing(Vec2::new(12.0, 4.0))
                    .show(ui, |ui| {
                        ui.label("Área Levantada:");
                        ui.label(format!("{:.3} km²", m.area_km2));
                        ui.end_row();
                        ui.label("Cota Min / Máx:");
                        ui.label(format!("{:.1} m / {:.1} m", m.min_elev, m.max_elev));
                        ui.end_row();
                        ui.label("Rugosidade (σ):");
                        ui.label(format!("{:.2} m", m.rugosidade));
                        ui.end_row();
                        ui.label("Declividade Máx:");
                        ui.label(format!("{:.2}°", m.declividade_max_graus));
                        ui.end_row();
                        ui.label("Volume de Corte:");
                        ui.label(format!("{:.0} m³", m.volume_corte_m3));
                        ui.end_row();
                        ui.label("Segmentos de Curva:");
                        ui.label(format!("{}", state.curvas_nivel.len()));
                        ui.end_row();
                    });

                ui.add_space(8.0);
                if ui.button("Exportar Relatório (.md + .csv)").clicked() {
                    let _ = tx_comando.send(AppCommand::ProcessarTerminal("EXPORT".into()));
                }
            } else {
                ui.label(
                    RichText::new("Nenhum DEM carregado. Use 'Buscar DEM + Sat' no Ribbon.")
                        .small()
                        .color(theme::TEXT_MUTED),
                );
            }
        });

    // 2. JANELA FLUTUANTE: COLETA DE CAMPO
    egui::Window::new("Coleta de Campo — Novo Ponto")
        .open(&mut state.win_coleta)
        .default_width(300.0)
        .resizable(true)
        .show(ctx, |ui| {
            ui.label(
                RichText::new("Dica: clique no Mapa 2D para preencher Lat/Lon automaticamente.")
                    .small()
                    .color(theme::TEXT_MUTED),
            );
            ui.add_space(6.0);

            egui::Grid::new("win_coleta_grid")
                .num_columns(2)
                .spacing(Vec2::new(8.0, 5.0))
                .show(ui, |ui| {
                    ui.label("ID do Ponto:");
                    ui.text_edit_singleline(&mut state.coleta_id);
                    ui.end_row();

                    ui.label("Categoria:");
                    ui.text_edit_singleline(&mut state.coleta_categoria);
                    ui.end_row();

                    ui.label("Latitude:");
                    ui.add(
                        egui::DragValue::new(&mut state.coleta_lat)
                            .speed(0.0001)
                            .fixed_decimals(5),
                    );
                    ui.end_row();

                    ui.label("Longitude:");
                    ui.add(
                        egui::DragValue::new(&mut state.coleta_lon)
                            .speed(0.0001)
                            .fixed_decimals(5),
                    );
                    ui.end_row();

                    ui.label("Observação:");
                    ui.text_edit_singleline(&mut state.coleta_obs);
                    ui.end_row();
                });

            ui.add_space(8.0);
            if ui.button("Salvar Ponto & Analisar DEM").clicked() {
                let novo = PontoColeta {
                    id: state.coleta_id.clone(),
                    lat: state.coleta_lat,
                    lon: state.coleta_lon,
                    categoria: state.coleta_categoria.clone(),
                    observacao: state.coleta_obs.clone(),
                };
                let _ = tx_comando.send(AppCommand::ProcessarTerminal(format!(
                    "DEM {:.5} {:.5}",
                    novo.lat, novo.lon
                )));
                state.demarcacoes.push(novo);
                state.coleta_id = format!("PT-{:03}", state.demarcacoes.len() + 1);
                state.coleta_obs.clear();
            }
        });

    // 3. JANELA FLUTUANTE: SIMULAÇÃO STEM (Escoamento Superficial)
    egui::Window::new("Simulação STEM — Hidrologia (Método Racional)")
        .open(&mut state.win_stem)
        .default_width(330.0)
        .resizable(true)
        .show(ctx, |ui| {
            ui.label(theme::section_label("PARÂMETROS DE ENTRADA"));
            ui.add(
                egui::Slider::new(&mut state.stem_precipitacao_mm_h, 5.0..=180.0)
                    .text("Precipitação (mm/h)"),
            );
            ui.add(
                egui::Slider::new(&mut state.stem_coef_runoff, 0.1..=0.95)
                    .text("Coef. Escoamento (C)"),
            );

            ui.add_space(6.0);
            if let Some(m) = &state.metricas_ativas {
                ui.label(
                    RichText::new(format!(
                        "Área da bacia ativa: {:.3} km² | Declividade méd: {:.2}°",
                        m.area_km2, m.declividade_media_graus
                    ))
                    .small()
                    .color(theme::TEXT_MUTED),
                );
                ui.add_space(4.0);
                if ui.button("Executar Simulação (Q = C·i·A / 3.6)").clicked() {
                    let q = (state.stem_coef_runoff as f64
                        * state.stem_precipitacao_mm_h as f64
                        * m.area_km2)
                        / 3.6;
                    state.stem_vazao_pico_m3s = Some(q);
                }

                if let Some(q) = state.stem_vazao_pico_m3s {
                    ui.add_space(6.0);
                    ui.separator();
                    ui.label(
                        RichText::new(format!("Vazão de Pico Estimada: {:.2} m³/s", q))
                            .strong()
                            .color(theme::SYS_GREEN),
                    );
                }
            } else {
                ui.label(
                    RichText::new("Carregue uma área DEM primeiro para vincular a área (km²).")
                        .small()
                        .color(theme::SYS_ORANGE),
                );
            }
        });

    // 4. JANELA FLUTUANTE: PIPELINE DE DADOS (ETL + QUALIDADE + LINHAGEM)
    egui::Window::new("Pipeline de Dados — ETL, Qualidade & Linhagem")
        .open(&mut state.win_etl)
        .default_width(380.0)
        .resizable(true)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                if ui.button("▶ ETL: Chuva & Calor").clicked() {
                    let _ = tx_comando.send(AppCommand::ProcessarTerminal("CLIMA".into()));
                }
                if ui.button("▶ ETL: Curvas de Nível").clicked() {
                    let _ = tx_comando.send(AppCommand::ProcessarTerminal(format!(
                        "CONTOUR {:.0}",
                        state.intervalo_curvas_m
                    )));
                }
                if ui.button("Exportar GeoJSON").clicked() {
                    let _ = tx_comando.send(AppCommand::ProcessarTerminal("EXPORT_GEOJSON".into()));
                }
            });

            if let Some(c) = &state.clima_ativo {
                ui.add_space(6.0);
                ui.separator();
                ui.label(theme::section_label("DADOS CLIMÁTICOS CARREGADOS (24H)"));
                egui::Grid::new("etl_clima_grid")
                    .num_columns(2)
                    .spacing(Vec2::new(12.0, 4.0))
                    .show(ui, |ui| {
                        ui.label("Temp. Ar (Méd / Máx):");
                        ui.label(format!("{:.1}°C / {:.1}°C", c.temp_ar_media_c, c.temp_ar_max_c));
                        ui.end_row();
                        ui.label("Temp. Solo (0cm):");
                        ui.label(format!("{:.1}°C", c.temp_solo_media_c));
                        ui.end_row();
                        ui.label("Radiação Solar Máx:");
                        ui.label(format!("{:.0} W/m²", c.radiacao_max_wm2));
                        ui.end_row();
                        ui.label("Pluviometria 24h / Pico:");
                        ui.label(format!(
                            "{:.1} mm / {:.1} mm/h",
                            c.chuva_total_24h_mm, c.chuva_pico_mm_h
                        ));
                        ui.end_row();
                    });
            }

            ui.add_space(8.0);
            ui.separator();
            ui.label(theme::section_label("QUALIDADE & LINHAGEM (ÚLTIMA EXECUÇÃO)"));

            if let Some(r) = state.etl_runs.last() {
                ui.label(
                    RichText::new(format!(
                        "{} • {} ({} ms)",
                        r.run_id, r.pipeline, r.duracao_ms
                    ))
                    .font(theme::mono(10.5))
                    .color(theme::ACCENT_BLUE),
                );
                ui.label(
                    RichText::new(format!("Origem: {}  →  Destino: {}", r.origem, r.destino))
                        .small()
                        .color(theme::TEXT_MUTED),
                );
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("Válidos: {}", r.validos))
                            .small()
                            .color(theme::SYS_GREEN),
                    );
                    ui.label(
                        RichText::new(format!("Rejeitados: {}", r.rejeitados))
                            .small()
                            .color(if r.rejeitados > 0 {
                                theme::SYS_ORANGE
                            } else {
                                theme::TEXT_MUTED
                            }),
                    );
                });
                ui.add_space(4.0);
                for passo in &r.transformacoes {
                    ui.label(RichText::new(format!("  ↳ {}", passo)).font(theme::mono(10.0)));
                }
            } else {
                ui.label(
                    RichText::new("Nenhuma execução ETL ainda. Clique em um pipeline acima.")
                        .small()
                        .color(theme::TEXT_MUTED),
                );
            }
        });
}