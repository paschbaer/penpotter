#!/usr/bin/env python3
from __future__ import annotations
import argparse, json, os, re, sys
from datetime import datetime, timezone
from pathlib import Path
from fnmatch import fnmatch

sys.path.insert(0, str(Path(__file__).resolve().parent))
from shared_meta import expand_id_range  # noqa: E402

COMPILER_VERSION = '2.0'

TASK_RE = re.compile(r'^\s*- \[[ xX]\]\s+(T\d+)\s*(\[P\])?\s*(\[US\d+\])?\s*(.*)$')

WAVE_BEGIN = '<!-- task-compiler:wave-map:begin -->'
WAVE_END = '<!-- task-compiler:wave-map:end -->'
EXIT_CANNOT_WRITE_WAVE_MAP = 1
EXIT_NOT_UTF8 = 3

# Native inline scheme used by specs/<id>/tasks.md:
#   "  - taskmeta: files=[...] deps=[...] exclusive=[...] est=30m"
INLINE_TASKMETA_RE = re.compile(r'^\s*-\s*taskmeta:\s*(.*)$')
# key=[...] or key=value; bracketed values may contain spaces.
NATIVE_TOKEN_RE = re.compile(r'([A-Za-z_][A-Za-z0-9_]*)=(\[[^\]]*\]|[^\s\]]+)')

# An accepted metadata fence: 'taskmeta', or an info-string token before it
# ('yaml taskmeta'). Anything else that still contains taskmeta keys is a
# near miss and must be reported, never silently ignored.
ACCEPTED_FENCE_RE = re.compile(r'^\s*```\s*(?:[A-Za-z][\w-]*\s+)?taskmeta\s*$')
FENCE_OPEN_RE = re.compile(r'^\s*```(\S*)')
TASKMETA_KEYS = ('depends_on', 'write_scope', 'exclusive_resources', 'estimated_minutes', 'agent_profile')


def near_miss_fences(lines):
    """Warnings for fences that look like metadata but were not parsed.

    Any fence opener is examined, including a bare ``` — that is the most common
    way to write one, and skipping it would let the clearest near miss pass
    silently. The scan jumps past the matching close, so a closing fence is
    never mistaken for an opener.
    """
    out = []
    i, n = 0, len(lines)
    while i < n:
        if not FENCE_OPEN_RE.match(lines[i]):
            i += 1
            continue
        j = i + 1
        body = []
        while j < n and lines[j].strip() != '```':
            body.append(lines[j])
            j += 1
        if not ACCEPTED_FENCE_RE.match(lines[i]):
            hit = next(
                (key for key in TASKMETA_KEYS if any(f'{key}:' in b for b in body)),
                None,
            )
            if hit:
                out.append(
                    f"line {i + 1}: fence was not parsed as taskmeta metadata (found {hit}): "
                    f"use ```taskmeta or ```yaml taskmeta"
                )
        i = j + 1
    return out


def parse_list(body):
    """Split a bracketed list body. Comma-separated -> list; a comma-free body
    is kept as a single item (e.g. 'exclusive=[xtask rules]')."""
    body = body.strip()
    if not body:
        return []
    if ',' in body:
        return [x.strip().strip('"\'') for x in body.split(',') if x.strip()]
    return [body.strip().strip('"\'')]


def scalar(v):
    v = v.strip()
    if v.startswith('[') and v.endswith(']'):
        return parse_list(v[1:-1])
    if v.isdigit():
        return int(v)
    if v.lower() in ('true', 'false'):
        return v.lower() == 'true'
    return v.strip('"\'')


def parse_meta(lines):
    """Parse a fenced ```taskmeta block (key: value / '- item' lists)."""
    data = {}
    key = None
    for raw in lines:
        if not raw.strip():
            continue
        if re.match(r'^\s+-\s+', raw) and key:
            data.setdefault(key, []).append(re.sub(r'^\s+-\s+', '', raw).strip().strip('"\''))
            continue
        m = re.match(r'^\s*([A-Za-z_][A-Za-z0-9_-]*):\s*(.*)$', raw)
        if m:
            key = m.group(1)
            data[key] = scalar(m.group(2)) if m.group(2).strip() else []
    return data


