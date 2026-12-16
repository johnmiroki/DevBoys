// Development-only stand-in for the Tauri runtime when the UI is opened in a regular browser.
// App commands go to the dev server (crates/devtoys-dev-server); plugin calls get browser equivalents.

const devServer = 'http://127.0.0.1:1430/invoke';
let nextCallbackId = 1;

async function invokePlugin(command: string, args: Record<string, unknown>): Promise<unknown> {
  switch (command) {
    case 'plugin:clipboard-manager|read_text':
      return navigator.clipboard.readText().catch(() => '');
    case 'plugin:clipboard-manager|write_text':
      return navigator.clipboard.writeText(String(args.text ?? ''));
    case 'plugin:event|listen':
      return nextCallbackId++;
    case 'plugin:window|scale_factor':
      return window.devicePixelRatio;
    case 'plugin:window|inner_size':
      return { width: window.innerWidth, height: window.innerHeight };
    case 'plugin:opener|open_url':
      window.open(String(args.url), '_blank');
      return null;
    default:
      return null;
  }
}

function installBrowserShim(): void {
  (window as unknown as { __TAURI_EVENT_PLUGIN_INTERNALS__: unknown }).__TAURI_EVENT_PLUGIN_INTERNALS__ = {
    unregisterListener: () => undefined,
  };
  (window as unknown as { __TAURI_INTERNALS__: unknown }).__TAURI_INTERNALS__ = {
    metadata: { currentWindow: { label: 'main' }, currentWebview: { label: 'main', windowLabel: 'main' } },
    transformCallback: () => nextCallbackId++,
    unregisterCallback: () => undefined,
    convertFileSrc: (path: string) => path,
    async invoke(command: string, args: Record<string, unknown> = {}) {
      if (command.startsWith('plugin:')) return invokePlugin(command, args);
      const response = await fetch(`${devServer}/${command}`, { method: 'POST', body: JSON.stringify(args) });
      const body = await response.json();
      if (!response.ok) throw body;
      return body;
    },
  };
}

if (import.meta.env.DEV && !('__TAURI_INTERNALS__' in window)) installBrowserShim();
