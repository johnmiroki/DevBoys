import './dev/browserShim';
import { StrictMode } from 'react';
import { createRoot } from 'react-dom/client';
import './i18n';
import './kit/monaco';
import './styles/app.css';
import { App } from './App';
import { logToHost } from './api';

window.addEventListener('error', (event) => logToHost('error', `${event.message} at ${event.filename}:${event.lineno}`));
document.addEventListener('securitypolicyviolation', (event) =>
  logToHost('error', `Content security policy blocked ${event.blockedURI || 'inline content'} (${event.violatedDirective})`),
);
window.addEventListener('unhandledrejection', (event) => logToHost('error', `Unhandled rejection: ${String(event.reason)}`));

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <App />
  </StrictMode>,
);
