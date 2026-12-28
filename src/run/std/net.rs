use std::{
    cmp::Ordering,
    error::Error,
    fmt,
    hash::{Hash, Hasher},
    ops::{BitAnd, BitAndAssign, BitOr, BitOrAssign, Not},
    str::FromStr,
};

#[derive(Copy, Clone, Eq, PartialEq, Hash, PartialOrd, Ord)]
pub enum IpAddr {
    V4(Ipv4Addr),
    V6(Ipv6Addr),
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Ipv4Addr {
    octets: [u8; 4],
}

#[derive(Copy, Clone, PartialEq, Eq)]
pub struct Ipv6Addr {
    octets: [u8; 16],
}

#[derive(Copy, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum SocketAddr {
    V4(SocketAddrV4),
    V6(SocketAddrV6),
}

#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct SocketAddrV4 {
    ip: Ipv4Addr,
    port: u16,
}

#[derive(Copy, Clone, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct SocketAddrV6 {
    ip: Ipv6Addr,
    port: u16,
    flowinfo: u32,
    scope_id: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum AddrKind {
    Ip,
    Ipv4,
    Ipv6,
    Socket,
    SocketV4,
    SocketV6,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddrParseError(AddrKind);

impl Ipv4Addr {
    pub const BITS: u32 = 32;
    pub const LOCALHOST: Self = Ipv4Addr::new(127, 0, 0, 1);
    pub const UNSPECIFIED: Self = Ipv4Addr::new(0, 0, 0, 0);
    pub const BROADCAST: Self = Ipv4Addr::new(255, 255, 255, 255);

    pub const fn new(a: u8, b: u8, c: u8, d: u8) -> Ipv4Addr {
        Ipv4Addr {
            octets: [a, b, c, d],
        }
    }

    pub const fn to_bits(self) -> u32 {
        u32::from_be_bytes(self.octets)
    }

    pub const fn from_bits(bits: u32) -> Ipv4Addr {
        Ipv4Addr {
            octets: bits.to_be_bytes(),
        }
    }

    pub const fn from_octets(octets: [u8; 4]) -> Ipv4Addr {
        Ipv4Addr { octets }
    }

    pub const fn octets(&self) -> [u8; 4] {
        self.octets
    }

    pub const fn is_unspecified(&self) -> bool {
        self.to_bits() == 0
    }

    pub const fn is_loopback(&self) -> bool {
        self.octets[0] == 127
    }

    pub const fn is_private(&self) -> bool {
        match self.octets {
            [10, ..] => true,
            [172, b, ..] if b >= 16 && b <= 31 => true,
            [192, 168, ..] => true,
            _ => false,
        }
    }

    pub const fn is_link_local(&self) -> bool {
        matches!(self.octets, [169, 254, ..])
    }

    pub const fn is_multicast(&self) -> bool {
        self.octets[0] >= 224 && self.octets[0] <= 239
    }

    pub const fn is_broadcast(&self) -> bool {
        self.to_bits() == u32::MAX
    }

    pub const fn is_documentation(&self) -> bool {
        matches!(
            self.octets,
            [192, 0, 2, _] | [198, 51, 100, _] | [203, 0, 113, _]
        )
    }

    pub const fn to_ipv6_compatible(&self) -> Ipv6Addr {
        Ipv6Addr::from_bits(self.to_bits() as u128)
    }

    pub const fn to_ipv6_mapped(&self) -> Ipv6Addr {
        Ipv6Addr::from_bits(0xffff_0000_0000 | self.to_bits() as u128)
    }
}

impl Hash for Ipv4Addr {
    fn hash<H: Hasher>(&self, state: &mut H) {
        u32::from_ne_bytes(self.octets).hash(state);
    }
}

impl PartialOrd for Ipv4Addr {
    fn partial_cmp(&self, other: &Ipv4Addr) -> Option<Ordering> {
        Some(self.octets.cmp(&other.octets))
    }
}

impl Ord for Ipv4Addr {
    fn cmp(&self, other: &Ipv4Addr) -> Ordering {
        self.octets.cmp(&other.octets)
    }
}

impl fmt::Display for Ipv4Addr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let [a, b, c, d] = self.octets;
        f.pad(&format!("{a}.{b}.{c}.{d}"))
    }
}

