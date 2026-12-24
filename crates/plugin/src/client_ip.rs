//! Who a request comes from, also behind a reverse proxy.

use std::{
    net::{IpAddr, SocketAddr},
    str::FromStr,
};

use axum::http::HeaderMap;

const FORWARDED_FOR: &str = "x-forwarded-for";

/// Address that a request comes from. Handlers take it as an `Extension`.
///
/// Behind a reverse proxy, the connection itself only tells the address of the
/// proxy, the same for everyone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClientIp(pub IpAddr);

/// One address, or all that start with the same bits, such as `10.0.0.0/8`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct IpRange {
    network: IpAddr,
    prefix: u32,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("`{0}` is not an IP address or a range such as `10.0.0.0/8`")]
pub struct InvalidIpRange(String);

impl FromStr for IpRange {
    type Err = InvalidIpRange;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let invalid = || InvalidIpRange(text.to_string());
        let (address, prefix) = match text.split_once('/') {
            Some((address, prefix)) => (address, Some(prefix)),
            None => (text, None),
        };
        let network: IpAddr = address.parse().map_err(|_| invalid())?;
        let network = network.to_canonical();
        let bits = if network.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            Some(prefix) => prefix.parse().map_err(|_| invalid())?,
            None => bits,
        };
        if prefix > bits {
            return Err(invalid());
        }
        // Without the bits after the prefix, so equal ranges are equal.
        let network = match network {
            IpAddr::V4(address) => {
                let mask = u32::MAX.checked_shl(bits - prefix).unwrap_or(0);
                IpAddr::V4((address.to_bits() & mask).into())
            }
            IpAddr::V6(address) => {
                let mask = u128::MAX.checked_shl(bits - prefix).unwrap_or(0);
                IpAddr::V6((address.to_bits() & mask).into())
            }
        };
        Ok(Self { network, prefix })
    }
}

impl IpRange {
    pub fn contains(&self, address: IpAddr) -> bool {
        let same = match (self.network, address.to_canonical()) {
            (IpAddr::V4(network), IpAddr::V4(address)) => {
                (network.to_bits() ^ address.to_bits()).leading_zeros()
            }
            (IpAddr::V6(network), IpAddr::V6(address)) => {
                (network.to_bits() ^ address.to_bits()).leading_zeros()
            }
            _ => return false,
        };
        same >= self.prefix
    }
}

/// Reverse proxies that say truthfully who they pass a request on for.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TrustedProxies(Vec<IpRange>);

impl FromStr for TrustedProxies {
    type Err = InvalidIpRange;

    /// Addresses and ranges with commas between them.
    fn from_str(list: &str) -> Result<Self, Self::Err> {
        list.split(',')
            .map(str::trim)
            .filter(|range| !range.is_empty())
            .map(str::parse)
            .collect::<Result<_, _>>()
            .map(Self)
    }
}

impl TrustedProxies {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn trusts(&self, address: IpAddr) -> bool {
        self.0.iter().any(|range| range.contains(address))
    }

    /// The nearest address on the way of the request that is not a proxy.
    ///
    /// Anyone can send `X-Forwarded-For`, and every proxy adds the address it was
    /// called from at the end. So it is read from the end, and only as long as
    /// the address before it belongs to a trusted proxy.
    pub fn client(&self, peer: IpAddr, headers: &HeaderMap) -> ClientIp {
        let mut client = peer.to_canonical();
        let hops: Vec<_> = headers
            .get_all(FORWARDED_FOR)
            .iter()
            .map(|value| String::from_utf8_lossy(value.as_bytes()))
            .collect();
        for hop in hops.iter().rev().flat_map(|value| value.rsplit(',')) {
            if !self.trusts(client) {
                break;
            }
            let Some(address) = address_in(hop.trim()) else {
                break;
            };
            client = address;
        }
        ClientIp(client)
    }

    /// Whether a proxy seems to be in front that nobody told the server about.
    pub fn overlooks(&self, headers: &HeaderMap) -> bool {
        self.is_empty() && headers.contains_key(FORWARDED_FOR)
    }
}

