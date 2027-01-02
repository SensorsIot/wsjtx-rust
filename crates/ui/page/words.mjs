// The values of WsjtRustUI that only the page reads, named after their features, and the words of
// each value. No DOM here, so that node runs it alone.

/** Window boundaries, in CSS pixels. */
export const SCREEN_LAYOUT = Object.freeze({
  MIN_WIDTH_PX: 1366,
  MIN_HEIGHT_PX: 800,
  PHONE_WIDTH_PX: 360,
  FULL_SIZE_WIDTH_PX: 2560,
  FULL_SIZE_HEIGHT_PX: 1372,
});

/** Transmit conditions in words. */
export const TX_CONDITIONS = Object.freeze({
  on: "Tx on",
  on_auto: "Tx on · Auto",
  off: "Tx off",
  halted: "Tx off · halted",
  slice_not_live: "Tx off · receiver not ready",
});

/** The text of the attenuator's button beside the dial, and the sign there while a preamp is on. */
export const RADIO_SIGNS = Object.freeze({
  ATTENUATOR: "ATT",
  ATTENUATOR_ON: "ATT <dB> dB",
  PREAMP: "P.AMP <number>",
});

/** How long the operator has to read a log notice. */
export const MESSAGE_LINES = Object.freeze({ LOGGED_SECONDS: 8 });

/** What shows once a limit of the Hound has halted the sending ('CL-050-05'). */
export const HOUND_LIMIT_TEXT = "Hound limit reached · not sending";

/** The reason value_not_set_back of the OwnStation's own slice gives. */
export const SLICE_NOT_SET_BACK = "a setting of this station's slice could not be set back";

/** Free slot marks, in CSS pixels. */
export const FREE_SLOT_MARKS = Object.freeze({ BAR_HEIGHT_PX: 8 });

/** Level reference and the speed increment shared with settings. */
export const DISPLAY_LEVELS = Object.freeze({ REFERENCE_DBFS: -85, SPEED_STEP: 0.5 });

/** Offset steps, in Hz. */
export const RX_TX_STRIP = Object.freeze({ STEP_HZ: 1, SHIFT_STEP_HZ: 10 });

/** The names of the files the exports of Settings give the browser. */
export const EXPORT_FILES = Object.freeze({
  ADIF: "wsjt-rust_log.adi",
  CABRILLO: "wsjt-rust_cabrillo.log",
});

/** The entries of the field of problems, each with its severity and its text; "<…>" stands for what the
 * entry fills in. */
export const ERROR_ENTRIES = Object.freeze({
  link_lost: { severity: "error", text: "No link to the server · reconnecting" },
  shack_updated: { severity: "warn", text: "Server updated · reload" },
  emergency_halt: {
    severity: "error",
    text: "Emergency halt · <cause in words> · <what clears it>",
  },
  receiver_not_ready: { severity: "error", text: "Receiver not ready · waiting for the radio" },
  slice_value_not_set_back: {
    severity: "error",
    text: "Slice differs · <reason in words>",
  },
  radio_not_ready: { severity: "error", text: "Radio not ready · <reason in words>" },
  tx_refused: { severity: "error", text: "Tx refused · <refusal in words>" },
  shack_time_off: { severity: "error", text: "Shack time <condition in words> · Tx blocked" },
  other_radio_found: {
    severity: "warn",
    text: "Radio found: <model of radioFound> · the settings name <model of radio>",
  },
  alc_high: { severity: "warn", text: "ALC too high · audio drive lowered" },
  po_low: { severity: "warn", text: "Output power low" },
  power_not_reached: {
    severity: "warn",
    text: "Output power not reached at low ALC · audio drive held below the ALC limit",
  },
  swr_high: { severity: "warn", text: "SWR high" },
  swr_fault: {
    severity: "error",
    text: "SWR fault · no transmission until a Tune tone runs clean",
  },
  no_log_file: { severity: "warn", text: "No log file · the shack log started empty" },
  callsign_log_unreadable: {
    severity: "error",
    text: "Log file read error · <path> · its QSOs are not uploaded",
  },
  log_write_error: {
    severity: "error",
    text: "Log file error · not logged: <stationLetter> <call> <qsoDate> <timeOn>",
  },
  audio_not_ready: { severity: "error", text: "No slice audio · <condition in words>" },
  external_log_failed: {
    severity: "warn",
    text: "External log not reached · <address> · <condition in words>",
  },
  lotw_upload_failed: {
    severity: "warn",
    text:
      "Not uploaded to LoTW · <callsign> · <notSent> QSOs · <cause in words, with the exit code> · " +
      "<with_location or without_location>",
    with_location: "they go when the server next stops",
    without_location: "they do not go without a station location",
  },
  lotw_qs_os_not_signed: {
    severity: "warn",
    text: "TQSL cannot sign <count> QSOs of <callsign> for LoTW · they are tried again when the server next stops",
  },
  lotw_station_location_missing: {
    severity: "warn",
    text: "No LoTW station location for <callsign> · <notSent> QSOs not uploaded",
  },
  settings_directory_missing: {
    severity: "error",
    text: "Settings directory missing · <path> · no change is kept",
  },
  saved_not_usable: {
    severity: "warn",
    text: "Saved data not usable · <parts in words> · first values in use",
  },
});

