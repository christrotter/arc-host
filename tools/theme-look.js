// What tools/theme.mjs runs in the page: every page with THEME in PALETTE, light and dark. It takes the pictures, and finds the text that's
// hard to read or cut off by asking the page itself, so a theme's own rules count too.

const pen = Object.assign(document.createElement('canvas'), { width: 1, height: 1 }).getContext('2d', { willReadFrequently: true });
/** Colours over each other, the lowest first, as red, green, blue. Any way that CSS writes one will do. */
const mixed = (colours) => {
  pen.fillStyle = 'white';
  pen.fillRect(0, 0, 1, 1);
  for (const [colour, opacity] of colours) {
    pen.globalAlpha = opacity;
    pen.fillStyle = colour;
    pen.fillRect(0, 0, 1, 1);
  }
  pen.globalAlpha = 1;
  return [...pen.getImageData(0, 0, 1, 1).data].slice(0, 3);
};
const lightness = (colour) => {
  const [r, g, b] = colour.map((v) => v / 255).map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4));
  return 0.2126 * r + 0.7152 * g + 0.0722 * b;
};
const contrast = (a, b) => {
  const [dark, light] = [lightness(a), lightness(b)].sort((one, two) => one - two);
  return (light + 0.05) / (dark + 0.05);
};
const hex = (colour) => '#' + colour.map((v) => v.toString(16).padStart(2, '0')).join('');
const above = (element) => {
  const all = [];
  for (let one = element; one; one = one.parentElement) all.push(one);
  return all;
};
const nameOf = (element) => {
  const named = above(element).find((one) => one.classList.length > 0);
  return named ? '.' + [...named.classList].join('.') : element.localName;
};
const isShown = (element) => {
  const box = element.getBoundingClientRect();
  return box.width > 0 && box.height > 0 && box.bottom > 0 && box.top < innerHeight && getComputedStyle(element).visibility === 'visible';
};

const unreadable = new Map();
const cut = new Map();

const measure = (mode, page) => {
  const note = (element, text, under, needs, words) => {
    const ratio = contrast(text, under);
    const key = [mode, hex(text), hex(under)].join();
    if (ratio < needs && !unreadable.has(key)) {
      const [what, short] = [nameOf(element), words.trim().slice(0, 30)];
      unreadable.set(key, { mode, page, what, words: short, ratio: Math.floor(ratio * 10) / 10, needs, text: hex(text), under: hex(under) });
    }
  };
  for (const element of document.querySelectorAll('.window *, .popover *')) {
    if (element.closest('svg') || !isShown(element)) continue;
    const words = [...element.childNodes].filter((one) => one.nodeType === 3).map((one) => one.data).join('') || element.placeholder || '';
    const all = above(element);
    // what can't be used now is meant to be faint, and a picture has to be looked at
    if (words.trim() && !element.closest(':disabled')) {
      const covered = [];
      let isPicture = false;
      for (const one of all) {
        const { backgroundColor, backgroundImage } = getComputedStyle(one);
        isPicture ||= backgroundImage !== 'none';
        covered.unshift([backgroundColor, 1]);
        if (/^(rgb|color)\([^/]*\)$/.test(backgroundColor) && !backgroundColor.startsWith('rgba')) break;
      }
      const isHint = !element.childNodes.length && !element.value;
      const colour = getComputedStyle(element, isHint ? '::placeholder' : null).color;
      const opacity = all.reduce((sum, one) => sum * getComputedStyle(one).opacity, 1);
      const isFaint = isHint || !!element.closest('.code');
      if (!isPicture) note(element, mixed([...covered, [colour, opacity]]), mixed(covered), isFaint ? 3 : 4.5, words);
    }
    // a button that goes on past what it's in
    if (element.matches('button, input')) {
      const box = element.getBoundingClientRect();
      const within = all.slice(1).find((one) => getComputedStyle(one).overflowX !== 'visible') ?? document.documentElement;
      const room = within.getBoundingClientRect();
      const isLost = box.right > room.right + 1 || box.left < room.left - 1;
      const isNarrow = getComputedStyle(element).textOverflow !== 'ellipsis' && element.localName === 'button' && element.scrollWidth > element.clientWidth + 1;
      const key = [mode, nameOf(element), element.textContent].join();
      if ((isLost || isNarrow) && !cut.has(key)) cut.set(key, { mode, page, what: nameOf(element), words: element.textContent.trim().slice(0, 30) });
    }
  }
};

