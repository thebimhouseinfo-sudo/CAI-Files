"""Disposable M0 engine probes; not CAI native application acceptance."""
import hashlib
import importlib.metadata as md
import json
import os
from pathlib import Path
import platform
import statistics
import subprocess
import sys
import tempfile
import time


def sha(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def pdf_probe(root):
    import pypdfium2 as pdfium
    from reportlab.pdfgen import canvas
    p = root / 'sample.pdf'
    c = canvas.Canvas(str(p), pagesize=(300, 200), invariant=1)
    c.drawString(20, 150, 'CAI-M0-PDF'); c.showPage()
    c.setPageSize((200, 300)); c.setPageRotation(90)
    c.drawString(20, 150, 'CAI-M0-ROTATED'); c.save()
    before = sha(p)
    with pdfium.PdfDocument(p) as doc:
        assert len(doc) == 2
        pages = []
        for index, marker in enumerate(('CAI-M0-PDF', 'CAI-M0-ROTATED')):
            page = doc[index]
            text = page.get_textpage()
            assert marker in text.get_text_range()
            bitmap = page.render(scale=2)
            pixels = bitmap.to_pil()
            assert pixels.size == ((600, 400) if index == 0 else (400, 600)), pixels.size
            assert pixels.convert('L').getextrema()[0] < 100
            pages.append({'page': index+1, 'rotation': page.get_rotation(), 'pixels': list(pixels.size)})
            bitmap.close(); text.close(); page.close()
        assert pages[1]['rotation'] == 90
    assert before == sha(p)
    bad = root / 'broken.pdf'; bad.write_bytes(b'%PDF-1.7\nnot a valid document\n')
    try:
        doc = pdfium.PdfDocument(bad); doc.close()
    except pdfium.PdfiumError:
        pass
    else:
        raise AssertionError('invalid PDF unexpectedly loaded')
    return {'sha256': before, 'pages': pages, 'malformed_rejected': True, 'source_unchanged': True}


def glb_probe(root):
    import numpy as np
    import trimesh
    p = root / 'sample.glb'
    scene = trimesh.Scene()
    mesh = trimesh.creation.box(extents=[2, 4, 6])
    scene.add_geometry(mesh, node_name='AHU', geom_name='box')
    matrix = np.eye(4); matrix[:3, 3] = [10, 0, 0]
    scene.add_geometry(mesh.copy(), node_name='FCU', geom_name='box2', transform=matrix)
    p.write_bytes(scene.export(file_type='glb'))
    before = sha(p)
    loaded = trimesh.load_scene(p, file_type='glb', process=False)
    assert len(loaded.graph.nodes_geometry) == 2
    assert np.allclose(loaded.bounds, [[-1, -2, -3], [11, 2, 3]])
    assert sum(len(g.faces) for g in loaded.geometry.values()) == 24
    assert before == sha(p)
    return {'sha256': before, 'nodes': sorted(loaded.graph.nodes_geometry), 'bounds': loaded.bounds.tolist(), 'triangles': 24, 'source_unchanged': True}


def fs_probe(root):
    d = root / 'large'; d.mkdir()
    for i in range(10000):
        (d / f'file-{i:05}.txt').touch()
    runs = []
    for _ in range(5):
        t = time.perf_counter(); first = None; names = []
        with os.scandir(d) as entries:
            for e in entries:
                names.append(e.name)
                if len(names) == 50:
                    first = time.perf_counter()-t
        names.sort()
        assert len(names) == 10000 and names[0] == 'file-00000.txt'
        runs.append([round(first*1000, 3), round((time.perf_counter()-t)*1000, 3)])
    return {'entries': 10000, 'runs_ms_first50_sorted': runs, 'median_ms': [statistics.median(v) for v in zip(*runs)], 'scope': 'name enumeration only; no UI, stat, cloud, native Rust or cold-cache claim'}


def worker_probe(root):
    p = root / 'sentinel'; p.write_bytes(b'untouched')
    before = sha(p)
    w = subprocess.Popen([sys.executable, '-c', 'import time; print("ready",flush=True); time.sleep(30)'], stdout=subprocess.PIPE, text=True)
    try:
        assert w.stdout.readline().strip() == 'ready'
        w.kill(); rc = w.wait(timeout=5)
        assert rc != 0
    finally:
        if w.poll() is None:
            w.kill(); w.wait(timeout=5)
        w.stdout.close()
    r = subprocess.run([sys.executable, '-c', 'print("restarted")'], capture_output=True, text=True, timeout=5, check=True)
    assert r.stdout.strip() == 'restarted' and before == sha(p)
    return {'killed_exit': rc, 'restart': True, 'sentinel_unchanged': True, 'scope': 'generic process isolation only; not engine IPC or CAI UI recovery'}


def main():
    results = {'environment': platform.platform(), 'python': platform.python_version(), 'versions': {x: md.version(x) for x in ('pypdfium2','reportlab','trimesh','numpy')}, 'results': {}}
    with tempfile.TemporaryDirectory(prefix='cai-m0-') as d:
        for probe in (pdf_probe, glb_probe, fs_probe, worker_probe):
            try:
                results['results'][probe.__name__] = {'status': 'PASS', **probe(Path(d))}
            except Exception as exc:
                results['results'][probe.__name__] = {'status': 'FAIL', 'error': repr(exc)}
    print(json.dumps(results, indent=2))
    return int(any(v['status'] != 'PASS' for v in results['results'].values()))


if __name__ == '__main__':
    sys.exit(main())