const OPERATING_MODES = { ft8: "FT8", ft4: "FT4" };

const ACTIVITIES = {
  none: "None",
  na_vhf: "NA VHF",
  eu_vhf: "EU VHF",
  ww_digi: "WW Digi",
  arrl_digi: "ARRL Digi",
  field_day: "Field Day",
  rtty: "RTTY Roundup",
  hound: "Hound",
};

/** The criteria the operator can choose (QSOValueCriterion), in the order and by the names of 'FR-069',
 * each "New …" followed by its "on Band". */
const CRITERIA = {
  not_worked_before_dxcc_entity: "New DXCC",
  not_worked_before_dxcc_entity_band: "New DXCC on Band",
  not_worked_before_continent: "New Continent",
  not_worked_before_continent_band: "New Continent on Band",
  not_worked_before_cq_zone: "New CQ Zone",
  not_worked_before_cq_zone_band: "New CQ Zone on Band",
  not_worked_before_itu_zone: "New ITU Zone",
  not_worked_before_itu_zone_band: "New ITU Zone on Band",
  not_worked_before_us_state: "New State",
  not_worked_before_us_state_band: "New State on Band",
  not_worked_before_grid_field: "New Grid Field (JN)",
  not_worked_before_grid_field_band: "New Grid Field on Band",
  not_worked_before_grid: "New Grid (JN47)",
  not_worked_before_grid_band: "New Grid on Band",
  not_worked_before_prefix: "New Prefix (DL1)",
  not_worked_before_prefix_band: "New Prefix on Band",
  not_worked_before_callsign: "New Call",
  not_worked_before_callsign_band: "New Call on Band",
  most_wanted: "Most wanted DXCC entity",
  cq_directives: "CQ directives",
  dxcc_entities: "DXCC entities",
  states: "States",
  region: "Region",
  distance: "Distance",
  distance_steps3000_km: "Distance in steps of 3000 km",
  distance_steps500_km: "Distance in steps of 500 km",
  snr: "Signal",
  hears_us: "Hears us",
};

/** The literals of CRITERIA, in its order. */
export const CRITERIA_OFFERED = Object.freeze(Object.keys(CRITERIA));

