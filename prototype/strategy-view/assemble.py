"""Inline bundle.js into index.template.html to produce the standalone viewer."""
from pathlib import Path

here = Path(__file__).resolve().parent
bundle = (here / "bundle.js").read_text(encoding="utf-8").replace("</script", "<\\/script")
page = (here / "index.template.html").read_text(encoding="utf-8").replace("/*BUNDLE*/", bundle)
(here / "north-africa-3d.html").write_text(page, encoding="utf-8")
print("wrote north-africa-3d.html", len(page), "bytes")
