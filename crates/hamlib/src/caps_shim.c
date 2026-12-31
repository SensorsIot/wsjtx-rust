/* Reads the fields of struct rig_caps for which Hamlib has no function, by its own headers. */
#include <hamlib/rig.h>

int wsjt_rust_caps_timeout(const struct rig_caps *c) { return c->timeout; }
int wsjt_rust_caps_rate_min(const struct rig_caps *c) { return c->serial_rate_min; }
int wsjt_rust_caps_rate_max(const struct rig_caps *c) { return c->serial_rate_max; }

/* Entry i of the model's list of preamps, in dB. Returns 0 at the end of the list. */
int wsjt_rust_caps_preamp(const struct rig_caps *c, int i)
{
    return i < 0 || i >= HAMLIB_MAXDBLSTSIZ ? RIG_DBLST_END : c->preamp[i];
}

/* Entry i of the model's list of attenuators, in dB. Returns 0 at the end of the list. */
int wsjt_rust_caps_attenuator(const struct rig_caps *c, int i)
{
    return i < 0 || i >= HAMLIB_MAXDBLSTSIZ ? RIG_DBLST_END : c->attenuator[i];
}

/* Entry i of a range list: 0 receive list 1, 1 transmit list 1, 2 receive list 2, 3 transmit
   list 2. Returns 0 at the end of the list. */
int wsjt_rust_caps_range(const struct rig_caps *c, int list, int i, double *low, double *high,
                    uint64_t *modes)
{
    const freq_range_t *ranges;
    switch (list) {
    case 0: ranges = c->rx_range_list1; break;
    case 1: ranges = c->tx_range_list1; break;
    case 2: ranges = c->rx_range_list2; break;
    case 3: ranges = c->tx_range_list2; break;
    default: return 0;
    }
    if (i < 0 || i >= HAMLIB_FRQRANGESIZ || RIG_IS_FRNG_END(ranges[i])) return 0;
    *low = ranges[i].startf;
    *high = ranges[i].endf;
    *modes = ranges[i].modes;
    return 1;
}

/* Every mode the filters of the model name. */
uint64_t wsjt_rust_caps_filter_modes(const struct rig_caps *c)
{
    uint64_t modes = 0;
    int i;
    for (i = 0; i < HAMLIB_FLTLSTSIZ && c->filters[i].modes; i++) modes |= c->filters[i].modes;
    return modes;
}