impl fmt::Debug for Ipv4Addr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl From<[u8; 4]> for Ipv4Addr {
    fn from(octets: [u8; 4]) -> Ipv4Addr {
        Ipv4Addr { octets }
    }
}

impl From<u32> for Ipv4Addr {
    fn from(bits: u32) -> Ipv4Addr {
        Ipv4Addr::from_bits(bits)
    }
}

impl From<Ipv4Addr> for u32 {
    fn from(it: Ipv4Addr) -> u32 {
        it.to_bits()
    }
}

impl Ipv6Addr {
    pub const BITS: u32 = 128;
    pub const LOCALHOST: Self = Ipv6Addr::from_bits(1);
    pub const UNSPECIFIED: Self = Ipv6Addr::from_bits(0);

    pub const fn new(a: u16, b: u16, c: u16, d: u16, e: u16, f: u16, g: u16, h: u16) -> Ipv6Addr {
        Ipv6Addr::from_segments([a, b, c, d, e, f, g, h])
    }

    pub const fn from_segments(segments: [u16; 8]) -> Ipv6Addr {
        let mut octets = [0; 16];
        for (index, segment) in segments.iter().enumerate() {
            [octets[2 * index], octets[2 * index + 1]] = segment.to_be_bytes();
        }
        Ipv6Addr { octets }
    }

    pub const fn to_bits(self) -> u128 {
        u128::from_be_bytes(self.octets)
    }

    pub const fn from_bits(bits: u128) -> Ipv6Addr {
        Ipv6Addr {
            octets: bits.to_be_bytes(),
        }
    }

    pub const fn from_octets(octets: [u8; 16]) -> Ipv6Addr {
        Ipv6Addr { octets }
    }

    pub const fn octets(&self) -> [u8; 16] {
        self.octets
    }

    pub const fn segments(&self) -> [u16; 8] {
        std::array::from_fn(|index| {
            u16::from_be_bytes([self.octets[2 * index], self.octets[2 * index + 1]])
        })
    }

    pub const fn is_unspecified(&self) -> bool {
        self.octets == [0; 16]
    }

    pub const fn is_loopback(&self) -> bool {
        *self == Ipv6Addr::LOCALHOST
    }

    pub const fn is_unique_local(&self) -> bool {
        (self.segments()[0] & 0xfe00) == 0xfc00
    }

    pub const fn is_unicast_link_local(&self) -> bool {
        (self.segments()[0] & 0xffc0) == 0xfe80
    }

    pub const fn is_multicast(&self) -> bool {
        self.octets[0] == 0xff
    }

    pub const fn to_ipv4_mapped(&self) -> Option<Ipv4Addr> {
        match self.octets {
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0xff, 0xff, a, b, c, d] => {
                Some(Ipv4Addr::new(a, b, c, d))
            }
            _ => None,
        }
    }

    pub const fn to_ipv4(&self) -> Option<Ipv4Addr> {
        match self.octets {
            [0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, a, b, c, d] => Some(Ipv4Addr::new(a, b, c, d)),
            _ => self.to_ipv4_mapped(),
        }
    }

    pub const fn to_canonical(&self) -> IpAddr {
        match self.to_ipv4_mapped() {
            Some(it) => IpAddr::V4(it),
            None => IpAddr::V6(*self),
        }
    }
}

impl Hash for Ipv6Addr {
    fn hash<H: Hasher>(&self, state: &mut H) {
        // What a `u128` gives, that can be too great for the runner.
        state.write(&self.octets);
    }
}

impl PartialOrd for Ipv6Addr {
    fn partial_cmp(&self, other: &Ipv6Addr) -> Option<Ordering> {
        Some(self.octets.cmp(&other.octets))
    }
}

impl Ord for Ipv6Addr {
    fn cmp(&self, other: &Ipv6Addr) -> Ordering {
        self.octets.cmp(&other.octets)
    }
}

impl fmt::Display for Ipv6Addr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(it) = self.to_ipv4_mapped() {
            return f.pad(&format!("::ffff:{it}"));
        }
        let segments = self.segments();
        // The longest row of zeros, the first one if there are more, is not written.
        let (mut start, mut len) = (0, 0);
        let mut at = 0;
        while at < 8 {
            let row = segments[at..].iter().take_while(|it| **it == 0).count();
            if row > len {
                (start, len) = (at, row);
            }
            at += row.max(1);
        }
        let write = |all: &[u16]| {
            let all: Vec<String> = all.iter().map(|it| format!("{it:x}")).collect();
            all.join(":")
        };
        f.pad(&match len > 1 {
            true => format!(
                "{}::{}",
                write(&segments[..start]),
                write(&segments[start + len..])
            ),
            false => write(&segments),
        })
    }
}

