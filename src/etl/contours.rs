use crate::bus::messages::{ContourSegment, EtlRunReport, QualityViolation};
use crate::workers::analysis::DatasetAtivo;
use std::fs;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

/// Gera curvas de nível (isolinhas) a partir da grade DEM usando Marching Squares,
/// aplicando Quality Gate e emitindo relatório de linhagem ETL.
pub fn gerar_curvas_de_nivel(
    ds: &DatasetAtivo,
    intervalo_m: f32,
) -> (Vec<ContourSegment>, EtlRunReport) {
    let inicio = Instant::now();
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let run_id = format!("CTR-{}", ts % 100_000);

    let intervalo = intervalo_m.max(1.0);
    let grid = ds.grid as usize;
    let mut segmentos = Vec::new();
    let mut violacoes = Vec::new();

    if grid < 2 || ds.elevacoes.len() != grid * grid {
        violacoes.push(QualityViolation {
            registro: 0,
            campo: "dem_grid".into(),
            motivo: "Grade DEM inválida ou incompleta para Marching Squares".into(),
        });
        let report = EtlRunReport {
            run_id,
            pipeline: format!("DEM → Curvas de Nível ({:.0}m)", intervalo),
            origem: ds.nome.clone(),
            destino: "Camada Vetorial 2D + GeoJSON".into(),
            lidos: ds.elevacoes.len(),
            validos: 0,
            rejeitados: 1,
            duracao_ms: inicio.elapsed().as_millis(),
            transformacoes: vec!["Quality Gate: falha de integridade da grade".into()],
            violacoes,
        };
        return (segmentos, report);
    }

    let mut min_e = f32::MAX;
    let mut max_e = f32::MIN;
    let mut rejeitados = 0usize;

    for (idx, &e) in ds.elevacoes.iter().enumerate() {
        if e.is_finite() && (-500.0..=9000.0).contains(&e) {
            if e < min_e {
                min_e = e;
            }
            if e > max_e {
                max_e = e;
            }
        } else {
            rejeitados += 1;
            violacoes.push(QualityViolation {
                registro: idx,
                campo: "elevation".into(),
                motivo: "Valor não-finito ou fora do domínio altimétrico".into(),
            });
        }
    }

    let coord = |gx: f64, gz: f64| -> (f64, f64) {
        let fx = (gx / (grid - 1) as f64) * 2.0 - 1.0;
        let fz = (gz / (grid - 1) as f64) * 2.0 - 1.0;
        (
            ds.lat_centro + fz * ds.raio_graus,
            ds.lon_centro + fx * ds.raio_graus,
        )
    };

    let start_level = (min_e / intervalo).ceil() * intervalo;
    let mut level = start_level;
    let mut niveis_gerados = 0usize;

    while level <= max_e && niveis_gerados < 120 {
        niveis_gerados += 1;

        for z in 0..(grid - 1) {
            for x in 0..(grid - 1) {
                let v00 = ds.elevacoes[z * grid + x];
                let v10 = ds.elevacoes[z * grid + (x + 1)];
                let v11 = ds.elevacoes[(z + 1) * grid + (x + 1)];
                let v01 = ds.elevacoes[(z + 1) * grid + x];

                if !(v00.is_finite() && v10.is_finite() && v11.is_finite() && v01.is_finite()) {
                    continue;
                }

                let mut pts: Vec<(f64, f64)> = Vec::with_capacity(4);
                let xf = x as f64;
                let zf = z as f64;

                // Aresta inferior: (x, z) -> (x+1, z)
                if (v00 < level) != (v10 < level) {
                    let t = ((level - v00) / (v10 - v00)).clamp(0.0, 1.0) as f64;
                    pts.push(coord(xf + t, zf));
                }
                // Aresta direita: (x+1, z) -> (x+1, z+1)
                if (v10 < level) != (v11 < level) {
                    let t = ((level - v10) / (v11 - v10)).clamp(0.0, 1.0) as f64;
                    pts.push(coord(xf + 1.0, zf + t));
                }
                // Aresta superior: (x+1, z+1) -> (x, z+1)
                if (v11 < level) != (v01 < level) {
                    let t = ((level - v11) / (v01 - v11)).clamp(0.0, 1.0) as f64;
                    pts.push(coord(xf + 1.0 - t, zf + 1.0));
                }
                // Aresta esquerda: (x, z+1) -> (x, z)
                if (v01 < level) != (v00 < level) {
                    let t = ((level - v01) / (v00 - v01)).clamp(0.0, 1.0) as f64;
                    pts.push(coord(xf, zf + 1.0 - t));
                }

                if pts.len() == 2 {
                    segmentos.push(ContourSegment {
                        elevacao: level,
                        lat1: pts[0].0,
                        lon1: pts[0].1,
                        lat2: pts[1].0,
                        lon2: pts[1].1,
                    });
                } else if pts.len() == 4 {
                    segmentos.push(ContourSegment {
                        elevacao: level,
                        lat1: pts[0].0,
                        lon1: pts[0].1,
                        lat2: pts[1].0,
                        lon2: pts[1].1,
                    });
                    segmentos.push(ContourSegment {
                        elevacao: level,
                        lat1: pts[2].0,
                        lon1: pts[2].1,
                        lat2: pts[3].0,
                        lon2: pts[3].1,
                    });
                }
            }
        }

        level += intervalo;
    }

    let validos = ds.elevacoes.len().saturating_sub(rejeitados);
    let report = EtlRunReport {
        run_id,
        pipeline: format!("DEM → Curvas de Nível ({:.0}m)", intervalo),
        origem: ds.nome.clone(),
        destino: format!("Mapa 2D ({} segmentos em {} níveis)", segmentos.len(), niveis_gerados),
        lidos: ds.elevacoes.len(),
        validos,
        rejeitados,
        duracao_ms: inicio.elapsed().as_millis(),
        transformacoes: vec![
            format!("Extract: grade {}x{} ({} cotas)", grid, grid, ds.elevacoes.len()),
            "Quality Gate: finitude + domínio altimétrico (-500m..9000m)".into(),
            format!(
                "Transform: Marching Squares (equidistância {:.0}m, {} níveis)",
                intervalo, niveis_gerados
            ),
            format!("Load: {} segmentos publicados na camada vetorial 2D", segmentos.len()),
        ],
        violacoes,
    };

    (segmentos, report)
}

