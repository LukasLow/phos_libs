use super::cli_project::Project;
use std::fmt::Write;

#[test]
fn iprange_canonical_masks_bounds_and_membership_reference() {
    let p = Project::new("iprange-reference");
    let mut source = String::from(
        r#"import "phos_libs":net_ip as net
import "phos_libs":net_iprange as iprange

def addr(text Str) -> Result[net:IpAddr, iprange:IpRangeErr]:
    match net:parse_ip(text):
        Ok(value):
            return value
        Err(_err):
            return Err(iprange:IpRangeErr.InvalidAddress)

def show_count(count iprange:AddressCount):
    match count:
        iprange:AddressCount.Finite(value):
            print(value)
        iprange:AddressCount.FullIpv6:
            print("FullIpv6")

def main() -> Result[None, iprange:IpRangeErr]:
"#,
    );
    let mut expected = String::new();
    for (i, row) in include_str!("../.dev/references/iprange.psv")
        .lines()
        .enumerate()
    {
        let fields: Vec<_> = row.split('|').collect();
        let [
            input,
            canonical,
            mask,
            hostmask,
            first,
            last,
            count,
            member,
            outside,
        ] = fields.as_slice()
        else {
            panic!("bad fixture")
        };
        writeln!(source, "    prefix_{i} := iprange:parse_prefix(\"{input}\")?\n    bounds_{i} := iprange:prefix_range(prefix_{i})?\n    print(iprange:prefix_text(prefix_{i})?)\n    print(net:address_text(iprange:prefix_mask(prefix_{i})?),net:address_text(iprange:prefix_hostmask(prefix_{i})?))\n    print(net:address_text(bounds_{i}.first),net:address_text(bounds_{i}.last))\n    show_count(iprange:prefix_size(prefix_{i})?)\n    print(iprange:prefix_contains(prefix_{i},addr(\"{member}\")?)?,iprange:prefix_contains(prefix_{i},bounds_{i}.first)?,iprange:prefix_contains(prefix_{i},bounds_{i}.last)?,iprange:prefix_contains(prefix_{i},addr(\"{outside}\")?)?)\n    print(iprange:range_contains(bounds_{i},addr(\"{member}\")?)?,iprange:range_contains(bounds_{i},addr(\"{outside}\")?)?)\n    print(iprange:prefix_text(iprange:prefix_from_mask(addr(\"{member}\")?,addr(\"{mask}\")?)?)?)\n    print(iprange:prefix_text(iprange:parse_prefix(\"{member}/{mask}\")?)?)").unwrap();
        writeln!(expected, "{canonical}\n{mask} {hostmask}\n{first} {last}\n{count}\ntrue true true false\ntrue false\n{canonical}\n{canonical}").unwrap();
    }
    source.push_str("    return None\n");
    p.write("main.phos", &source);
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(
            out.status.success(),
            "{profile}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn iprange_invalid_bounds_masks_cross_family_overlap_and_direct_records() {
    let p = Project::new("iprange-invalid");
    p.write("main.phos", r#"import "phos_libs":net_ip as net
import "phos_libs":net_iprange as iprange

def addr(text Str) -> Result[net:IpAddr, iprange:IpRangeErr]:
    match net:parse_ip(text):
        Ok(value):
            return value
        Err(_err):
            return Err(iprange:IpRangeErr.InvalidAddress)

def main() -> Result[None, iprange:IpRangeErr]:
    print(iprange:parse_prefix("192.0.2.1/33"))
    print(iprange:parse_prefix("::/129"))
    print(iprange:parse_prefix("192.0.2.1/01"))
    print(iprange:parse_prefix("192.0.2.1/-1"))
    print(iprange:parse_prefix("192.0.2.1/0.0.0.255"))
    print(iprange:parse_prefix("192.0.2.1/255.0.255.0"))
    print(iprange:parse_prefix("::1/ffff:0:ffff::"))
    print(iprange:parse_prefix("192.0.2.1/ffff::"))
    print(iprange:parse_prefix("fe80::1%eth0/64"))
    print(iprange:parse_prefix("192.0.2.1//24"))
    print(iprange:parse_prefix("192.0.2.1/"))
    print(iprange:prefix_range(iprange:Prefix(addr("192.0.2.1")?,-1)))
    print(iprange:prefix_range(iprange:Prefix(addr("192.0.2.1")?,24)))
    print(iprange:parse_range("192.0.2.2","192.0.2.1"))
    print(iprange:parse_range("192.0.2.2","::1"))
    print(iprange:range_contains(iprange:Range(addr("192.0.2.2")?,addr("192.0.2.1")?),addr("192.0.2.1")?))
    highest Int := 9223372036854775807
    lowest Int := -9223372036854775807 - 1
    print(iprange:prefix(addr("::")?,highest))
    print(iprange:prefix(addr("::")?,lowest))
    bytes List[U8] := [49,57,50,46,48,46,50,46,49,47,50,52]
    print(iprange:prefix_text(iprange:parse_prefix_ascii(bytes)?)?)
    print(bytes)
    print(iprange:parse_prefix_ascii([255,47,48]))
    print(iprange:parse_prefix_ascii([58,58,47,49,32]))
    left := iprange:parse_prefix("192.0.2.0/25")?
    right := iprange:parse_prefix("192.0.2.128/25")?
    outer := iprange:parse_prefix("192.0.2.0/24")?
    nested := iprange:parse_prefix("192.0.2.64/26")?
    mapped := iprange:parse_prefix("::ffff:192.0.2.0/120")?
    print(iprange:prefix_overlaps(left,right)?,iprange:prefix_overlaps(outer,nested)?,iprange:prefix_overlaps(mapped,outer)?)
    print(iprange:prefix_contains_prefix(outer,nested)?,iprange:prefix_contains_prefix(nested,outer)?,iprange:prefix_contains_prefix(mapped,outer)?)
    print(iprange:range_overlaps(iprange:prefix_range(left)?,iprange:prefix_range(right)?)?,iprange:range_overlaps(iprange:prefix_range(outer)?,iprange:prefix_range(nested)?)?,iprange:range_overlaps(iprange:prefix_range(mapped)?,iprange:prefix_range(outer)?)?)
    range := iprange:parse_range("2001:db8::1","2001:db8::2")?
    print(iprange:range_contains(range,addr("2001:db8::1")?)?,iprange:range_contains(range,addr("2001:db8::2")?)?,iprange:range_contains(range,addr("2001:db8::3")?)?)
    return None
"#);
    let expected = concat!(
        "Err(InvalidLength)\nErr(InvalidLength)\nErr(InvalidLength)\nErr(InvalidLength)\n",
        "Err(InvalidMask)\nErr(InvalidMask)\nErr(InvalidMask)\nErr(FamilyMismatch)\nErr(InvalidAddress)\nErr(InvalidSyntax)\nErr(InvalidSyntax)\n",
        "Err(InvalidLength)\nErr(NonCanonical)\nErr(ReversedRange)\nErr(FamilyMismatch)\nErr(ReversedRange)\n",
        "Err(InvalidLength)\nErr(InvalidLength)\n192.0.2.0/24\n[49, 57, 50, 46, 48, 46, 50, 46, 49, 47, 50, 52]\nErr(InvalidAddress)\nErr(InvalidLength)\n",
        "false true false\ntrue false false\nfalse true false\ntrue true false\n"
    );
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}

#[test]
fn iprange_inclusive_intersection_validates_both_ranges() {
    let p = Project::new("iprange-intersection");
    p.write(
        "main.phos",
        r#"import "phos_libs":net_ip as net
import "phos_libs":net_iprange as iprange

def addr(text Str) -> Result[net:IpAddr, iprange:IpRangeErr]:
    match net:parse_ip(text):
        Ok(value):
            return value
        Err(_err):
            return Err(iprange:IpRangeErr.InvalidAddress)

def show(left iprange:Range, right iprange:Range) -> Result[None, iprange:IpRangeErr]:
    common := iprange:range_intersection(left,right)?
    if common != None:
        print(net:address_text(common.first),net:address_text(common.last))
    else:
        print("empty")
    return None

def main() -> Result[None, iprange:IpRangeErr]:
    left_range := iprange:parse_range("192.0.2.1","192.0.2.10")?
    right_range := iprange:parse_range("192.0.2.5","192.0.2.20")?
    show(left_range,right_range)?
    show(right_range,left_range)?
    show(left_range,iprange:parse_range("192.0.2.10","192.0.2.20")?)?
    show(left_range,iprange:parse_range("192.0.2.11","192.0.2.20")?)?
    mapped := iprange:parse_range("::ffff:192.0.2.1","::ffff:192.0.2.10")?
    show(left_range,mapped)?
    full := iprange:prefix_range(iprange:parse_prefix("::/0")?)?
    high := iprange:parse_range("ffff::","ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff")?
    show(full,high)?
    show(high,high)?
    reversed := iprange:Range(addr("192.0.2.20")?,addr("192.0.2.1")?)
    mixed := iprange:Range(addr("::")?,addr("192.0.2.10")?)
    print(iprange:range_intersection(reversed,full))
    print(iprange:range_intersection(left_range,mixed))
    return None
"#,
    );
    let expected = concat!(
        "192.0.2.5 192.0.2.10\n192.0.2.5 192.0.2.10\n",
        "192.0.2.10 192.0.2.10\nempty\nempty\n",
        "ffff:: ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff\n",
        "ffff:: ffff:ffff:ffff:ffff:ffff:ffff:ffff:ffff\n",
        "Err(ReversedRange)\nErr(FamilyMismatch)\n"
    );
    for profile in ["dev", "prod"] {
        let out = p.invoke("run", &["main.phos", "-p", profile]);
        assert!(out.status.success(), "{profile}: {out:?}");
        assert_eq!(String::from_utf8_lossy(&out.stdout), expected, "{profile}");
    }
}
