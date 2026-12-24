import * as v from 'vscode';
import { readdir, readFile, stat } from 'node:fs/promises';
import { homedir } from 'node:os';
import { basename, dirname, join } from 'node:path';
import { randomBytes } from 'node:crypto';
import { combine, escapeHTML as esc, shouldOpen } from './model';

const actions = new Map([
  ['new', 'workbench.action.files.newUntitledFile'], ['folder', 'workbench.action.files.openFolder'],
  ['clone', 'git.clone'], ['commands', 'workbench.action.showCommands'], ['recent', 'workbench.action.openRecent']
]);

type Recent = {folderUri?: v.Uri, workspace?: {configPath?: v.Uri}, remoteAuthority?: string};
async function projects() {
  const root = join(homedir(), 'Projects');
  // Internal command: fall back to the native picker and local folders if it changes.
  const history = await v.commands.executeCommand<{workspaces:Recent[]}>('_workbench.getRecentlyOpened').then(r => r?.workspaces, () => undefined);
  const paths = (Array.isArray(history) ? history : []).slice(0,30).flatMap(item => {
    const uri = item?.folderUri ?? item?.workspace?.configPath;
    return !item?.remoteAuthority && uri?.scheme === 'file' && !uri.authority && uri.fsPath ? [uri.fsPath] : [];
  });
  const recent = await Promise.all(paths.map(async path => {
    const info = await stat(path).catch(() => null);
    return info?.isDirectory() || (info?.isFile() && path.endsWith('.code-workspace')) ? path : '';
  }));
  const dirs = await readdir(root, {withFileTypes:true}).catch(() => []);
  const local = dirs.filter(d => d.isDirectory() && !d.name.startsWith('.')).map(d => join(root,d.name)).sort((a,b)=>a.localeCompare(b));
  return combine(recent,local);
}

export function activate(context: v.ExtensionContext) {
  let current: v.WebviewPanel | undefined;
  const media = join(context.extensionPath, 'media');
  const config = () => v.workspace.getConfiguration('fieldNotes.home');
  const idle = () => shouldOpen(config().get<boolean>('showOnStartup',true), v.window.tabGroups.all.map(g => g.tabs.length), Boolean(v.workspace.workspaceFile || v.workspace.workspaceFolders?.length));
  async function open(auto = false) {
    if (current) { if (!auto) current.reveal(); return; }
    const [entries, template, style] = await Promise.all([projects(), readFile(join(media,'home.html'),'utf8'),readFile(join(media,'home.css'),'utf8')]);
    if (current || (auto && !idle())) return;
    const panel = v.window.createWebviewPanel('fieldNotes.home','Field Notes',v.ViewColumn.Active,{enableScripts:true,localResourceRoots:[],enableCommandUris:false});
    current = panel;
    panel.onDidDispose(() => { current = undefined; });
    const rows = entries.map(({path,recent},i) => {
      const parent = dirname(path), home = homedir();
      const label = parent===home ? '~' : parent.startsWith(home+'/') ? '~'+parent.slice(home.length) : parent;
      return `<li><button data-project="${i}" title="${esc(path)}"><svg><use href="#folder"/></svg><span><bdi>${esc(basename(path))}</bdi><small>${esc(label)}</small></span>${recent?'<em>Recent</em>':''}<svg class="go"><use href="#arrow"/></svg></button></li>`;
    }).join('');
    const values: Record<string,string> = {style,nonce:randomBytes(18).toString('base64'),name:esc(config().get<string>('name','').trim().slice(0,60)),rows:rows||'<li class="empty">No local projects yet. Open a folder to get started.</li>'};
    panel.webview.onDidReceiveMessage(async message => {
      if (!panel.active || !message || typeof message !== 'object') return;
      try {
        if (typeof message.action === 'string' && actions.has(message.action)) {
          await v.commands.executeCommand(actions.get(message.action)!);
        } else if (Number.isInteger(message.index) && entries[message.index]) {
          const path = entries[message.index].path;
          const info = await stat(path);
          if (!info.isDirectory() && !(info.isFile() && path.endsWith('.code-workspace'))) throw Error();
          await v.commands.executeCommand('vscode.openFolder',v.Uri.file(path),{forceNewWindow:!!v.workspace.workspaceFolders || v.window.tabGroups.all.some(g=>g.tabs.some(t=>!(t.input instanceof v.TabInputWebview)))});
        }
      } catch { void v.window.showWarningMessage('Field Notes: Could not open that item. Try Open Recent or check the folder.'); }
    });
    panel.webview.html = template.replace(/@@(style|nonce|name|rows)@@/g,(_,key:string) => values[key]);
  }
  context.subscriptions.push(v.commands.registerCommand('fieldNotes.home.open',()=>open()));
  if (idle()) void open(true).catch(()=>v.window.showWarningMessage('Field Notes Home could not load. Try Field Notes: Open Home.'));
}
