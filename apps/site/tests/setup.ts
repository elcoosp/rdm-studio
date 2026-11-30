import { parseHTML } from "linkedom";

const { window, document, navigator, HTMLElement, Element, Node } = parseHTML(
  "<!doctype html><html><head></head><body></body></html>",
);

function createStorage(): Storage {
  const store = new Map<string, string>();
  return {
    get length() {
      return store.size;
    },
    clear() {
      store.clear();
    },
    getItem(key: string) {
      return store.has(key) ? store.get(key)! : null;
    },
    key(index: number) {
      return Array.from(store.keys())[index] ?? null;
    },
    removeItem(key: string) {
      store.delete(key);
    },
    setItem(key: string, value: string) {
      store.set(key, String(value));
    },
  };
}

let currentHref = "https://vercel.app";
const locationMock = {
  get href() {
    return currentHref;
  },
  set href(v: string) {
    currentHref = new URL(v, currentHref).toString();
  },
  get origin() {
    return new URL(currentHref).origin;
  },
  get pathname() {
    return new URL(currentHref).pathname;
  },
  get search() {
    return new URL(currentHref).search;
  },
  get hash() {
    return new URL(currentHref).hash;
  },
  assign(v: string) {
    currentHref = new URL(v, currentHref).toString();
  },
  replace(v: string) {
    currentHref = new URL(v, currentHref).toString();
  },
};

const historyMock = {
  replaceState(_state: unknown, _title: string, url?: string | URL | null) {
    if (url !== undefined && url !== null) {
      currentHref = new URL(String(url), currentHref).toString();
    }
  },
  pushState(_state: unknown, _title: string, url?: string | URL | null) {
    if (url !== undefined && url !== null) {
      currentHref = new URL(String(url), currentHref).toString();
    }
  },
};

Object.defineProperties(window, {
  sessionStorage: { value: createStorage(), configurable: true },
  localStorage: { value: createStorage(), configurable: true },
  location: { value: locationMock, configurable: true },
  history: { value: historyMock, configurable: true },
});

for (const [k, v] of Object.entries({ window, document, navigator, HTMLElement, Element, Node })) {
  Object.defineProperty(globalThis, k, { value: v, configurable: true, writable: true });
}
