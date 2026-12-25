/**
 * What's new, with everything in it that's the same as before taken from there. What draws a part can then see by its
 * identity whether anything about it has changed.
 */
export function share<T>(before: unknown, now: T): T {
  if (Object.is(before, now) || typeof now !== 'object' || now === null) return now;
  if (typeof before !== 'object' || before === null || Array.isArray(before) !== Array.isArray(now)) return now;
  const [old, names] = [before as Record<string, unknown>, Object.keys(now)];
  const out = (Array.isArray(now) ? [] : {}) as Record<string, unknown>;
  let isSame = names.length === Object.keys(old).length;
  for (const name of names) {
    out[name] = share(old[name], (now as Record<string, unknown>)[name]);
    isSame &&= Object.is(out[name], old[name]) && name in old;
  }
  return (isSame ? old : out) as T;
}
