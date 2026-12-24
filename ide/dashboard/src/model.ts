import {isAbsolute} from 'node:path';

export function combine(recent: string[], local: string[]) {
  return [...new Set([...recent,...local].filter(isAbsolute))].slice(0,6)
    .map(path => ({path, recent: recent.includes(path)}));
}

export function escapeHTML(text: string) {
  return text.replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');
}

export function shouldOpen(enabled: boolean, tabCounts: number[], workspace = false): boolean {
  return enabled && !workspace && tabCounts.every(count => count === 0);
}
