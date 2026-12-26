use std::path::Path;

use crate::sound::TABLE_LEN;

pub fn write_wav(path: &Path, samples: &[f32], sr: u32) -> Result<(), String> {
    let data_len = (samples.len() * 2) as u32;
    let mut b = Vec::with_capacity(44 + samples.len() * 2);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&(36 + data_len).to_le_bytes());
    b.extend_from_slice(b"WAVE");
    b.extend_from_slice(b"fmt ");
    b.extend_from_slice(&16u32.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&1u16.to_le_bytes());
    b.extend_from_slice(&sr.to_le_bytes());
    b.extend_from_slice(&(sr * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&data_len.to_le_bytes());
    for &s in samples {
        let v = (s.clamp(-1.0, 1.0) * i16::MAX as f32) as i16;
        b.extend_from_slice(&v.to_le_bytes());
    }
    std::fs::write(path, b).map_err(|e| e.to_string())
}

/// Lee un WAV en memoria. Soporta PCM 8/16 bits y float 32, mono o multicanal
/// (devuelve la mezcla a mono) y devuelve (muestras, frecuencia de muestreo).
pub fn read_wav(bytes: &[u8]) -> Result<(Vec<f32>, u32), String> {
    if bytes.len() < 12 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("no es un archivo WAV válido".into());
    }
    let mut pos = 12usize;
    let mut fmt: Option<(u16, u16, u32, u16)> = None;
    let mut data: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let size = u32::from_le_bytes(bytes[pos + 4..pos + 8].try_into().unwrap()) as usize;
        let start = pos + 8;
        let end = start.saturating_add(size).min(bytes.len());
        match id {
            b"fmt " => {
                if end - start < 16 {
                    return Err("cabecera fmt incompleta".into());
                }
                let f = &bytes[start..end];
                fmt = Some((
                    u16::from_le_bytes(f[0..2].try_into().unwrap()),
                    u16::from_le_bytes(f[2..4].try_into().unwrap()),
                    u32::from_le_bytes(f[4..8].try_into().unwrap()),
                    u16::from_le_bytes(f[14..16].try_into().unwrap()),
                ));
            }
            b"data" => data = Some(&bytes[start..end]),
            _ => {}
        }
        pos = start + size + (size & 1);
    }
    let (format, channels, sr, bits) = fmt.ok_or_else(|| "falta la cabecera fmt".to_string())?;
    let body = data.ok_or_else(|| "el WAV no tiene datos".to_string())?;
    let channels = channels.max(1) as usize;
    let samples: Vec<f32> = match (format, bits) {
        (1, 8) => body.iter().map(|&b| (b as f32 - 128.0) / 128.0).collect(),
        (1, 16) => body
            .chunks_exact(2)
            .map(|c| i16::from_le_bytes([c[0], c[1]]) as f32 / 32_768.0)
            .collect(),
        (1, 24) => body
            .chunks_exact(3)
            .map(|c| {
                let v = ((c[2] as i32) << 16 | (c[1] as i32) << 8 | c[0] as i32) << 8 >> 8;
                v as f32 / 8_388_608.0
            })
            .collect(),
        (3, 32) => body
            .chunks_exact(4)
            .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
            .collect(),
        _ => {
            return Err(format!(
            "formato WAV no soportado (formato {format}, {bits} bits); usa PCM 8/16/24 o float 32"
        ))
        }
    };
    if samples.is_empty() {
        return Err("el WAV no tiene muestras".into());
    }
    let mono: Vec<f32> = if channels == 1 {
        samples
    } else {
        samples
            .chunks(channels)
            .map(|fr| fr.iter().sum::<f32>() / fr.len() as f32)
            .collect()
    };
    Ok((mono, sr))
}

/// Extrae una vuelta de la señal: busca un ciclo entre dos cruces ascendentes por cero
/// (si solo hay uno, usa el resto del archivo), quita la continua, normaliza y remuestrea a 2048.
pub fn table_from_samples(samples: &[f32]) -> Result<Vec<f32>, String> {
    if samples.len() < 64 {
        return Err("el WAV es demasiado corto para sacar una vuelta".into());
    }
    let start = (1..samples.len())
        .find(|&i| samples[i - 1] <= 0.0 && samples[i] > 0.0)
        .ok_or_else(|| {
            "no se encontró un ciclo (¿está en silencio o no empieza en cruz?)".to_string()
        })?;
    let end = ((start + 1)..samples.len())
        .find(|&i| samples[i - 1] <= 0.0 && samples[i] > 0.0)
        .unwrap_or(samples.len());
    let cycle_len = end.saturating_sub(start);
    if cycle_len < 16 {
        return Err("el WAV no tiene un ciclo utilizable".into());
    }
    let cycle: Vec<f32> = (0..cycle_len)
        .map(|i| samples[(start + i) % samples.len()])
        .collect();
    let mean = cycle.iter().sum::<f32>() / cycle_len as f32;
    let mut out: Vec<f32> = (0..TABLE_LEN)
        .map(|i| (i as f32 / TABLE_LEN as f32) * cycle_len as f32)
        .map(|p| {
            let i = p.floor() as usize % cycle_len;
            let j = (i + 1) % cycle_len;
            let f = p - p.floor();
            (cycle[i] - mean) + ((cycle[j] - mean) - (cycle[i] - mean)) * f
        })
        .collect();
    let peak = out.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
    if peak < 1e-4 {
        return Err("el WAV parece estar en silencio".into());
    }
    for x in &mut out {
        *x /= peak;
    }
    Ok(out)
}