/** The words of each literal, by the name of the value it comes in. */
const WORDS = {
  emergency_halt_cause: {
    operator_asked: "the operator asked for it",
    radio_differs: "the radio differs and cannot be set back",
    radio_error: "error of the radio link",
    swr_fault: "SWR fault",
  },
  radio_not_ready: {
    link_missing: "no link to the radio",
    cannot_key: "the radio cannot be keyed over its link",
    audio_input_missing: "the soundcard input is not open",
    audio_output_missing: "the soundcard output is not open",
    key_not_confirmed: "the radio did not confirm a key or a release",
    value_not_set_back: "a value of the radio could not be set back",
    link_error: "error of the radio link",
  },
  refusal: {
    auto_on: "Auto is on; switch Auto off first",
    qso_active: "a QSO is active; halt it first",
    busy: "the station transmits; wait for its end",
    shack_time_not_synchronized: "the PC clock is not synchronized; set it right",
    pack_refused: "the message cannot be sent; check the callsign and the grid locator",
    frequency_out_of_range: "the Tx offset is out of range; choose another",
    not_approved: "the transmitter did not approve it; try again",
  },
  transmitter_refusal: {
    other_station_transmits: "another station transmits; wait for its end",
    radio_not_ready: "the radio is not ready",
    swr_fault_lasts: "the SWR fault lasts; give a Tune once the antenna is right",
    not_automatic: "the level is set by hand; let the shack set it",
    band_unknown: "the band is not known; choose a band",
    finding_ended: "the level finding has ended; its result stands in the shack's Settings",
  },
  band_refusal: {
    auto_on: "Auto is on. Switch Auto off to change the band or the frequency.",
    qso_active: "A QSO is active. Halt it or wait for its end to change the band or the frequency.",
    on_air: "The station transmits. Wait for its end to change the band or the frequency.",
    no_working_frequency:
      "This band has no working frequency for this mode. Type a frequency, or add one in the shack's Settings.",
    outside_band:
      "The station would leave the amateur band there: the frequency and the whole audio range above it must lie inside one band.",
    outside_radio: "The radio cannot transmit on this frequency. Choose another.",
  },
  attenuator_refusal: {
    no_link: "The attenuator was not switched: there is no link to the radio.",
    not_taken: "The radio did not switch its attenuator. Try again, or switch it at the radio.",
  },
  time_condition: { synchronized: "synchronized", unsynchronized: "not synchronized" },
  audio_condition: {
    audio_running: "running",
    audio_opening: "the audio is being opened",
    audio_missing: "the audio input is missing",
    audio_refused: "the audio input refused its format; check the radio's settings",
    no_audio_endpoint: "no audio input chosen; choose it in the shack's Settings",
  },
  what_runs: {
    auto: "Auto runs at a station",
    qso: "a QSO runs",
    transmission: "a transmission runs",
    tune: "a Tune runs",
    selection: "a station has it selected",
  },
  wait_reason: {
    no_receive: "no slice audio",
    callsign_or_grid_unusable: "callsign or grid locator not usable",
    activity_set: "a special activity is set",
    off_band: "the band does not count for the contest; only who calls you is answered",
    no_qso_exchange: "no QSO exchange given",
  },
  udp_conditions: {
    socket_unavailable: "no socket to it",
    send_failed: "the sending failed",
  },
  lotw_upload_failure: {
    file_not_written: "the file for TQSL could not be written",
    tqsl_not_found: "TQSL was not found",
    signed_file_unreadable: "the file TQSL signed could not be read",
    tqsl_failed: "TQSL failed",
    time_limit: "TQSL did not end in time",
  },
  /** The faults of a file of a LogImport ('CL-010-18'). */
  import_fault: {
    malformed: "its tag is not written as ADIF writes it",
    length_mismatch: "its length does not fit its value",
    unsupported_character: "it has a control character",
    field_too_long: "it is too long",
    missing_required_field: "it is missing",
    invalid_value: "its value is not allowed",
    repeated_field: "it stands more than once in the record",
  },
  unusable_saved: {
    shack_settings: "shack settings",
    operating_strategies: "operating strategies",
    most_wanted_list: "most-wanted list",
    contest_file: "contest file",
    country_file: "country file",
    settings_directory: "settings directory",
  },
  /** What follows "The radio cannot ". */
  radio_abilities: {
    key_over_link: "be keyed over its link",
    set_power: "set its output power",
    split: "work in split",
    data_radio_mode: "set its data mode",
    read_alc: "give its ALC",
  },
  result: {
    level_set: "the level is set",
    alc_before_target: "the ALC limit came before the power target",
    max_without_alc: "the highest drive stays below the power target",
    no_alc: "the radio gives no ALC",
    high_swr: "ended by a high SWR",
    interrupted: "interrupted",
    meters_not_read: "the meters could not be read",
  },
  warnings: {
    alc_high: "ALC too high",
    po_low: "output power low",
    power_not_reached: "output power not reached at low ALC",
    swr_high: "SWR high",
    swr_fault: "SWR fault",
  },
  level_mode: { manual: "by hand", automatic: "by the shack" },
  level_mark: { low: "Audio level low", high: "Audio overdriven" },
  audio_endpoint_failure: {
    audio_endpoint_limit: "an entry has no usable name; unplug it and press Refresh",
    audio_unavailable: "the audio of the PC could not be read; press Refresh",
  },
  /** The HighlightClasses, in the list of Settings and in the tip of a row. WSJT-X says "New DXCC" and
   * "on Band"; here the words also stand before a value: "New country on this band: Angola". */
  highlight_class: {
    to_own_callsign: "My call in message",
    names_own_callsign: "My call elsewhere in message",
    not_worked_before_continent: "New continent",
    not_worked_before_continent_band: "New continent on this band",
    not_worked_before_cq_zone: "New CQ zone",
    not_worked_before_cq_zone_band: "New CQ zone on this band",
    not_worked_before_itu_zone: "New ITU zone",
    not_worked_before_itu_zone_band: "New ITU zone on this band",
    not_worked_before_dxcc_entity: "New country",
    not_worked_before_dxcc_entity_band: "New country on this band",
    not_worked_before_grid: "New grid",
    not_worked_before_grid_band: "New grid on this band",
    not_worked_before_callsign: "New call",
    not_worked_before_callsign_band: "New call on this band",
    cq: "Worth a call",
    new_multiplier: "New multiplier",
  },
  order: CRITERIA,
  operating_mode: OPERATING_MODES,
  special_activity: ACTIVITIES,
  activity_in_force: ACTIVITIES,
  country_file_status: { bundled: "shipped with the program", fetched: "from country-files.com" },
};

