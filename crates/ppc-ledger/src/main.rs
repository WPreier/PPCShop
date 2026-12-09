//! `ppc-ledger` siegelt das Journal, legt im WORM-Speicher ab und bildet die
//! Merkle-Bäume (ShopPlan Kap. 06, O-79). Er schreibt selbst keine Ereignisse;
//! das tut `journal.buchen()` in der Transaktion von ppc-core.
//!
//! Stand Stufe 0 / Woche 1: Gerüst. Siegel und WORM folgen in Modulwoche 2.

fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--version") => println!("ppc-ledger {}", env!("CARGO_PKG_VERSION")),
        Some("merkle-leer") => println!("{}", hex(&ppc_journal::merkle::wurzel::<&[u8]>(&[]))),
        _ => {
            eprintln!(
                "ppc-ledger: Siegel und WORM-Ablage folgen in Modulwoche 2 (ShopPlan Kap. 17)"
            );
            std::process::exit(2);
        }
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}
