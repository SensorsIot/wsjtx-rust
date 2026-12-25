"""The rules a value has to keep to be read back by the program.

Task: tell whether the program accepts a value of the former station
Used by: module

They are those of `rules.rs` of wsjt-rust-settings: there one value outside its rule makes its whole
file unusable, so a value is checked here before it is written.
"""
import datetime
import ipaddress
import re

ADIF_BANDS = ("2190m 630m 560m 160m 80m 60m 40m 30m 20m 17m 15m 12m 10m 8m 6m 5m 4m 2m 1.25m 70cm 33cm 23cm 13cm "
              "9cm 6cm 3cm 1.25cm 6mm 4mm 2.5mm 2mm 1mm submm").split()
US_STATES = ("AL AK AZ AR CA CO CT DE FL GA HI ID IL IN IA KS KY LA ME MD MA MI MN MS MO MT NE NV NH NJ NM NY NC ND "
             "OH OK OR PA RI SC SD TN TX UT VT VA WA WV WI WY DC").split()
CONTINENTS = ("af", "an", "as", "eu", "na", "oc", "sa")
SERIAL_RATES = (115200, 57600, 38400, 19200, 9600, 4800, 2400, 1200)
MESSAGES = ("heartbeat", "status", "decode", "clear", "qso_logged", "logged_adif", "close")
UDP_TARGETS_MAX = 16
ENDPOINT_BYTES_MAX = 256


def is_text(value):
    return isinstance(value, str)


def is_number(value, low, high):
    return isinstance(value, int) and not isinstance(value, bool) and low <= value <= high


def once(items):
    return len(set(items)) == len(items)


def ipv4(value):
    return is_text(value) and _address(ipaddress.IPv4Address, value)


def ipv6(value):
    return is_text(value) and "%" not in value and _address(ipaddress.IPv6Address, value)


def _address(kind, value):
    try:
        kind(value)
        return True
    except ValueError:
        return False


def callsign(value):
    return is_text(value) and (value == "" or bool(
        re.fullmatch(r"[A-Z0-9/]{3,12}", value) and re.search("[A-Z]", value) and re.search("[0-9]", value)))


def grid_locator(value):
    return is_text(value) and bool(re.fullmatch(r"(?:[A-R]{2}[0-9]{2}(?:[A-X]{2}(?:[0-9]{2})?)?)?", value))


def endpoint(value):
    return is_text(value) and 1 <= len(value.encode("utf-8")) <= ENDPOINT_BYTES_MAX


def serial_port(value):
    return is_text(value) and bool(re.fullmatch(r"COM[1-9][0-9]{0,2}", value)) and int(value[3:]) <= 256


def _host_name(value):
    return bool(re.fullmatch(r"[A-Za-z0-9.-]{1,253}", value))


def _port(value):
    return bool(re.fullmatch(r"[0-9]{1,5}", value)) and 1 <= int(value) <= 65535


def _in_brackets(value):
    return value.startswith("[") and value.endswith("]") and ipv6(value[1:-1])


def web_bind(value):
    host, _, port = value.rpartition(":") if is_text(value) else ("", "", "")
    return (ipv4(host) or _in_brackets(host)) and _port(port)


def web_origin(value):
    found = re.fullmatch(r"https?://(\[[^\]]*\]|[^:/\[\]]*)(?::(.*))?", value) if is_text(value) else None
    return bool(found) and (_in_brackets(found[1]) or _host_name(found[1])) and (found[2] is None or _port(found[2]))


def udp_target(value):
    interface = value.get("multicast_interface")
    return (is_text(value["address"]) and (ipv6(value["address"]) or _host_name(value["address"]))
            and is_number(value["port"], 0, 65534) and isinstance(value["enabled"], bool)
            and is_number(value["multicast_ttl"], 0, 255)
            and (interface is None or ipv4(interface)
                 or is_text(interface) and bool(re.fullmatch(r"[0-9]{1,19}", interface)) and int(interface) >= 1)
            and once(value["messages"]) and set(value["messages"]) <= set(MESSAGES))


def strategy_name(value):
    return is_text(value) and bool(re.fullmatch(r"[!-~](?:[ -~]{0,30}[!-~])?", value))


def bands(value):
    """The bands of a strategy or of one entry of its DXCC entities; None is every band."""
    return value is None or (1 <= len(value["bands"]) <= 32 and once(value["bands"])
                             and set(value["bands"]) <= set(ADIF_BANDS))


def _day(value):
    try:
        return bool(re.fullmatch(r"\d{4}-\d\d-\d\d", value)) and 1930 <= datetime.date.fromisoformat(value).year <= 2099
    except (TypeError, ValueError):
        return False


def _entity(value):
    if value["kind"] == "prefix":
        fits = re.fullmatch(r"[A-Z0-9/]{1,13}", value["value"])
    else:
        fits = 1 <= len(value["value"]) <= 64
    return bool(fits) and bands(value.get("bands"))


def ranking_keys(keys):
    """The name of the first key the program does not accept, None where it accepts all."""
    since, region = keys.get("worked_since"), keys.get("region")
    fits = {
        "bands": bands(keys.get("bands")),
        "worked_before_thing": once(keys["worked_before_thing"]),
        "region_continents": bool(keys["region_continents"]) == (region == "selected")
        and once(keys["region_continents"]) and set(keys["region_continents"]) <= set(CONTINENTS),
        "minimum_snr_db": "minimum_snr_db" not in keys or is_number(keys["minimum_snr_db"], -50, 49),
        "worked_since": since is None or since["kind"] != "from_to"
        or _day(since["first_date"]) and _day(since["last_date"]) and since["first_date"] <= since["last_date"],
        "dxcc_entities": all(len(entries) <= 64 and all(map(_entity, entries))
                             for entries in keys["dxcc_entities"].values()),
        "states": all(once(names) and set(names) <= set(US_STATES) for names in keys["states"].values()),
        "cq_directives": all(len(words) <= 32 and once(words)
                             and all(re.fullmatch(r"[A-Z0-9]{1,8}", word) for word in words)
                             for words in keys["cq_directives"].values()),
        "order": len(keys["order"]) <= 16 and once(keys["order"]),
    }
    return next((name for name, fit in fits.items() if not fit), None)


def auto_keys(keys):
    """The name of the first key the program does not accept, None where it accepts all."""
    ranges = {"leave_calls": (1, 20), "leave_calls_heard": (keys.get("leave_calls", 1), 40), "gone_minutes": (1, 60),
              "tx_changes": (1, 20), "move_every_heard": (0, 20), "move_every_not_heard": (0, 20),
              "move_every_no_reports": (0, 20), "cq_wait_periods": (1, 20), "retry_minutes": (1, 120)}
    return next((name for name, (low, high) in ranges.items()
                 if name in keys and not is_number(keys[name], low, high)), None)
