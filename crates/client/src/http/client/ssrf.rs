//! The pieces behind [`PendingRequest::deny_private_networks`]: a resolver that drops non-public
//! addresses, a redirect policy that refuses literal non-public hosts, and the address checks.
//!
//! [`PendingRequest::deny_private_networks`]: super::PendingRequest::deny_private_networks

use std::error::Error as StdError;
use std::fmt;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};

use reqwest::dns::{Addrs, Name, Resolve, Resolving};
use url::{Host, Url};

/// Why a request refused a private or non-public address.
#[derive(Debug, Clone, Copy)]
pub(super) struct BlockedAddress;

impl fmt::Display for BlockedAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("the address is in a private or non-public network range")
    }
}

impl StdError for BlockedAddress {}

/// A DNS resolver that drops addresses in private or non-public ranges, so a hostname can't be
/// pointed at an internal service. Dropping (rather than failing on) just the blocked answers
/// keeps a dual-stack host that also has a public address reachable.
#[derive(Debug, Default)]
pub(super) struct PublicResolver;

impl Resolve for PublicResolver {
    fn resolve(&self, name: Name) -> Resolving {
        let host = name.as_str().to_owned();
        Box::pin(async move {
            let addrs = tokio::net::lookup_host((host.as_str(), 0))
                .await
                .map_err(|error| -> Box<dyn StdError + Send + Sync> { Box::new(error) })?;
            let public =
                filter_public_addrs(addrs).map_err(|error| -> Box<dyn StdError + Send + Sync> { Box::new(error) })?;
            let addrs: Addrs = Box::new(public.into_iter());

            Ok(addrs)
        })
    }
}

/// Keep only the addresses that a client may reach, failing when none are left.
fn filter_public_addrs(addrs: impl IntoIterator<Item = SocketAddr>) -> Result<Vec<SocketAddr>, BlockedAddress> {
    let public: Vec<SocketAddr> = addrs.into_iter().filter(|addr| !is_blocked_ip(addr.ip())).collect();
    if public.is_empty() {
        return Err(BlockedAddress);
    }

    Ok(public)
}

/// Whether `url`'s host is a literal IP address in a blocked range. reqwest skips the resolver for
/// literal IP hosts, so the request checks them before sending and the redirect policy checks them
/// on every hop.
pub(super) fn host_is_blocked(url: &Url) -> bool {
    match url.host() {
        Some(Host::Ipv4(ip)) => is_blocked_ip(IpAddr::V4(ip)),
        Some(Host::Ipv6(ip)) => is_blocked_ip(IpAddr::V6(ip)),
        _ => false,
    }
}

/// A redirect policy that refuses a literal blocked IP and keeps the default ten-redirect limit.
pub(super) fn guarded_redirect_policy() -> reqwest::redirect::Policy {
    reqwest::redirect::Policy::custom(|attempt| {
        if attempt.previous().len() >= 10 || host_is_blocked(attempt.url()) {
            return attempt.error(BlockedAddress);
        }

        attempt.follow()
    })
}

const fn is_blocked_ip(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => is_blocked_v4(v4),
        IpAddr::V6(v6) => is_blocked_v6(v6),
    }
}

const fn is_blocked_v6(v6: Ipv6Addr) -> bool {
    if let Some(v4) = v6.to_ipv4_mapped() {
        return is_blocked_v4(v4);
    }
    let seg = v6.segments();
    v6.is_loopback()
        || v6.is_unspecified()
        || v6.is_multicast()
        || v6.is_unique_local()
        || v6.is_unicast_link_local()
        // Deprecated IPv4-compatible IPv6 (::/96)
        || (seg[0] == 0 && seg[1] == 0 && seg[2] == 0 && seg[3] == 0 && seg[4] == 0 && seg[5] == 0)
        // NAT64 well-known prefix (64:ff9b::/96)
        || (seg[0] == 0x0064 && seg[1] == 0xff9b && seg[2] == 0 && seg[3] == 0 && seg[4] == 0 && seg[5] == 0)
        // NAT64 local-use prefix (64:ff9b:1::/48)
        || (seg[0] == 0x0064 && seg[1] == 0xff9b && seg[2] == 0x0001)
        // Discard-only (100::/64)
        || (seg[0] == 0x0100 && seg[1] == 0 && seg[2] == 0 && seg[3] == 0)
        // Teredo (2001::/32)
        || (seg[0] == 0x2001 && seg[1] == 0x0000)
        // Documentation (2001:db8::/32)
        || (seg[0] == 0x2001 && seg[1] == 0x0db8)
        // 6to4 (2002::/16)
        || seg[0] == 0x2002
        // Deprecated site-local (fec0::/10)
        || (seg[0] & 0xffc0) == 0xfec0
}

const fn is_blocked_v4(v4: Ipv4Addr) -> bool {
    let octets = v4.octets();
    v4.is_loopback()
        || v4.is_private()
        || v4.is_link_local()
        || v4.is_unspecified()
        || v4.is_broadcast()
        || v4.is_multicast()
        || octets[0] == 0
        || (octets[0] == 100 && octets[1] >= 64 && octets[1] <= 127)
        || (octets[0] == 192 && octets[1] == 0 && octets[2] == 0)
        || (octets[0] == 192 && octets[1] == 0 && octets[2] == 2)
        || (octets[0] == 192 && octets[1] == 88 && octets[2] == 99)
        || (octets[0] == 198 && (octets[1] == 18 || octets[1] == 19))
        || (octets[0] == 198 && octets[1] == 51 && octets[2] == 100)
        || (octets[0] == 203 && octets[1] == 0 && octets[2] == 113)
        || octets[0] >= 240
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blocked_and_public_addresses() {
        let blocked = [
            "127.0.0.1",
            "10.0.0.1",
            "192.168.1.1",
            "172.16.0.1",
            "100.64.0.1",
            "169.254.169.254",
            "0.0.0.0",
            "224.0.0.1",
            "::1",
            "fc00::1",
            "fe80::1",
            "::ffff:10.0.0.1",
            "64:ff9b::a00:1",
        ];
        for raw in blocked {
            assert!(is_blocked_ip(raw.parse().unwrap()), "{raw} should be blocked");
        }

        for raw in ["8.8.8.8", "1.1.1.1", "2606:4700::1111"] {
            assert!(!is_blocked_ip(raw.parse().unwrap()), "{raw} should be allowed");
        }
    }

    #[test]
    fn literal_hosts_are_checked() {
        assert!(host_is_blocked(&Url::parse("http://127.0.0.1:8080/x").unwrap()));
        assert!(host_is_blocked(&Url::parse("http://[::1]/x").unwrap()));
        assert!(!host_is_blocked(&Url::parse("https://example.com/x").unwrap()));
    }

    #[test]
    fn the_resolver_drops_blocked_addresses() {
        let blocked = SocketAddr::from(([127, 0, 0, 1], 80));
        let public = SocketAddr::from(([8, 8, 8, 8], 443));

        assert_eq!(filter_public_addrs([blocked, public]).unwrap(), [public]);
        assert!(filter_public_addrs([blocked]).is_err());
    }
}
