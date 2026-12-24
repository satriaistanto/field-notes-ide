"""Regenerate a matched pair of SVG sets. Run from the project root."""
from pathlib import Path
import json

root = Path('icons')
defs = {}
# Motifs are defined in a 20-unit square, reused as folder badges.
paths = {
 'leaf': (0,'M4 16Q0 5 17 3Q18 20 4 16ZM2 18L13 8'),
 'code': (1,'M6 5L1 10L6 15M14 5L19 10L14 15M12 3L8 17'),
 'data': (2,'M3 5a7 3 0 1 0 14 0a7 3 0 1 0-14 0M3 5V15C3 19 17 19 17 15V5M3 10C3 14 17 14 17 10'),
 'network': (3,'M8 5a2 2 0 1 0 4 0a2 2 0 1 0-4 0M2 15a2 2 0 1 0 4 0a2 2 0 1 0-4 0M14 15a2 2 0 1 0 4 0a2 2 0 1 0-4 0M9 7L5 13M11 7L15 13M6 15H14'),
 'flask': (4,'M6 2H14M8 2V8L3 16Q2 18 5 18H15Q18 18 17 16L12 8V2M6 12H14'),
 'chart': (0,'M2 2V17H18M6 13V9M11 13V5M16 13V3'),
 'book': (5,'M16 2H6Q3 2 3 5V16Q3 14 6 14H16ZM3 16Q3 18 6 18H16M7 6H12M7 9H10'),
 'check': (0,'M2 10L8 16L18 4'),
 'image': (3,'M2 3H18V17H2ZM2 14L7 9L11 13L14 10L18 14M12 7h1'),
 'chip': (1,'M5 5H15V15H5ZM8 2V5M12 2V5M8 15V18M12 15V18M2 8H5M2 12H5M15 8H18M15 12H18M9 9H11V11H9Z'),
 'orbit': (2,'M3 17C-3 11 11-3 17 3S9 23 3 17ZM2 3L18 17M9 10h2'),
 'file': (6,'M4 2H12L16 6V18H4ZM11 2V7H16M7 11H13M7 14H11'),
 'python': (2,'M3 9V7Q3 5 5 5H11M7 5V3Q7 2 9 2H13Q15 2 15 4V8Q15 10 13 10H7Q5 10 5 12V16Q5 18 7 18H11Q13 18 13 16V15M9 15H15Q17 15 17 13V11'),
 'rust': (1,'M2 10a8 8 0 1 0 16 0a8 8 0 1 0-16 0M7 14V6H11C15 6 15 10 11 10H7M10 10L14 14'),
 'cpp': (2,'M10 5C0-1-2 21 10 15M10 10H14M12 8V12M15 10H19M17 8V12'),
 'json': (5,'M7 2C2 2 7 10 2 10C7 10 2 18 7 18M13 2C18 2 13 10 18 10C13 10 18 18 13 18'),
 'shell': (0,'M3 4L9 10L3 16M10 16H17'),
 'config': (4,'M2 5H7M11 5H18M2 15H11M15 15H18M7 3H11V7H7ZM11 13H15V17H11Z'),
 'markdown': (2,'M2 15V5L7 11L12 5V15M16 5V15M13 12L16 15L19 12'),
 'lua': (2,'M2 11a7 7 0 1 0 14 0a7 7 0 1 0-14 0M14 3a2 2 0 1 0 4 0a2 2 0 1 0-4 0M10 9h1'),
 'tex': (4,'M3 6V3H17V6M10 3V17M6 17H14'),
 'style': (3,'M7 2L4 18M15 2L12 18M2 7H18M2 13H18'),
 'git': (1,'M5 3V14Q5 17 8 17H14M5 12C5 8 15 12 15 5M3 3a2 2 0 1 0 4 0a2 2 0 1 0-4 0M13 4a2 2 0 1 0 4 0a2 2 0 1 0-4 0'),
}
folders = dict(src='code',data='data',models='network',experiments='flask',results='chart',docs='book',tests='check',assets='image',hardware='chip',simulation='orbit',samples='leaf',scripts='shell',tools='config',images='image',icons='image',themes='style',lib='book',dist='check',notebooks='flask')
files = dict(py='python',pyi='python',ipynb='flask',rs='rust',cpp='cpp',hpp='cpp',cc='cpp',c='code',h='code',ino='chip',lua='lua',sh='shell',fish='shell',bash='shell',zsh='shell',md='markdown',tex='tex',bib='book',json='json',jsonc='json',yaml='config',yml='config',toml='config',ini='config',conf='config',css='style',js='code',ts='code',html='code',svg='image',jpg='image',png='image',csv='data',db='data',sql='data',pdf='book',npy='data',npz='data')

def variant(mode, palette):
    colors=palette.split()
    def draw(key, folder=False, opened=False):
        idx,path=paths.get(key,(0,''))
        color='#'+colors[idx]
        suffix=('open-' if opened else 'folder-') if folder else ''
        name=mode+'-'+suffix+key
        dest=root/('folders' if folder else 'files')/(name+'.svg')
        dest.parent.mkdir(parents=True,exist_ok=True)
        svg='<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 20" fill="none" stroke="'+color+'" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">'
        if folder:
            svg+='<path d="M2 16V4Q2 3 3 3H8L10 5H16Q17 5 17 6V7"/>'
            shape='M2 16L4 8H19L17 17H3Z' if opened else 'M2 7H17V16Q17 17 16 17H3Q2 17 2 16Z'
            svg+=f'<path fill="{color}" fill-opacity="0.16" d="{shape}"/>'
            if path: svg+=f'<path transform="translate({7 if opened else 5} 8) scale(.42)" stroke-width="3.5" d="{path}"/>'
        else: svg+=f'<path d="{path}"/>'
        dest.write_text(svg+'</svg>\n')
        defs[name]={'iconPath':'./'+str(dest.relative_to(root))}
        return name
    icons={k:draw(k) for k in paths}
    block={'file':icons['file']}
    for opened in (False,True):
        end='Expanded' if opened else ''
        mapped={k:draw(k,True,opened) for k in set(folders.values())|{'plain'}}
        block['folder'+end]=mapped['plain']
        block['rootFolder'+end]=mapped['leaf']
        block['folderNames'+end]={k:mapped[v] for k,v in folders.items()}
    for key,m in [('fileExtensions',files),('fileNames',{'readme.md':'book','.gitignore':'git','cargo.toml':'rust','license':'leaf','makefile':'config'}),('languageIds',dict(python='python',rust='rust',shellscript='shell',markdown='markdown',latex='tex',cpp='cpp',json='json',toml='config',fish='shell'))]:
        block[key]={k:icons[v] for k,v in m.items()}
    return block

manifest=variant('night','a5d59e f3a184 99c9ed e2afd5 82d3c4 efc181 a9bbaa')
manifest['light']=variant('day','305834 933b25 264e70 714567 215956 774a10 4e5b51')
manifest['iconDefinitions']=defs
(root/'field-notes-icons.json').write_text(json.dumps(manifest,indent=2,sort_keys=True)+'\n')
