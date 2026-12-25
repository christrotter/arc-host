import { Component, type ReactNode } from 'react';
import { createRoot } from 'react-dom/client';

import { Here } from './context.ts';
import { Button } from './controls.tsx';
import { tauriShell } from './shell.ts';
import { Store } from './store.ts';
import { App } from './window/App.tsx';

const shell = tauriShell();
const store = new Store(shell, window.localStorage);

const note = (why: unknown) => {
  const { message, stack } = why instanceof Error ? why : { message: String(why), stack: '' };
  shell.note([message, stack].filter(Boolean).join('\n')).catch(() => {});
};
window.addEventListener('error', ({ error, message }) => note(error ?? message));
window.addEventListener('unhandledrejection', ({ reason }) => note(reason));
// WebKit's own menu would be there with a right click, and has only Reload. A text field's is of use
window.addEventListener('contextmenu', (event) => (event.target as Element).matches('input, textarea') || event.preventDefault());

/** A mistake of the page's own would leave the window empty. The edits aren't lost with it. */
class Safe extends Component<{ children: ReactNode }, { why: string | null }> {
  override state = { why: null };

  static getDerivedStateFromError = (why: unknown) => ({ why: String(why) });

  override componentDidCatch(why: unknown) {
    note(why);
  }

  override render() {
    if (this.state.why === null) return this.props.children;
    return (
      <div className="empty">
        <h1>The window has a problem</h1>
        <p>{this.state.why}</p>
        <Button look="main-one" onClick={() => location.reload()}>Start it again</Button>
      </div>
    );
  }
}

createRoot(document.getElementById('root')!).render(
  <Safe>
    <Here value={{ store, shell }}>
      <App />
    </Here>
  </Safe>,
);
void store.start();
