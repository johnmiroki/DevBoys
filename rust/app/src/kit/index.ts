export * from './controls';
export * from './DataGrid';
export * from './FileSelector';
export * from './files';
export * from './format';
export * from './Icon';
export * from './ImageViewer';
export * from './Setting';
export * from './SplitView';
export * from './TextEditor';
export * from './theme';
export * from './useToolOperation';
export * from './WebView';
export { useAppSetting, useSetting, useToolSetting } from '../settings';

/** Data handed to a tool by smart detection. `nonce` changes every time new data arrives. */
export interface IncomingData {
  dataType: string;
  data: string;
  nonce: number;
}

export interface ToolPageProps {
  toolId: string;
  incoming?: IncomingData;
}
