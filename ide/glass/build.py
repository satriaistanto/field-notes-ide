"""Build into a new private directory; never write into the system application."""
import hashlib,json,os,shutil,subprocess,sys
from pathlib import Path
here=Path(__file__).resolve().parent
stock=Path('/usr/share/vscodium')
main=Path('resources/app/out/mainImpl.js')
expected='04ae0fb28a610efd94d026a8a9e702e3dec1fc9754e3f7ea33118aef6a4f1aa9'
commit='c072cf642cbbadabefa22f39c58cc902a8b7427f'

def replace(s,needle,repl):
    if s.count(needle)!=1: raise ValueError('unexpected build anchor: '+needle)
    return s.replace(needle,repl)

def copy(src,dst):
    subprocess.run(['cp','-a','--reflink=auto',str(src),str(dst)],check=True)

def write(path,data):
    path.write_text(json.dumps(data,indent=2,ensure_ascii=False)+'\n')

def build(dest):
    if json.loads((stock/'resources/app/product.json').read_text())['commit']!=commit or hashlib.sha256((stock/main).read_bytes()).hexdigest()!=expected:
        raise RuntimeError('VSCodium changed; review main window creation and selectors before rebuilding')
    os.umask(0o077)
    dest.mkdir(mode=0o700,parents=True,exist_ok=False)
    app=dest/'app';ext=dest/'extensions';ext.mkdir()
    copy(stock,app)
    css=(here/'glass.css').read_text().replace('.GLASS',':is(.field-notes-local-field-notes-glass-themes-paper-json,.field-notes-local-field-notes-glass-themes-midnight-json)')
    original=(stock/main).read_text()
    # Only touch editor windows. Leave the browser sandbox and all integrity-listed files alone.
    patch='this._win=new Wn.BrowserWindow({...it,transparent:true,backgroundColor:"#00000000"}),this._win.webContents.on("dom-ready",()=>{const wc=this._win?.webContents;if(wc?.getURL().split("?")[0].endsWith("/workbench.html"))wc.insertCSS('+json.dumps(css)+',{cssOrigin:"user"}).catch(err=>this.logService.warn(err))}),'
    patched=replace(original,'this._win=new Wn.BrowserWindow(it),',patch)
    patched=replace(patched,'r.setBackgroundColor(t.colorInfo.background)','r.setBackgroundColor("#00000000")')
    (app/main).write_text(patched)
    subprocess.run(['node','--check',str(app/main)],check=True)
    base=Path.home()/'.vscode-oss/extensions'
    for item in json.loads((base/'extensions.json').read_text()):
        name=item['relativeLocation']
        if not name or name in ('.','..') or Path(name).name!=name or (base/name).is_symlink():raise ValueError('Unexpected extension path')
        if not name.startswith('field-notes-local.field-notes-glass-'):copy(base/name,ext/name)
    d=ext/'field-notes-local.field-notes-home-1.0.0';js=d/'out/extension.js';html=d/'media/home.html';style=d/'media/home.css'
    js.write_text(replace(js.read_text(),'const actions = new Map([',"const actions = new Map([['glass','fieldNotes.toggleGlass'],"))
    btn='<button data-action="glass"><svg viewBox="0 0 24 24"><circle cx="12" cy="12" r="9"/><path d="M12 3v18a9 9 0 0 0 0-18" fill="currentColor"/></svg>Toggle Glass Mode</button>'
    html.write_text(replace(html.read_text(),'</nav>',btn+'</nav>'))
    style.write_text(style.read_text()+'\n'+(here/'home.css').read_text())
    g=ext/'field-notes-local.field-notes-glass-1.0.0';(g/'themes').mkdir(parents=True)
    shutil.copyfile(here/'toggle.js',g/'toggle.js');themes=[]
    from contrast import PALETTES, TINT
    for name,kind in [('paper','vs'),('midnight','vs-dark')]:
        t=json.loads((here.parent/'themes'/f'field-notes-{name}.json').read_text());t['name']='Field Notes — '+name.title()+' Glass'
        colors=PALETTES[name.title()]
        for key in ['editor.background','editorGutter.background','terminal.background','panel.background']:
            t['colors'][key]=TINT[name.title()]
        for row in t['tokenColors']:
            fg=row['settings']['foreground'];row['settings']['foreground']=colors.get(fg,fg)
        for key,fg in t['semanticTokenColors'].items():t['semanticTokenColors'][key]=colors.get(fg,fg)
        for key,fg in t['colors'].items():
            if key.startswith(('editor.','terminal.','editorLineNumber.','editorBracketHighlight.','editorCursor.','editorWarning.','editorError.','editorInfo.','editorCodeLens.')):t['colors'][key]=colors.get(fg,fg)
        # Preserve explicit cell backgrounds, but strengthen the default 16 foregrounds.
        tokens=t['semanticTokenColors']
        for ansi,role in zip(('Black','Red','Green','Yellow','Blue','Magenta','Cyan','White'),('comment','keyword','string','number','function','class','parameter','variable')):
            t['colors']['terminal.ansi'+ansi]=tokens[role]
            t['colors']['terminal.ansiBright'+ansi]=tokens[role]
        path=f'./themes/{name}.json';write(g/path,t);themes.append(dict(label=t['name'],uiTheme=kind,path=path))
    cmd='fieldNotes.toggleGlass'
    write(g/'package.json',dict(name='field-notes-glass',displayName='Field Notes Glass',publisher='field-notes-local',version='1.0.0',main='./toggle.js',engines={'vscode':'^1.100.0'},extensionKind=['ui'],capabilities={'untrustedWorkspaces':{'supported':True}},contributes=dict(themes=themes,commands=[dict(command=cmd,category='Field Notes',title='Toggle Glass Mode')],keybindings=[dict(command=cmd,key='win+shift+g')])) )
    user=dest/'profile/User';user.mkdir(parents=True)
    settings=json.loads((here.parent/'presets/settings.json').read_text())|json.loads((here.parent/'presets/home.json').read_text())
    old=json.loads((Path.home()/'.config/VSCodium/User/settings.json').read_text())
    settings.update({k:old[k] for k in settings if k in old});settings['extensions.experimental.affinity']={'asvetliakov.vscode-neovim':1}
    settings['workbench.colorTheme']='Field Notes — '+('Midnight' if 'Midnight' in settings['workbench.colorTheme'] else 'Paper')+' Glass'
    settings['terminal.integrated.gpuAcceleration']='off'
    write(user/'settings.json',settings)
    print('Staged:',dest,'theme:',settings['workbench.colorTheme'])

if __name__=='__main__':build(Path(sys.argv[1]).absolute())
