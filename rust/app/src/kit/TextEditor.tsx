import { useEffect, useRef, useState, type ReactNode } from 'react';
import { useTranslation } from 'react-i18next';
import Editor, { DiffEditor as MonacoDiffEditor, type OnMount } from '@monaco-editor/react';
import { readText, writeText } from '@tauri-apps/plugin-clipboard-manager';
import { monaco } from './monaco';
import { useAppSetting } from '../settings';
import { useResolvedTheme } from './theme';
import { Button, IconButton } from './controls';
import { Glyph } from './Icon';
import { openTextFile, saveTextAs, type FileFilter } from './files';

export type WrapMode = 'auto' | 'always' | 'never';

export type HighlightColor = 'selection' | 'red' | 'green' | 'blue' | 'orange' | 'purple' | 'yellow' | 'teal' | 'none';

/** A span of text to highlight, as UTF-16 code unit offsets into the editor text (JavaScript string indexes). */
export interface TextHighlight {
  start: number;
  end: number;
  color?: HighlightColor;
  hoverMessage?: string;
}

export interface TextEditorProps {
  title?: string;
  value: string;
  onChange?: (value: string) => void;
  readOnly?: boolean;
  language?: string;
  wrap?: WrapMode;
  lineNumbers?: boolean;
  highlights?: TextHighlight[];
  extendable?: boolean;
  commandBar?: boolean;
  fileFilters?: FileFilter[];
  saveFileName?: string;
  actions?: ReactNode;
  minHeight?: number;
  onSelectionChange?: (start: number, end: number) => void;
  /** Selects and reveals this span (UTF-16 offsets) whenever it changes. */
  selection?: { start: number; end: number };
}

function useEditorOptions(wrap: WrapMode, lineNumbers: boolean | undefined) {
  const [font] = useAppSetting('TextEditorFont');
  const [wrapSetting] = useAppSetting('TextEditorTextWrapping');
  const [lineNumbersSetting] = useAppSetting('TextEditorLineNumbers');
  const [highlightLine] = useAppSetting('TextEditorHighlightCurrentLine');
  const [renderWhitespace] = useAppSetting('TextEditorRenderWhitespace');
  const wordWrap = wrap === 'always' || (wrap === 'auto' && wrapSetting) ? 'on' : 'off';
  return {
    fontFamily: font,
    fontSize: 14,
    wordWrap,
    lineNumbers: (lineNumbers ?? lineNumbersSetting) ? 'on' : 'off',
    renderLineHighlight: highlightLine ? 'all' : 'none',
    renderWhitespace: renderWhitespace ? 'all' : 'none',
    minimap: { enabled: false },
    scrollBeyondLastLine: false,
    automaticLayout: true,
    fixedOverflowWidgets: true,
    tabSize: 4,
  } satisfies monaco.editor.IStandaloneEditorConstructionOptions;
}