impl fmt::Debug for Ipv6Addr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl From<[u8; 16]> for Ipv6Addr {
    fn from(octets: [u8; 16]) -> Ipv6Addr {
        Ipv6Addr { octets }
    }
}

impl From<[u16; 8]> for Ipv6Addr {
    fn from(segments: [u16; 8]) -> Ipv6Addr {
        Ipv6Addr::from_segments(segments)
    }
}

impl From<u128> for Ipv6Addr {
    fn from(bits: u128) -> Ipv6Addr {
        Ipv6Addr::from_bits(bits)
    }
}

impl From<Ipv6Addr> for u128 {
    fn from(it: Ipv6Addr) -> u128 {
        it.to_bits()
    }
}

macro_rules! of_both {
    ($($name:ident)+) => {
        impl IpAddr {
            $(
                pub const fn $name(&self) -> bool {
                    match self {
                        IpAddr::V4(it) => it.$name(),
                        IpAddr::V6(it) => it.$name(),
                    }
                }
            )+
        }
    };
}

of_both! { is_unspecified is_loopback is_multicast }

impl IpAddr {
    pub const fn is_ipv4(&self) -> bool {
        matches!(self, IpAddr::V4(_))
    }

    pub const fn is_ipv6(&self) -> bool {
        matches!(self, IpAddr::V6(_))
    }

    pub const fn to_canonical(&self) -> IpAddr {
        match self {
            IpAddr::V4(_) => *self,
            IpAddr::V6(it) => it.to_canonical(),
        }
    }
}

impl fmt::Display for IpAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            IpAddr::V4(it) => fmt::Display::fmt(it, f),
            IpAddr::V6(it) => fmt::Display::fmt(it, f),
        }
    }
}

impl fmt::Debug for IpAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl From<Ipv4Addr> for IpAddr {
    fn from(it: Ipv4Addr) -> IpAddr {
        IpAddr::V4(it)
    }
}

impl From<Ipv6Addr> for IpAddr {
    fn from(it: Ipv6Addr) -> IpAddr {
        IpAddr::V6(it)
    }
}

impl From<[u8; 4]> for IpAddr {
    fn from(octets: [u8; 4]) -> IpAddr {
        IpAddr::V4(Ipv4Addr::from(octets))
    }
}

impl From<[u8; 16]> for IpAddr {
    fn from(octets: [u8; 16]) -> IpAddr {
        IpAddr::V6(Ipv6Addr::from(octets))
    }
}

impl From<[u16; 8]> for IpAddr {
    fn from(segments: [u16; 8]) -> IpAddr {
        IpAddr::V6(Ipv6Addr::from(segments))
    }
}

impl SocketAddrV4 {
    pub const fn new(ip: Ipv4Addr, port: u16) -> SocketAddrV4 {
        SocketAddrV4 { ip, port }
    }

    pub const fn ip(&self) -> &Ipv4Addr {
        &self.ip
    }

    pub const fn port(&self) -> u16 {
        self.port
    }

    pub const fn set_ip(&mut self, ip: Ipv4Addr) {
        self.ip = ip;
    }

    pub const fn set_port(&mut self, port: u16) {
        self.port = port;
    }
}

impl SocketAddrV6 {
    pub const fn new(ip: Ipv6Addr, port: u16, flowinfo: u32, scope_id: u32) -> SocketAddrV6 {
        SocketAddrV6 {
            ip,
            port,
            flowinfo,
            scope_id,
        }
    }

    pub const fn ip(&self) -> &Ipv6Addr {
        &self.ip
    }

    pub const fn port(&self) -> u16 {
        self.port
    }

    pub const fn flowinfo(&self) -> u32 {
        self.flowinfo
    }

    pub const fn scope_id(&self) -> u32 {
        self.scope_id
    }

    pub const fn set_flowinfo(&mut self, flowinfo: u32) {
        self.flowinfo = flowinfo;
    }

    pub const fn set_scope_id(&mut self, scope_id: u32) {
        self.scope_id = scope_id;
    }

    pub const fn set_ip(&mut self, ip: Ipv6Addr) {
        self.ip = ip;
    }

