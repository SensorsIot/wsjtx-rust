"""The strategies of the former station in the form of the program.

Task: convert the former station's strategies
Used by: module

A strategy with a value the program does not accept is left out whole and named: without that value it
would call other stations than before.
"""
from . import rules
from .outcome import Unreadable

SHIPPED = ("Default", "DXCC all", "New DXCC on band", "New DXCC", "Casual", "POTA/SOTA")
CONTESTS = ("ww_digi", "arrl_digi", "arrl_field_day", "arrl_vhf_jan", "arrl_vhf_jun", "arrl_vhf_sep", "iaru_50_mgm",
            "iaru_70_mgm", "ft8_activity")
OWN_MAX = 16            # the operator's own strategies; one with a shipped name takes that one's place

MEMBERS = {"name", "class", "bands", "filters", "order", "contest", "callers_first", "leave", "tx_move_every",
           "busy_pause", "cq_when_idle", "cq_wait_periods", "retry_minutes"}
LISTS = {"countries", "states", "cq_targets"}
FILTERS = LISTS | {"new", "new_per", "new_means", "region", "min_snr_db", "worked_since", "treat_73_as_cq"}
THINGS = {"dxcc": "dxcc", "call": "callsign_key", "grid": "grid_key", "cq_zone": "cq_zone", "itu_zone": "itu_zone",
          "continent": "continent", "prefix": "prefix"}
SCOPES = {"ever": "ever", "band": "this_band", "band_mode": "band_operating_mode"}
MEANS = {"not_worked": "not_worked", "not_confirmed": "not_confirmed"}
ENTITIES = {"country": "dxcc_entity", "prefix": "prefix"}
ORDER = {"most_wanted": "most_wanted",
         "new_dxcc": "not_worked_before_dxcc_entity",
         "new_dxcc_band": "not_worked_before_dxcc_entity_band",
         "new_dxcc_band_mode": "not_worked_before_dxcc_entity_band_operating_mode",
         "new_call": "not_worked_before_callsign", "new_call_band": "not_worked_before_callsign_band",
         "new_grid": "not_worked_before_grid", "new_grid_band": "not_worked_before_grid_band",
         "new_cq_zone": "not_worked_before_cq_zone", "new_itu_zone": "not_worked_before_itu_zone",
         "new_continent": "not_worked_before_continent", "new_prefix": "not_worked_before_prefix",
         "snr_bucket": "snr_bucket", "snr": "snr", "distance": "distance", "hears_us": "hears_us"}
LEAVES = {"calls": {"calls", "calls_heard"}, "until_logged": {"gone_minutes"}, "contest": {"tx_changes"}}
# The keys only the program has, with their shipped values.
ONLY_NEW = {"cq_quiet_periods": 8, "cq_calls": 6, "leave_for_calling_stations": True}


def _exactly(value, names, where):
    if not isinstance(value, dict) or set(value) != set(names):
        raise Unreadable(f"{where} does not have the members expected")
    return value


def _word(value, words, where):
    if not isinstance(value, str) or value not in words:
        raise Unreadable(f"{where} is none of the words expected")
    return words[value]


def _flag(value, where):
    if not isinstance(value, bool):
        raise Unreadable(f"{where} is neither true nor false")
    return value


def _texts(value, where):
    if not isinstance(value, list) or not all(isinstance(text, str) for text in value):
        raise Unreadable(f"{where} is no list of texts")
    return value


def _bands(value, where):
    """{bands: {bands: [...]}}, empty for every band."""
    return {} if value is None else {"bands": {"bands": _texts(value, where)}}


def _entity(value):
    _exactly(value, ("kind", "value", "bands"), "an entry of countries")
    if not isinstance(value["value"], str):
        raise Unreadable("an entry of countries has no text as its value")
    return {"kind": _word(value["kind"], ENTITIES, "the kind of a country"), "value": value["value"],
            **_bands(value["bands"], "the bands of a country")}


def _lists(filters):
    def sides(name):
        side = _exactly(filters[name], ("include", "exclude"), name)
        if not all(isinstance(entries, list) for entries in side.values()):
            raise Unreadable(f"{name} holds no lists")
        return side["include"], side["exclude"]
    (include, exclude) = sides("countries")
    entities = {"included": [_entity(e) for e in include], "excluded": [_entity(e) for e in exclude]}
    texts = {new: dict(zip(("included", "excluded"), (_texts(side, old) for side in sides(old))))
             for old, new in (("states", "states"), ("cq_targets", "cq_directives"))}
    return {"dxcc_entities": entities, **texts}


def _region(value):
    kind = value.get("kind") if isinstance(value, dict) else None
    _exactly(value, ("kind", "continents") if kind == "selected" else ("kind",), "region")
    return {"region": _word(kind, {"all": "all", "dx": "dx", "selected": "selected"}, "region"),
            "region_continents": [c.lower() for c in _texts(value.get("continents", []), "continents")]}