/// Some proxies write the port as well.
fn address_in(hop: &str) -> Option<IpAddr> {
    hop.parse()
        .or_else(|_| hop.parse().map(|address: SocketAddr| address.ip()))
        .ok()
        .map(|address: IpAddr| address.to_canonical())
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    #[rstest]
    #[case::one("10.0.0.7", "10.0.0.7", true)]
    #[case::another("10.0.0.7", "10.0.0.8", false)]
    #[case::in_range("10.0.0.0/8", "10.200.3.4", true)]
    #[case::next_to_range("10.0.0.0/8", "11.0.0.1", false)]
    #[case::not_on_a_byte("192.168.4.0/22", "192.168.7.255", true)]
    #[case::past_it("192.168.4.0/22", "192.168.8.0", false)]
    #[case::everyone("0.0.0.0/0", "203.0.113.7", true)]
    #[case::ipv6("2001:db8::/32", "2001:db8:1::1", true)]
    #[case::other_ipv6("2001:db8::/32", "2001:db9::1", false)]
    #[case::ipv4_inside_ipv6("127.0.0.1", "::ffff:127.0.0.1", true)]
    #[case::families_differ("0.0.0.0/0", "2001:db8::1", false)]
    fn a_range_has_the_addresses_with_its_bits(
        #[case] range: IpRange,
        #[case] address: IpAddr,
        #[case] inside: bool,
    ) {
        assert_eq!(range.contains(address), inside);
    }

    #[rstest]
    #[case::one("10.0.0.7", "10.0.0.7/32")]
    #[case::from_inside("10.0.0.7/24", "10.0.0.0/24")]
    #[case::everyone("10.0.0.7/0", "0.0.0.0/0")]
    #[case::ipv6("2001:db8::7/32", "2001:db8::/32")]
    fn ranges_with_the_same_addresses_are_equal(#[case] a: IpRange, #[case] b: IpRange) {
        assert_eq!(a, b);
    }

    #[rstest]
    #[case::name("nginx")]
    #[case::too_long("10.0.0.0/33")]
    #[case::no_length("10.0.0.0/")]
    #[case::port("10.0.0.1:80")]
    #[case::one_of_several("127.0.0.1, proxy")]
    fn what_is_not_an_address_is_refused(#[case] list: &str) {
        assert!(list.parse::<TrustedProxies>().is_err());
    }

    #[rstest]
    #[case::no_proxy("", "203.0.113.7", &[], "203.0.113.7")]
    #[case::nobody_trusted("", "127.0.0.1", &["203.0.113.7"], "127.0.0.1")]
    #[case::sent_by_the_client("127.0.0.1", "203.0.113.7", &["198.51.100.1"], "203.0.113.7")]
    #[case::one_proxy("127.0.0.1", "127.0.0.1", &["203.0.113.7"], "203.0.113.7")]
    #[case::made_up_before_it("127.0.0.1", "127.0.0.1", &["198.51.100.1, 203.0.113.7"], "203.0.113.7")]
    #[case::two_proxies("127.0.0.1,10.0.0.0/8", "127.0.0.1", &["198.51.100.1, 203.0.113.7, 10.1.2.3"], "203.0.113.7")]
    #[case::two_headers("127.0.0.1", "127.0.0.1", &["198.51.100.1", "203.0.113.7"], "203.0.113.7")]
    #[case::from_inside("127.0.0.1,10.0.0.0/8", "127.0.0.1", &["10.0.0.9"], "10.0.0.9")]
    #[case::header_missing("127.0.0.1", "127.0.0.1", &[], "127.0.0.1")]
    #[case::nonsense("127.0.0.1", "127.0.0.1", &["203.0.113.7, unknown"], "127.0.0.1")]
    #[case::with_port("127.0.0.1", "::ffff:127.0.0.1", &["203.0.113.7:5050"], "203.0.113.7")]
    #[case::ipv6_with_port("::1", "::1", &["[2001:db8::7]:5050"], "2001:db8::7")]
    fn the_client_is_the_nearest_address_that_is_not_a_proxy(
        #[case] trusted: TrustedProxies,
        #[case] peer: IpAddr,
        #[case] forwarded: &[&str],
        #[case] client: IpAddr,
    ) {
        let mut headers = HeaderMap::new();
        for value in forwarded {
            headers.append(FORWARDED_FOR, value.parse().unwrap());
        }
        assert_eq!(trusted.client(peer, &headers), ClientIp(client));
    }
}
