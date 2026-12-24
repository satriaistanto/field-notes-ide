"""Check authored text/surface pairs, syntax, and static extension assets."""
import json
import re
import xml.etree.ElementTree as ET
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]

def read(path):
    return json.loads(path.read_text())

def luminance(color):
    assert re.fullmatch(r'#[0-9a-fA-F]{6}', color), color
    def linear(i):
        c = int(color[i:i+2], 16) / 255
        return c/12.92 if c <= .04045 else ((c+.055)/1.055)**2.4
    return sum(w * linear(i) for w, i in zip((.2126,.7152,.0722), (1,3,5)))

def ratio(a, b):
    low, high = sorted((luminance(a), luminance(b)))
    return (high+.05)/(low+.05)

def check_theme(path):
    t = read(path)
    c = t['colors']
    assert t['semanticHighlighting'] and len(t['semanticTokenColors']) >= 15
    pairs = []
    for name in ('editor','sideBar','activityBar','terminal','statusBar','input','button','badge','editorWidget','menu','dropdown','notifications','quickInput','panelTitle.active','tab.active','tab.inactive','titleBar.active','list.activeSelection','list.inactiveSelection','list.hover'):
        prefix = name if name.endswith(('active','Selection','hover')) else name+'.'
        if prefix.endswith('.'):
            fg,bg=prefix+'foreground',prefix+'background'
        else:
            fg,bg=prefix+'Foreground',prefix+'Background'
        pairs.append((fg,c[fg],c['panel.background' if name=='panelTitle.active' else bg]))
    pairs.extend((k,v,c['terminal.background']) for k,v in c.items() if k.startswith('terminal.ansi'))
    for surface in ('editor.background','editor.lineHighlightBackground','editor.selectionBackground'):
        pairs.extend((r['name'],r['settings']['foreground'],c[surface]) for r in t['tokenColors'])
        pairs.extend((k,v,c[surface]) for k,v in t['semanticTokenColors'].items())
        pairs.extend((k,c[k],c[surface]) for k in ('editor.foreground','editorLineNumber.foreground','editorError.foreground','editorWarning.foreground'))
    scores=sorted((ratio(a,b),name,a,b) for name,a,b in pairs)
    print(path.name, len(scores), 'pairs; minimum',round(scores[0][0],2),scores[0][1:])
    assert scores[0][0]>=4.5, [s for s in scores if s[0]<4.5][:8]

if __name__=='__main__':
    assert (ROOT/'package.json').exists(), 'Missing Field Notes extension manifest'
    pkg=read(ROOT/'package.json')
    assert not {'main','browser','activationEvents','scripts','extensionDependencies'} & pkg.keys()
    data=pkg['contributes']
    assert {t['uiTheme'] for t in data['themes']}=={'vs','vs-dark'}
    for theme in data['themes']:
        check_theme(ROOT/theme['path'])
    path=ROOT/data['iconThemes'][0]['path']
    icons=read(path)
    defs=icons['iconDefinitions']
    for name, icon in defs.items():
        root=ET.parse(path.parent/icon['iconPath']).getroot()
        assert root.tag.endswith('svg') and root.get('viewBox')
        assert not any(el.tag.endswith(('script','image','foreignObject')) for el in root.iter())
    for block in (icons,icons['light']):
        for name in ('file','folder','folderExpanded','rootFolder','rootFolderExpanded'):
            assert block[name] in defs
        for key in ('fileExtensions','fileNames','languageIds','folderNames','folderNamesExpanded'):
            assert set(block[key].values())<=defs.keys()
        assert {'src','data','models','experiments','results','docs','tests','assets','hardware','simulation'}<=block['folderNames'].keys()
    print(len(defs),'SVG references verified')
