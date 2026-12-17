use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

use devtoys_api::{Icon, ToolEntry, ToolInfo, ToolResult, call, unknown_operation};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::message::Message;

pub const ENTRY: ToolEntry = ToolEntry {
    info: ToolInfo {
        id: "SubnetCalculator",
        group: crate::GROUP.id,
        icon: Icon::fluent('\u{EE22}'),
        strings: "SubnetCalculator",
        accepted_data_types: &[devtoys_api::data_types::IP_NETWORK],
    },
    invoke,
};

const ENGLISH: &[(&str, &str)] = &[
    (
        "InvalidNetwork",
        "Enter an IPv4 or IPv6 address with an optional prefix or mask, such as 192.168.1.10/24 or 2001:db8::/48",
    ),
    ("InvalidMember", "The address or network to look for isn't valid"),
    (
        "InvalidSplitPrefix",
        "The new prefix length must be between the network's prefix length and {0}",
    ),
];

/// Most subnets returned when splitting a network; the count is always exact.
pub const MAX_LISTED_SUBNETS: usize = 1024;
const TWO_POW_128: &str = "340282366920938463463374607431768211456";

fn invoke(op: &str, payload: Value) -> ToolResult<Value> {
    match op {
        "calculate" => call(payload, |r: CalculateRequest| Ok(respond(&r))),
        _ => unknown_operation(op),
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CalculateRequest {
    pub input: String,
    #[serde(default)]
    pub member: String,
    #[serde(default)]
    pub split_prefix: Option<u8>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Subnet {
    pub version: u8,
    pub address: String,
    pub network: String,
    pub network_address: String,
    pub prefix_length: u8,
    pub netmask: String,
    pub wildcard: String,
    pub broadcast: Option<String>,
    pub last_address: String,
    pub first_host: String,
    pub last_host: String,
    pub address_count: String,
    pub host_count: String,
    pub expanded: Option<String>,
}

#[derive(Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Split {
    pub count: String,
    pub subnets: Vec<String>,
}

#[derive(Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct CalculateResponse {
    subnet: Option<Subnet>,
    contains: Option<bool>,
    split: Option<Split>,
    error: Option<Message>,
}

fn respond(request: &CalculateRequest) -> CalculateResponse {
    let network = match Network::parse(&request.input) {
        Ok(network) => network,
        Err(error) => {
            return CalculateResponse {
                error: Some(error),
                ..Default::default()
            };
        }
    };
    let mut response = CalculateResponse {
        subnet: Some(network.describe()),
        ..Default::default()
    };
    if !request.member.trim().is_empty() {
        match network.contains(&request.member) {
            Ok(contains) => response.contains = Some(contains),
            Err(error) => response.error = Some(error),
        }
    }
    if let Some(prefix) = request.split_prefix {
        match network.split(prefix) {
            Ok(split) => response.split = Some(split),
            Err(error) => response.error = Some(error),
        }
    }
    response
}

/// An IPv4 or IPv6 interface: an address with its prefix length, both held in a u128.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Network {
    v6: bool,
    address: u128,
    prefix: u8,
}

impl Network {
    /// Reads `address`, `address/prefix`, `address/netmask`, `address/hostmask` or `address netmask` the way
    /// Python's `ipaddress.ip_interface` does.
    pub fn parse(text: &str) -> Result<Network, Message> {
        let invalid = || Message::key("InvalidNetwork");
        let text = text.trim();
        let (address_text, mask_text) = match text.split_once('/') {
            Some((address, mask)) => (address.trim(), Some(mask.trim())),
            None => match text.split_once(char::is_whitespace) {
                Some((address, mask)) => (address, Some(mask.trim())),
                None => (text, None),
            },
        };
        let address: IpAddr = address_text.parse().map_err(|_| invalid())?;
        let (v6, address) = match address {
            IpAddr::V4(v4) => (false, u128::from(u32::from(v4))),
            IpAddr::V6(v6) => (true, u128::from(v6)),
        };
        let bits = if v6 { 128 } else { 32 };
        let prefix = match mask_text {
            None => bits,
            Some(mask) if !mask.is_empty() && mask.bytes().all(|b| b.is_ascii_digit()) => {
                mask.parse::<u8>().ok().filter(|p| *p <= bits).ok_or_else(invalid)?
            }
            Some(mask) if !v6 => {
                let mask = u128::from(u32::from(mask.parse::<Ipv4Addr>().map_err(|_| invalid())?));
                prefix_from_netmask(mask, 32)
                    .or_else(|| prefix_from_netmask(!mask & all_ones(32), 32))
                    .ok_or_else(invalid)?
            }
            Some(_) => return Err(invalid()),
        };
        Ok(Network { v6, address, prefix })
    }

