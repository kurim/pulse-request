// Builds the global `pm` object from the JSON state in `__init` and the native `__native` helpers.
const __s = JSON.parse(__init);
const __logs = [];
const __lc = (k) => String(k).toLowerCase();
const __fmt = (a) => a.map((x) => (typeof x === "string" ? x : JSON.stringify(x))).join(" ");
const console = {};
for (const l of ["log", "info", "warn", "error"]) console[l] = (...a) => __logs.push({ level: l, message: __fmt(a) });

const __vars = (m) => ({
  get: (k) => (k in m ? m[k] : undefined),
  set: (k, v) => { m[k] = String(v); },
  unset: (k) => { delete m[k]; },
  has: (k) => k in m,
  toObject: () => ({ ...m }),
});

const __headers = {
  get: (k) => (__s.headers.find((h) => __lc(h.key) === __lc(k)) || {}).value,
  has: (k) => __s.headers.some((h) => __lc(h.key) === __lc(k)),
  // add appends, set replaces any existing header of that name.
  add: (a, b) => {
    const h = typeof a === "object" ? a : { key: a, value: b };
    __s.headers.push({ key: String(h.key), value: String(h.value) });
  },
  set: (k, v) => { __headers.remove(k); __headers.add(k, v); },
  // Postman: upsert({key, value}) replaces a header of that name or adds it.
  upsert: (h) => __headers.set(h.key, h.value),
  remove: (k) => { __s.headers = __s.headers.filter((h) => __lc(h.key) !== __lc(k)); },
  toObject: () => Object.fromEntries(__s.headers.map((h) => [h.key, h.value])),
};

// btoa/atob (not part of QuickJS): Latin-1 strings <-> base64
const __b64 = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
const btoa = (s) => {
  s = String(s);
  let o = "";
  for (let i = 0; i < s.length; i += 3) {
    const a = s.charCodeAt(i), b = s.charCodeAt(i + 1), c = s.charCodeAt(i + 2);
    if (a > 255 || b > 255 || c > 255) throw new Error("btoa: string contains characters outside Latin-1");
    o += __b64[a >> 2] + __b64[((a & 3) << 4) | ((b || 0) >> 4)]
      + (i + 1 < s.length ? __b64[((b & 15) << 2) | ((c || 0) >> 6)] : "=") + (i + 2 < s.length ? __b64[c & 63] : "=");
  }
  return o;
};
const atob = (s) => {
  s = String(s).replace(/[=\s]+$/g, "");
  let o = "", bits = 0, n = 0;
  for (const ch of s) {
    const v = __b64.indexOf(ch);
    if (v < 0) throw new Error("atob: invalid character");
    bits = (bits << 6) | v; n += 6;
    if (n >= 8) { n -= 8; o += String.fromCharCode((bits >> n) & 255); }
  }
  return o;
};

const __tests = [];
const __eq = (a, b) => JSON.stringify(a) === JSON.stringify(b);
const __show = (v) => (typeof v === "string" ? JSON.stringify(v) : String(JSON.stringify(v)));
// Chai-style subset: expect(x).to.equal / eql / include / have.property / have.length / be.above ... with .not
function __expect(actual, neg = false) {
  const check = (ok, what) => { if (ok === neg) throw new Error(`expected ${__show(actual)} ${neg ? "not " : ""}${what}`); };
  const a = {
    equal: (v) => check(actual === v, `to equal ${__show(v)}`),
    eql: (v) => check(__eq(actual, v), `to deeply equal ${__show(v)}`),
    include: (v) => check(typeof actual === "string" || Array.isArray(actual) ? actual.includes(v) : Object.entries(v).every(([k, x]) => __eq(actual?.[k], x)), `to include ${__show(v)}`),
    property: (k, v) => check(actual != null && k in Object(actual) && (v === undefined || __eq(actual[k], v)), `to have property ${k}`),
    length: (n) => check(actual?.length === n, `to have length ${n}`),
    above: (n) => check(actual > n, `to be above ${n}`),
    below: (n) => check(actual < n, `to be below ${n}`),
    least: (n) => check(actual >= n, `to be at least ${n}`),
    most: (n) => check(actual <= n, `to be at most ${n}`),
    match: (re) => check(re.test(actual), `to match ${re}`),
    a: (t) => check((Array.isArray(actual) ? "array" : actual === null ? "null" : typeof actual) === t, `to be a ${t}`),
    oneOf: (l) => check(l.some((x) => __eq(x, actual)), `to be one of ${__show(l)}`),
  };
  for (const k of Object.keys(a)) { const f = a[k]; a[k] = (...x) => { f(...x); return a; }; } // chainable
  a.an = a.a; a.equals = a.equal; a.eq = a.equal; a.deep = { equal: a.eql }; a.contain = a.include; a.lengthOf = a.length;
  a.greaterThan = a.above; a.lessThan = a.below; a.includes = a.include;
  for (const [n, f] of Object.entries({
    ok: () => !!actual, true: () => actual === true, false: () => actual === false,
    null: () => actual === null, undefined: () => actual === undefined, empty: () => !actual || !Object.keys(actual).length || actual.length === 0,
  })) Object.defineProperty(a, n, { get: () => check(f(), `to be ${n}`) });
  for (const w of ["to", "be", "been", "is", "that", "which", "and", "has", "have", "with", "at", "of", "same"])
    Object.defineProperty(a, w, { get: () => a });
  Object.defineProperty(a, "not", { get: () => __expect(actual, !neg) });
  return a;
}

