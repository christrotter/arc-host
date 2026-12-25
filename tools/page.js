// What a script in the page can use, for tools/page.sh and app/examples/check.rs.

const wait = (ms) => new Promise((done) => setTimeout(done, ms));
const all = (query) => [...document.querySelectorAll(query)];
const until = async (query, most = 5000) => {
  for (const end = Date.now() + most; ; await wait(10)) {
    const found = typeof query === 'function' ? query() : typeof query === 'string' ? document.querySelector(query) : query;
    if (found) return found;
    if (Date.now() > end) throw new Error('never came: ' + query);
  }
};
const byText = (text, within = document) => [...within.querySelectorAll('button')].find((one) => one.textContent.trim() === text);
const click = async (what) => {
  const element = await until(typeof what === 'string' && !/[.#\[>]/.test(what) ? () => byText(what) : what);
  element.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true }));
  if (element.focus) element.focus();
  element.dispatchEvent(new PointerEvent('pointerup', { bubbles: true, cancelable: true }));
  element.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }));
  await wait(80);
  return element;
};
const press = async (key, more = {}) => {
  const event = { key, bubbles: true, cancelable: true, ...more };
  (document.activeElement ?? document.body).dispatchEvent(new KeyboardEvent('keydown', event));
  (document.activeElement ?? document.body).dispatchEvent(new KeyboardEvent('keyup', event));
  await wait(60);
};
const type = async (what, text) => {
  const element = await until(what);
  element.focus();
  Object.getOwnPropertyDescriptor(Object.getPrototypeOf(element), 'value').set.call(element, text);
  element.dispatchEvent(new InputEvent('input', { bubbles: true }));
  await wait(120);
};
// what the shell answers from now on, for what tools/page.sh can't do: answer('folder', '/some/where')
const answer = (command, value) => void ((window.__answers ??= {})[command] = value);
