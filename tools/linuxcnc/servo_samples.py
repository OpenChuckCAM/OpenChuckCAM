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

# The sampler's pins, in halsampler's columns after the number: X, Y, Z, A, line.
SIGNALS = (("oc-x", "axis.x.pos-cmd"), ("oc-y", "axis.y.pos-cmd"), ("oc-z", "axis.z.pos-cmd"),
           ("oc-a", "axis.a.pos-cmd"), ("oc-line", "motion.program-line"))


def sampler_commands():
    """The halcmd commands that set the sampler up, in order.

    Every pin is connected before the sampler joins the servo thread: a period in
    between would sample unconnected pins, [0, 0, 0, 0] on line 0, a position the
    machine was never at (CodeRabbit on #1075).
    """
    commands = [["loadrt", "sampler", "depth=65536", "cfg=ffffs"]]
    commands += [["net", name, pin, f"sampler.0.pin.{n}"] for n, (name, pin) in enumerate(SIGNALS)]
    commands.append(["addf", "sampler.0", "servo-thread"])
    return commands


def overrun_error(text):
    """The report's error for `halcmd getp sampler.0.overruns` printing text, or None.

    A full FIFO refuses the write before the sample is numbered (LinuxCNC 2.9,
    hal_stream_write), so a lost sample leaves no gap in the numbers: only this
    count shows it. A count that cannot be read fails the run too.
    """
    try:
        count = int(text.strip())
    except ValueError:
        return f"could not read the sampler's overrun count: {text.strip()!r}"
    if count < 0:
        return f"could not read the sampler's overrun count: {count}"
    if count:
        return f"the sampler lost {count} servo samples (its FIFO was full)"
    return None


def parse(lines, period=SERVO_PERIOD):
    """(samples, lost) from halsampler's lines.

    samples: (time, line, [x, y, z, a]) for each well-formed line, in order,
    time from the sample's number. lost: how many samples are missing, from
    gaps in the numbers (the FIFO numbers each sample it holds). A sample the
    full FIFO refused has no number, so it leaves no gap: overrun_error reads
    the sampler's count of those. Malformed lines are skipped.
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
