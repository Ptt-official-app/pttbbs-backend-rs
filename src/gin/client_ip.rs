//! `c.ClientIP()`: only a proxy that is trusted can say who the client is.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use axum::http::HeaderMap;

use crate::gocompat::error::{Error, Result};

const CLIENT_IP_HEADERS: [&str; 2] = ["x-forwarded-for", "x-real-ip"];

/// The first bits of an address. An IPv4 address that is written as an IPv6 one counts as IPv4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Network {
    address: IpAddr,
    length: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustedProxies(Vec<Network>);

impl TrustedProxies {
    /// `engine.SetTrustedProxies`: ip addresses and CIDR blocks.
    pub fn new<'a>(proxies: impl IntoIterator<Item = &'a str>) -> Result<Self> {
        let networks = proxies.into_iter().map(Network::parse);
        Ok(TrustedProxies(networks.collect::<Result<_>>()?))
    }

    fn contains(&self, address: IpAddr) -> bool {
        self.0.iter().any(|network| network.contains(address))
    }

    /// The address of the client, as the trusted proxy wrote it, or that of the peer.
    pub fn client_ip(&self, peer: SocketAddr, headers: &HeaderMap) -> String {
        if matches!(peer, SocketAddr::V6(peer) if peer.scope_id() != 0) {
            return String::new();
        }
        let peer = peer.ip().to_canonical();
        if !self.contains(peer) {
            return peer.to_string();
        }
        let mut names = CLIENT_IP_HEADERS.iter();
        let forwarded = names.find_map(|name| self.forwarded_ip(headers, name));
        forwarded.unwrap_or_else(|| peer.to_string())
    }

    /// `validateHeader`: every proxy appends the address that it sees, so the last one that is not
    /// a trusted proxy is the client. What comes before it can be made up.
    fn forwarded_ip(&self, headers: &HeaderMap, name: &str) -> Option<String> {
        let values = headers.get_all(name).iter();
        let values: Vec<_> = values
            .map(|value| String::from_utf8_lossy(value.as_bytes()))
            .collect();
        let values = values.join(",");
        let mut rest = Some(values.as_str());
        while let Some(values) = rest {
            let last = match values.rsplit_once(',') {
                Some((before, last)) => {
                    rest = Some(before);
                    last
                }
                None => {
                    rest = None;
                    values
                }
            };
            let last = last.trim();
            let address: IpAddr = last.parse().ok()?;
            if rest.is_none() || !self.contains(address.to_canonical()) {
                return Some(last.to_string());
            }
        }
        None
    }
}

impl Network {
    fn parse(text: &str) -> Result<Self> {
        let Some((address, length)) = text.split_once('/') else {
            let address: IpAddr = text
                .parse()
                .map_err(|_| Error::from_display(format!("invalid IP address: {text}")))?;
            // gin gives a mapped address the length of an IPv4 one.
            return Ok(Network::new(address, bits(address.to_canonical())));
        };
        let network = Network::parse_cidr(address, length);
        network.ok_or_else(|| Error::from_display(format!("invalid CIDR address: {text}")))
    }

    /// `net.ParseCIDR`.
    fn parse_cidr(address: &str, length: &str) -> Option<Self> {
        let address: IpAddr = address.parse().ok()?;
        let is_number = length.bytes().all(|c| c.is_ascii_digit());
        let length: u32 = length.parse().ok().filter(|_| is_number)?;
        if length > bits(address) {
            return None;
        }
        let network = Network::new(address, length);
        Some(match network.address.to_canonical() {
            // With fewer than 96 bits, the masked address is no longer a mapped one.
            IpAddr::V4(v4) if address.is_ipv6() => Network::new(v4.into(), length - 96),
            _ => network,
        })
    }

    fn new(address: IpAddr, length: u32) -> Self {
        let address = match address {
            IpAddr::V4(v4) => {
                Ipv4Addr::from_bits(first_bits(v4.to_bits().into(), length, 32) as u32).into()
            }
            IpAddr::V6(v6) => Ipv6Addr::from_bits(first_bits(v6.to_bits(), length, 128)).into(),
        };
        Network { address, length }
    }

    fn contains(&self, address: IpAddr) -> bool {
        address.is_ipv4() == self.address.is_ipv4() && Network::new(address, self.length) == *self
    }
}

fn bits(address: IpAddr) -> u32 {
    if address.is_ipv4() { 32 } else { 128 }
}

fn first_bits(address: u128, length: u32, bits: u32) -> u128 {
    let dropped = bits - length;
    let kept = address.checked_shr(dropped).unwrap_or(0);
    kept.checked_shl(dropped).unwrap_or(0)
}