    fn bits(self) -> u8 {
        if self.v6 { 128 } else { 32 }
    }

    fn netmask(self) -> u128 {
        let host_bits = self.bits() - self.prefix;
        if host_bits >= 128 {
            0
        } else {
            all_ones(self.bits()) & !((1u128 << host_bits) - 1)
        }
    }

    fn first(self) -> u128 {
        self.address & self.netmask()
    }

    fn last(self) -> u128 {
        self.first() | (!self.netmask() & all_ones(self.bits()))
    }

    fn format(self, value: u128) -> String {
        if self.v6 {
            Ipv6Addr::from(value).to_string()
        } else {
            Ipv4Addr::from(value as u32).to_string()
        }
    }

    pub fn describe(self) -> Subnet {
        let host_bits = u32::from(self.bits() - self.prefix);
        let (first_host, last_host, host_count) = match (self.v6, host_bits) {
            (_, 0) => (self.first(), self.last(), "1".to_owned()),
            (_, 1) => (self.first(), self.last(), "2".to_owned()),
            (false, _) => (
                self.first() + 1,
                self.last() - 1,
                ((1u128 << host_bits) - 2).to_string(),
            ),
            (true, 128) => (1, u128::MAX, u128::MAX.to_string()),
            (true, _) => (self.first() + 1, self.last(), ((1u128 << host_bits) - 1).to_string()),
        };
        Subnet {
            version: if self.v6 { 6 } else { 4 },
            address: self.format(self.address),
            network: format!("{}/{}", self.format(self.first()), self.prefix),
            network_address: self.format(self.first()),
            prefix_length: self.prefix,
            netmask: self.format(self.netmask()),
            wildcard: self.format(!self.netmask() & all_ones(self.bits())),
            broadcast: (!self.v6).then(|| self.format(self.last())),
            last_address: self.format(self.last()),
            first_host: self.format(first_host),
            last_host: self.format(last_host),
            address_count: power_of_two(host_bits),
            host_count,
            expanded: self.v6.then(|| expand_v6(self.first())),
        }
    }

    /// Like Python's `address in network` for an address and `subnet_of` for a network; other IP versions are never
    /// contained.
    pub fn contains(self, member: &str) -> Result<bool, Message> {
        let member = Network::parse(member).map_err(|_| Message::key("InvalidMember"))?;
        Ok(member.v6 == self.v6
            && member.prefix >= self.prefix
            && member.first() >= self.first()
            && member.last() <= self.last())
    }

    pub fn split(self, prefix: u8) -> Result<Split, Message> {
        if prefix < self.prefix || prefix > self.bits() {
            return Err(Message::key_with(
                "InvalidSplitPrefix",
                vec![Message::text(self.bits().to_string())],
            ));
        }
        let step_bits = u32::from(self.bits() - prefix);
        let first = self.first();
        let subnets = (0..MAX_LISTED_SUBNETS as u128)
            .take_while(|index| u32::from(prefix - self.prefix) >= 128 || *index < 1u128 << (prefix - self.prefix))
            .map(|index| {
                let start = if step_bits >= 128 {
                    first
                } else {
                    first + (index << step_bits)
                };
                format!("{}/{prefix}", self.format(start))
            })
            .collect();
        Ok(Split {
            count: power_of_two(u32::from(prefix - self.prefix)),
            subnets,
        })
    }
}

fn all_ones(bits: u8) -> u128 {
    if bits >= 128 { u128::MAX } else { (1u128 << bits) - 1 }
}

