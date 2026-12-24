"""The former station's files in the form of the program. They are only read.

Task: convert the former station's settings
Used by: module

What the program does not accept keeps its value of the first start and is named in `left`; so is every
former value without a counterpart. Neither the token nor the key is ever named with its content.
"""
import json
import re
import secrets
from dataclasses import dataclass, field

from . import kept_files, rules
from .former_strategies import convert
from .outcome import Unreadable
from .places import CERTIFICATE, KEY
from .record import write_whole

RADIO = {"model": "Icom IC-7300", "kind": "cat", "slices_offered": 1}
# Written, but not asked back: the first two are the file's own, and the program finds the radio's place itself.
NOT_COMPARED = ("shack_id", "revision", "cat_place")
WORDS_WITHOUT = {"profile.json": ("display_name", "agc", "power_limit_pct"), "qso-settings.json": ("auto_seq",)}


@dataclass
class TakenOver:
    settings: dict = field(default_factory=dict)        # members of shack_settings.json
    strategies: list = field(default_factory=list)      # of operating_strategies.json
    left: list = field(default_factory=list)            # what does not come over, in words
    log: object = None                                  # the path of the former log, None where none stands


def read(folder, tls):
    """The TakenOver of the former profile in `folder`. `tls`: whether the program will have its TLS files."""
    taken = TakenOver()
    for name, take in (("profile.json", _profile), ("udp.json", _udp), ("pskr.json", _psk_reporter),
                       ("qso-settings.json", _qso), ("strategy.json", _strategies)):
        before = dict(taken.settings), list(taken.strategies), list(taken.left)
        try:
            take(_members(folder / name), taken)
        except (Unreadable, KeyError, TypeError, ValueError, AttributeError) as e:
            taken.settings, taken.strategies, taken.left = before
            cause = e if isinstance(e, Unreadable) else "it is not of the form expected"
            taken.left.append(f"{name}: {cause}; its values are those of a first start")
    _listener(taken, tls)
    log = folder / "contacts.adi"
    taken.log = log if log.is_file() else None
    if taken.log is None:
        taken.left.append("contacts.adi: the former log is not there")
    taken.left += ["ignore_calls", "session_ignore_minutes", "busy_pause", "accept_commands", "the access token",
                   "which strategy was active: choose it once"]
    return taken


def _members(path):
    """The members of a former file, None where the file is not there."""
    try:
        said = json.loads(path.read_text(encoding="utf-8"))
    except FileNotFoundError:
        return None
    except (OSError, ValueError) as e:
        raise Unreadable("it cannot be read") from e
    if not isinstance(said, dict):
        raise Unreadable("it is not of the form expected")
    return said


def _version(said, number):
    if said["schema_version"] != number:
        raise Unreadable(f"its form is not {number}")


def _take(taken, name, value, accepted):
    """Take a value the program accepts; name one it does not accept. None is no value."""
    if value is None:
        return
    if accepted(value):
        taken.settings[name] = value
    else:
        taken.left.append(f"{name}: the program does not accept the former value")


def _capitals(value):
    return value.upper() if isinstance(value, str) else value


def _profile(said, taken):
    if said is None:
        raise Unreadable("it is not there")
    _take(taken, "callsign", _capitals(said["callsign"]), rules.callsign)
    _take(taken, "grid_locator", _capitals(said["locator"]), rules.grid_locator)
    _take(taken, "web_bind", said["endpoint"]["bind"], rules.web_bind)
    _take(taken, "web_origin", said["endpoint"].get("origin"), rules.web_origin)
    _take(taken, "input_audio_endpoint", said["audio"].get("input_device"), rules.endpoint)
    _take(taken, "output_audio_endpoint", said["audio"].get("output_device"), rules.endpoint)
    _radio(said["control"], taken)
    native = said.get("native") or {}
    _take(taken, "flex_radio_address", native.get("radio_address"), rules.ipv4)
    _take(taken, "flex_discovery_address", native.get("discovery_address"), rules.ipv4)
    _take(taken, "flex_register_port", native.get("register_port"), lambda port: rules.is_number(port, 1, 65535))
    taken.left += WORDS_WITHOUT["profile.json"]


def _radio(control, taken):
    place = re.fullmatch(r"(?:icom7300://)?(COM\d+)(?:\?(.*))?", str(control.get("endpoint")), re.I)
    if control["mode"] != "cat" or not place or not rules.serial_port(place[1].upper()):
        taken.left.append("radio: the former station did not reach an IC-7300 on a serial port")
        return
    taken.settings["radio"] = dict(RADIO)
    rate = re.search(r"(?:^|&)baud=([^&]*)", place[2] or "")
    if rate and rate[1].isascii() and rate[1].isdigit() and int(rate[1]) in rules.SERIAL_RATES:
        taken.settings["cat_place"] = {"serial_port": place[1].upper(), "serial_rate": int(rate[1])}
    elif rate and rate[1] != "auto":
        taken.left.append("cat_place: the program does not accept the former rate and finds the radio itself")