/** Monaco-based multi-line text input with the DevToys command bar (paste, open, clear / save, copy, expand). */
export function TextEditor({
  title,
  value,
  onChange,
  readOnly,
  language = 'plaintext',
  wrap = 'auto',
  lineNumbers,
  highlights,
  extendable = true,
  commandBar = true,
  fileFilters,
  saveFileName,
  actions,
  minHeight = 120,
  onSelectionChange,
  selection,
}: TextEditorProps) {
  const { t } = useTranslation('UITextInputWrapper');
  const theme = useResolvedTheme();
  const options = useEditorOptions(wrap, lineNumbers);
  const [endOfLine] = useAppSetting('TextEditorEndOfLinePreference');
  const [pasteClearsText] = useAppSetting('TextEditorPasteClearsText');
  const [fullScreen, setFullScreen] = useState(false);
  const editorRef = useRef<monaco.editor.IStandaloneCodeEditor | null>(null);
  const onSelectionChangeRef = useRef(onSelectionChange);
  onSelectionChangeRef.current = onSelectionChange;
  const decorationsRef = useRef<monaco.editor.IEditorDecorationsCollection | null>(null);
  const content = useEditorContent(value, onChange);

  const onMount: OnMount = (editor) => {
    editorRef.current = editor;
    content.attach(editor);
    decorationsRef.current = editor.createDecorationsCollection();
    editor.onDidChangeCursorSelection(() => {
      const model = editor.getModel();
      const selection = editor.getSelection();
      if (model && selection && onSelectionChangeRef.current) {
        onSelectionChangeRef.current(model.getOffsetAt(selection.getStartPosition()), model.getOffsetAt(selection.getEndPosition()));
      }
    });
    applyEndOfLine(editor, endOfLine);
  };

  useEffect(() => {
    if (editorRef.current) applyEndOfLine(editorRef.current, endOfLine);
  }, [endOfLine]);


  useEffect(() => {
    const editor = editorRef.current;
    const model = editor?.getModel();
    if (!editor || !model || !decorationsRef.current) return;
    decorationsRef.current.set(
      (highlights ?? []).map((highlight) => {
        const start = model.getPositionAt(highlight.start);
        const end = model.getPositionAt(highlight.end);
        return {
          range: new monaco.Range(start.lineNumber, start.column, end.lineNumber, end.column),
          options: {
            inlineClassName: `text-highlight text-highlight-${highlight.color ?? 'selection'}`,
            hoverMessage: highlight.hoverMessage ? { value: highlight.hoverMessage } : undefined,
          },
        };
      }),
    );
  }, [highlights, value]);

  const selectionStart = selection?.start;
  const selectionEnd = selection?.end;
  useEffect(() => {
    const editor = editorRef.current;
    const model = editor?.getModel();
    if (!editor || !model || selectionStart === undefined || selectionEnd === undefined) return;
    const start = model.getPositionAt(selectionStart);
    const end = model.getPositionAt(selectionEnd);
    const range = new monaco.Range(start.lineNumber, start.column, end.lineNumber, end.column);
    editor.setSelection(range);
    editor.revealRangeInCenterIfOutsideViewport(range);
  }, [selectionStart, selectionEnd]);

  async function paste() {
    const text = await readText().catch(() => '');
    const editor = editorRef.current;
    if (pasteClearsText || !editor) {
      onChange?.(text);
      return;
    }
    const selection = editor.getSelection();
    if (selection) editor.executeEdits('paste', [{ range: selection, text, forceMoveMarkers: true }]);
  }

  async function openFile() {
    const text = await openTextFile(fileFilters);
    if (text !== undefined) onChange?.(text);
  }

  return (
    <div className={`text-editor ${fullScreen ? 'full-screen' : ''}`} style={{ minHeight }}>
      {(title || commandBar || actions) && (
        <div className="text-editor-header">
          <div className="field-title">{title}</div>
          <div className="text-editor-commands">
            {actions}
            {commandBar && !readOnly && (
              <>
                <Button glyph={Glyph.Paste} onClick={() => void paste()}>
                  {t('PasteButtonText')}
                </Button>
                <IconButton glyph={Glyph.OpenFile} title={t('LoadFileButtonText')} onClick={() => void openFile()} />
                <IconButton glyph={Glyph.Clear} title={t('ClearButtonText')} onClick={() => onChange?.('')} />
              </>
            )}
            {commandBar && readOnly && (
              <>
                <IconButton glyph={Glyph.SaveAs} title={t('SaveAsButtonText')} onClick={() => void saveTextAs(value, saveFileName, fileFilters)} />
                <Button glyph={Glyph.Copy} onClick={() => void writeText(value)}>
                  {t('CopyButtonText')}
                </Button>
              </>
            )}
            {extendable && (
              <IconButton
                glyph={fullScreen ? Glyph.Shrink : Glyph.Expand}
                title={fullScreen ? t('ShrinkButtonToolTip') : t('ExtendButtonToolTip')}
                onClick={() => setFullScreen(!fullScreen)}
              />
            )}
          </div>
        </div>
      )}
      <div className="text-editor-body">
        <Editor
          defaultValue={value}
          language={language}
          theme={theme === 'dark' ? 'vs-dark' : 'vs'}
          options={{ ...options, readOnly }}
          onMount={onMount}
        />
      </div>
    </div>
  );
}

function applyEndOfLine(editor: monaco.editor.IStandaloneCodeEditor, preference: string) {
  const model = editor.getModel();
  if (!model || preference === 'TextDefault') return;
  model.setEOL(preference === 'CRLF' ? monaco.editor.EndOfLineSequence.CRLF : monaco.editor.EndOfLineSequence.LF);
}

/** Tooltips of the previous / next difference buttons; their presence turns the buttons on. */
export interface DiffNavigationLabels {
  previous: string;
  next: string;
}

const previousDifferenceGlyph = '\uF19B';
const nextDifferenceGlyph = '\uF148';

/**
 * Side-by-side or inline diff of two texts, both editable unless `readOnly`. With `navigation`, buttons and
 * Alt+F5 / Shift+Alt+F5 (VS Code's "next / previous change" keys) jump between differences.
 */
