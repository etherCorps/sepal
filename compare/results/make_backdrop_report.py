"""Backdrop-filter, step 4 (PR #38): what drawing `backdrop-filter: blur()` costs, and what a
live resize shows.

    python3 compare/results/make_backdrop_report.py <session>... > compare/results/backdrop-filter.md

Builds (compare/builds/make-backdrop.sh): the branch's host with the blur on (bf-on) and off
(bf-off, SEPAL_BACKDROP=0, the same binary), main's (bf-main) and 0.3.0-alpha.1's (bf-alpha1);
bff-* the same with compare/harness/frosted-header.patch. Warm-up and aborted runs are left out.
Each cell is the median of the runs, the range under it. GPU time is the driver's
(`accumulatedGPUTime`, what Activity Monitor shows); memory is the app's footprint after the
scenario and its peak over the run.

Live resize (scenarios 13-15): every frame the window showed while its corner was dragged in
and out, judged against a settled frame of the same size (compare/harness/resize_frames.swift).
"""
import json
import statistics
import sys
from collections import defaultdict
from pathlib import Path

RAW = Path(__file__).parent / 'raw'
ORDER = ['bf-main', 'bf-on', 'bf-off', 'bf-alpha1', 'bff-main', 'bff-on', 'bff-off', 'bff-alpha1']
NAMES = {
    1: 'first launch', 8: 'create an issue (types the title in the open dialog)', 9: 'show all, scroll top to bottom',
    12: 'the New issue dialog opened and closed ten times', 13: 'live resize', 14: 'live resize, dialog open',
    15: 'live resize, list scrolled 400 px',
}
KINDS = ['wrong_size', 'stretched', 'blank', 'other']


def runs(sessions):
    out = []
    for s in sessions:
        for line in (RAW / s / 'runs.jsonl').read_text().splitlines():
            r = json.loads(line)
            if r.get('status') == 'ok' and not r.get('warmup'):
                out.append(r)
    return out


def cell(values, digits=0):
    values = [v for v in values if v is not None]
    if not values:
        return '-'
    fmt = f'{{:,.{digits}f}}'
    m = statistics.median(values)
    if len(values) == 1:
        return fmt.format(m)
    return f'{fmt.format(m)}<br>({fmt.format(min(values))}-{fmt.format(max(values))})'


def peak_mb(r):
    procs = (r.get('footprint') or {}).get('processes') or []
    return max((p.get('peak') or 0 for p in procs), default=0) / 1e6 or None


ROWS = [
    ('GPU, ms', lambda r: r['gpu_ns'] / 1e6 if r.get('gpu_ns') is not None else None, 0),
    ('CPU, ms', lambda r: r['usage']['cpu_ns'] / 1e6, 0),
    ('frames drawn', lambda r: r.get('trace_redraws'), 0),
    ('of them partial', lambda r: (r.get('trace_damage') or {}).get('partial'), 0),
    ('footprint after, MB', lambda r: r['footprint']['total'] / 1e6 if r.get('footprint', {}).get('total') else None, 1),
    ('of it graphics, MB', lambda r: r['footprint']['gpu'] / 1e6 if r.get('footprint', {}).get('gpu') is not None else None, 1),
    ('peak footprint, MB', peak_mb, 1),
]


def table(rs, scenario):
    by = defaultdict(list)
    for r in rs:
        if r['scenario'] == scenario:
            by[r['build']].append(r)
    builds = [b for b in ORDER if b in by] + sorted(b for b in by if b not in ORDER)
    if not builds:
        return ''
    out = [f'### Scenario {scenario}: {NAMES.get(scenario, "")}', '', '| | ' + ' | '.join(f'{b} ({len(by[b])})' for b in builds) + ' |',
           '|---|' + '---|' * len(builds)]
    for label, get, digits in ROWS:
        out.append(f'| {label} | ' + ' | '.join(cell([get(r) for r in by[b]], digits) for b in builds) + ' |')
    return '\n'.join(out) + '\n'


def resize_table(rs, scenario):
    by = defaultdict(list)
    for r in rs:
        if r['scenario'] == scenario and (r.get('extra') or {}).get('judged'):
            by[r['build']].append(r)
    builds = [b for b in ORDER if b in by] + sorted(b for b in by if b not in ORDER)
    if not builds:
        return ''
    j = lambda r: r['extra']['judged']
    rows = [
        ('frames judged', lambda r: j(r)['complete'] - j(r)['counts'].get('unchecked', 0), 0),
        ('bad frames', lambda r: j(r)['bad'], 0),
        *[(f'  {k}', (lambda k: lambda r: j(r)['counts'].get(k, 0))(k), 0) for k in KINDS],
        ('bad on screen, ms', lambda r: sum(v for k, v in j(r)['on_screen_ms'].items() if k in KINDS), 0),
        ('unchecked (no reference)', lambda r: j(r)['counts'].get('unchecked', 0), 0),
        ('GPU over the drag, ms', lambda r: r['extra']['drag']['gpu_ns'] / 1e6, 0),
        ('CPU over the drag, ms', lambda r: r['extra']['drag']['usage']['cpu_ns'] / 1e6, 0),
        ('footprint after the drag, MB', lambda r: r['extra']['drag']['footprint_after']['total'] / 1e6, 1),
        ('peak footprint, MB', peak_mb, 1),
    ]
    out = [f'### Scenario {scenario}: {NAMES.get(scenario, "")}', '', '| | ' + ' | '.join(f'{b} ({len(by[b])})' for b in builds) + ' |',
           '|---|' + '---|' * len(builds)]
    for label, get, digits in rows:
        out.append(f'| {label} | ' + ' | '.join(cell([get(r) for r in by[b]], digits) for b in builds) + ' |')
    return '\n'.join(out) + '\n'


def main(sessions, notes=''):
    rs = runs(sessions)
    print('# Backdrop-filter, step 4\n')
    for paragraph in __doc__.split('\n\n')[2:]:
        print(' '.join(paragraph.split()) + '\n')
    print(f'Sessions: {", ".join(sessions)}.\n')
    for n in sorted({r['scenario'] for r in rs}):
        print(resize_table(rs, n) if n in (13, 14, 15) else table(rs, n))
    if notes:
        print(notes)


if __name__ == '__main__':
    main(sys.argv[1:] or ['backdrop-1'])
