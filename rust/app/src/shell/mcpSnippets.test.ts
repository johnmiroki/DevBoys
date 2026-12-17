import { describe, expect, it } from 'vitest';
import { mcpSnippets } from './mcpSnippets';

describe('mcpSnippets', () => {
  it('quotes Windows paths with spaces without escaping their backslashes', () => {
    const snippets = mcpSnippets({ command: 'C:\\Program Files\\DevBoys\\DevBoys.exe', args: ['mcp'] });
    expect(snippets.claudeCode).toBe(String.raw`claude mcp add devboys -- "C:\Program Files\DevBoys\DevBoys.exe" mcp`);
    expect(JSON.parse(snippets.json)).toEqual({
      mcpServers: { devboys: { command: 'C:\\Program Files\\DevBoys\\DevBoys.exe', args: ['mcp'] } },
    });
  });

  it('escapes POSIX paths with spaces', () => {
    const snippets = mcpSnippets({ command: '/home/me/My Apps/DevBoys.AppImage', args: ['mcp'] });
    expect(snippets.claudeCode).toBe('claude mcp add devboys -- "/home/me/My Apps/DevBoys.AppImage" mcp');
  });

  it('leaves plain paths unquoted and writes the VS Code server entry', () => {
    const snippets = mcpSnippets({ command: '/Applications/DevBoys.app/Contents/MacOS/devtoys-app', args: ['mcp'] });
    expect(snippets.claudeCode).toBe('claude mcp add devboys -- /Applications/DevBoys.app/Contents/MacOS/devtoys-app mcp');
    expect(JSON.parse(snippets.vsCode).servers.devboys).toEqual({
      type: 'stdio',
      command: '/Applications/DevBoys.app/Contents/MacOS/devtoys-app',
      args: ['mcp'],
    });
  });
});