fn prefix_from_netmask(mask: u128, bits: u8) -> Option<u8> {
    let ones = mask.count_ones() as u8;
    let host_bits = bits - ones;
    let expected = if host_bits >= 128 {
        0
    } else {
        all_ones(bits) & !((1u128 << host_bits) - 1)
    };
    (mask == expected).then_some(ones)
}

fn power_of_two(exponent: u32) -> String {
    if exponent >= 128 {
        TWO_POW_128.to_owned()
    } else {
        (1u128 << exponent).to_string()
    }
}

fn expand_v6(value: u128) -> String {
    Ipv6Addr::from(value)
        .segments()
        .iter()
        .map(|segment| format!("{segment:04x}"))
        .collect::<Vec<_>>()
        .join(":")
}

/// Calculate an IPv4 or IPv6 subnet: network, broadcast, host range, counts, netmask and wildcard.
#[derive(Debug, Clone, clap::Args)]
pub struct Args {
    /// Address with optional prefix or mask, such as 192.168.1.10/24, 10.0.0.1/255.0.0.0, "10.0.0.1 255.0.0.0" or 2001:db8::/48.
    #[arg(short, long)]
    input: String,
    /// Address or network to test for membership in the subnet; prints "contains: true|false".
    #[arg(short, long, default_value = "")]
    member: String,
    /// Prefix length to split the subnet into; lists up to 1024 subnets after a "subnets: <count>" line.
    #[arg(short, long = "split")]
    split: Option<u8>,
}

fn render(args: &Args) -> Result<String, Message> {
    let network = Network::parse(&args.input)?;
    let subnet = network.describe();
    let mut lines = vec![
        format!("network: {}", subnet.network),
        format!("netmask: {}", subnet.netmask),
        format!("wildcard: {}", subnet.wildcard),
    ];
    if let Some(broadcast) = &subnet.broadcast {
        lines.push(format!("broadcast: {broadcast}"));
    } else {
        lines.push(format!("last address: {}", subnet.last_address));
    }
    lines.push(format!("first host: {}", subnet.first_host));
    lines.push(format!("last host: {}", subnet.last_host));
    lines.push(format!("addresses: {}", subnet.address_count));
    lines.push(format!("hosts: {}", subnet.host_count));
    if !args.member.trim().is_empty() {
        lines.push(format!("contains: {}", network.contains(&args.member)?));
    }
    if let Some(prefix) = args.split {
        let split = network.split(prefix)?;
        lines.push(format!("subnets: {}", split.count));
        lines.extend(split.subnets);
    }
    Ok(lines.join("\n"))
}

pub fn run(args: Args) -> anyhow::Result<i32> {
    crate::cli_text::print(render(&args), ENGLISH)
}

#[cfg(test)]
mod tests {
    use clap::Parser;

    use super::*;

    fn subnet(text: &str) -> Subnet {
        Network::parse(text).unwrap().describe()
    }

    struct PythonVector {
        input: &'static str,
        network: &'static str,
        netmask: &'static str,
        hostmask: &'static str,
        broadcast: &'static str,
        addresses: &'static str,
        first_host: &'static str,
        last_host: &'static str,
        hosts: &'static str,
    }