    pub const fn set_port(&mut self, port: u16) {
        self.port = port;
    }
}

impl SocketAddr {
    pub const fn new(ip: IpAddr, port: u16) -> SocketAddr {
        match ip {
            IpAddr::V4(it) => SocketAddr::V4(SocketAddrV4::new(it, port)),
            IpAddr::V6(it) => SocketAddr::V6(SocketAddrV6::new(it, port, 0, 0)),
        }
    }

    pub const fn ip(&self) -> IpAddr {
        match self {
            SocketAddr::V4(it) => IpAddr::V4(it.ip),
            SocketAddr::V6(it) => IpAddr::V6(it.ip),
        }
    }

    pub const fn port(&self) -> u16 {
        match self {
            SocketAddr::V4(it) => it.port,
            SocketAddr::V6(it) => it.port,
        }
    }

    pub const fn set_ip(&mut self, ip: IpAddr) {
        *self = SocketAddr::new(ip, self.port());
    }

    pub const fn set_port(&mut self, port: u16) {
        match self {
            SocketAddr::V4(it) => it.port = port,
            SocketAddr::V6(it) => it.port = port,
        }
    }

    pub const fn is_ipv4(&self) -> bool {
        matches!(self, SocketAddr::V4(_))
    }

    pub const fn is_ipv6(&self) -> bool {
        matches!(self, SocketAddr::V6(_))
    }
}

impl fmt::Display for SocketAddrV4 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&format!("{}:{}", self.ip, self.port))
    }
}

impl fmt::Display for SocketAddrV6 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&match self.scope_id {
            0 => format!("[{}]:{}", self.ip, self.port),
            scope => format!("[{}%{}]:{}", self.ip, scope, self.port),
        })
    }
}

impl fmt::Display for SocketAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SocketAddr::V4(it) => fmt::Display::fmt(it, f),
            SocketAddr::V6(it) => fmt::Display::fmt(it, f),
        }
    }
}

