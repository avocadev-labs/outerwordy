// The stores expect a window. Node has none, and these few pieces are all they touch.
const saved = new Map<string, string>();

Object.assign(globalThis, {
  window: globalThis,
  document: { hasFocus: () => true },
  localStorage: {
    getItem: (key: string) => saved.get(key) ?? null,
    setItem: (key: string, value: string) => void saved.set(key, value),
  },
});
