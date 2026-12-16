/** Renders an HTML document in a sandboxed frame (scripts disabled). */
export function WebView({ html, title }: { html: string; title?: string }) {
  return (
    <div className="web-view">
      {title && (
        <div className="text-editor-header">
          <div className="field-title">{title}</div>
        </div>
      )}
      <iframe className="web-view-frame" sandbox="allow-popups" srcDoc={html} title={title ?? 'preview'} />
    </div>
  );
}