    const PYTHON_VECTORS: &[PythonVector] = &[
        PythonVector {
            input: "192.168.1.10/24",
            network: "192.168.1.0/24",
            netmask: "255.255.255.0",
            hostmask: "0.0.0.255",
            broadcast: "192.168.1.255",
            addresses: "256",
            first_host: "192.168.1.1",
            last_host: "192.168.1.254",
            hosts: "254",
        },
        PythonVector {
            input: "10.0.0.1/8",
            network: "10.0.0.0/8",
            netmask: "255.0.0.0",
            hostmask: "0.255.255.255",
            broadcast: "10.255.255.255",
            addresses: "16777216",
            first_host: "10.0.0.1",
            last_host: "10.255.255.254",
            hosts: "16777214",
        },
        PythonVector {
            input: "172.16.5.4/255.255.240.0",
            network: "172.16.0.0/20",
            netmask: "255.255.240.0",
            hostmask: "0.0.15.255",
            broadcast: "172.16.15.255",
            addresses: "4096",
            first_host: "172.16.0.1",
            last_host: "172.16.15.254",
            hosts: "4094",
        },
        PythonVector {
            input: "10.1.2.3/0.0.0.255",
            network: "10.1.2.0/24",
            netmask: "255.255.255.0",
            hostmask: "0.0.0.255",
            broadcast: "10.1.2.255",
            addresses: "256",
            first_host: "10.1.2.1",
            last_host: "10.1.2.254",
            hosts: "254",
        },
        PythonVector {
            input: "192.168.1.1 255.255.255.0",
            network: "192.168.1.0/24",
            netmask: "255.255.255.0",
            hostmask: "0.0.0.255",
            broadcast: "192.168.1.255",
            addresses: "256",
            first_host: "192.168.1.1",
            last_host: "192.168.1.254",
            hosts: "254",
        },
        PythonVector {
            input: "203.0.113.77/27",
            network: "203.0.113.64/27",
            netmask: "255.255.255.224",
            hostmask: "0.0.0.31",
            broadcast: "203.0.113.95",
            addresses: "32",
            first_host: "203.0.113.65",
            last_host: "203.0.113.94",
            hosts: "30",
        },
        PythonVector {
            input: "198.51.100.5/30",
            network: "198.51.100.4/30",
            netmask: "255.255.255.252",
            hostmask: "0.0.0.3",
            broadcast: "198.51.100.7",
            addresses: "4",
            first_host: "198.51.100.5",
            last_host: "198.51.100.6",
            hosts: "2",
        },
        PythonVector {
            input: "198.51.100.5/31",
            network: "198.51.100.4/31",
            netmask: "255.255.255.254",
            hostmask: "0.0.0.1",
            broadcast: "198.51.100.5",
            addresses: "2",
            first_host: "198.51.100.4",
            last_host: "198.51.100.5",
            hosts: "2",
        },
        PythonVector {
            input: "198.51.100.5/32",
            network: "198.51.100.5/32",
            netmask: "255.255.255.255",
            hostmask: "0.0.0.0",
            broadcast: "198.51.100.5",
            addresses: "1",
            first_host: "198.51.100.5",
            last_host: "198.51.100.5",
            hosts: "1",
        },
        PythonVector {
            input: "198.51.100.5",
            network: "198.51.100.5/32",
            netmask: "255.255.255.255",
            hostmask: "0.0.0.0",
            broadcast: "198.51.100.5",
            addresses: "1",
            first_host: "198.51.100.5",
            last_host: "198.51.100.5",
            hosts: "1",
        },
        PythonVector {
            input: "0.0.0.0/0",
            network: "0.0.0.0/0",
            netmask: "0.0.0.0",
            hostmask: "255.255.255.255",
            broadcast: "255.255.255.255",
            addresses: "4294967296",
            first_host: "0.0.0.1",
            last_host: "255.255.255.254",
            hosts: "4294967294",
        },
        PythonVector {
            input: "255.255.255.255/1",
            network: "128.0.0.0/1",
            netmask: "128.0.0.0",
            hostmask: "127.255.255.255",
            broadcast: "255.255.255.255",
            addresses: "2147483648",
            first_host: "128.0.0.1",
            last_host: "255.255.255.254",
            hosts: "2147483646",
        },
        PythonVector {
            input: "2001:db8::1/64",
            network: "2001:db8::/64",
            netmask: "ffff:ffff:ffff:ffff::",
            hostmask: "::ffff:ffff:ffff:ffff",
            broadcast: "2001:db8::ffff:ffff:ffff:ffff",
            addresses: "18446744073709551616",
            first_host: "2001:db8::1",
            last_host: "2001:db8::ffff:ffff:ffff:ffff",
            hosts: "18446744073709551615",
        },
        PythonVector {
            input: "2001:db8:abcd:12::/48",
            network: "2001:db8:abcd::/48",
            netmask: "ffff:ffff:ffff::",
            hostmask: "::ffff:ffff:ffff:ffff:ffff",
            broadcast: "2001:db8:abcd:ffff:ffff:ffff:ffff:ffff",
            addresses: "1208925819614629174706176",
            first_host: "2001:db8:abcd::1",
            last_host: "2001:db8:abcd:ffff:ffff:ffff:ffff:ffff",
            hosts: "1208925819614629174706175",
        },
        PythonVector {
            input: "fe80::1ff:fe23:4567:890a/10",
            network: "fe80::/10",
            netmask: "ffc0::",
            hostmask: "3f:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            broadcast: "febf:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            addresses: "332306998946228968225951765070086144",
            first_host: "fe80::1",
            last_host: "febf:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            hosts: "332306998946228968225951765070086143",
        },
        PythonVector {
            input: "2001:db8::/126",
            network: "2001:db8::/126",
            netmask: "ffff:ffff:ffff:ffff:ffff:ffff:ffff:fffc",
            hostmask: "::3",
            broadcast: "2001:db8::3",
            addresses: "4",
            first_host: "2001:db8::1",
            last_host: "2001:db8::3",
            hosts: "3",
        },
        PythonVector {
            input: "2001:db8::5/127",
            network: "2001:db8::4/127",
            netmask: "ffff:ffff:ffff:ffff:ffff:ffff:ffff:fffe",
            hostmask: "::1",
            broadcast: "2001:db8::5",
            addresses: "2",
            first_host: "2001:db8::4",
            last_host: "2001:db8::5",
            hosts: "2",
        },
        PythonVector {
            input: "::1/128",
            network: "::1/128",
            netmask: "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            hostmask: "::",
            broadcast: "::1",
            addresses: "1",
            first_host: "::1",
            last_host: "::1",
            hosts: "1",
        },
        PythonVector {
            input: "::/0",
            network: "::/0",
            netmask: "::",
            hostmask: "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            broadcast: "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            addresses: "340282366920938463463374607431768211456",
            first_host: "::1",
            last_host: "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            hosts: "340282366920938463463374607431768211455",
        },
        PythonVector {
            input: "2001:db8::",
            network: "2001:db8::/128",
            netmask: "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff",
            hostmask: "::",
            broadcast: "2001:db8::",
            addresses: "1",
            first_host: "2001:db8::",
            last_host: "2001:db8::",
            hosts: "1",
        },
        PythonVector {
            input: "::ffff:192.0.2.1/96",
            network: "::ffff:0.0.0.0/96",
            netmask: "ffff:ffff:ffff:ffff:ffff:ffff::",
            hostmask: "::ffff:ffff",
            broadcast: "::ffff:255.255.255.255",
            addresses: "4294967296",
            first_host: "::ffff:0.0.0.1",
            last_host: "::ffff:255.255.255.255",
            hosts: "4294967295",
        },
    ];