/** A literal of an enumeration in words.
 * @param {string} value the name of the value it comes in
 * @param {string} literal
 * @returns {string} */
export function words(value, literal) {
  const known = Object.hasOwn(WORDS, value) ? WORDS[value] : {};
  return Object.hasOwn(known, literal) ? known[literal] : String(literal).replaceAll("_", " ");
}

/** A text with what it fills in: each "<…>" in its order.
 * @param {string} text
 * @param {...unknown} fills
 * @returns {string} */
export function filled(text, ...fills) {
  return text.replace(/<[^>]*>/g, (place) => (fills.length > 0 ? String(fills.shift()) : place));
}

/** A time of the shack as UTC, HH:MM:SS, in FT4 with the tenth of a second a period starts at.
 * @param {number} ms of UTC
 * @param {boolean} [withTenth]
 * @returns {string} */
export function utc(ms, withTenth = false) {
  return new Date(ms).toISOString().slice(11, withTenth ? 21 : 19);
}

/** A frequency of a radio in MHz.
 * @param {number} hz
 * @returns {string} */
export function megahertz(hz) {
  return (hz / 1e6).toFixed(6);
}

/** The whole Hz of a frequency typed in MHz, rounded to the nearest; null where the text is no number.
 * @param {string} text
 * @returns {number|null} */
export function hertz(text) {
  const hz = /^\d+(\.\d*)?$/.test(text) ? Math.round(Number(text) * 1e6) : NaN;
  return Number.isSafeInteger(hz) ? hz : null;
}

/** A frequency in MHz as an entry of the band list shows it: three decimals, and more only where
 * they say something, so that the list stays narrow.
 * @param {number} hz
 * @returns {string} */
export function shortMegahertz(hz) {
  return megahertz(hz).replace(/0{1,3}$/, "");
}
