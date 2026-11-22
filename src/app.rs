use crate::bus::messages::{
    AppCommand, AppResponse, ArcisVertex, ClimateSnapshot, ContourSegment, DemMetrics, EtlRunReport,
};
use crate::splash::SplashState;
use eframe::egui;
use std::sync::mpsc::{Receiver, Sender};
use std::sync::Arc;

pub enum AppScreen {
    Splash(SplashState),
    Workspace,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RibbonTab {
    Inicio,
    Cad,
    Gis,
    Stem,
    Dados,
    Analise,
    Inserir,
    Exibir,
    Saida,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ActiveView {
    Mapa2D,
    Cena3D,
    DesenhoCad,
    TabelaAtributos,
}

#[derive(Clone, Copy)]
pub struct SatMapMeta {
    pub zoom: u8,
    pub tile_x0: i32,
    pub tile_y0: i32,
}

#[derive(Clone)]
pub struct PontoColeta {
    pub id: String,
    pub lat: f64,
    pub lon: f64,
    pub categoria: String,
    pub observacao: String,
}

pub struct ArcisState {
    pub ribbon_tab: RibbonTab,
    pub active_view: ActiveView,
    pub modulo_ativo: String,
    pub busca_comando: String,
    pub busca_gis: String,
    pub camadas_ativas: Vec<String>,
    pub camada_selecionada: usize,
    pub historico_terminal: Vec<String>,
    pub input_terminal: String,
    pub filtro_hierarquia: String,
    pub opacidade_viewport: f32,
    pub snap_ativo: bool,
    pub orto_ativo: bool,
    pub mostrar_esquerda: bool,
    pub mostrar_direita: bool,
    pub mostrar_console: bool,
    // Janelas flutuantes não modais
    pub win_analise: bool,
    pub win_coleta: bool,
    pub win_stem: bool,
    pub win_etl: bool,
    // Formulário de Coleta de Campo
    pub coleta_id: String,
    pub coleta_categoria: String,
    pub coleta_obs: String,
    pub coleta_lat: f64,
    pub coleta_lon: f64,
    // Parâmetros de Simulação STEM
    pub stem_precipitacao_mm_h: f32,
    pub stem_coef_runoff: f32,
    pub stem_vazao_pico_m3s: Option<f64>,
    // ETL: Histórico de Execuções, Qualidade, Linhagem, Clima e Curvas de Nível
    pub etl_runs: Vec<EtlRunReport>,
    pub clima_ativo: Option<ClimateSnapshot>,
    pub curvas_nivel: Vec<ContourSegment>,
    pub mostrar_curvas: bool,
    pub intervalo_curvas_m: f32,
    // Câmera Orbital 3D e Cursor
    pub cam_yaw: f32,
    pub cam_pitch: f32,
    pub cam_zoom: f32,
    pub cursor_lat_lon: Option<(f64, f64)>,
    // Mapa de Satélite 2D e Pontos Coletados
    pub sat_texture: Option<egui::TextureHandle>,
    pub sat_pending_rgba: Option<(u32, u32, Vec<u8>)>,
    pub sat_meta: Option<SatMapMeta>,
    pub demarcacoes: Vec<PontoColeta>,
    // Dados reais da GPU e Levantamento
    pub vertices_carregados: Arc<Vec<ArcisVertex>>,
    pub indices_carregados: Arc<Vec<u32>>,
    pub metricas_ativas: Option<DemMetrics>,
}

pub struct ArcisApp {
    pub screen: AppScreen,
    pub state: ArcisState,
    pub tx_comando: Sender<AppCommand>,
    pub rx_resposta: Receiver<AppResponse>,
}

impl ArcisApp {
    pub fn new(tx_comando: Sender<AppCommand>, rx_resposta: Receiver<AppResponse>) -> Self {
        Self {
            screen: AppScreen::Splash(SplashState::new()),
            state: ArcisState {
                ribbon_tab: RibbonTab::Gis,
                active_view: ActiveView::Mapa2D,
                modulo_ativo: "GIS".into(),
                busca_comando: String::new(),
                busca_gis: "Garanhuns, PE".into(),
                camadas_ativas: Vec::new(),
                camada_selecionada: 0,
                historico_terminal: vec![
                    "[SYSTEM] Arcis Desktop pronto. Busque uma região para gerar DEM 3D + Satélite + Curvas de Nível.".into(),
                ],
                input_terminal: String::new(),
                filtro_hierarquia: String::new(),
                opacidade_viewport: 1.0,
                snap_ativo: true,
                orto_ativo: false,
                mostrar_esquerda: true,
                mostrar_direita: true,
                mostrar_console: true,
                win_analise: false,
                win_coleta: false,
                win_stem: false,
                win_etl: false,
                coleta_id: "PT-001".into(),
                coleta_categoria: "Controle Topográfico".into(),
                coleta_obs: String::new(),
                coleta_lat: -8.1159,
                coleta_lon: -35.0154,
                stem_precipitacao_mm_h: 45.0,
                stem_coef_runoff: 0.45,
                stem_vazao_pico_m3s: None,
                etl_runs: Vec::new(),
                clima_ativo: None,
                curvas_nivel: Vec::new(),
                mostrar_curvas: true,
                intervalo_curvas_m: 10.0,
                cam_yaw: 0.6,
                cam_pitch: 0.7,
                cam_zoom: 1.8,
                cursor_lat_lon: None,
                sat_texture: None,
                sat_pending_rgba: None,
                sat_meta: None,
                demarcacoes: Vec::new(),
                vertices_carregados: Arc::new(Vec::new()),
                indices_carregados: Arc::new(Vec::new()),
                metricas_ativas: None,
            },
            tx_comando,
            rx_resposta,
        }
    }

    pub fn ler_mensagens_background(&mut self) {
        while let Ok(msg) = self.rx_resposta.try_recv() {
            match msg {
                AppResponse::Log(texto) => self.state.historico_terminal.push(texto),
                AppResponse::OperacaoConcluida {
                    nome_camada,
                    vertices,
                    indices,
                    metrics,
                } => {
                    if !self.state.camadas_ativas.contains(&nome_camada) {
                        self.state.camadas_ativas.push(nome_camada);
                    }
                    self.state.camada_selecionada =
                        self.state.camadas_ativas.len().saturating_sub(1);
                    self.state.vertices_carregados = Arc::new(vertices);
                    self.state.indices_carregados = Arc::new(indices);
                    self.state.metricas_ativas = Some(metrics);
                    self.state
                        .historico_terminal
                        .push("[GPU] Malha 3D atualizada na placa de vídeo.".into());
                }
                AppResponse::MapaSatelitePronto {
                    zoom,
                    tile_x0,
                    tile_y0,
                    width,
                    height,
                    rgba,
                } => {
                    self.state.sat_meta = Some(SatMapMeta {
                        zoom,
                        tile_x0,
                        tile_y0,
                    });
                    self.state.sat_pending_rgba = Some((width, height, rgba));
                }
                AppResponse::EtlConcluido { report, clima } => {
                    if let Some(c) = clima {
                        if c.chuva_pico_mm_h > 0.0 {
                            self.state.stem_precipitacao_mm_h = c.chuva_pico_mm_h.clamp(5.0, 180.0);
                        }
                        let camada_clima = format!("Clima_{:.2}_{:.2}.etl", c.lat, c.lon);
                        if !self.state.camadas_ativas.contains(&camada_clima) {
                            self.state.camadas_ativas.push(camada_clima);
                        }
                        self.state.clima_ativo = Some(c);
                    }
                    self.state.etl_runs.push(report);
                }
                AppResponse::CurvasProntas {
                    intervalo_m,
                    segmentos,
                    report,
                } => {
                    self.state.intervalo_curvas_m = intervalo_m;
                    self.state.curvas_nivel = segmentos;
                    let camada_curvas = format!("Curvas_Nivel_{:.0}m.geojson", intervalo_m);
                    if !self.state.camadas_ativas.contains(&camada_curvas) {
                        self.state.camadas_ativas.push(camada_curvas);
                    }
                    self.state.etl_runs.push(report);
                }
            }
        }
    }
}