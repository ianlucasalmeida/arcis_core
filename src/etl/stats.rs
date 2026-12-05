#[derive(Clone, Debug)]
pub struct HistogramBin {
    pub min: f32,
    pub max: f32,
    pub count: usize,
    pub pct: f32,
}

#[derive(Clone, Debug)]
pub struct SeriesStats {
    pub titulo: String,
    pub unidade: String,
    pub total: usize,
    pub min: f32,
    pub max: f32,
    pub media: f32,
    pub p10: f32,
    pub p50: f32,
    pub p90: f32,
    pub valores: Vec<f32>,
}

impl SeriesStats {
    pub fn from_slice(titulo: &str, unidade: &str, raw: &[f32]) -> Option<Self> {
        let mut valores: Vec<f32> = raw.iter().copied().filter(|v| v.is_finite()).collect();
        if valores.is_empty() {
            return None;
        }
        valores.sort_by(|a, b| a.total_cmp(b));

        let n = valores.len();
        let min = valores[0];
        let max = valores[n - 1];
        let media = valores.iter().sum::<f32>() / n as f32;

        let pct_at = |p: f32| -> f32 {
            let idx = ((n - 1) as f32 * p).round() as usize;
            valores[idx.min(n - 1)]
        };

        Some(Self {
            titulo: titulo.to_string(),
            unidade: unidade.to_string(),
            total: n,
            min,
            max,
            media,
            p10: pct_at(0.10),
            p50: pct_at(0.50),
            p90: pct_at(0.90),
            valores,
        })
    }

    pub fn build_bins(&self, num_bins: usize) -> Vec<HistogramBin> {
        let k = num_bins.clamp(4, 32);
        let span = (self.max - self.min).max(1e-4);
        let step = span / k as f32;
        let mut counts = vec![0usize; k];

        for &v in &self.valores {
            let idx = (((v - self.min) / step).floor() as usize).min(k - 1);
            counts[idx] += 1;
        }

        let total_f = self.total.max(1) as f32;
        counts
            .into_iter()
            .enumerate()
            .map(|(i, count)| HistogramBin {
                min: self.min + i as f32 * step,
                max: self.min + (i + 1) as f32 * step,
                count,
                pct: (count as f32 / total_f) * 100.0,
            })
            .collect()
    }
}

#[derive(Clone, Debug)]
pub struct TerrainHistogramData {
    pub elevacao: SeriesStats,
    pub declividade: SeriesStats,
}

pub fn calcular_histogramas(elevacoes: &[f32], slopes: &[f32]) -> Option<TerrainHistogramData> {
    let elevacao = SeriesStats::from_slice("Distribuicao Altimetrica", "m", elevacoes)?;
    let declividade = SeriesStats::from_slice("Distribuicao de Declividade", "graus", slopes)?;
    Some(TerrainHistogramData {
        elevacao,
        declividade,
    })
}