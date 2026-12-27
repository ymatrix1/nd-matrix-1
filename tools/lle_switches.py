"""How the `NS4_LLE_*` switches of the default-on LLE paths read a value.

One rule for the census tools and the harness (`nord_lle::fx_fir::enabled`, `pru::enabled`,
`fw_route::rate::enabled`): a path that is on by default is off only for a value of `OPT_OUT`.
"""

from __future__ import annotations

#: Values that opt out, case and surrounding space ignored.
OPT_OUT = ("0", "false", "off")


def switched_on(value: str) -> bool:
    """Whether `value` leaves a default-on switch on."""
    return value.strip().lower() not in OPT_OUT
