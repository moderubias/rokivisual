# /// script
# requires-python = ">=3.12"
# dependencies = ["matplotlib==3.11.2", "seaborn==0.13.2", "numpy==2.5.5", "pandas==3.1.2"]
# ///
"""Compare complete static figure construction and export, excluding imports and input I/O."""
import gc
import io
import json
from pathlib import Path
import platform
import statistics
import subprocess
import sys
import time
import xml.etree.ElementTree as ET

import matplotlib as mpl
from matplotlib.figure import Figure
import numpy as np
import pandas
from PIL import Image
import seaborn as sns

ROOT = Path(sys.argv[1])
REPEATS = 7
WIDTH, HEIGHT, DPI = 1200, 480, 96
COLOR = "#1561c1"
mpl.rcParams.update({"svg.fonttype": "none", "font.family": "DejaVu Sans", "font.size": 9})
EXECUTABLE = next(msg["executable"] for line in (ROOT / 'build.jsonl').read_text().splitlines()
                  if (msg := json.loads(line)).get("executable") and msg["target"]["name"] == "compare")


def inputs(mark, n):
    x = np.linspace(0, 50, n)
    y = np.sin(x) + 0.1 * np.sin(x * 40)
    if mark == "scatter":
        y += 0.32 * np.cos(x * 71.4)
    return x, y


def rust(mark, fmt, x, y, simplify):
    raw = np.column_stack((x, y)).astype("<f8").tobytes()
    run = subprocess.run([EXECUTABLE, mark, fmt, str(REPEATS), "auto" if simplify else "full"], input=raw,
                         stdout=subprocess.PIPE, stderr=subprocess.PIPE, check=True)
    return run.stdout, [int(t) for t in run.stderr.splitlines()]


def python(library, mark, fmt, x, y):
    samples = []
    preview = None
    for i in range(REPEATS + 1):
        gc.collect()
        start = time.perf_counter_ns()
        fig = Figure(figsize=(WIDTH / DPI, HEIGHT / DPI), dpi=DPI)
        ax = fig.subplots()
        ax.set(xlim=(0, 50), ylim=(-2, 2))
        ax.grid(False)
        for spine in ax.spines.values():
            spine.set_visible(False)
        if mark == "line":
            opts = dict(color=COLOR, linewidth=2 * 72 / DPI)
            if library == 'Seaborn':
                sns.lineplot(x=x, y=y, ax=ax, sort=False, legend=False,
                             estimator=None, errorbar=None, **opts)
            else:
                ax.plot(x, y, **opts)
        else:
            opts = dict(color=COLOR, s=(4 * 72 / DPI) ** 2, linewidths=0)
            if library == 'Seaborn':
                sns.scatterplot(x=x, y=y, ax=ax, legend=False, **opts)
            else:
                ax.scatter(x, y, **opts)
        buf = io.BytesIO()
        fig.savefig(buf, format=fmt, dpi=DPI)
        data = buf.getvalue()
        elapsed = time.perf_counter_ns() - start
        if i:
            samples.append(elapsed)
        else:
            preview = data
        del ax, fig, buf
    return preview, samples


def validate(data, fmt):
    if fmt == 'svg':
        doc = ET.fromstring(data)
        assert any(elem.get("stroke") == COLOR or elem.get("fill") == COLOR
                   or COLOR in elem.get("style", "") for elem in doc.iter())
    else:
        with Image.open(io.BytesIO(data)) as image:
            assert image.size == (WIDTH, HEIGHT)
            rgb = np.asarray(image.convert('RGB')).astype(int)
            assert ((rgb[:, :, 2] - rgb[:, :, 0]) > 75).sum() > 100


def measure():
    versions = dict(python=platform.python_version(), numpy=np.__version__, pandas=pandas.__version__,
                    matplotlib=mpl.__version__, seaborn=sns.__version__,
                    rust=subprocess.check_output(['rustc', '--version'], text=True).strip())
    print(versions, flush=True)
    rows = []
    # Use each renderer’s default optimizer or disable simplification for all.
    cases = [('line', 1000, 'svg', True), ('line', 100000, 'svg', True),
             ('line', 100000, 'svg', False), ('scatter', 5000, 'svg', True),
             ('line', 100000, 'png', True), ('line', 100000, 'png', False), ('scatter', 5000, 'png', True)]
    for mark, n, fmt, simplify in cases:
        x, y = inputs(mark, n)
        mpl.rcParams['path.simplify'] = simplify
        print(f'{mark} {n} → {fmt}, simplification {simplify}', flush=True)
        for library in ['Rokivisual', 'Matplotlib', 'Seaborn']:
            data, samples = (rust(mark, fmt, x, y, simplify) if library == 'Rokivisual'
                             else python(library, mark, fmt, x, y))
            validate(data, fmt)
            assert len(samples) == REPEATS
            median = statistics.median(samples) / 1e6
            print(f'  {library:12} {median:9.3f} ms  {len(data):10} bytes', flush=True)
            file = f'{library}-{mark}-{n}-{simplify}.{fmt}'
            (ROOT / file).write_bytes(data)
            rows.append(dict(library=library, mark=mark, n=n, fmt=fmt, simplify=simplify,
                             bytes=len(data), median_ms=median, samples_ns=samples))
    (ROOT / 'results.json').write_text(json.dumps(dict(versions=versions, rows=rows), indent=2))


if __name__ == "__main__":
    measure()
