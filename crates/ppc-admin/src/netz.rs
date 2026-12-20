// Co-author: OpenAI Codex
//! Office network (O-30): The service accepts requests only from approved networks.
//!
//! The sender address of the TCP connection is decisive. Heads like `X-Forwarded-For` are never
//! evaluated.

use std::net::IpAddr;

/// A network in CIDR spelling, e.g. B. `10.0.10.0/24` or `fd00::/8`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Netz {
    pub basis: IpAddr,
    pub praefix: u8,
}

impl Netz {
    pub fn lesen(s: &str) -> Result<Self, String> {
        let (a, p) = s
            .trim()
            .split_once('/')
            .ok_or_else(|| format!("{s}: /Präfix fehlt"))?;
        let basis: IpAddr = a.parse().map_err(|_| format!("{s}: keine IP-Adresse"))?;
        let praefix: u8 = p.parse().map_err(|_| format!("{s}: Präfix ungültig"))?;
        let max = if basis.is_ipv4() { 32 } else { 128 };
        if praefix > max {
            return Err(format!("{s}: Präfix größer als {max}"));
        }
        let n = Self { basis, praefix };
        if !n.enthaelt(basis) || n.maske(basis) != Some(bits(basis)) {
            return Err(format!("{s}: Host-Bits gesetzt"));
        }
        Ok(n)
    }

    /// List as `10.0.10.0/24, 127.0.0.1/32`.
    pub fn liste(s: &str) -> Result<Vec<Self>, String> {
        s.split(',')
            .filter(|t| !t.trim().is_empty())
            .map(Self::lesen)
            .collect()
    }

    fn maske(&self, a: IpAddr) -> Option<u128> {
        let len = match (self.basis, a) {
            (IpAddr::V4(_), IpAddr::V4(_)) => 32u32,
            (IpAddr::V6(_), IpAddr::V6(_)) => 128u32,
            _ => return None,
        };
        let p = u32::from(self.praefix);
        let m = if p == 0 {
            0
        } else {
            (u128::MAX << (128 - p)) >> (128 - len)
        };
        Some(bits(a) & m)
    }

    pub fn enthaelt(&self, a: IpAddr) -> bool {
        // IPv4 in IPv6 (::ffff:a.b.c.d) wie IPv4 behandeln.
        let a = match a {
            IpAddr::V6(v6) => v6.to_ipv4_mapped().map_or(a, IpAddr::V4),
            v4 => v4,
        };
        match (self.maske(a), self.maske(self.basis)) {
            (Some(x), Some(y)) => x == y,
            _ => false,
        }
    }
}

fn bits(a: IpAddr) -> u128 {
    match a {
        IpAddr::V4(v) => u128::from(u32::from(v)),
        IpAddr::V6(v) => u128::from(v),
    }
}

/// Is the address in one of the networks?
pub fn erlaubt(netze: &[Netz], a: IpAddr) -> bool {
    netze.iter().any(|n| n.enthaelt(a))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    #[test]
    fn netze() {
        let l = Netz::liste("10.0.10.0/24, 127.0.0.1/32,fd00::/8").unwrap();
        for (a, ja) in [
            ("10.0.10.7", true),
            ("10.0.11.7", false),
            ("127.0.0.1", true),
            ("127.0.0.2", false),
            ("fd12::1", true),
            ("fe80::1", false),
            ("::ffff:10.0.10.9", true),
            ("8.8.8.8", false),
        ] {
            assert_eq!(erlaubt(&l, a.parse().unwrap()), ja, "{a}");
        }
        assert!(erlaubt(
            &Netz::liste("0.0.0.0/0").unwrap(),
            "1.2.3.4".parse().unwrap()
        ));
        for f in ["10.0.10.1/24", "10.0.10.0", "10.0.10.0/33", "x/8", "::/129"] {
            assert!(Netz::lesen(f).is_err(), "{f}");
        }
        assert!(Netz::liste("").unwrap().is_empty());
    }
}
