"""Tests of the first install: what it takes over from the former station, and the way back to it.

The PC of the tests is that of install_stand_ins.py, and every former file is invented there.
"""
import json
import stat
import unittest

from install_stand_ins import (CERTIFICATE, NEW, NEXT, PC, PRIVATE_KEY, TOKEN, Behaviour, calls_in, contest_strategy,
                               former_strategy, log_of, strategy_file)
from test_install import Case

from installer import limits
from installer.former_strategies import convert

QSOS = ["DL1AAA", "F1BBB", "I1CCC"]
REFUSED = {"code": "qsoUnreadable", "fault": {"record_index": 2, "field": "TIME_ON", "call": "F1BBB"}}


class FirstInstall(Case):
    def setUp(self):
        self.pc = PC(self)

    def kept(self, name="shack_settings.json"):
        return json.loads((self.pc.places.data / name).read_text(encoding="utf-8"))

    def log(self, pc=None):
        path = (pc or self.pc).places.data / "wsjt-rust-shacklog.adi"
        return calls_in(path.read_bytes()) if path.is_file() else []

    def test_every_value_and_qso_arrives(self):
        self.pc.install_former()
        former = self.pc.files(self.pc.places.former)
        self.assertEqual(self.pc.install(), 0, self.pc.said)
        self.assertEqual(self.pc.files(self.pc.places.former), former)
        self.assertEqual((self.pc.runs(), self.pc.windows.task_on), ([NEW], False))
        settings = self.kept()
        self.assertRegex(settings.pop("shack_id"), "^[0-9a-f]{7}$")
        contests = settings.pop("contest_keys")
        self.assertEqual(settings, {
            "form_number": 2, "revision": 0, "callsign": "N0CALL", "grid_locator": "JN36AB",
            "web_bind": "0.0.0.0:8443", "web_origin": "https://station.example:8443",
            "input_audio_endpoint": "{0.0.1.00000000}.{in}", "output_audio_endpoint": "{0.0.0.00000000}.{out}",
            "radio": {"model": "Icom IC-7300", "kind": "cat", "slices_offered": 1},
            "cat_place": {"serial_port": "COM3", "serial_rate": 115200},
            "flex_radio_address": "192.0.2.9", "flex_register_port": 4992,
            "udp_targets": [{"address": "127.0.0.1", "port": 2237, "enabled": True, "multicast_ttl": 1,
                             "messages": ["heartbeat", "status", "logged_adif"]},
                            {"address": "ff02::1", "port": 2240, "enabled": False, "multicast_ttl": 3,
                             "multicast_interface": "7", "messages": ["decode"]}],
            "psk_spots_read": True, "psk_spots_used": False, "call_first": False, "shack_continent": "eu"})
        self.assertEqual([c["contest_id"] for c in contests], ["ww_digi"])
        self.assertEqual([s["name"] for s in self.kept("operating_strategies.json")["operating_strategies"]],
                         ["Hunting"])
        self.assertEqual(self.log(), QSOS)
        self.assertEqual((self.pc.places.data / "server.pem").read_text(), CERTIFICATE)
        self.assertEqual((self.pc.places.data / "server.key.pem").read_text(), PRIVATE_KEY)
        for words in (self.pc.said, self.pc.report, self.pc.take_over, self.pc.places.record.read_text()):
            self.assertNotIn(TOKEN, words)
            self.assertNotIn(PRIVATE_KEY, words)

    def test_former_files_with_a_byte_order_mark_are_read(self):
        self.pc.install_former()
        marked = [path for path in self.pc.places.former.rglob("*") if path.suffix in (".json", ".txt")]
        self.assertLessEqual({"grant.json", "station-running.json", "access-token.txt", "profile.json"},
                             {path.name for path in marked})
        for path in marked:
            path.write_bytes(b"\xef\xbb\xbf" + path.read_bytes())
        self.assertEqual(self.pc.install(), 0, self.pc.said)
        self.assertEqual((self.kept()["callsign"], self.kept()["psk_spots_used"], self.log()), ("N0CALL", False, QSOS))
        self.assertNotIn("cannot be read", self.pc.report)

    def test_the_report_names_what_has_no_counterpart_and_how_it_starts(self):
        self.pc.install_former()
        self.pc.install()
        for named in ("display_name", "agc", "power_limit_pct", "auto_seq", "ignore_calls", "session_ignore_minutes",
                      "busy_pause", "accept_commands", "the access token", "My contest", "choose it once",
                      "callsign", "the former log has 3 QSOs", "Start menu entry", "New-NetFirewallRule"):
            self.assertIn(named, self.pc.take_over)
        self.assertIn(r"%LOCALAPPDATA%\wsjt-rust\Install\take-over.txt", self.pc.said)
        self.assertNotIn("N0CALL", self.pc.said)

    def test_a_second_install_takes_nothing_over(self):
        self.pc.install_former()
        self.pc.install()
        former_reads, report = len(self.pc.windows.pc.output), self.pc.take_over
        self.assertIn("display_name", report)
        self.assertEqual(self.pc.install(NEXT), 0, self.pc.said)
        self.assertNotIn("taken over", "\n".join(self.pc.output[former_reads:]))
        self.assertEqual((self.pc.runs(), self.log()), ([NEXT], QSOS))
        self.assertEqual(self.pc.take_over, report)

    def test_a_read_only_key_of_the_former_station_holds_no_later_install_up(self):
        self.pc.install_former()
        (self.pc.places.former / "station" / "secrets" / "server.key.pem").chmod(stat.S_IREAD)
        for commit in (NEW, NEXT, NEW, NEXT):
            self.assertEqual(self.pc.install(commit), 0, self.pc.said)

    def test_a_radio_found_elsewhere_is_named(self):
        self.pc.install_former()
        self.pc.behaviours[NEW].changes = {"cat_place": {"serial_port": "COM9", "serial_rate": 19200}}
        self.assertEqual(self.pc.install(), 0, self.pc.said)
        self.assertIn("COM9, 19200 baud", self.pc.said)

    def test_without_a_former_station_the_program_has_its_first_values(self):
        self.assertEqual(self.pc.install(), 0, self.pc.said)
        self.assertEqual(self.pc.runs(), [NEW])
        self.assertFalse((self.pc.places.data / "shack_settings.json").exists())

    def test_files_of_the_program_in_the_data_directory_stay(self):
        self.pc.install_former()
        self.pc.places.data.mkdir()
        (self.pc.places.data / "wsjt-rust-shacklog.adi").write_bytes(log_of("DL1AAA"))
        self.assertEqual(self.pc.install(), 0, self.pc.said)
        self.assertIn("nothing is taken over", self.pc.said)
        self.assertEqual((self.pc.runs(), self.log()), ([NEW], ["DL1AAA"]))
        self.assertFalse((self.pc.places.data / "shack_settings.json").exists())

    def test_a_callsign_log_or_its_copy_alone_keeps_the_former_station_out(self):
        for name in ("wsjt-rust-shacklog-N0CALL.adi", "WSJT-Rust-ShackLog-ea8_n0call.ADI",
                     "wsjt-rust-shacklog-N0CALL.form-2-1.adi"):
            with self.subTest(name):
                self.pc = PC(self)
                self.pc.behaviours[NEW].callsign_logs = True
                self.pc.install_former()
                self.pc.places.data.mkdir()
                (self.pc.places.data / name).write_bytes(log_of("DL1AAA"))
                self.assertEqual(self.pc.install(), 0, self.pc.said)
                self.assertIn("nothing is taken over", self.pc.said)
                self.assertEqual(self.pc.runs(), [NEW])
                self.assertEqual({path: data for path, data in self.pc.files(self.pc.places.data).items()
                                  if "audio_last_names" not in path}, {f"wsjt-rust\\{name}": log_of("DL1AAA")})

    def test_tls_files_that_are_there_are_not_overwritten(self):
        self.pc.install_former()
        self.pc.places.data.mkdir()
        (self.pc.places.data / "server.pem").write_text("another", encoding="utf-8")
        self.assertEqual(self.pc.install(), 0, self.pc.said)
        self.assertEqual((self.pc.places.data / "server.pem").read_text(), "another")
        self.assertFalse((self.pc.places.data / "server.key.pem").exists())
        self.assertNotIn("web_bind", self.kept())       # without its TLS files it could not listen there

    # The former station's state

    def assert_station_stays(self, exit_code):
        before = self.pc.files()
        self.assertEqual(self.pc.install(), exit_code, self.pc.said)
        self.assertEqual((self.pc.files(), self.pc.runs(), self.pc.starts), (before, ["former"], []))
        self.assertTrue(self.pc.windows.task_on)
        self.assertIn("the former station runs", self.pc.output[-1])

    def test_a_busy_former_station_is_left_alone(self):
        idle = {"transmit": {"arm_state": "disarmed", "tune": False}, "ptt": "released", "transmitting": False}
        busy = {
            "armed": ("/transmit", {**idle, "transmit": {"arm_state": "armed", "tune": False}}),
            "tune": ("/transmit", {**idle, "transmit": {"arm_state": "disarmed", "tune": True}}),
            "ptt": ("/transmit", {**idle, "ptt": "pressed"}), "transmits": ("/transmit", {**idle, "transmitting": True}),
            "QSO": ("/contact", {"contact": {"state": "report"}}),
            "a word not known": ("/contact", {"contact": {"state": "invented"}}),
            "automation": ("/automation", {"run": {"state": "waiting"}}),
            "not readable": ("/transmit", {})}
        for name, (path, said) in busy.items():
            with self.subTest(name):
                self.pc = PC(self)
                self.pc.install_former()
                self.pc.former_state[path] = said
                self.assert_station_stays(3)
        self.assertIn("you may end the former station yourself", self.pc.output[-1])

    def test_a_finished_contact_is_idle(self):
        self.pc.install_former()
        self.pc.former_state.update({"/contact": {"contact": {"state": "completed"}}, "/automation": {"run": None}})
        self.assertEqual(self.pc.install(), 0, self.pc.said)

    def test_a_former_station_busy_at_the_second_question_goes_on(self):
        self.pc.install_former()
        self.pc.at_question["/automation"] = [
            lambda: self.pc.former_state.update({"/contact": {"contact": {"state": "calling"}}})]
        self.assert_station_stays(3)

    def test_a_former_station_that_does_not_end_goes_on(self):
        self.pc.install_former()
        self.pc.former_ends = False
        self.assert_station_stays(3)

    def test_a_task_that_cannot_be_switched_off_changes_nothing(self):
        self.pc.install_former()
        self.pc.windows.refuses_task = True
        self.assert_station_stays(1)
        self.assertIn('Disable-ScheduledTask -TaskName "WSTX Rust Station HB9BLA"', self.pc.output[-1])

    def test_with_too_little_time_left_the_former_station_goes_on(self):
        self.pc.install_former()
        self.pc.build_seconds = limits.TOTAL - limits.AFTER_CLOSING + 1
        self.assert_station_stays(3)

    def test_a_former_station_that_does_not_run_is_no_obstacle(self):
        self.pc.install_former()
        self.pc.former = None
        self.assertEqual((self.pc.install(), self.log()), (0, QSOS), self.pc.said)

    def test_a_profile_that_is_not_found_changes_nothing(self):
        self.pc.install_former()
        profile = self.pc.places.former / "station" / "profiles" / "ic7300"
        profile.rename(profile.with_name("elsewhere"))
        self.assert_station_stays(1)

    # The way back

    def test_after_each_mismatch_the_former_station_runs_and_the_next_install_takes_everything(self):
        def late(pc):
            pc.at_question["callsign"] = [lambda: pc.clock.sleep(limits.TAKE_OVER)]
            pc.unreadable.add("cat_place")

        def has(*strategies):
            return lambda pc: pc.behaviours[NEW].changes.update(operating_strategies=list(strategies))
        (written,), _, _ = convert([former_strategy()])
        faults = {
            "a value": lambda pc: pc.behaviours[NEW].changes.update(callsign="N0WRONG"),
            "other ranking keys": has({**written, "ranking_keys": {}}),
            "other Auto keys": has({**written, "auto_keys": {}}),
            "no strategy": has(),
            "the count": lambda pc: setattr(pc.behaviours[NEW], "miscounts", 1),
            "a refusal": lambda pc: setattr(pc.behaviours[NEW], "refuses_import", REFUSED),
            "no start": lambda pc: setattr(pc.behaviours[NEW], "starts", False),
            "past its limit": late}
        for name, happens in faults.items():
            with self.subTest(name):
                self.pc = pc = PC(self)
                pc.install_former()
                pc.places.data.mkdir()
                (pc.places.data / "note.txt").write_text("mine", encoding="utf-8")
                before = pc.files()
                happens(pc)
                self.assertEqual(pc.install(), 1)
                self.assertEqual((pc.files(), pc.runs(), pc.windows.task_on), (before, ["former"], True))
                self.assertEqual((pc.record["install"], pc.record["taken_over"], pc.windows.entry), (None, None, None))
                self.assertIn("The former station is back and runs", pc.output[-1])
                self.assertIn("set-aside", pc.output[-1])
                self.assertIn("shack_settings.json", pc.set_aside())
                self.assertLess(pc.clock.now() - 1000, limits.TOTAL)
                pc.behaviours[NEW] = Behaviour()
                pc.unreadable.clear()
                self.assertEqual((pc.install(), self.log(pc)), (0, QSOS), pc.said)
                self.assertEqual(self.kept()["callsign"], "N0CALL")

    def fails_after_the_import(self):
        """The first install imports the former log into the callsign log, and then fails for the count."""
        self.pc.install_former()
        self.pc.behaviours[NEW] = Behaviour(callsign_logs=True, miscounts=1)
        self.assertEqual(self.pc.install(), 1)
        self.assertIn("of the 3 QSOs of the former log 2 are added", self.pc.output[-1])
        self.assertIn("The former station is back and runs", self.pc.output[-1])
        return calls_in(self.pc.set_aside()["wsjt-rust-shacklog-N0CALL.adi"])

    def test_the_former_qsos_are_not_lacking_after_a_first_install_that_fails(self):
        self.assertEqual(self.fails_after_the_import(), QSOS)
        self.assertNotIn("lack", self.pc.output[-1])

    def test_a_new_qso_is_lacking_after_a_first_install_that_fails(self):
        self.after_the_start(self.pc, lambda program: program.log_qso("S51DX"))
        self.assertEqual(self.fails_after_the_import(), ["S51DX", *QSOS])
        self.assertIn("The logs there hold 1 QSOs that the present logs lack", self.pc.output[-1])

    def test_a_refused_import_is_explained(self):
        self.pc.install_former()
        self.pc.behaviours[NEW].refuses_import = REFUSED
        self.assertEqual(self.pc.install(), 1)
        self.assertIn("qsoUnreadable, at record 2, field TIME_ON", self.pc.output[-1])
        self.assertNotIn("F1BBB", self.pc.said)

    def test_a_first_install_cut_off_anywhere_ends_whole_with_the_next_command(self):
        for pc in self.cuts(PC.install_former, PC.install):
            self.assert_startup_refuses_while_unfinished(pc)
            self.assertEqual(pc.install(), 0, pc.said)
            self.assertEqual((pc.runs(), pc.record["install"], pc.windows.task_on), ([NEW], None, False))
            self.assertEqual((sorted(self.log(pc)), bool(pc.record["taken_over"])), (QSOS, True))
            for named in ("display_name", "Start menu entry", "New-NetFirewallRule"):
                self.assertIn(named, pc.take_over)
            self.assertEqual(pc.do("startup", NEW), 0, pc.said)

    def test_a_failing_first_install_cut_off_anywhere_ends_whole_with_the_next_command(self):
        def prepare(pc):
            pc.install_former()
            pc.behaviours[NEW].changes = {"callsign": "N0WRONG"}
        for pc in self.cuts(prepare, PC.install):
            self.assert_startup_refuses_while_unfinished(pc)
            pc.behaviours[NEW] = Behaviour()
            self.assertEqual(pc.install(), 0, pc.said)
            self.assertEqual((pc.runs(), pc.record["install"], sorted(self.log(pc))), ([NEW], None, QSOS))

    def in_use_since(self):
        """Each PC whose first install was cut off with the new version running, a QSO logged and a setting changed
        since, and its take-over unfinished."""
        found = 0
        for pc in self.cuts(PC.install_former, PC.install):
            if pc.runs() == [NEW] and pc.record["install"]:
                found += 1
                pc.programs[0].log_qso("S51DX")
                pc.programs[0].values["callsign"] = "N0NEW"
                path = pc.places.data / "shack_settings.json"
                path.write_text(path.read_text().replace("N0CALL", "N0NEW"), encoding="utf-8")
                yield pc
        self.assertGreater(found, 1)

    def assert_goes_on(self, pc):
        self.assertEqual((pc.runs(), pc.closings, pc.record["install"]), ([NEW], [], None))
        self.assertIn("N0NEW", (pc.places.data / "shack_settings.json").read_text())
        self.assertEqual(self.log(pc).count("S51DX"), 1)

    def test_what_the_operator_did_since_a_cut_off_stays(self):
        for pc in self.in_use_since():
            self.assertEqual(pc.install(), 0, pc.said)
            self.assert_goes_on(pc)
            self.assertEqual(sorted(self.log(pc)), sorted([*QSOS, "S51DX"]))
            self.assertIn("changed since the install began: callsign", pc.said)

    def test_a_mismatch_of_the_log_after_a_cut_off_keeps_the_new_version(self):
        for changes in ({"refuses_import": REFUSED}, {"refuses_import": {"code": "autoOn"}},
                        {"refuses_import": {"code": "shackClosing"}}, {"miscounts": 1}):
            for pc in self.in_use_since():
                pc.programs[0].behaviour = Behaviour(**changes)
                self.assertEqual(pc.install(), 1)
                self.assert_goes_on(pc)
                self.assertIn(r"%LOCALAPPDATA%\WstxRust\station\profiles\ic7300\contacts.adi", pc.output[-1])
                self.assertIn("log_import", pc.output[-1])
                for named in ("the former log is not fully taken over", "display_name"):
                    self.assertIn(named, pc.take_over)
                self.assertTrue(pc.record["taken_over"]["former_log_left"])
                self.assertEqual(pc.do("startup", NEW), 0, pc.said)
                self.assertEqual(pc.install(NEXT), 0, pc.said)

    # The former files

    def arrives(self, **files):
        self.pc = PC(self)
        self.pc.install_former({name.replace("_", ".") if name != "qso_settings" else "qso-settings.json": said
                                for name, said in files.items()})
        self.assertEqual(self.pc.install(), 0, self.pc.said)

    def strategies(self, *strategies):
        self.arrives(strategy_json=strategy_file(*strategies))
        path = self.pc.places.data / "operating_strategies.json"
        return {s["name"]: s for s in self.kept(path.name)["operating_strategies"]} if path.exists() else {}

    def test_an_older_udp_file_arrives_whole(self):
        target = {"address": "192.0.2.4:2238", "enabled": True, "multicast_ttl": 1, "multicast_interface": None,
                  "messages": ["status"], "accept_commands": True}
        self.arrives(udp_json={"schema_version": 1, "profile_id": "ic7300", "revision": 1, "instance_name": "WSJT-X",
                               "targets": [target, {**target, "address": "logger.example:2239"},
                                           {**target, "address": "192.0.2.4:65535"}]})
        self.assertEqual([(t["address"], t["port"]) for t in self.kept()["udp_targets"]],
                         [("192.0.2.4", 2238), ("logger.example", 2239)])
        self.assertIn("UDP target 3", self.pc.report)

    def test_without_its_files_the_former_defaults_come_over(self):
        self.pc.install_former({"udp.json": None, "pskr.json": None, "qso-settings.json": None, "strategy.json": None})
        self.assertEqual(self.pc.install(), 0, self.pc.said)
        kept = self.kept()
        self.assertEqual([(t["address"], t["port"], len(t["messages"]), t["multicast_ttl"])
                          for t in kept["udp_targets"]], [("127.0.0.1", 2237, 7, 1)])
        self.assertEqual((kept["psk_spots_read"], kept["psk_spots_used"], "call_first" in kept), (True, True, False))

    def test_a_file_of_another_form_is_named_and_the_others_arrive(self):
        self.arrives(udp_json={"schema_version": 9}, pskr_json=b"no JSON")
        self.assertIn("udp.json: its form is not 1", self.pc.report)
        self.assertIn("pskr.json: it cannot be read", self.pc.report)
        self.assertNotIn("udp_targets", self.kept())
        self.assertEqual(self.kept()["callsign"], "N0CALL")

    def test_a_radio_without_a_rate_has_no_place(self):
        for endpoint in ("COM3", "icom7300://COM3?baud=auto&radio=94&controller=E0"):
            with self.subTest(endpoint):
                self.arrives(profile_json={
                    "callsign": "N0CALL", "locator": "JN36", "endpoint": {"bind": "127.0.0.1:9000", "origin": None},
                    "audio": {"input_device": None, "output_device": None},
                    "control": {"mode": "cat", "endpoint": endpoint}})
                self.assertNotIn("cat_place", self.kept())
                self.assertEqual(self.kept()["radio"]["model"], "Icom IC-7300")
                self.assertEqual(self.kept()["web_bind"], "127.0.0.1:9000")

    def test_each_time_filter_arrives(self):
        ranges = {"kind": "from_to", "from": "2024-01-01", "to": "2024-12-31"}
        for former, new in (({"kind": "all"}, {"kind": "all"}), ({"kind": "today"}, {"kind": "today"}),
                            (ranges, {"kind": "from_to", "first_date": "2024-01-01", "last_date": "2024-12-31"})):
            found = self.strategies(former_strategy(filters={"worked_since": former}))
            self.assertEqual(found["Hunting"]["ranking_keys"]["worked_since"], new)

    def test_the_keys_of_a_strategy_arrive_under_their_new_names(self):
        country = {"kind": "country", "value": "Italy", "bands": ["20m"]}
        prefix = {"kind": "prefix", "value": "F", "bands": None}
        found = self.strategies(former_strategy(
            bands=["20m"], callers_first=False, leave={"mode": "until_logged", "gone_minutes": 9}, order=["hears_us"],
            filters={"new": ["dxcc", "call", "grid", "cq_zone", "itu_zone", "continent", "prefix"],
                     "new_per": "band_mode", "new_means": "not_confirmed", "min_snr_db": None,
                     "region": {"kind": "selected", "continents": ["NA", "OC"]}, "treat_73_as_cq": False,
                     "countries": {"include": [country], "exclude": [prefix]},
                     "states": {"include": ["TX"], "exclude": []}, "cq_targets": {"include": ["DX"], "exclude": []}}))
        self.assertEqual(found["Hunting"], {
            "name": "Hunting",
            "ranking_keys": {
                "skip_worked": True, "bands": {"bands": ["20m"]},
                "worked_before_thing": ["dxcc", "callsign_key", "grid_key", "cq_zone", "itu_zone", "continent",
                                        "prefix"],
                "worked_before_scope": "band_operating_mode", "worked_before_basis": "not_confirmed",
                "region": "selected", "region_continents": ["na", "oc"], "minimum_snr_db": -50,
                "worked_since": {"kind": "all"}, "treat73_as_cq": False,
                "dxcc_entities": {"included": [{"kind": "dxcc_entity", "value": "Italy", "bands": {"bands": ["20m"]}}],
                                  "excluded": [{"kind": "prefix", "value": "F"}]},
                "states": {"included": ["TX"], "excluded": []}, "cq_directives": {"included": ["DX"], "excluded": []},
                "order": ["hears_us"], "calling_stations_first": False},
            "auto_keys": {"leave_mode": "until_logged", "gone_minutes": 9, "move_every_heard": 0,
                          "move_every_not_heard": 2, "move_every_no_reports": 3, "cq_when_idle": False,
                          "cq_wait_periods": 3, "retry_minutes": 15, "cq_quiet_periods": 8, "cq_calls": 6,
                          "leave_for_calling_stations": True}})

    def test_both_words_of_new_means_and_a_minimum_arrive(self):
        for means in ("not_worked", "not_confirmed"):
            found = self.strategies(former_strategy(filters={"new_means": means, "min_snr_db": -17}))
            keys = found["Hunting"]["ranking_keys"]
            self.assertEqual((keys["worked_before_basis"], keys["minimum_snr_db"]), (means, -17))

    def test_a_contest_strategy_becomes_the_keys_of_its_contest(self):
        self.assertEqual(self.strategies(contest_strategy()), {})
        lists = {"included": [], "excluded": []}
        self.assertEqual(self.kept()["contest_keys"], [{"contest_id": "ww_digi", "keys": {
            "ranking_keys": {"worked_before_thing": [], "region_continents": [], "bands": {"bands": ["20m", "40m"]},
                             "dxcc_entities": lists, "states": lists, "cq_directives": lists, "order": [],
                             "calling_stations_first": True},
            "auto_keys": {"leave_mode": "contest", "tx_changes": 4, "move_every_heard": 0, "move_every_not_heard": 2,
                          "move_every_no_reports": 3, "cq_when_idle": False, "cq_wait_periods": 3,
                          "retry_minutes": 15, "cq_quiet_periods": 8, "cq_calls": 6,
                          "leave_for_calling_stations": True}}}])

    def test_of_two_strategies_of_one_contest_none_is_taken(self):
        self.strategies(contest_strategy("First"), contest_strategy("Second"), contest_strategy("Third", "arrl_digi"))
        self.assertEqual([c["contest_id"] for c in self.kept()["contest_keys"]], ["arrl_digi"])
        self.assertIn("contest strategies First, Second", self.pc.report)

    def test_a_shipped_name_takes_its_place_and_the_seventeenth_own_one_is_named(self):
        own = [former_strategy(f"Own {number}") for number in range(1, 18)]
        found = self.strategies(former_strategy("casual"), *own)
        self.assertEqual(set(found), {"Casual", *(f"Own {number}" for number in range(1, 17))})
        self.assertIn("strategy Own 17: the program keeps 16", self.pc.report)

    def test_a_strategy_the_program_does_not_accept_is_named_and_left_out(self):
        found = self.strategies(former_strategy("Good"), former_strategy("Far", bands=["11m"]),
                                former_strategy("Slow", retry_minutes=500))
        self.assertEqual(set(found), {"Good"})
        self.assertIn("strategy Far: the program does not accept its bands", self.pc.report)
        self.assertIn("strategy Slow: the program does not accept its retry_minutes", self.pc.report)


if __name__ == "__main__":
    unittest.main()