const pm = {
  test: (name, fn) => {
    try { fn(); __tests.push({ name: String(name), passed: true, error: "" }); }
    catch (e) { __tests.push({ name: String(name), passed: false, error: String((e && e.message) || e) }); }
  },
  expect: (v) => __expect(v),
  environment: __vars(__s.environment),
  globals: __vars(__s.globals),
  collectionVariables: __vars(__s.collection),
  // set() writes to the local layer; get() resolves local > environment > collection > folders > globals
  variables: ((l) => {
    const chain = () => [__s.variables, __s.environment, __s.collection, __s.scope, __s.globals];
    return {
      ...l,
      get: (k) => (chain().find((m) => k in m) || {})[k],
      has: (k) => chain().some((m) => k in m),
      toObject: () => Object.assign({}, ...chain().reverse()),
    };
  })(__vars(__s.variables)),
  request: {
    // A String object, so it works as text (match, startsWith, +) and also has Postman's url helpers.
    get url() {
      const u = new String(__s.url);
      const fromUrl = (__s.url.split("?")[1] || "").split("#")[0].split("&").filter(Boolean).map((kv) => {
        const [k, ...v] = kv.split("=");
        return { key: decodeURIComponent(k), value: decodeURIComponent(v.join("=").replace(/\+/g, " ")) };
      });
      const all = () => [...fromUrl, ...__s.params].map((q) => ({ ...q }));
      const find = (k) => __s.params.find((q) => q.key === k);
      u.query = {
        all, toObject: () => Object.fromEntries(all().filter((q) => !q.disabled).map((q) => [q.key, q.value])),
        get: (k) => (all().find((q) => q.key === k) || {}).value,
        has: (k) => all().some((q) => q.key === k),
        count: () => all().length,
        add: (q) => { __s.params.push(typeof q === "string" ? { key: q, value: "" } : { key: String(q.key), value: String(q.value ?? ""), ...(q.disabled ? { disabled: true } : {}) }); },
        upsert: (q) => { const f = find(q.key); if (f) { f.value = String(q.value ?? ""); if ("disabled" in q) f.disabled = !!q.disabled; } else u.query.add(q); },
        remove: (k) => { __s.params = __s.params.filter((q) => q.key !== k); },
        clear: () => { __s.params = []; },
      };
      u.getQueryString = () => all().map((q) => encodeURIComponent(q.key) + "=" + encodeURIComponent(q.value)).join("&");
      return u;
    },
    set url(v) { __s.url = String(v); },
    get method() { return __s.method; },
    headers: __headers,
  },
  crypto: {
    randomHex: (n) => __native.randomHex(n),
    randomBytes: (n) => __native.randomBytes(n),
    sha256: (s) => __native.sha256(String(s)),
    sha256Base64: (s) => __native.sha256Base64(String(s)),
    base64: (s) => __native.base64(String(s)),
    rsaSignSha256: (pem, data) => __native.rsaSignSha256(String(pem), String(data)),
  },
};
if (__s.response) {
  const r = __s.response;
  pm.response = {
    code: r.status,
    status: r.status_text,
    responseTime: r.time_ms,
    headers: { get: (k) => (r.headers.find((h) => __lc(h[0]) === __lc(k)) || [])[1] },
    text: () => r.body,
    json: () => JSON.parse(r.body),
    to: { have: {
      status: (c) => __expect(typeof c === "number" ? r.status : r.status_text).to.equal(c),
      header: (k) => __expect((r.headers.find((h) => __lc(h[0]) === __lc(k)) || [])[1]).to.not.be.undefined,
    }, be: { get ok() { __expect(r.status).to.be.at.least(200); __expect(r.status).to.be.below(300); } } },
  };
}

// ---- legacy Postman sandbox API (pre-`pm`), so old scripts keep working ----
const postman = {
  setEnvironmentVariable: (k, v) => { __s.environment[k] = String(v); },
  getEnvironmentVariable: (k) => __s.environment[k],
  clearEnvironmentVariable: (k) => { delete __s.environment[k]; },
  setGlobalVariable: (k, v) => { __s.globals[k] = String(v); },
  getGlobalVariable: (k) => __s.globals[k],
  clearGlobalVariable: (k) => { delete __s.globals[k]; },
};
// pm.setEnvironmentVariable(...) etc. also exist in old scripts
for (const k of Object.keys(postman)) pm[k] = postman[k];
const environment = __s.environment;
const globals = __s.globals;
const request = { url: __s.url, method: __s.method, headers: __headers.toObject() };
const tests = new Proxy({}, { set: (o, name, ok) => { o[name] = ok; __tests.push({ name: String(name), passed: !!ok, error: ok ? "" : "false" }); return true; } });
var responseBody, responseCode, responseHeaders, responseTime;
if (__s.response) {
  responseBody = __s.response.body;
  responseCode = { code: __s.response.status, name: __s.response.status_text, detail: "" };
  responseHeaders = Object.fromEntries(__s.response.headers.map((h) => [h[0], h[1]]));
  responseTime = __s.response.time_ms;
}
// `pr` = short alias for `pm`
const pr = pm;
const __state = () => JSON.stringify({ globals: __s.globals, collection: __s.collection, environment: __s.environment, variables: __s.variables, headers: __s.headers, params: __s.params, url: __s.url, logs: __logs, tests: __tests });