impl fmt::Debug for SocketAddrV4 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl fmt::Debug for SocketAddrV6 {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl fmt::Debug for SocketAddr {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl From<SocketAddrV4> for SocketAddr {
    fn from(it: SocketAddrV4) -> SocketAddr {
        SocketAddr::V4(it)
    }
}

impl From<SocketAddrV6> for SocketAddr {
    fn from(it: SocketAddrV6) -> SocketAddr {
        SocketAddr::V6(it)
    }
}

impl<I: Into<IpAddr>> From<(I, u16)> for SocketAddr {
    fn from(pieces: (I, u16)) -> SocketAddr {
        SocketAddr::new(pieces.0.into(), pieces.1)
    }
}

fn read_v4(text: &str) -> Option<Ipv4Addr> {
    let mut octets = [0u8; 4];
    let mut parts = text.split('.');
    for octet in &mut octets {
        let part = parts.next()?;
        let is_number = !part.is_empty() && part.bytes().all(|it| it.is_ascii_digit());
        if !is_number || part.len() > 1 && part.starts_with('0') {
            return None;
        }
        *octet = part.parse::<u8>().ok()?;
    }
    parts.next().is_none().then_some(Ipv4Addr { octets })
}

/// The segments of a part, that can end as an address of four.
fn read_segments(text: &str) -> Option<Vec<u16>> {
    let mut segments: Vec<u16> = Vec::new();
    if text.is_empty() {
        return Some(segments);
    }
    let count = text.split(':').count();
    for (index, part) in text.split(':').enumerate() {
        if index + 1 == count && part.contains('.') {
            let bits = read_v4(part)?.to_bits();
            segments.push((bits >> 16) as u16);
            segments.push(bits as u16);
            continue;
        }
        if part.is_empty() || part.len() > 4 || !part.bytes().all(|it| it.is_ascii_hexdigit()) {
            return None;
        }
        segments.push(u16::from_str_radix(part, 16).ok()?);
    }
    Some(segments)
}

fn read_v6(text: &str) -> Option<Ipv6Addr> {
    let (head, tail) = match text.split_once("::") {
        Some((head, tail)) => (read_segments(head)?, Some(read_segments(tail)?)),
        None => (read_segments(text)?, None),
    };
    let mut segments = [0u16; 8];
    match tail {
        None if head.len() == 8 => {
            segments.copy_from_slice(&head);
        }
        Some(tail) if !text.split_once("::")?.0.contains('.') && head.len() + tail.len() < 8 => {
            for (index, it) in head.iter().enumerate() {
                segments[index] = *it;
            }
            for (index, it) in tail.iter().enumerate() {
                segments[8 - tail.len() + index] = *it;
            }
        }
        _ => return None,
    }
    Some(Ipv6Addr::from_segments(segments))
}

fn read_port(text: &str) -> Option<u16> {
    let is_number = !text.is_empty() && text.bytes().all(|it| it.is_ascii_digit());
    if is_number {
        text.parse::<u16>().ok()
    } else {
        None
    }
}

fn read_socket_v4(text: &str) -> Option<SocketAddrV4> {
    let (ip, port) = text.split_once(':')?;
    Some(SocketAddrV4 {
        ip: read_v4(ip)?,
        port: read_port(port)?,
    })
}

fn read_socket_v6(text: &str) -> Option<SocketAddrV6> {
    let (ip, port) = text.strip_prefix('[')?.split_once("]:")?;
    let (ip, scope_id) = match ip.split_once('%') {
        Some((ip, scope)) => (ip, scope.parse::<u32>().ok()?),
        None => (ip, 0),
    };
    Some(SocketAddrV6 {
        ip: read_v6(ip)?,
        port: read_port(port)?,
        flowinfo: 0,
        scope_id,
    })
}

macro_rules! read {
    ($($type:ident $kind:ident $text:ident => $read:expr;)+) => {
        $(
            impl FromStr for $type {
                type Err = AddrParseError;

                fn from_str($text: &str) -> Result<$type, AddrParseError> {
                    let read: Option<$type> = $read;
                    read.ok_or(AddrParseError(AddrKind::$kind))
                }
            }
        )+
    };
}

read! {
    Ipv4Addr Ipv4 text => read_v4(text);
    Ipv6Addr Ipv6 text => read_v6(text);
    IpAddr Ip text => read_v4(text).map(IpAddr::V4).or_else(|| read_v6(text).map(IpAddr::V6));
    SocketAddrV4 SocketV4 text => read_socket_v4(text);
    SocketAddrV6 SocketV6 text => read_socket_v6(text);
    SocketAddr Socket text => read_socket_v4(text)
        .map(SocketAddr::V4)
        .or_else(|| read_socket_v6(text).map(SocketAddr::V6));
}

impl fmt::Display for AddrParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            AddrKind::Ip => "invalid IP address syntax",
            AddrKind::Ipv4 => "invalid IPv4 address syntax",
            AddrKind::Ipv6 => "invalid IPv6 address syntax",
            AddrKind::Socket => "invalid socket address syntax",
            AddrKind::SocketV4 => "invalid IPv4 socket address syntax",
            AddrKind::SocketV6 => "invalid IPv6 socket address syntax",
        })
    }
}

impl Error for AddrParseError {}

/// Nobody answers: the network is not looked at.
#[derive(Debug)]
pub struct TcpStream(());

#[derive(Debug)]
pub struct TcpListener(());

#[derive(Debug)]
pub struct UdpSocket(());

fn nobody<T>() -> std::io::Result<T> {
    Err(std::io::Error::from(std::io::ErrorKind::NetworkUnreachable))
}

impl TcpStream {
    pub fn connect<A>(_: A) -> std::io::Result<TcpStream> {
        nobody()
    }

    pub fn connect_timeout(_: &SocketAddr, _: std::time::Duration) -> std::io::Result<TcpStream> {
        nobody()
    }
}

impl TcpListener {
    pub fn bind<A>(_: A) -> std::io::Result<TcpListener> {
        nobody()
    }
}

impl UdpSocket {
    pub fn bind<A>(_: A) -> std::io::Result<UdpSocket> {
        nobody()
    }
}

impl BitAnd for Ipv4Addr {
    type Output = Ipv4Addr;

    fn bitand(self, other: Ipv4Addr) -> Ipv4Addr {
        Ipv4Addr::from_bits(self.to_bits() & other.to_bits())
    }
}

impl BitAndAssign for Ipv4Addr {
    fn bitand_assign(&mut self, other: Ipv4Addr) {
        *self = *self & other;
    }
}

impl BitOr for Ipv4Addr {
    type Output = Ipv4Addr;

    fn bitor(self, other: Ipv4Addr) -> Ipv4Addr {
        Ipv4Addr::from_bits(self.to_bits() | other.to_bits())
    }
}