/** How the boards are drawn, but for their size, which goes by the room, and for what's lit, as leds can move. */
const drawing = () => all('.boards svg, .boards svg :is(g, path, text)').filter((one) => !one.closest('.lit')).map((one) => {
  const has = getComputedStyle(one);
  const how = ['fill', 'stroke', 'strokeWidth', 'opacity', 'filter', 'display', 'visibility', 'fontFamily', 'fontWeight', 'letterSpacing', 'textTransform'];
  return [one.getAttribute('class') ?? one.localName, ...how.map((name) => `${name} ${has[name]}`)];
});
const wear = async (theme, palette, mode) => {
  await invoke('ask', { request: { do: 'settings', change: { app: { theme, appearance: mode, palettes: { [theme]: palette } } } } });
  await until(() => document.documentElement.dataset.mode === mode);
  await wait(300);
};

// a pretend keyboard takes a few seconds to start, as a real one does
await until('.picture[data-ready]', 40000);
let problems = [];
const drawn = [];
for (const mode of ['light', 'dark']) {
  await wear('system', 'theme:system/macos', mode);
  const right = drawing();
  await wear(THEME, PALETTE, mode);
  const now = drawing();
  const other = now.findIndex((one, i) => one.join() !== right[i]?.join());
  if (right.length < 20 || now.length !== right.length || other >= 0) {
    const how = other < 0 ? `${now.length} shapes, not ${right.length}` : `"${now[other][0]}" has ${now[other].filter((one, i) => one !== right[other]?.[i]).join(', ')}`;
    drawn.push(`${THEME}: the boards don't look as in System, ${mode}: ${how}`);
  }
  const seen = async (page) => {
    await wait(250);
    measure(mode, page);
    await shot(`${page}-${mode}`);
  };
  await seen('keyboard');
  await click('[data-part="R_R1_C4"]');
  await until('.sheet');
  // the camera has to get there
  await wait(1200);
  await seen('editor');
  await press('Escape');
  for (const page of ['Devices', 'Trackball', 'Metrics', 'Settings']) {
    await click(page);
    // its tab stays as it was left
    const first = { Devices: 'Config', Trackball: 'Overview', Metrics: 'Graphs', Settings: 'General' }[page];
    await until(() => byText(first));
    await click(first);
    if (page === 'Metrics') await until('.timeline canvas');
    await seen(page.toLowerCase());
    if (page === 'Devices') {
      await click('Haptic');
      await seen('haptic');
    }
    if (page === 'Metrics') {
      await click('Logs');
      await until('.log .line');
      await seen('logs');
    }
    if (page === 'Trackball') {
      await click('Experiments');
      await until('.graph .series');
      await seen('experiments');
      await click(() => byText('Open'));
      await seen('measure');
    }
    if (page === 'Settings') {
      await click('Appearance');
      await seen('appearance');
    }
    if (page === 'Settings') problems = all('[data-theme-problem]').map((one) => one.textContent).filter((words) => words.startsWith(THEME + ':'));
  }
  const on = all('[aria-label="Theme"] [aria-checked="true"]').length;
  if (on !== 1) problems.push('the app didn’t put it on');
  if (all('[aria-label="Palette"] [aria-checked="true"]').length !== 1) problems.push('the app didn’t put its palette on');
  await click('Keyboard');
}
return { theme: THEME, palette: PALETTE, problems: [...problems, ...drawn], unreadable: [...unreadable.values()], cut: [...cut.values()] };
