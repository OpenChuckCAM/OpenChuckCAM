# SPDX-License-Identifier: AGPL-3.0-or-later
"""The servo thread's samples of the simulated machine (OI-2030, issue #771).

sim_driver.py loads HAL's `sampler` into the servo thread and runs
`halsampler -t`, which writes one line per servo period: the sample's number,
the commanded X, Y, Z and A, and the program line. Polling from Python left
gaps of 50 to 100 ms on a busy machine, and a corner inside a gap was
"never reached"; every servo period is here.
"""

# The servo thread's period, seconds (checks.ini, [EMCMOT] SERVO_PERIOD).
SERVO_PERIOD = 0.001


def parse(lines, period=SERVO_PERIOD):
    """(samples, lost) from halsampler's lines.

    samples: (time, line, [x, y, z, a]) for each well-formed line, in order,
    time from the sample's number. lost: how many samples are missing, from
    gaps in the numbers (halsampler numbers every sample it takes from the
    FIFO, so a gap means the FIFO overran). Malformed lines are skipped.
    """
    samples, lost, previous = [], 0, None
    for text in lines:
        parts = text.split()
        if len(parts) != 6:
            continue
        try:
            n = int(parts[0])
            position = [float(v) for v in parts[1:5]]
            line = int(parts[5])
        except ValueError:
            continue
        if previous is not None and n > previous + 1:
            lost += n - previous - 1
        previous = n
        samples.append((n * period, line, position))
    return samples, lost
