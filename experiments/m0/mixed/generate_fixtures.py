"""Generate only authored disposable fixtures; run on CI, not user PC."""
from pathlib import Path
import sys
import numpy as np
import trimesh
from openpyxl import Workbook
from reportlab.pdfgen import canvas

out = Path(sys.argv[1])
out.mkdir(parents=True, exist_ok=True)
c = canvas.Canvas(str(out / "sample.pdf"), pagesize=(420, 500), invariant=1)
c.setFont("Helvetica-Bold", 18)
c.drawString(30, 460, "CAI M0 | HVAC layout")
c.setFont("Helvetica", 11)
c.drawString(30, 435, "Synthetic read-only PDF fixture")
c.rect(40, 90, 340, 300)
c.rect(65, 260, 100, 65)
c.drawString(70, 280, "AHU-01")
c.rect(250, 120, 95, 55)
c.drawString(255, 140, "FCU-02")
c.line(165, 290, 295, 290)
c.line(295, 290, 295, 175)
c.showPage()
c.save()
wb = Workbook()
ws = wb.active
ws.title = "Equipment"
for row in [["Tag", "Type", "Airflow (L/s)"], ["AHU-01", "AHU", 1500], ["FCU-01", "FCU", 450], ["FCU-02", "FCU", 600]]:
    ws.append(row)
wb.save(out / "sample.xlsx")
scene = trimesh.Scene()
for name, dims, pos, rgba in [("AHU", [2, 1.2, 1.0], [-1.4, 0, 0], [70, 140, 210, 255]), ("FCU", [1.4, 0.7, 0.9], [1.4, 0, 0], [215, 150, 60, 255])]:
    mesh = trimesh.creation.box(extents=dims)
    # Uniform vertex colors avoid trimesh's SciPy-backed face-to-vertex conversion.
    mesh.visual.vertex_colors = np.tile(np.asarray(rgba, dtype=np.uint8), (len(mesh.vertices), 1))
    transform = np.eye(4)
    transform[:3, 3] = pos
    scene.add_geometry(mesh, node_name=name, geom_name=name, transform=transform)
(out / "sample.glb").write_bytes(scene.export(file_type="glb"))
