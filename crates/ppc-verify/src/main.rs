//! Aufruf:
//!
//! ```text
//! ppc-verify vektoren journal/vektoren-v1.json
//! ppc-verify kette export.jsonl
//! ```
//!
//! Rückgabewert 0 = in Ordnung, 1 = Bruch gefunden, 2 = Aufruf- oder Lesefehler.

use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (art, pfad) = match args.as_slice() {
        [a, p] if a == "vektoren" || a == "kette" => (a.as_str(), p.as_str()),
        [a] if a == "--version" => {
            println!("ppc-verify {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        _ => {
            eprintln!("Aufruf: ppc-verify vektoren <datei.json> | kette <export.jsonl>");
            return ExitCode::from(2);
        }
    };
    let text = match std::fs::read_to_string(pfad) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("{pfad}: {e}");
            return ExitCode::from(2);
        }
    };
    let zeilen = match art {
        "vektoren" => ppc_verify::vektoren_lesen(&text),
        _ => ppc_verify::jsonl_lesen(&text),
    };
    let zeilen = match zeilen {
        Ok(z) => z,
        Err(e) => {
            eprintln!("{pfad}: {e}");
            return ExitCode::from(2);
        }
    };
    match ppc_verify::kette_pruefen(&zeilen) {
        Ok(b) => {
            println!(
                "OK: {} Ereignisse, letzte seq {}, letzter Hash {}",
                b.anzahl, b.letzte_seq, b.letzter_hash
            );
            ExitCode::SUCCESS
        }
        Err(f) => {
            println!("{f}");
            ExitCode::from(1)
        }
    }
}
