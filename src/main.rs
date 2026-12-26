use std::path::Path;
use std::time::Duration;

use ts4140::audio::AudioOut;
use ts4140::cli::{parse_args, Command};
use ts4140::engine;
use ts4140::live;
use ts4140::player;
use ts4140::score::Score;
use ts4140::store::{JsonFileStore, ScoreStore};
use ts4140::wav;

fn load_or_exit(path: &str) -> Score {
    match JsonFileStore::new(path).load() {
        Ok(Some(s)) => s,
        Ok(None) => {
            eprintln!("no existe {path}");
            std::process::exit(1);
        }
        Err(e) => {
            eprintln!("no se pudo leer {path}: {e}");
            std::process::exit(1);
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = match parse_args(&args) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{e}\nuso: ts4140 render <in.json> <out.wav> [s] | init [out.json] | play <in.json> [s] | app");
            std::process::exit(2);
        }
    };
    match cmd {
        Command::Render {
            input,
            output,
            seconds,
        } => {
            let score = load_or_exit(&input);
            let sound = ts4140::files::sound_from_score(&score);
            let samples = player::render_with(&engine::compile(&score), &sound, seconds, 48_000);
            wav::write_wav(Path::new(&output), &samples, 48_000).unwrap_or_else(|e| {
                eprintln!("no se pudo escribir {output}: {e}");
                std::process::exit(1);
            });
            println!(
                "escrito {output}: {} muestras ({} s, 48000 Hz)",
                samples.len(),
                seconds
            );
        }
        Command::Init { path } => {
            JsonFileStore::new(&path)
                .save(&Score::default())
                .unwrap_or_else(|e| {
                    eprintln!("no se pudo guardar {path}: {e}");
                    std::process::exit(1);
                });
            println!("guardado {path}");
        }
        Command::Play { input, seconds } => {
            let score = load_or_exit(&input);
            let sound = ts4140::files::sound_from_score(&score);
            let audio = live::open(engine::compile(&score), sound).unwrap_or_else(|e| {
                eprintln!("no se pudo abrir el audio: {e}");
                std::process::exit(1);
            });
            audio.set_playing(true);
            println!("tocando {seconds} s · Ctrl-C para salir");
            std::thread::sleep(Duration::from_secs_f32(seconds));
            println!("fin");
        }
        Command::App => {
            let store = JsonFileStore::new("ts4140.json");
            let (score, first_run) = match store.load() {
                Ok(Some(s)) => (s, false),
                Ok(None) => (Score::default(), true),
                Err(e) => {
                    eprintln!("no se pudo leer la partitura: {e}; se abre la demo");
                    (Score::default(), false)
                }
            };
            if let Err(e) = ts4140::ui::run(score, first_run) {
                eprintln!("no se pudo abrir la ventana: {e}");
                std::process::exit(1);
            }
        }
    }
}