def _since(value):
    kind = value.get("kind") if isinstance(value, dict) else None
    _exactly(value, ("kind", "from", "to") if kind == "from_to" else ("kind",), "worked_since")
    said = {"kind": _word(kind, {"all": "all", "today": "today", "from_to": "from_to"}, "worked_since")}
    return {**said, "first_date": value["from"], "last_date": value["to"]} if kind == "from_to" else said


def _filters(filters):
    """The ranking keys of a strategy that is no contest's."""
    _exactly(filters, FILTERS, "filters")
    least = filters["min_snr_db"]
    return {"skip_worked": True,
            "worked_before_thing": [_word(t, THINGS, "new") for t in _texts(filters["new"], "new")],
            "worked_before_scope": _word(filters["new_per"], SCOPES, "new_per"),
            "worked_before_basis": _word(filters["new_means"], MEANS, "new_means"),
            **_region(filters["region"]), "minimum_snr_db": -50 if least is None else least,
            "worked_since": _since(filters["worked_since"]),
            "treat73_as_cq": _flag(filters["treat_73_as_cq"], "treat_73_as_cq"), **_lists(filters)}


def _auto_keys(strategy):
    leave = strategy["leave"]
    mode = leave.get("mode") if isinstance(leave, dict) else None
    _exactly(leave, {"mode"} | LEAVES[_word(mode, {m: m for m in LEAVES}, "leave")], "leave")
    names = {"calls": "leave_calls", "calls_heard": "leave_calls_heard"}
    move = _exactly(strategy["tx_move_every"], ("heard", "not_heard", "no_reports"), "tx_move_every")
    return {"leave_mode": mode, **{names.get(name, name): leave[name] for name in LEAVES[mode]},
            **{f"move_every_{name}": times for name, times in move.items()},
            "cq_when_idle": _flag(strategy["cq_when_idle"], "cq_when_idle"),
            "cq_wait_periods": strategy["cq_wait_periods"], "retry_minutes": strategy["retry_minutes"], **ONLY_NEW}


def _keys(strategy):
    """{ranking_keys, auto_keys} of a former strategy or contest strategy."""
    contest = strategy["class"] == "contest"
    if contest:
        filters = _exactly(strategy["filters"], LISTS, "the filters of a contest")
        ranking = {"worked_before_thing": [], "region_continents": [], **_lists(filters)}
    else:
        ranking = _filters(strategy["filters"])
    order = [_word(word, ORDER, "order") for word in _texts(strategy["order"], "order")]
    if contest and order:
        raise Unreadable("a contest strategy has an order")
    return {"ranking_keys": {**ranking, **_bands(strategy["bands"], "bands"), "order": order,
                             "calling_stations_first": _flag(strategy["callers_first"], "callers_first")},
            "auto_keys": _auto_keys(strategy)}


def convert(strategies):
    """(operating strategies, contest keys, what is left out) of the former list. Unreadable where it is not of the
    former form."""
    if not isinstance(strategies, list):
        raise Unreadable("strategies is no list")
    own, shipped, contests, left = [], {}, {}, []
    for strategy in strategies:
        _exactly(strategy, MEMBERS, "a strategy")
        name = strategy["name"]
        if not isinstance(name, str):
            raise Unreadable("a strategy has no name")
        contest = _word(strategy["class"], {"strategy": False, "contest": True}, "the class of a strategy")
        keys = _keys(strategy)
        if contest:
            contests.setdefault(str(strategy["contest"]), []).append((name, keys))
            continue
        refused = rules.ranking_keys(keys["ranking_keys"]) or rules.auto_keys(keys["auto_keys"])
        same = next((s for s in SHIPPED if s.lower() == name.lower()), None)
        if refused:
            left.append(f"strategy {name}: the program does not accept its {refused}")
        elif not rules.strategy_name(name) or name.lower() in {s["name"].lower() for s in (*own, *shipped.values())}:
            left.append(f"strategy {name}: the program does not accept its name")
        elif same:
            shipped[same] = {"name": same, **keys}
        elif len(own) == OWN_MAX:
            left.append(f"strategy {name}: the program keeps {OWN_MAX} own strategies")
        else:
            own.append({"name": name, **keys})
    kept = []
    for contest, found in contests.items():
        names = ", ".join(name for name, _ in found)
        refused = rules.ranking_keys(found[0][1]["ranking_keys"]) or rules.auto_keys(found[0][1]["auto_keys"])
        if contest not in CONTESTS:
            left.append(f"contest strategy {names}: the program does not have its contest")
        elif len(found) > 1:
            left.append(f"contest strategies {names}: the program keeps one set of keys for each contest, and these are"
                        f" of one contest, {contest}; its shipped keys stay")
        elif refused:
            left.append(f"contest strategy {names}: the program does not accept its {refused}")
        else:
            kept.append({"contest_id": contest, "keys": found[0][1]})
            left.append(f"the name of the contest strategy {names}: its keys are those of the contest {contest} now")
    return [*shipped.values(), *own], kept, left
