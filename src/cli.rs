/// Órdenes de la línea de comandos. `ts4140` sin argumentos abre el instrumento.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Render {
        input: String,
        output: String,
        seconds: f32,
    },
    Init {
        path: String,
    },
    Play {
        input: String,
        seconds: f32,
    },
    App,
}

pub fn parse_args(args: &[String]) -> Result<Command, String> {
    match args.first().map(String::as_str) {
        None | Some("app") => {
            if args.len() > 1 {
                return Err("la orden app no lleva argumentos".to_string());
            }
            Ok(Command::App)
        }
        Some("init") => Ok(Command::Init {
            path: args
                .get(1)
                .cloned()
                .unwrap_or_else(|| "ts4140.json".to_string()),
        }),
        Some("render") => {
            if args.len() < 3 {
                return Err("faltan <entrada.json> y/o <salida.wav>".to_string());
            }
            let seconds = parse_secs(args.get(3), 8.0)?;
            Ok(Command::Render {
                input: args[1].clone(),
                output: args[2].clone(),
                seconds,
            })
        }
        Some("play") => {
            if args.len() < 2 {
                return Err("falta <entrada.json>".to_string());
            }
            let seconds = parse_secs(args.get(2), 10.0)?;
            Ok(Command::Play {
                input: args[1].clone(),
                seconds,
            })
        }
        Some(other) => Err(format!("orden desconocida: {other}")),
    }
}

fn parse_secs(arg: Option<&String>, default: f32) -> Result<f32, String> {
    match arg {
        None => Ok(default),
        Some(s) => {
            let v: f32 = s.parse().map_err(|_| format!("segundos inválidos: {s}"))?;
            if v.is_finite() && v >= 0.0 {
                Ok(v)
            } else {
                Err(format!("segundos inválidos: {s}"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn ordenes_validas() {
        assert_eq!(parse_args(&args(&[])), Ok(Command::App));
        assert_eq!(parse_args(&args(&["app"])), Ok(Command::App));
        assert_eq!(
            parse_args(&args(&["init"])),
            Ok(Command::Init {
                path: "ts4140.json".to_string()
            })
        );
        assert_eq!(
            parse_args(&args(&["init", "a.json"])),
            Ok(Command::Init {
                path: "a.json".to_string()
            })
        );
        assert_eq!(
            parse_args(&args(&["render", "in.json", "out.wav"])),
            Ok(Command::Render {
                input: "in.json".to_string(),
                output: "out.wav".to_string(),
                seconds: 8.0
            })
        );
        assert_eq!(
            parse_args(&args(&["render", "in.json", "out.wav", "5"])),
            Ok(Command::Render {
                input: "in.json".to_string(),
                output: "out.wav".to_string(),
                seconds: 5.0
            })
        );
        assert_eq!(
            parse_args(&args(&["play", "in.json"])),
            Ok(Command::Play {
                input: "in.json".to_string(),
                seconds: 10.0
            })
        );
        assert_eq!(
            parse_args(&args(&["play", "in.json", "3"])),
            Ok(Command::Play {
                input: "in.json".to_string(),
                seconds: 3.0
            })
        );
    }

    #[test]
    fn ordenes_invalidas() {
        assert!(parse_args(&args(&["foo"])).is_err());
        assert!(parse_args(&args(&["render", "solo.json"])).is_err());
        assert!(parse_args(&args(&["play"])).is_err());
        assert!(parse_args(&args(&["play", "in.json", "-1"])).is_err());
        assert!(parse_args(&args(&["render", "in.json", "out.wav", "xyz"])).is_err());
        assert!(parse_args(&args(&["app", "extra"])).is_err());
    }
}