def parse_native(rest):
    """Parse the inline 'taskmeta: files=[] deps=[] exclusive=[] est=NNm' body."""
    data = {}
    for m in NATIVE_TOKEN_RE.finditer(rest):
        key, val = m.group(1), m.group(2)
        if val.startswith('['):
            data[key] = parse_list(val[1:-1])
        elif key == 'est':
            data[key] = int(re.sub(r'[^0-9]', '', val) or '0')
        else:
            data[key] = val
    return data


def normalize(meta, fmt):
    """Map either scheme to a canonical meta dict consumed by the scheduler."""
    if fmt == 'native':
        return {
            'depends_on': expand_id_range(meta.get('deps', [])),
            'write_scope': meta.get('files', []),
            'read_scope': [],
            'exclusive_resources': meta.get('exclusive', []),
            'validation': [],
            'agent_profile': 'rust-builder',
            'estimated_minutes': meta.get('est', 30),
            'max_attempts': 2,
            'non_goals': [],
        }
    return {
        'depends_on': expand_id_range(meta.get('depends_on', [])),
        'write_scope': meta.get('write_scope', []),
        'read_scope': meta.get('read_scope', []),
        'exclusive_resources': meta.get('exclusive_resources', []),
        'validation': meta.get('validation', []),
        'agent_profile': meta.get('agent_profile', 'rust-builder'),
        'estimated_minutes': meta.get('estimated_minutes', 30),
        'max_attempts': meta.get('max_attempts', 2),
        'non_goals': meta.get('non_goals', []),
    }


def parse(text):
    lines = text.splitlines()
    tasks = []
    i = 0
    n = len(lines)
    while i < n:
        m = TASK_RE.match(lines[i])
        if not m:
            i += 1
            continue
        tid, pm, story, desc = m.groups()
        meta, fmt = {}, None
        j = i + 1
        while j < n and not TASK_RE.match(lines[j]):
            if ACCEPTED_FENCE_RE.match(lines[j]):
                k = j + 1
                while k < n and lines[k].strip() != '```':
                    k += 1
                meta, fmt = parse_meta(lines[j + 1:k]), 'fenced'
                j = k + 1
                break
            im = INLINE_TASKMETA_RE.match(lines[j])
            if im:
                meta, fmt = parse_native(im.group(1)), 'native'
                j += 1
                break
            j += 1
        tasks.append({
            'id': tid,
            'parallel_marked': bool(pm),
            'story': story[1:-1] if story else None,
            'description': desc.strip(),
            'meta': normalize(meta, fmt) if fmt else {},
            'has_meta': fmt is not None,
        })
        i = j
    return tasks


def overlap_pair(a, b):
    """Return the first conflicting scope pair, or None."""
    for x in a:
        for y in b:
            if x == y or fnmatch(x, y) or fnmatch(y, x):
                return (x, y)
            xp = x.rstrip('*').rstrip('/')
            yp = y.rstrip('*').rstrip('/')
            if xp and yp and (xp.startswith(yp + '/') or yp.startswith(xp + '/')):
                return (x, y)
    return None


def conflict_between(t, w):
    """Return (kind, resource) for the first reason two tasks cannot share a wave."""
    hit = overlap_pair(t['meta'].get('write_scope', []), w['meta'].get('write_scope', []))
    if hit:
        return ('write_scope', hit[0])
    shared = set(t['meta'].get('exclusive_resources', [])) & set(
        w['meta'].get('exclusive_resources', [])
    )
    if shared:
        return ('exclusive_resource', sorted(shared)[0])
    return None


def derive_feature(path):
    """Feature id from a specs/<id>/ path, else the parent directory name."""
    parts = list(path.parts)
    if 'specs' in parts:
        idx = parts.index('specs')
        if idx + 2 == len(parts) and parts[idx + 1] != path.name:
            return parts[idx + 1]
    return path.parent.name


