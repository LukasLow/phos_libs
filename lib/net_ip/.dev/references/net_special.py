#!/usr/bin/env python3
"""Frozen reference for RFC reverse names, transition fields and selected IANA ranges."""
import ipaddress as ip

CASES = ["0.0.0.0","0.0.0.1","100.63.255.255","100.64.0.0","100.127.255.255","100.128.0.0","192.0.1.255","192.0.2.0","192.0.2.255","192.0.3.0","198.17.255.255","198.18.0.0","198.19.255.255","198.20.0.0","198.51.100.1","203.0.113.255","239.255.255.255","240.0.0.0","255.255.255.255","::","::1","::ffff:192.0.2.45","2001:db7:ffff:ffff:ffff:ffff:ffff:ffff","2001:db8::","2001:db9::","3fff:0000::","3fff:0fff:ffff:ffff:ffff:ffff:ffff:ffff","3fff:1000::","2001:2::","2001:2:0:ffff:ffff:ffff:ffff:ffff","2001:2:1::","2001:0:4136:e378:8000:63bf:3fff:fdd2","2001:0::","2001:1::","2002:c000:022d::1","2003::","febf:ffff::","fec0::","feff:ffff::","ff00::1","ff01::1","ff02::1","ff05::2","ffff::1","fe80::1","2001:4860::1","8.8.8.8"]
DOC = tuple(map(ip.ip_network, ["192.0.2.0/24","198.51.100.0/24","203.0.113.0/24","2001:db8::/32","3fff::/20"]))
BENCH=tuple(map(ip.ip_network,["198.18.0.0/15","2001:2::/48"]))
SHARED=ip.ip_network("100.64.0.0/10")
RES=ip.ip_network("240.0.0.0/4")
SITE=ip.ip_network("fec0::/10")

def row(text):
 a=ip.ip_address(text); v6=a.version==6
 teredo=a.teredo if v6 else None
 six=a.sixtofour if v6 else None
 flags = [any(a in n for n in DOC),any(a in n for n in BENCH),a in SHARED,a==ip.IPv4Address("255.255.255.255"),a in RES,a in SITE,six is not None,teredo is not None]
 fields="none" if teredo is None else f"{teredo[0]} {teredo[1]} {(int(a)>>48)&65535} {(~(int(a)>>32))&65535}"
 scope=str((int(a)>>112)&15) if v6 and a.is_multicast else "none"
 return "|".join([text,str(a.version),a.reverse_pointer," ".join(str(v).lower() for v in flags),str(six) if six is not None else "none",fields,scope])

for text in CASES: print(row(text))