/// De bytes de un WAV a tabla de una vuelta de 2048 muestras.
pub fn wav_to_table(bytes: &[u8]) -> Result<Vec<f32>, String> {
    let (samples, _sr) = read_wav(bytes)?;
    table_from_samples(&samples)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sound::{builtin_waves, lookup};

    #[test]
    fn cabecera_wav_correcta() {
        let samples = vec![0.0f32, 0.5, -0.5, 1.0, -1.0];
        let path = std::env::temp_dir().join(format!("ts4140_wav_{}.wav", std::process::id()));
        write_wav(&path, &samples, 48_000).unwrap();
        let b = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        assert_eq!(b.len(), 44 + samples.len() * 2);
        assert_eq!(&b[0..4], b"RIFF");
        assert_eq!(&b[8..16], b"WAVEfmt ");
        assert_eq!(u32::from_le_bytes(b[24..28].try_into().unwrap()), 48_000);
        assert_eq!(u16::from_le_bytes(b[34..36].try_into().unwrap()), 16);
        assert_eq!(&b[36..40], b"data");
        assert_eq!(i16::from_le_bytes(b[44..46].try_into().unwrap()), 0);
        assert_eq!(i16::from_le_bytes(b[46..48].try_into().unwrap()), 16_383);
    }

    #[test]
    fn leer_wav_ida_y_vuelta() {
        let samples = vec![0.0f32, 0.25, -0.25, 0.5, -0.5, 0.75, -0.75];
        let path = std::env::temp_dir().join(format!("ts4140_wav2_{}.wav", std::process::id()));
        write_wav(&path, &samples, 44_100).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        std::fs::remove_file(&path).unwrap();
        let (got, sr) = read_wav(&bytes).unwrap();
        assert_eq!(sr, 44_100);
        assert_eq!(got.len(), samples.len());
        for (a, b) in got.iter().zip(&samples) {
            assert!((a - b).abs() < 1e-4, "{a} vs {b}");
        }
    }

    #[test]
    fn wav_a_tabla_saca_un_ciclo_normalizado() {
        let sine = builtin_waves()
            .into_iter()
            .find(|t| t.name == "seno")
            .unwrap();
        let mut samples = Vec::new();
        for _ in 0..2 {
            samples.extend_from_slice(&sine.data[..]);
        }
        let bytes = {
            let path = std::env::temp_dir().join(format!("ts4140_wav3_{}.wav", std::process::id()));
            write_wav(&path, &samples, 48_000).unwrap();
            let b = std::fs::read(&path).unwrap();
            std::fs::remove_file(&path).unwrap();
            b
        };
        let table = wav_to_table(&bytes).unwrap();
        assert_eq!(table.len(), TABLE_LEN);
        let peak = table.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
        assert!((peak - 1.0).abs() < 1e-3);
        // correlación alta con el seno de ejemplo (mismo ciclo, casi mismo punto de partida)
        let mut num = 0.0f32;
        let mut da = 0.0f32;
        let mut db = 0.0f32;
        for (a, b) in table.iter().zip(sine.data.iter()) {
            num += a * b;
            da += a * a;
            db += b * b;
        }
        let corr = num / (da.sqrt() * db.sqrt());
        assert!(corr > 0.99, "correlación {corr}");
    }

    #[test]
    fn wav_en_silencio_es_error() {
        let bytes = {
            let path = std::env::temp_dir().join(format!("ts4140_wav4_{}.wav", std::process::id()));
            write_wav(&path, &vec![0.0f32; 512], 48_000).unwrap();
            let b = std::fs::read(&path).unwrap();
            std::fs::remove_file(&path).unwrap();
            b
        };
        assert!(read_wav(&bytes).is_ok());
        let err = table_from_samples(&vec![0.0f32; 512]).unwrap_err();
        assert!(err.contains("ciclo") || err.contains("silencio"), "{err}");
        assert!(table_from_samples(&[0.1; 10]).is_err());
        assert!(read_wav(b"esto no es wav").is_err());
        // lookup importado para que no quede sin usar en este módulo
        assert_eq!(lookup(&[1.0, 0.0], 0.25), 0.5);
    }
}
