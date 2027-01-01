"""python3 net_address.py net_address_cases.txt — pure offline reference."""
import ipaddress
import pathlib
import sys

rfc1918 = tuple(ipaddress.ip_network(prefix) for prefix in ("10.0.0.0/8", "172.16.0.0/12", "192.168.0.0/16"))
ula = ipaddress.ip_network("fc00::/7")

for text in pathlib.Path(sys.argv[1]).read_text().splitlines():
    try:
        addr = ipaddress.ip_address(text)
    except ValueError:
        print("invalid")
        continue
    if getattr(addr, "scope_id", None) is not None:
        print("invalid")
        continue
    mapped = getattr(addr, "ipv4_mapped", None)
    if mapped is not None:
        print("::ffff:" + str(mapped))
        print(list(addr.packed))
        print("false false false false false true")
        continue
    print(addr.compressed)
    print(list(addr.packed))
    private = any(addr in prefix for prefix in rfc1918) if addr.version == 4 else addr in ula
    flags = (addr.is_unspecified, addr.is_loopback, private, addr.is_link_local, addr.is_multicast, False)
    print(" ".join(str(flag).lower() for flag in flags))
