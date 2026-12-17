import { invoke } from '@tauri-apps/api/core';

export type IconFont = 'DevToys-Tools-Icons' | 'FluentSystemIcons';

export interface Icon {
  font: IconFont;
  glyph: string;
}

export interface ToolInfo {
  id: string;
  group: string;
  icon: Icon;
  strings: string;
  acceptedDataTypes: string[];
}

export interface GroupInfo {
  id: string;
  icon: Icon;
  strings: string;
}

export interface Registry {
  groups: GroupInfo[];
  tools: ToolInfo[];
}

export interface DetectedTool {
  toolId: string;
  dataType: string;
  data: string;
}

export interface ToolError {
  kind: 'unknownTool' | 'unknownOperation' | 'invalidPayload' | 'failed';
  message: string;
}

export function loadRegistry(): Promise<Registry> {
  return invoke<Registry>('registry');
}

export function invokeTool<Response>(tool: string, op: string, payload: unknown): Promise<Response> {
  return invoke<Response>('invoke_tool', { tool, op, payload });
}

export function detect(text: string): Promise<DetectedTool[]> {
  return invoke<DetectedTool[]>('detect', { text });
}

export function loadSettings(): Promise<Record<string, unknown>> {
  return invoke<Record<string, unknown>>('settings_load');
}

export function saveSetting(key: string, value: unknown): Promise<void> {
  return invoke('settings_set', { key, value: value ?? null });
}

export function readTextFile(path: string): Promise<string> {
  return invoke<string>('read_text_file', { path });
}

export function writeTextFile(path: string, text: string): Promise<void> {
  return invoke('write_text_file', { path, text });
}

export function writeBinaryFile(path: string, base64: string): Promise<void> {
  return invoke('write_binary_file', { path, base64 });
}

export function logToHost(level: 'error' | 'info', message: string): void {
  void invoke('log_frontend', { level, message }).catch(() => undefined);
}

/** How an MCP client starts DevBoys as an MCP server. */
export interface McpServer {
  command: string;
  args: string[];
  /** Settings i18n key of a warning when the command will stop working. */
  warning?: string | null;
}

export function mcpServer(): Promise<McpServer> {
  return invoke<McpServer>('mcp_server');
}

export function appVersion(): Promise<string> {
  return invoke<string>('app_version');
}

export function errorMessage(error: unknown): string {
  if (typeof error === 'string') return error;
  if (error && typeof error === 'object' && 'message' in error) return String((error as ToolError).message);
  return String(error);
}
