// The little that's another way on another OS's own window: which key its shortcuts have, and how that's written.

export const isMac = /Mac/.test(navigator.userAgent);

/** Whether the key that this OS has its shortcuts with is down: ⌘, or Ctrl. */
export const isCommand = (event: { metaKey: boolean; ctrlKey: boolean }) =>
  (isMac ? event.metaKey && !event.ctrlKey : event.ctrlKey && !event.metaKey);

/** A shortcut with that key, as this OS writes it. */
export const shortcut = (key: string, withShift = false) =>
  (isMac ? `${withShift ? '⇧' : ''}⌘${key}` : `Ctrl+${withShift ? 'Shift+' : ''}${key}`);
