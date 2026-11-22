use bytemuck::{Pod, Zeroable};

#[repr(C)]
#[derive(Copy, Clone, Debug, Pod, Zeroable)]
pub struct ArcisVertex {
    pub position: [f32; 3],
    pub color: [f32; 3],
}

#[derive(Clone, Debug)]
pub struct DemMetrics {
    pub lat_centro: f64,
    pub lon_centro: f64,
    pub grid_size: u32,
    pub min_elev: f32,
    pub max_elev: f32,
    pub media_elev: f32,
    pub amplitude: f32,
    pub rugosidade: f32,
    pub declividade_media_graus: f32,
    pub declividade_max_graus: f32,
    pub area_km2: f64,
    pub volume_corte_m3: f64,
    pub modo_visualizacao: String,
}

#[derive(Clone, Debug)]
pub struct ClimateSnapshot {
    pub lat: f64,
    pub lon: f64,
    pub temp_ar_media_c: f32,
    pub temp_ar_max_c: f32,
    pub temp_solo_media_c: f32,
    pub radiacao_max_wm2: f32,
    pub chuva_total_24h_mm: f32,
    pub chuva_pico_mm_h: f32,
}

#[derive(Clone, Debug)]
pub struct ContourSegment {
    pub elevacao: f32,
    pub lat1: f64,
    pub lon1: f64,
    pub lat2: f64,
    pub lon2: f64,
}

#[derive(Clone, Debug)]
pub struct QualityViolation {
    pub registro: usize,
    pub campo: String,
    pub motivo: String,
}

#[derive(Clone, Debug)]
pub struct EtlRunReport {
    pub run_id: String,
    pub pipeline: String,
    pub origem: String,
    pub destino: String,
    pub lidos: usize,
    pub validos: usize,
    pub rejeitados: usize,
    pub duracao_ms: u128,
    pub transformacoes: Vec<String>,
    pub violacoes: Vec<QualityViolation>,
}

pub enum AppCommand {
    ProcessarTerminal(String),
}

pub enum AppResponse {
    Log(String),
    OperacaoConcluida {
        nome_camada: String,
        vertices: Vec<ArcisVertex>,
        indices: Vec<u32>,
        metrics: DemMetrics,
    },
    MapaSatelitePronto {
        zoom: u8,
        tile_x0: i32,
        tile_y0: i32,
        width: u32,
        height: u32,
        rgba: Vec<u8>,
    },
    EtlConcluido {
        report: EtlRunReport,
        clima: Option<ClimateSnapshot>,
    },
    CurvasProntas {
        intervalo_m: f32,
        segmentos: Vec<ContourSegment>,
        report: EtlRunReport,
    },
}