impl BitOrAssign for Ipv4Addr {
    fn bitor_assign(&mut self, other: Ipv4Addr) {
        *self = *self | other;
    }
}

impl Not for Ipv4Addr {
    type Output = Ipv4Addr;

    fn not(self) -> Ipv4Addr {
        Ipv4Addr::from_bits(!self.to_bits())
    }
}

impl BitAnd for Ipv6Addr {
    type Output = Ipv6Addr;

    fn bitand(self, other: Ipv6Addr) -> Ipv6Addr {
        Ipv6Addr::from_bits(self.to_bits() & other.to_bits())
    }
}

impl BitAndAssign for Ipv6Addr {
    fn bitand_assign(&mut self, other: Ipv6Addr) {
        *self = *self & other;
    }
}

impl BitOr for Ipv6Addr {
    type Output = Ipv6Addr;

    fn bitor(self, other: Ipv6Addr) -> Ipv6Addr {
        Ipv6Addr::from_bits(self.to_bits() | other.to_bits())
    }
}

impl BitOrAssign for Ipv6Addr {
    fn bitor_assign(&mut self, other: Ipv6Addr) {
        *self = *self | other;
    }
}

impl Not for Ipv6Addr {
    type Output = Ipv6Addr;

    fn not(self) -> Ipv6Addr {
        Ipv6Addr::from_bits(!self.to_bits())
    }
}

impl PartialEq<Ipv4Addr> for IpAddr {
    fn eq(&self, other: &Ipv4Addr) -> bool {
        matches!(self, IpAddr::V4(it) if it == other)
    }
}

impl PartialEq<Ipv6Addr> for IpAddr {
    fn eq(&self, other: &Ipv6Addr) -> bool {
        matches!(self, IpAddr::V6(it) if it == other)
    }
}

/// What an address can be written as. A name is of nobody, because no one can be asked.
trait Host {
    fn host(&self) -> std::io::Result<IpAddr>;
}

impl Host for IpAddr {
    fn host(&self) -> std::io::Result<IpAddr> {
        Ok(*self)
    }
}

impl Host for Ipv4Addr {
    fn host(&self) -> std::io::Result<IpAddr> {
        Ok(IpAddr::V4(*self))
    }
}

impl Host for Ipv6Addr {
    fn host(&self) -> std::io::Result<IpAddr> {
        Ok(IpAddr::V6(*self))
    }
}

impl Host for str {
    fn host(&self) -> std::io::Result<IpAddr> {
        match self.parse::<IpAddr>() {
            Ok(it) => Ok(it),
            Err(_) => nobody(),
        }
    }
}

pub trait ToSocketAddrs {
    fn to_socket_addrs(&self) -> std::io::Result<std::vec::IntoIter<SocketAddr>>;
}

impl ToSocketAddrs for SocketAddr {
    fn to_socket_addrs(&self) -> std::io::Result<std::vec::IntoIter<SocketAddr>> {
        Ok(vec![*self].into_iter())
    }
}

impl ToSocketAddrs for SocketAddrV4 {
    fn to_socket_addrs(&self) -> std::io::Result<std::vec::IntoIter<SocketAddr>> {
        Ok(vec![SocketAddr::V4(*self)].into_iter())
    }
}

impl ToSocketAddrs for SocketAddrV6 {
    fn to_socket_addrs(&self) -> std::io::Result<std::vec::IntoIter<SocketAddr>> {
        Ok(vec![SocketAddr::V6(*self)].into_iter())
    }
}

impl<T: Host> ToSocketAddrs for (T, u16) {
    fn to_socket_addrs(&self) -> std::io::Result<std::vec::IntoIter<SocketAddr>> {
        let ip = self.0.host()?;
        Ok(vec![SocketAddr::new(ip, self.1)].into_iter())
    }
}

impl ToSocketAddrs for str {
    fn to_socket_addrs(&self) -> std::io::Result<std::vec::IntoIter<SocketAddr>> {
        match self.parse::<SocketAddr>() {
            Ok(it) => Ok(vec![it].into_iter()),
            Err(_) => nobody(),
        }
    }
}

impl ToSocketAddrs for [SocketAddr] {
    fn to_socket_addrs(&self) -> std::io::Result<std::vec::IntoIter<SocketAddr>> {
        Ok(self.to_vec().into_iter())
    }
}
