'use strict';
const v=require('vscode');
exports.activate=context=>context.subscriptions.push(v.commands.registerCommand('fieldNotes.toggleGlass',async()=>{
 const cfg=v.workspace.getConfiguration('workbench');
 const current=cfg.get('colorTheme');
 if(!/^Field Notes — (Paper|Midnight)( Glass)?$/.test(current)){
   return v.window.showInformationMessage('Choose Field Notes — Paper or Midnight to toggle Glass.');
 }
 const next=current.endsWith(' Glass')?current.slice(0,-6):current+' Glass';
 await cfg.update('colorTheme',next,v.ConfigurationTarget.Global);
 if(v.workspace.getConfiguration('workbench').get('colorTheme')!==next){
   void v.window.showWarningMessage('A workspace or profile theme overrides this window. No workspace settings were changed.');
 }
}));
