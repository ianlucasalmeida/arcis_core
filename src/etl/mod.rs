pub mod contours;
pub mod stats;

use crate::bus::messages::{AppResponse, ClimateSnapshot, EtlRunReport, QualityViolation};
use reqwest::Client;
use serde::Deserialize;
use std::sync::mpsc::Sender;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

#[derive(Deserialize)]
struct OpenMeteoClimateResp {
    hourly: HourlyClimate,
}

#[derive(Deserialize)]
struct HourlyClimate {
    temperature_2m: Vec<Option<f32>>,
    precipitation: Vec<Option<f32>>,
    soil_temperature_0cm: Vec<Option<f32>>,
    shortwave_radiation: Vec<Option<f32>>,
}

pub async fn executar_pipeline_clima(
    client: &Client,
    lat: f64,
    lon: f64,
    tx: &Sender<AppResponse>,
) {
    let inicio = Instant::now();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let run_id = format!("ETL-{}", ts % 100_000);

    let _ = tx.send(AppResponse::Log(format!(
        "[ETL:{}] Extraindo Pluviometria + Calor (Open-Meteo) em {:.4}, {:.4}...",
        run_id, lat, lon
    )));

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.5}&longitude={:.5}&hourly=temperature_2m,precipitation,soil_temperature_0cm,shortwave_radiation&forecast_days=1",
        lat, lon
    );

    let mut violacoes = Vec::new();

    if !(-90.0..=90.0).contains(&lat) || !(-180.0..=180.0).contains(&lon) {
        violacoes.push(QualityViolation {
            registro: 0,
            campo: "lat/lon".into(),
            motivo: "Coordenadas fora do domínio WGS84".into(),
        });
        let _ = tx.send(AppResponse::EtlConcluido {
            report: EtlRunReport {
                run_id,
                pipeline: "Clima → GIS/STEM".into(),
                origem: "Open-Meteo Forecast API".into(),
                destino: "Camada Térmica + Simulação STEM".into(),
                lidos: 0,
                validos: 0,
                rejeitados: 1,
                duracao_ms: inicio.elapsed().as_millis(),
                transformacoes: vec!["Validação WGS84 (Fail-Closed)".into()],
                violacoes,
            },
            clima: None,
        });
        return;
    }

    match client.get(&url).send().await {
        Ok(resp) if resp.status().is_success() => match resp.json::<OpenMeteoClimateResp>().await {
            Ok(data) => {
                let h = data.hourly;
                let total = h.temperature_2m.len();
                let mut validos = 0usize;
                let mut rejeitados = 0usize;

                let mut soma_temp_ar = 0.0f32;
                let mut max_temp_ar = f32::MIN;
                let mut soma_temp_solo = 0.0f32;
                let mut max_rad = 0.0f32;
                let mut soma_chuva = 0.0f32;
                let mut pico_chuva = 0.0f32;

                for i in 0..total {
                    let t_ar = h.temperature_2m.get(i).and_then(|v| *v);
                    let chuva = h.precipitation.get(i).and_then(|v| *v);
                    let t_solo = h.soil_temperature_0cm.get(i).and_then(|v| *v);
                    let rad = h.shortwave_radiation.get(i).and_then(|v| *v);

                    match (t_ar, chuva, t_solo, rad) {
                        (Some(ta), Some(ch), Some(ts_val), Some(r))
                            if (-60.0..=65.0).contains(&ta)
                                && (0.0..=500.0).contains(&ch)
                                && (-50.0..=90.0).contains(&ts_val)
                                && (0.0..=1500.0).contains(&r) =>
                        {
                            validos += 1;
                            soma_temp_ar += ta;
                            if ta > max_temp_ar {
                                max_temp_ar = ta;
                            }
                            soma_temp_solo += ts_val;
                            if r > max_rad {
                                max_rad = r;
                            }
                            soma_chuva += ch;
                            if ch > pico_chuva {
                                pico_chuva = ch;
                            }
                        }
                        _ => {
                            rejeitados += 1;
                            violacoes.push(QualityViolation {
                                registro: i,
                                campo: "hourly_metrics".into(),
                                motivo: "Valor nulo ou fora da faixa física aceita".into(),
                            });
                        }
                    }
                }

                let clima = if validos > 0 {
                    Some(ClimateSnapshot {
                        lat,
                        lon,
                        temp_ar_media_c: soma_temp_ar / validos as f32,
                        temp_ar_max_c: max_temp_ar,
                        temp_solo_media_c: soma_temp_solo / validos as f32,
                        radiacao_max_wm2: max_rad,
                        chuva_total_24h_mm: soma_chuva,
                        chuva_pico_mm_h: pico_chuva,
                    })
                } else {
                    None
                };

                let report = EtlRunReport {
                    run_id: run_id.clone(),
                    pipeline: "Open-Meteo Pluviometria & Calor".into(),
                    origem: "api.open-meteo.com/v1/forecast (24h)".into(),
                    destino: "GIS Inspector + STEM Hidrologia".into(),
                    lidos: total,
                    validos,
                    rejeitados,
                    duracao_ms: inicio.elapsed().as_millis(),
                    transformacoes: vec![
                        "Extract: JSON horário (24 registros)".into(),
                        "Quality Gate: not_null + domínio físico".into(),
                        "Transform: agregação térmica e pico pluviométrico".into(),
                        "Load: atualização do parâmetro STEM (mm/h)".into(),
                    ],
                    violacoes,
                };

                let _ = tx.send(AppResponse::Log(format!(
                    "[ETL:{}] Concluído em {}ms | {} válidos / {} rejeitados | Chuva 24h: {:.1}mm | Temp Máx: {:.1}°C",
                    run_id, report.duracao_ms, validos, rejeitados, soma_chuva, max_temp_ar
                )));
                let _ = tx.send(AppResponse::EtlConcluido { report, clima });
            }
            Err(e) => {
                let _ = tx.send(AppResponse::Log(format!("[ETL] Erro parse clima: {}", e)));
            }
        },
        Ok(resp) => {
            let _ = tx.send(AppResponse::Log(format!(
                "[ETL] HTTP {} ao consultar Open-Meteo",
                resp.status()
            )));
        }
        Err(e) => {
            let _ = tx.send(AppResponse::Log(format!("[ETL] Erro de rede: {}", e)));
        }
    }
}