def _udp(said, taken):
    if said is None:
        targets = [{"address": "127.0.0.1:2237", "enabled": True, "multicast_ttl": 1, "multicast_interface": None,
                    "messages": list(rules.MESSAGES)}]
    else:
        _version(said, 1)
        targets = said["targets"]
    accepted = []
    for number, target in enumerate(targets, 1):
        host, _, port = target["address"].rpartition(":")
        new = {"address": host.removeprefix("[").removesuffix("]"), "port": int(port), "enabled": target["enabled"],
               "messages": target["messages"], "multicast_ttl": target["multicast_ttl"]}
        if target["multicast_interface"] is not None:
            new["multicast_interface"] = target["multicast_interface"]
        if len(accepted) == rules.UDP_TARGETS_MAX:
            taken.left.append(f"UDP target {number}: the program keeps {rules.UDP_TARGETS_MAX}")
        elif rules.udp_target(new):
            accepted.append(new)
        else:
            taken.left.append(f"UDP target {number}: the program does not accept it")
    taken.settings["udp_targets"] = accepted


def _psk_reporter(said, taken):
    if said is not None:
        _version(said, 2)
    for old, new in (("enabled", "psk_spots_read"), ("use", "psk_spots_used")):
        _switch(taken, new, True if said is None else said[old])


def _qso(said, taken):
    if said is not None:
        _version(said, 1)
        _switch(taken, "call_first", said["call_first"])
        taken.left += WORDS_WITHOUT["qso-settings.json"]


def _switch(taken, name, value):
    if not isinstance(value, bool):
        raise Unreadable(f"{name} is neither true nor false")
    taken.settings[name] = value


def _strategies(said, taken):
    if said is None:
        return
    _version(said, 4)
    configuration = said["configuration"]
    continent = configuration["continent"]
    taken.strategies, contests, left = convert(configuration["strategies"])
    _take(taken, "shack_continent", continent.lower() if isinstance(continent, str) else continent,
          lambda value: value in rules.CONTINENTS)
    if contests:
        taken.settings["contest_keys"] = contests
    taken.left += left


def _listener(taken, tls):
    """Leave out an address the program could not listen on: beyond this PC it needs its TLS files and an origin,
    and the origin has to name the way it is reached."""
    origin, bind = taken.settings.get("web_origin"), taken.settings.get("web_bind", "")
    if origin and origin.startswith("https://") != tls:
        del taken.settings["web_origin"]
        origin = None
        taken.left.append("web_origin: it does not fit the program's TLS files")
    here = bind.startswith("127.") or bind.startswith("[::1]")
    if bind and not here and not (tls and origin):
        del taken.settings["web_bind"]
        taken.left.append("web_bind: beyond this PC the program needs its TLS files and an origin; it listens on"
                          f" {kept_files.WEB_BIND}")


def write(taken, data, form_number):
    """Write the settings into the dataDirectory, before the program's first start."""
    members = {"form_number": form_number, "shack_id": secrets.token_hex(4)[:7], "revision": 0, **taken.settings}
    write_whole(data / kept_files.SHACK_SETTINGS, json.dumps(members).encode("utf-8"))
    if taken.strategies:
        members = {"form_number": form_number, "operating_strategies": taken.strategies, "strategies_revision": 0}
        write_whole(data / kept_files.STRATEGIES, json.dumps(members).encode("utf-8"))


def copy_tls(former_secrets, data):
    """Copy the two TLS files, but never over one that stands there. Whether the program has both now."""
    names = (CERTIFICATE, KEY)
    if not any((data / name).exists() for name in names) and all((former_secrets / name).is_file() for name in names):
        for name in names:
            kept_files.put(former_secrets / name, data / name)
    return has_tls(data)


def has_tls(data, former_secrets=None):
    """Whether the program will have both files, those of `former_secrets` copied where none stands there."""
    def both(folder):
        return all((folder / name).is_file() for name in (CERTIFICATE, KEY))
    none = not any((data / name).exists() for name in (CERTIFICATE, KEY))
    return both(data) or bool(former_secrets) and none and both(former_secrets)


def _present(value):
    """The value without its absent members, as the kept files have it."""
    if isinstance(value, dict):
        return {name: _present(v) for name, v in value.items() if v is not None}
    return [_present(v) for v in value] if isinstance(value, list) else value


def differing(taken, link):
    """The names of the values the running program does not have as they were written. NotGiven while the program does
    not give one yet."""
    found = []
    for name, value in taken.settings.items():
        if name == "contest_keys":
            contests = {c["id"]: c for c in _present(link.read("contests") or [])}
            found += [f"contest_keys of {kept['contest_id']}" for kept in value
                      if any(contests.get(kept["contest_id"], {}).get(part) != keys
                             for part, keys in kept["keys"].items())]
        elif name not in NOT_COMPARED and _present(link.read(name)) != value:
            found.append(name)
    if taken.strategies:
        strategies = {s["name"]: s for s in _present(link.read("operating_strategies") or [])}
        if any(strategies.get(s["name"]) != s for s in taken.strategies):
            found.append("operating_strategies")
    return found
