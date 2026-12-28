//! Addresses: how they are read, written, and what each one is for.

use std::{
    collections::BTreeSet,
    net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, SocketAddrV4, SocketAddrV6},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Net {
    base: Ipv4Addr,
    bits: u8,
}

impl Net {
    fn mask(self) -> u32 {
        u32::MAX.checked_shl(32 - u32::from(self.bits)).unwrap_or(0)
    }

    fn has(self, it: Ipv4Addr) -> bool {
        u32::from(it) & self.mask() == u32::from(self.base)
    }

    fn halves(self) -> Option<[Net; 2]> {
        let bits = self.bits.checked_add(1).filter(|it| *it <= 32)?;
        let other = u32::from(self.base) | 1 << (32 - bits);
        Some([Net { bits, ..self }, Net { base: other.into(), bits }])
    }
}

impl std::str::FromStr for Net {
    type Err = String;

    fn from_str(text: &str) -> Result<Self, String> {
        let (base, bits) = text.split_once('/').unwrap_or((text, "32"));
        let base: Ipv4Addr = base.parse().map_err(|it| format!("{base}: {it}"))?;
        let bits = bits.parse::<u8>().map_err(|it| it.to_string())?;
        let net = Net { base, bits };
        Ok(Net { base: Ipv4Addr::from(u32::from(base) & net.mask()), ..net })
    }
}

pub fn lines() -> Vec<String> {
    let mut lines = Vec::new();
    for text in ["10.1.2.3/8", "192.168.1.77/26", "1.2.3/4", "0.0.0.0/0", "7.7.7.7", "1.1.1.1/x"] {
        lines.push(match text.parse::<Net>() {
            Ok(net) => format!("{net:?} {:?} {}", net.halves(), net.has(Ipv4Addr::new(10, 9, 8, 7))),
            Err(wrong) => wrong,
        });
    }
    let all = ["127.0.0.1", "::1", "10.0.0.1", "8.8.8.8", "169.254.1.1", "224.0.0.1", "255.255.255.255", "0.0.0.0", "ff02::1", "fe80::1", "2001:db8::8a2e:370:7334", "::ffff:1.2.3.4", "nope"];
    let mut sorted = BTreeSet::new();
    for text in all {
        let Ok(ip) = text.parse::<IpAddr>() else {
            lines.push(format!("{:?}", text.parse::<IpAddr>().map_err(|it| it.to_string())));
            continue;
        };
        lines.push(format!("{ip} {} {} {} {}", ip.is_loopback(), ip.is_multicast(), ip.is_unspecified(), ip.is_ipv4()));
        lines.push(match ip {
            IpAddr::V4(it) => format!("{:?} {} {} {}", it.octets(), it.is_private(), it.is_link_local(), it.is_broadcast()),
            IpAddr::V6(it) => format!("{:x?} {:?}", it.segments(), it.to_ipv4_mapped()),
        });
        sorted.insert(ip);
    }
    lines.push(format!("{sorted:?}"));
    lines.push(format!("{:>15}|{:<15}|{:^15}", Ipv4Addr::LOCALHOST, Ipv4Addr::BROADCAST, Ipv4Addr::UNSPECIFIED));
    lines.push(format!("{} {}", Ipv6Addr::LOCALHOST, Ipv6Addr::UNSPECIFIED));
    lines.push(format!("{}", Ipv6Addr::new(1, 0, 0, 2, 0, 0, 0, 3)));
    lines.push(format!("{}", Ipv6Addr::new(1, 0, 2, 0, 3, 0, 4, 0)));
    lines.push(format!("{} {}", Ipv4Addr::new(1, 2, 3, 4).to_ipv6_mapped(), u128::from(Ipv6Addr::LOCALHOST)));
    lines.push(format!("{:?}", Ipv4Addr::from([9, 8, 7, 6])));
    lines.push(format!("{:?}", IpAddr::from([9, 8, 7, 6])));

    let at: SocketAddr = "127.0.0.1:8080".parse().unwrap();
    lines.push(format!("{at} {} {} {:?}", at.ip(), at.port(), at));
    let mut at = SocketAddr::from(([1, 2, 3, 4], 80));
    at.set_port(81);
    lines.push(format!("{at} {}", at.is_ipv4()));
    let six: SocketAddr = "[::1]:443".parse().unwrap();
    lines.push(format!("{six} {:?} {}", six.ip(), six > at));
    lines.push(format!("{}", SocketAddrV4::new(Ipv4Addr::LOCALHOST, 9)));
    lines.push(format!("{}", SocketAddrV6::new(Ipv6Addr::LOCALHOST, 9, 0, 0)));
    lines.push(format!("{:?}", "1.2.3.4".parse::<SocketAddr>().map_err(|it| it.to_string())));
    if let SocketAddr::V4(it) = at {
        lines.push(format!("{:?} {}", it.ip().octets(), it.port()));
    }
    lines.push(format!("{}", SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1)));
    lines
}