/// Exporta os segmentos de curvas de nível em formato GeoJSON padrão (RFC 7946).
pub fn exportar_curvas_geojson(
    nome_base: &str,
    intervalo_m: f32,
    segmentos: &[ContourSegment],
) -> Result<String, String> {
    if segmentos.is_empty() {
        return Err("Nenhuma curva de nível disponível para exportar.".into());
    }

    fs::create_dir_all("exports").map_err(|e| format!("Falha ao criar exports/: {}", e))?;

    let nome_limpo: String = nome_base
        .chars()
        .map(|c| if c.is_alphanumeric() || c == '_' { c } else { '_' })
        .collect();
    let caminho = format!("exports/curvas_{}_{:.0}m.geojson", nome_limpo, intervalo_m);

    let mut json = String::with_capacity(segmentos.len() * 120 + 128);
    json.push_str("{\n  \"type\": \"FeatureCollection\",\n  \"features\": [\n");

    for (i, s) in segmentos.iter().enumerate() {
        let virgula = if i + 1 < segmentos.len() { "," } else { "" };
        json.push_str(&format!(
            "    {{\"type\":\"Feature\",\"properties\":{{\"elevation_m\":{:.1}}},\"geometry\":{{\"type\":\"LineString\",\"coordinates\":[[{:.6},{:.6}],[{:.6},{:.6}]]}}}}{}\n",
            s.elevacao, s.lon1, s.lat1, s.lon2, s.lat2, virgula
        ));
    }

    json.push_str("  ]\n}\n");

    fs::write(&caminho, json).map_err(|e| format!("Falha ao gravar GeoJSON: {}", e))?;
    Ok(format!("GeoJSON salvo em {} ({} feições)", caminho, segmentos.len()))
}