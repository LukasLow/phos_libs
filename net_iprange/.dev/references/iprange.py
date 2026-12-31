"""Frozen independent Python ipaddress CIDR/mask/range reference."""
import ipaddress
import pathlib
import random


def text(address):
    if isinstance(address, ipaddress.IPv6Address) and address.ipv4_mapped is not None:
        return "::ffff:" + str(address.ipv4_mapped)
    return str(address)


cases = ["0.0.0.0/0", "255.255.255.255/0", "192.0.2.123/24", "192.0.2.255/31",
         "255.255.255.255/32", "0.0.0.0/32", "10.255.255.255/8", "192.0.2.123/25",
         "::/0", "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff/0", "::1/128", "::/128",
         "ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff/128", "2001:db8:abcd:ef12:3456:789a:bcde:f012/65",
         "2001:db8::ffff/127", "8000::1/1", "7fff:ffff:ffff:ffff:ffff:ffff:ffff:ffff/1",
         "::ffff:192.0.2.129/120", "::ffff:192.0.2.129/96", "::ffff:192.0.2.129/95",
         "::ffff:192.0.2.129/128", "2001:db8::/32"]
rng = random.Random(30129)
for width, typ in [(32, ipaddress.IPv4Address), (128, ipaddress.IPv6Address)]:
    for _ in range(24):
        cases.append(f"{typ(rng.getrandbits(width))}/{rng.randrange(width+1)}")
rows = []
for literal in cases:
    interface = ipaddress.ip_interface(literal)
    network = interface.network
    first, last = network.network_address, network.broadcast_address
    typ = type(first)
    if int(first) > 0:
        outside = typ(int(first)-1)
    elif int(last) < (1 << first.max_prefixlen)-1:
        outside = typ(int(last)+1)
    else:
        outside = ipaddress.IPv4Address(0) if first.version == 6 else ipaddress.IPv6Address(0)
    count = str(network.num_addresses) if network.num_addresses < 1<<128 else "FullIpv6"
    canonical = f"{text(first)}/{network.prefixlen}"
    rows.append("|".join([literal, canonical, text(network.netmask), text(network.hostmask),
                          text(first), text(last), count, text(interface.ip), text(outside)]))
pathlib.Path(__file__).with_name("iprange.psv").write_text("\n".join(rows)+"\n", encoding="ascii")
print(f"Python {len(rows)} prefix reference rows")