def decode_source(path):
    """Read the plan as UTF-8, or fail with its own exit code.

    Distinct from the marker contract: a wrongly encoded file is a different
    user problem than a malformed marker pair.
    """
    try:
        return path.read_bytes().decode('utf-8')
    except UnicodeDecodeError as exc:
        print(f'compile_tasks: {path} is not valid UTF-8 ({exc})', file=sys.stderr)
        raise SystemExit(EXIT_NOT_UTF8)


def wave_map_span(raw):
    """Return (start, end, newline) for the single marked region.

    Raises ValueError instead of guessing: a missing, unbalanced or duplicated
    marker pair would otherwise let the writer corrupt a hand-authored file.
    """
    opens, closes = raw.count(WAVE_BEGIN), raw.count(WAVE_END)
    if opens != 1 or closes != 1:
        raise ValueError(
            f'wave-map marker pair malformed: {opens} begin and {closes} end marker(s)'
        )
    start = raw.index(WAVE_BEGIN) + len(WAVE_BEGIN)
    end = raw.index(WAVE_END)
    if start > end:
        raise ValueError('wave-map end marker precedes the begin marker')
    return start, end, ('\r\n' if '\r\n' in raw else '\n')


def render_wave_map(waves, nl='\n'):
    """Render the region body: one row per compiled wave, W prefix only."""
    rows = ['| Wave | Tasks |', '|---|---|']
    rows += [f"| W{i} | {', '.join(wave)} |" for i, wave in enumerate(waves, 1)]
    return nl + nl.join(rows) + nl


