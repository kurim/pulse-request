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
  remove: (k) => { __s.headers = __s.headers.filter((h) => __lc(h.key) !== __lc(k)); },
  toObject: () => Object.fromEntries(__s.headers.map((h) => [h.key, h.value])),
};

const pm = {
  environment: __vars(__s.environment),
  variables: __vars(__s.variables),
  request: {
    get url() { return __s.url; },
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
  };
}
const __state = () => JSON.stringify({ environment: __s.environment, variables: __s.variables, headers: __s.headers, url: __s.url, logs: __logs });
