#!/usr/bin/env python3
"""Compile a LaTeX formula with an external TeX engine and optionally check ink.

This is the isolated subprocess half of translation S3.3: OCR/host code turns
a scanned formula into LaTeX, this tool compiles it in a temporary directory
with ``standalone`` (border 2pt, no shell escape) and, with ``--check``,
renders the PDF once and fails when the page has no visible ink.  The engine
never imports TeX; the caller embeds the returned PDF/PNG as a Form/XObject.

Exit codes: 0 success, 1 compile/check failure, 2 usage error.
"""
from __future__ import annotations

import argparse
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

MAX_PDF_BYTES = 20 * 1024 * 1024


def fail(message: str, code: int = 1) -> int:
    print(f"tex-formula-render: {message}", file=sys.stderr)
    return code


def tex_document(latex: str, display: bool) -> str:
    body = f"\\[{latex}\\]" if display else f"${latex}$"
    return (
        "\\documentclass[border=2pt]{standalone}\n"
        "\\usepackage{amsmath,amssymb}\n"
        "\\begin{document}\n"
        f"{body}\n"
        "\\end{document}\n"
    )


def compile_formula(latex: str, engine: str, timeout: float, display: bool, workdir: Path) -> Path:
    source = workdir / "formula.tex"
    source.write_text(tex_document(latex, display), encoding="utf-8")
    command = [
        engine,
        "-interaction=nonstopmode",
        "-halt-on-error",
        "-no-shell-escape",
        source.name,
    ]
    # Kpathsea paranoid modes block absolute/parent file reads and writes;
    # shell escape is disabled both by flag and texmf variable.
    environment = os.environ.copy()
    environment.update(
        {"openin_any": "p", "openout_any": "p", "shell_escape": "f"}
    )
    try:
        result = subprocess.run(
            command,
            cwd=workdir,
            capture_output=True,
            timeout=timeout,
            check=False,
            env=environment,
        )
    except subprocess.TimeoutExpired:
        raise RuntimeError(f"{engine} timed out after {timeout:.1f}s")
    except OSError as error:
        raise RuntimeError(f"{engine} could not start: {error}")
    if result.returncode != 0:
        log = (workdir / "formula.log")
        detail = ""
        if log.exists():
            lines = [line for line in log.read_text(errors="replace").splitlines() if line.startswith("!")]
            detail = ("; " + "; ".join(lines[:3])) if lines else ""
        raise RuntimeError(
            f"{engine} exited {result.returncode}{detail} "
            f"({len(result.stdout) + len(result.stderr)} bytes output)"
        )
    pdf = workdir / "formula.pdf"
    if not pdf.is_file() or pdf.stat().st_size == 0:
        raise RuntimeError(f"{engine} produced no PDF")
    if pdf.stat().st_size > MAX_PDF_BYTES:
        raise RuntimeError(f"formula PDF is {pdf.stat().st_size} bytes (limit {MAX_PDF_BYTES})")
    return pdf


def ink_fraction(png: Path) -> float:
    from PIL import Image

    with Image.open(png) as image:
        data = image.convert("RGBA").tobytes()
    if not data:
        return 0.0
    ink = 0
    for offset in range(0, len(data), 4):
        red, green, blue, alpha = data[offset : offset + 4]
        distance = min(255 - red, 255 - green, 255 - blue) * alpha // 255
        if distance > 8:
            ink += 1
    return ink / (len(data) // 4)


def render_png(pdf: Path, dpi: int, workdir: Path) -> Path:
    output = workdir / "formula.png"
    renderer = shutil.which("mutool")
    if renderer:
        result = subprocess.run(
            [renderer, "draw", "-q", "-r", str(dpi), "-o", str(output), str(pdf)],
            capture_output=True,
            timeout=60,
            check=False,
        )
    else:
        renderer = shutil.which("pdftoppm")
        if not renderer:
            raise RuntimeError("neither mutool nor pdftoppm is available for --check")
        result = subprocess.run(
            [renderer, "-png", "-r", str(dpi), "-singlefile", str(pdf), str(output.with_suffix(""))],
            capture_output=True,
            timeout=60,
            check=False,
        )
        output = workdir / "formula.png"
    if result.returncode != 0 or not output.is_file():
        raise RuntimeError(f"formula render failed: {result.stderr.decode(errors='replace')[:200]}")
    return output


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--latex", required=True, help="LaTeX math body (without surrounding $)")
    parser.add_argument("--out", type=Path, help="output PDF path (or --check only)")
    parser.add_argument("--engine", default="pdflatex")
    parser.add_argument("--timeout", type=float, default=30.0)
    parser.add_argument("--display", action="store_true", help="wrap in display math \\[...\\]")
    parser.add_argument("--check", action="store_true", help="render once and fail on blank output")
    parser.add_argument("--min-ink", type=float, default=0.0005)
    parser.add_argument("--dpi", type=int, default=144)
    parser.add_argument("--png", type=Path, help="optional rendered PNG output")
    args = parser.parse_args()
    if not args.latex.strip():
        return fail("--latex must not be empty", 2)
    if args.timeout <= 0:
        return fail("--timeout must be positive", 2)
    if args.dpi <= 0:
        return fail("--dpi must be positive", 2)
    if args.out is None and not args.check and args.png is None:
        return fail("provide --out PDF, --png, or --check", 2)

    with tempfile.TemporaryDirectory(prefix="torcular-formula-") as tmp:
        workdir = Path(tmp)
        try:
            pdf = compile_formula(args.latex, args.engine, args.timeout, args.display, workdir)
            if args.check or args.png:
                png = render_png(pdf, args.dpi, workdir)
                fraction = ink_fraction(png)
                if args.check and fraction < args.min_ink:
                    return fail(f"rendered formula is blank (ink {fraction:.6f} < {args.min_ink})")
                if args.png:
                    args.png.parent.mkdir(parents=True, exist_ok=True)
                    shutil.copyfile(png, args.png)
            if args.out:
                args.out.parent.mkdir(parents=True, exist_ok=True)
                shutil.copyfile(pdf, args.out)
                print(f"tex-formula-render: {args.out} ({pdf.stat().st_size} bytes)")
            elif args.check:
                print(f"tex-formula-render: check OK (ink {fraction:.6f})")
        except RuntimeError as error:
            return fail(str(error))
    return 0


if __name__ == "__main__":
    sys.exit(main())