export function DiffEditor({
  title,
  original,
  modified,
  inline,
  language = 'plaintext',
  readOnly,
  onOriginalChange,
  onModifiedChange,
  navigation,
}: {
  title?: string;
  original: string;
  modified: string;
  inline?: boolean;
  language?: string;
  readOnly?: boolean;
  onOriginalChange?: (value: string) => void;
  onModifiedChange?: (value: string) => void;
  navigation?: DiffNavigationLabels;
}) {
  const { t } = useTranslation('UITextInputWrapper');
  const theme = useResolvedTheme();
  const options = useEditorOptions('auto', undefined);
  const [fullScreen, setFullScreen] = useState(false);
  const originalContent = useEditorContent(original, onOriginalChange);
  const modifiedContent = useEditorContent(modified, onModifiedChange);
  const diffEditorRef = useRef<monaco.editor.IStandaloneDiffEditor | null>(null);
  const [initialTexts] = useState({ original, modified });

  function goToDiff(target: 'previous' | 'next') {
    const editor = diffEditorRef.current;
    if (!editor) return;
    editor.goToDiff(target);
    editor.getModifiedEditor().focus();
  }

  useEffect(
    () => () => {
      const editor = diffEditorRef.current;
      const models = editor?.getModel();
      editor?.setModel(null);
      models?.original.dispose();
      models?.modified.dispose();
    },
    [],
  );

  return (
    <div className={`text-editor ${fullScreen ? 'full-screen' : ''}`} style={{ minHeight: 200 }}>
      <div className="text-editor-header">
        <div className="field-title">{title}</div>
        <div className="text-editor-commands">
          {navigation && (
            <>
              <IconButton glyph={previousDifferenceGlyph} title={navigation.previous} onClick={() => goToDiff('previous')} />
              <IconButton glyph={nextDifferenceGlyph} title={navigation.next} onClick={() => goToDiff('next')} />
            </>
          )}
          <IconButton
            glyph={fullScreen ? Glyph.Shrink : Glyph.Expand}
            title={fullScreen ? t('ShrinkButtonToolTip') : t('ExtendButtonToolTip')}
            onClick={() => setFullScreen(!fullScreen)}
          />
        </div>
      </div>
      <div className="text-editor-body">
        <MonacoDiffEditor
          original={initialTexts.original}
          modified={initialTexts.modified}
          keepCurrentOriginalModel
          keepCurrentModifiedModel
          language={language}
          theme={theme === 'dark' ? 'vs-dark' : 'vs'}
          options={{ ...options, renderSideBySide: !inline, readOnly, originalEditable: !readOnly, useInlineViewWhenSpaceIsLimited: false }}
          onMount={(editor) => {
            diffEditorRef.current = editor;
            originalContent.attach(editor.getOriginalEditor());
            modifiedContent.attach(editor.getModifiedEditor());
            if (navigation) addDiffNavigationKeys(editor, navigation);
          }}
        />
      </div>
    </div>
  );
}

function addDiffNavigationKeys(editor: monaco.editor.IStandaloneDiffEditor, labels: DiffNavigationLabels) {
  const { KeyMod, KeyCode } = monaco;
  for (const side of [editor.getOriginalEditor(), editor.getModifiedEditor()]) {
    side.addAction({ id: 'devboys.diff.next', label: labels.next, keybindings: [KeyMod.Alt | KeyCode.F5], run: () => editor.goToDiff('next') });
    side.addAction({
      id: 'devboys.diff.previous',
      label: labels.previous,
      keybindings: [KeyMod.Shift | KeyMod.Alt | KeyCode.F5],
      run: () => editor.goToDiff('previous'),
    });
  }
}

/**
 * Keeps a Monaco editor and a controlled `value` in step without the editor owning React state. When typing outpaces
 * React, `value` arrives as an older text this editor already reported; writing that back would drop keystrokes, so
 * values still awaiting their echo are skipped and only outside changes are written into the editor.
 */
function useEditorContent(value: string, onChange: ((value: string) => void) | undefined) {
  const editorRef = useRef<monaco.editor.ICodeEditor | null>(null);
  const pendingEchoes = useRef<string[]>([]);
  const onChangeRef = useRef(onChange);
  onChangeRef.current = onChange;
  const valueRef = useRef(value);
  valueRef.current = value;

  useEffect(() => {
    const editor = editorRef.current;
    if (!editor) return;
    const echo = pendingEchoes.current.indexOf(value);
    if (echo >= 0) {
      pendingEchoes.current.splice(0, echo + 1);
      return;
    }
    pendingEchoes.current = [];
    if (value !== editor.getValue()) editor.setValue(value);
  }, [value]);

  return {
    attach(editor: monaco.editor.ICodeEditor) {
      editorRef.current = editor;
      if (editor.getValue() !== valueRef.current) editor.setValue(valueRef.current);
      editor.onDidChangeModelContent((event) => {
        if (event.isFlush) return;
        const text = editor.getValue();
        pendingEchoes.current.push(text);
        onChangeRef.current?.(text);
      });
    },
  };
}
