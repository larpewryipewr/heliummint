// To refresh: npm install --no-save lucide@1.8.0 && node scripts/icons.cjs
const lucide = require('lucide');
const fs = require('node:fs');
const names = 'Files Search Terminal Bot Plug Settings Folder FolderOpen File FileCode FilePlus2 FolderPlus Save Plus X RefreshCw ChevronRight ChevronDown ArrowDown ArrowUp Replace GitBranch Braces FileText FileJson FileType Image Hash Command Copy PanelRight PanelLeft Keyboard CodeXml SquareTerminal Sparkles Snowflake SquareCode CircleHelp Check Clock3 ArrowUpRight CircleDot LockKeyhole Zap ListFilter WrapText TextCursorInput PanelBottom Trash2 Minus Play'.split(' ');
const icons = names.map(name => {
  const shape = lucide[name].map(([type, attrs]) => '<' + type + ' ' +
    Object.entries(attrs).map(([k, v]) => k + '="' + v + '"').join(' ') + '/>').join('');
  return '    ("' + name + '", r#"' + shape + '"#),';
});
fs.writeFileSync('assets/lucide/paths.rs', '// Generated from Lucide 1.8.0 by scripts/icons.cjs. See LICENSE.\n&[\n' + icons.join('\n') + '\n]\n');