    /// Expected values from Python 3.13 `ipaddress.ip_interface(text).network`: `network_address`, `netmask`,
    /// `hostmask`, `broadcast_address`, `num_addresses`, and the first and last of `hosts()` (enumerated up to 8
    /// addresses, otherwise taken from its definition: network + 1 to broadcast - 1 for IPv4, to broadcast for IPv6).
    #[test]
    fn matches_python_ipaddress() {
        for vector in PYTHON_VECTORS {
            let subnet = subnet(vector.input);
            assert_eq!(subnet.network, vector.network, "{}", vector.input);
            assert_eq!(subnet.netmask, vector.netmask, "{}", vector.input);
            assert_eq!(subnet.wildcard, vector.hostmask, "{}", vector.input);
            assert_eq!(subnet.last_address, vector.broadcast, "{}", vector.input);
            assert_eq!(subnet.address_count, vector.addresses, "{}", vector.input);
            assert_eq!(subnet.first_host, vector.first_host, "{}", vector.input);
            assert_eq!(subnet.last_host, vector.last_host, "{}", vector.input);
            assert_eq!(subnet.host_count, vector.hosts, "{}", vector.input);
        }
    }

    /// Python 3.13 `ipaddress`: `ip_interface("10.1.2.3/20").network` and `.netmask`, `ip_network(n/mask).prefixlen`,
    /// `len(list(hosts()))` and `network_address.exploded`.
    #[test]
    fn reads_masks_like_python() {
        let interface = subnet("10.1.2.3/20");
        assert_eq!(interface.network, "10.1.0.0/20");
        assert_eq!(interface.netmask, "255.255.240.0");
        assert_eq!(subnet("192.168.1.0 255.255.255.192").prefix_length, 26);
        assert_eq!(subnet("192.168.1.0/255.255.255.252").host_count, "2");
        assert_eq!(
            subnet("2001:db8::/32").expanded.as_deref(),
            Some("2001:0db8:0000:0000:0000:0000:0000:0000")
        );
    }

