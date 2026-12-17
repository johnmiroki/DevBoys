import type { McpServer } from '../api';

/** Quotes for POSIX shells, or with plain double quotes for a Windows path, which cmd and PowerShell take as is. */
function shellQuote(text: string): string {
  if (/^[A-Za-z]:\\/.test(text)) return /\s/.test(text) ? `"${text}"` : text;
  return /[\s"'$`\\]/.test(text) ? `"${text.replace(/(["$`\\])/g, '\\$1')}"` : text;
}

export function mcpSnippets({ command, args }: McpServer) {
  return {
    claudeCode: `claude mcp add devboys -- ${[command, ...args].map(shellQuote).join(' ')}`,
    json: JSON.stringify({ mcpServers: { devboys: { command, args } } }, null, 2),
    vsCode: JSON.stringify({ servers: { devboys: { type: 'stdio', command, args } } }, null, 2),
  };
}