def write_wave_map(path, waves, raw, start, end, nl):
    """Replace only the marked region; every other byte is preserved.

    The splice runs on the SAME buffer the span was computed from, so an
    external edit between two reads cannot shift the offsets. The result is
    written through a temporary neighbour and moved into place, so a crash
    cannot leave the plan truncated.
    """
    body = render_wave_map(waves, nl)
    result = (raw[:start] + body + raw[end:]).encode('utf-8')
    tmp = path.with_name(path.name + '.wave-map.tmp')
    tmp.write_bytes(result)
    os.replace(tmp, path)


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('tasks_md', type=Path)
    ap.add_argument('--out-dir', type=Path, required=True)
    ap.add_argument('--write-wave-map', action='store_true',
                    help='replace the marked wave-map region in tasks_md with the compiled waves')
    ap.add_argument('--deterministic', action='store_true',
                    help='omit generated_at so two runs of the same input are byte-identical')
    args = ap.parse_args()
    raw = decode_source(args.tasks_md)
    tasks = parse(raw)
    errors = []
    warnings = near_miss_fences(raw.splitlines())
    ids = {t['id'] for t in tasks}

    for t in tasks:
        tid = t['id']
        m = t['meta']
        if not t['has_meta']:
            errors.append(f"{tid}: missing taskmeta")
            continue
        for d in m['depends_on']:
            if d not in ids:
                errors.append(f"{tid}: unknown dependency {d}")
            if d == tid:
                errors.append(f"{tid}: self dependency")
        if t['parallel_marked'] and not m['write_scope']:
            errors.append(f"{tid}: [P] requires write_scope")
        if isinstance(m['estimated_minutes'], int) and m['estimated_minutes'] > 60:
            warnings.append(f"{tid}: estimated duration exceeds 60 minutes")
        if isinstance(m['max_attempts'], int) and m['max_attempts'] > 2:
            warnings.append(f"{tid}: max_attempts exceeds 2")
        if any(x in ('**', '*', '.') for x in m['write_scope']):
            warnings.append(f"{tid}: repository-wide write scope")

    deps = {t['id']: set(t['meta'].get('depends_on', [])) for t in tasks}
    remaining = set(ids)
    waves = []
    deferrals = []
    done = set()
    while remaining:
        ready = sorted(x for x in remaining if deps[x] <= done)
        if not ready:
            errors.append('dependency cycle detected among: ' + ', '.join(sorted(remaining)))
            break
        pending = ready
        while pending:
            wave = []
            next_pending = []
            for tid in pending:
                t = next(x for x in tasks if x['id'] == tid)
                blocking = None
                for wid in wave:
                    w = next(x for x in tasks if x['id'] == wid)
                    reason = conflict_between(t, w)
                    if reason:
                        blocking = (wid, reason[0], reason[1])
                        break
                if blocking:
                    deferrals.append(blocking + (tid,))
                    next_pending.append(tid)
                else:
                    wave.append(tid)
            waves.append(wave)
            pending = next_pending
        done.update(ready)
        remaining -= set(ready)

    wave_of = {tid: i + 1 for i, wave in enumerate(waves) for tid in wave}
    conflicts = [
        {
            'a': blocker,
            'b': deferred,
            'kind': kind,
            'resource': resource,
            'wave_a': wave_of.get(blocker),
            'wave_b': wave_of.get(deferred),
        }
        for blocker, kind, resource, deferred in deferrals
    ]
    exclusive_conflicts = [c for c in conflicts if c['kind'] == 'exclusive_resource']

    span = None
    write_note = None
    if args.write_wave_map:
        try:
            span = wave_map_span(raw)
        except ValueError as exc:
            print(f'compile_tasks: {exc}', file=sys.stderr)
            return EXIT_CANNOT_WRITE_WAVE_MAP
        start, end, nl = span
        outside = raw[:start] + raw[end:]
        if any(re.match(r'^\|\s*(?:W|EW|Wave)\s*\d+\s*\|', line) for line in outside.splitlines()):
            warnings.append(
                'a wave table already exists outside the marker region: wrap it in the '
                'markers or delete it, otherwise the plan carries two tables'
            )
        if errors:
            write_note = f'wave map not written: plan invalid ({len(errors)} error(s))'
            print(f'compile_tasks: {write_note}', file=sys.stderr)

    out = args.out_dir
    (out / 'manifests').mkdir(parents=True, exist_ok=True)
    wave_map = wave_of
    graph = {
        'feature': derive_feature(args.tasks_md),
        'compiler_version': COMPILER_VERSION,
        'source': str(args.tasks_md),
        'valid': not errors,
        'tasks': [],
        'waves': waves,
        'conflicts': conflicts,
        'exclusive_resource_conflicts': exclusive_conflicts,
        'errors': errors,
        'warnings': warnings,
    }
    if not args.deterministic:
        graph['generated_at'] = datetime.now(timezone.utc).astimezone().isoformat(timespec='seconds')
    for t in tasks:
        rec = {**t, 'wave': wave_map.get(t['id'])}
        graph['tasks'].append(rec)
        (out / 'manifests' / f"{t['id']}.json").write_text(json.dumps(rec, indent=2), encoding='utf-8')
    (out / 'task-graph.json').write_text(json.dumps(graph, indent=2), encoding='utf-8')
    (out / 'execution-waves.md').write_text(
        '# Execution waves\n\n' + ''.join(
            f"## Wave {i}\n\n" + '\n'.join(f'- {x}' for x in w) + '\n\n'
            for i, w in enumerate(waves, 1)
        ),
        encoding='utf-8',
    )
    conflict_lines = [
        f"- {c['a']} (wave {c['wave_a']}) and {c['b']} (wave {c['wave_b']}) "
        f"share {c['kind']}: {c['resource']}"
        for c in conflicts
    ] or ['- None']
    report = ['# Validation report', '', f"Status: {'PASS' if not errors else 'FAIL'}", '',
              '## Errors'] + [f'- {x}' for x in errors or ['None']] + ['',
              '## Warnings'] + [f'- {x}' for x in warnings or ['None']] + ['',
              '## Conflicts'] + conflict_lines
    (out / 'validation-report.md').write_text('\n'.join(report) + '\n', encoding='utf-8')
    wrote = False
    if span is not None and not errors:
        write_wave_map(args.tasks_md, waves, raw, *span)
        wrote = True
    summary = {'valid': not errors, 'tasks': len(tasks), 'waves': len(waves), 'out_dir': str(out)}
    if args.write_wave_map:
        summary['wave_map_written'] = wrote
        if write_note:
            summary['wave_map_note'] = write_note
    print(json.dumps(summary))
    return 0 if not errors else 2


if __name__ == '__main__':
    raise SystemExit(main())