    #[test]
    fn rejects_invalid_input() {
        for text in [
            "",
            "1.2.3",
            "1.2.3.4/33",
            "1.2.3.4/255.0.255.0",
            "2001:db8::/129",
            "2001:db8::/ffff::",
            "01.2.3.4",
        ] {
            assert_eq!(Network::parse(text), Err(Message::key("InvalidNetwork")), "{text}");
        }
    }

    /// Python 3.13: `ip_address(m) in ip_network(n)` and `ip_network(m).subnet_of(ip_network(n))`.
    #[test]
    fn tests_membership_like_python() {
        let network = Network::parse("192.168.0.0/16").unwrap();
        assert_eq!(network.contains("192.168.255.255"), Ok(true));
        assert_eq!(network.contains("192.169.0.0"), Ok(false));
        assert_eq!(network.contains("192.168.4.0/22"), Ok(true));
        assert_eq!(network.contains("192.168.0.0/15"), Ok(false));
        assert_eq!(network.contains("::ffff:192.168.1.1"), Ok(false));
        assert_eq!(network.contains("nope"), Err(Message::key("InvalidMember")));
        let v6 = Network::parse("2001:db8::/32").unwrap();
        assert_eq!(v6.contains("2001:db8:ffff::1"), Ok(true));
        assert_eq!(v6.contains("2001:db9::"), Ok(false));
    }

    /// Python 3.13: `list(ip_network(n).subnets(new_prefix=p))`.
    #[test]
    fn splits_like_python() {
        let split = Network::parse("192.168.0.0/22").unwrap().split(24).unwrap();
        assert_eq!(split.count, "4");
        assert_eq!(
            split.subnets,
            ["192.168.0.0/24", "192.168.1.0/24", "192.168.2.0/24", "192.168.3.0/24"]
        );
        let split = Network::parse("2001:db8::/32").unwrap().split(34).unwrap();
        assert_eq!(
            split.subnets,
            [
                "2001:db8::/34",
                "2001:db8:4000::/34",
                "2001:db8:8000::/34",
                "2001:db8:c000::/34"
            ]
        );
        let split = Network::parse("10.0.0.0/8").unwrap().split(30).unwrap();
        assert_eq!(split.count, "4194304");
        assert_eq!(split.subnets.len(), MAX_LISTED_SUBNETS);
        assert_eq!(split.subnets[1023], "10.0.15.252/30");
        let all = Network::parse("::/0").unwrap().split(128).unwrap();
        assert_eq!(all.count, TWO_POW_128);
        assert_eq!(all.subnets[1], "::1/128");
        assert_eq!(
            Network::parse("10.0.0.0/8").unwrap().split(8).unwrap().subnets,
            ["10.0.0.0/8"]
        );
        assert!(Network::parse("10.0.0.0/8").unwrap().split(7).is_err());
        assert!(Network::parse("10.0.0.0/8").unwrap().split(33).is_err());
    }

    #[derive(Parser)]
    struct Cli {
        #[command(flatten)]
        args: Args,
    }

    #[test]
    fn cli_prints_subnet() {
        let args = Cli::try_parse_from(["subnet", "-i", "192.168.1.10/30", "-m", "192.168.1.9", "--split", "31"])
            .unwrap()
            .args;
        assert_eq!(
            render(&args).unwrap(),
            "network: 192.168.1.8/30\nnetmask: 255.255.255.252\nwildcard: 0.0.0.3\nbroadcast: 192.168.1.11\n\
             first host: 192.168.1.9\nlast host: 192.168.1.10\naddresses: 4\nhosts: 2\ncontains: true\n\
             subnets: 2\n192.168.1.8/31\n192.168.1.10/31"
        );
    }
}
