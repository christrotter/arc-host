/** @type {import('@ladle/react').UserConfig} */
export default {
  stories: 'src/**/*.stories.tsx',
  port: 5312,
  // Record takes the next key, so Ladle leaves them all alone
  hotkeys: Object.fromEntries(['search', 'nextStory', 'previousStory', 'nextComponent', 'previousComponent', 'control', 'darkMode', 'fullscreen', 'width', 'rtl', 'source', 'a11y'].map((one) => [one, []])),
  addons: { a11y: { enabled: false }, rtl: { enabled: false }, ladle: { enabled: false }, source: { enabled: false } },
};
