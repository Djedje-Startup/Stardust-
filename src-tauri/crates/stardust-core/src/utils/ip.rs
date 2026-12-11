// src/utils/ip.rs
use std::net::Ipv4Addr;

/// ✅ Vérifie si une IP est dans une plage CIDR
pub fn cidr_contains_ip(cidr: &str, ip: &str) -> bool {
    if let Some((network, mask_str)) = cidr.split_once('/') {
        if let (Ok(ip_addr), Ok(mask)) = (ip.parse::<Ipv4Addr>(), mask_str.parse::<u8>()) {
            if let Ok(network_addr) = network.parse::<Ipv4Addr>() {
                let ip_u32 = u32::from(ip_addr);
                let network_u32 = u32::from(network_addr);
                let mask_u32 = !(0xffffffff >> mask);
                return (ip_u32 & mask_u32) == (network_u32 & mask_u32);
            }
        }
    }
    // Comparaison exacte si ce n'est pas un CIDR
    cidr == ip
}

/// ✅ Vérifie si une IP est autorisée (exacte OU CIDR)
pub fn is_ip_allowed(ip: &str, allowed_entries: &[String]) -> bool {
    for entry in allowed_entries {
        if cidr_contains_ip(entry, ip) {
            return true;
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_cidr_contains_ip() {
        assert!(cidr_contains_ip("192.168.1.0/24", "192.168.1.100"));
        assert!(cidr_contains_ip("192.168.1.0/24", "192.168.1.255"));
        assert!(!cidr_contains_ip("192.168.1.0/24", "192.168.2.1"));
        assert!(cidr_contains_ip("192.168.1.100", "192.168.1.100"));
        assert!(!cidr_contains_ip("192.168.1.100", "192.168.1.101"));
    }
}