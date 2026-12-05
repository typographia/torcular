#!/usr/bin/env python3
import json, subprocess, sys, tempfile
from pathlib import Path
from importlib import util

spec = util.spec_from_file_location("trd", "tools/text-run-diff.py")
trd = util.module_from_spec(spec); spec.loader.exec_module(trd)
PDFS = Path(__file__).resolve().parents[2] / 'refs/engines/pdf.js/test/pdfs'

def run(cmd, mem='1G'):
    r = subprocess.run(['systemd-run','--user','--scope','-q','-p',f'MemoryMax={mem}','-p','MemorySwapMax=0',*cmd], capture_output=True)
    return r.stdout

def pdfium_bands(pm):
    glyphs = pm['glyphs']
    for g in glyphs:
        g['x'], g['y'] = g['origin'][0]/1e6, g['origin'][1]/1e6
    lines = []
    for g in glyphs:
        for line in lines:
            if abs(line['y'] - g['y']) <= 1.0:
                line['glyphs'].append(g); break
        else:
            lines.append({'y': g['y'], 'glyphs': [g]})
    out = []
    for line in lines:
        line['glyphs'].sort(key=lambda g: g['x'])
        out.append((line['y'], ''.join(g['text'] for g in line['glyphs'])))
    return out

def main():
    targets = sys.argv[1:]
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        for name in targets:
            pdf = PDFS / name
            (tmp/'r.json').write_bytes(run(['target/release/torcular','layout','dump',str(pdf),'1']))
            (tmp/'p.json').write_bytes(run(['node','tools/oracle/pdfjs-dump.mjs',str(pdf),'1'],'16G'))
            (tmp/'m.json').write_bytes(run(['tools/oracle/pdfium-dump',str(pdf),'1'],'16G'))
            rust = [l for l in trd.rust_lines(tmp/'r.json') if not l['rotated'] and not l.get('vertical')]
            oracle = trd.pdfjs_lines(tmp/'p.json')
            bands = pdfium_bands(json.loads((tmp/'m.json').read_bytes()))
            used = set()
            print(f'== {name}')
            for line in rust:
                cands = [(abs(line['origin'][0]-o['origin'][0])+abs(line['origin'][1]-o['origin'][1]), j)
                         for j, o in enumerate(oracle) if j not in used
                         and abs(line['origin'][0]-o['origin'][0]) <= 0.05
                         and abs(line['origin'][1]-o['origin'][1]) <= 0.05]
                if not cands: continue
                _, j = min(cands); used.add(j); o = oracle[j]
                if line['text'] == o['text']: continue
                y0 = line['origin'][1]
                band = next((t for y, t in bands if abs(y - y0) <= 1.5), '')
                print('  R:', repr(line['text'])[:76])
                print('  P:', repr(o['text'])[:76])
                print('  M:', repr(band)[:76])

main()
