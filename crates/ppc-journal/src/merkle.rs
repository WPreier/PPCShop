//! Merkle-Baum über Beleg-Hashes wie RFC 9162 Abschnitt 2.1.
//!
//! Blatt = SHA-256(0x00 ‖ Beleg-Hash), Knoten = SHA-256(0x01 ‖ links ‖ rechts).
//! Leerer Baum: SHA-256 der leeren Eingabe.

use sha2::{Digest, Sha256};

pub fn blatt(daten: &[u8]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update([0x00]);
    h.update(daten);
    h.finalize().into()
}

pub fn knoten(links: &[u8; 32], rechts: &[u8; 32]) -> [u8; 32] {
    let mut h = Sha256::new();
    h.update([0x01]);
    h.update(links);
    h.update(rechts);
    h.finalize().into()
}

/// Wurzel (MTH) über die Blätter in der gegebenen Reihenfolge.
pub fn wurzel<T: AsRef<[u8]>>(eintraege: &[T]) -> [u8; 32] {
    match eintraege.len() {
        0 => Sha256::digest([]).into(),
        1 => blatt(eintraege[0].as_ref()),
        n => {
            let k = teilung(n);
            knoten(&wurzel(&eintraege[..k]), &wurzel(&eintraege[k..]))
        }
    }
}

/// Inklusionsbeweis (PATH) für das Blatt `index`.
pub fn beweis<T: AsRef<[u8]>>(eintraege: &[T], index: usize) -> Option<Vec<[u8; 32]>> {
    if index >= eintraege.len() {
        return None;
    }
    let mut pfad = Vec::new();
    pfad_bauen(eintraege, index, &mut pfad);
    Some(pfad)
}

fn pfad_bauen<T: AsRef<[u8]>>(d: &[T], m: usize, pfad: &mut Vec<[u8; 32]>) {
    let n = d.len();
    if n <= 1 {
        return;
    }
    let k = teilung(n);
    if m < k {
        pfad_bauen(&d[..k], m, pfad);
        pfad.push(wurzel(&d[k..]));
    } else {
        pfad_bauen(&d[k..], m - k, pfad);
        pfad.push(wurzel(&d[..k]));
    }
}

/// Prüft einen Inklusionsbeweis (RFC 9162 2.1.3.2).
pub fn beweis_pruefen(
    eintrag: &[u8],
    index: u64,
    groesse: u64,
    pfad: &[[u8; 32]],
    wurzel_soll: &[u8; 32],
) -> bool {
    if index >= groesse {
        return false;
    }
    let (mut fn_, mut sn) = (index, groesse - 1);
    let mut r = blatt(eintrag);
    for p in pfad {
        if sn == 0 {
            return false;
        }
        if fn_ & 1 == 1 || fn_ == sn {
            r = knoten(p, &r);
            if fn_ & 1 == 0 {
                while fn_ & 1 == 0 && fn_ != 0 {
                    fn_ >>= 1;
                    sn >>= 1;
                }
            }
        } else {
            r = knoten(&r, p);
        }
        fn_ >>= 1;
        sn >>= 1;
    }
    sn == 0 && &r == wurzel_soll
}

/// Größte Zweierpotenz kleiner als `n` (n ≥ 2).
fn teilung(n: usize) -> usize {
    let mut k = 1;
    while k << 1 < n {
        k <<= 1;
    }
    k
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leerer_baum() {
        assert_eq!(
            hex::encode(wurzel::<&[u8]>(&[])),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
    }

    #[test]
    fn beweise_fuer_alle_groessen() {
        for n in 1..=17usize {
            let d: Vec<Vec<u8>> = (0..n).map(|i| vec![i as u8; 32]).collect();
            let w = wurzel(&d);
            for i in 0..n {
                let p = beweis(&d, i).unwrap();
                assert!(
                    beweis_pruefen(&d[i], i as u64, n as u64, &p, &w),
                    "n={n} i={i}"
                );
                assert!(!beweis_pruefen(&[0xff; 32], i as u64, n as u64, &p, &w));
            }
        }
    }

    #[test]
    fn drei_blaetter_von_hand() {
        let d = [b"a".to_vec(), b"b".to_vec(), b"c".to_vec()];
        let erwartet = knoten(&knoten(&blatt(b"a"), &blatt(b"b")), &blatt(b"c"));
        assert_eq!(wurzel(&d), erwartet);
    }
}
