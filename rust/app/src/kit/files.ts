import { open, save } from '@tauri-apps/plugin-dialog';
import { readTextFile, writeBinaryFile, writeTextFile } from '../api';

export interface FileFilter {
  name: string;
  extensions: string[];
}

export async function pickFiles(options: { multiple?: boolean; filters?: FileFilter[]; directory?: boolean } = {}): Promise<string[]> {
  const selection = await open({ multiple: options.multiple ?? false, filters: options.filters, directory: options.directory ?? false });
  if (selection === null) return [];
  return Array.isArray(selection) ? selection : [selection];
}

export async function openTextFile(filters?: FileFilter[]): Promise<string | undefined> {
  const [path] = await pickFiles({ filters });
  return path === undefined ? undefined : readTextFile(path);
}

export async function saveTextAs(text: string, defaultPath?: string, filters?: FileFilter[]): Promise<boolean> {
  const path = await save({ defaultPath, filters });
  if (!path) return false;
  await writeTextFile(path, text);
  return true;
}

export async function saveBinaryAs(base64: string, defaultPath?: string, filters?: FileFilter[]): Promise<boolean> {
  const path = await save({ defaultPath, filters });
  if (!path) return false;
  await writeBinaryFile(path, base64);
  return true;
}

export function fileName(path: string): string {
  return path.split(/[\\/]/).pop() ?? path;
}
