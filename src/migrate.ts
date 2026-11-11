/** Rewrites the legacy Postman sandbox API (postman.*, responseBody, tests[...]) to the pm API. */
const W = String.raw`(?<![\w.$])`; // not already part of a longer name or a property access
const rules: [RegExp, string][] = [
  [new RegExp(String.raw`(?:${W}postman|${W}pm)\.setEnvironmentVariable\(`, "g"), "pm.environment.set("],
  [new RegExp(String.raw`(?:${W}postman|${W}pm)\.getEnvironmentVariable\(`, "g"), "pm.environment.get("],
  [new RegExp(String.raw`(?:${W}postman|${W}pm)\.clearEnvironmentVariable\(`, "g"), "pm.environment.unset("],
  [new RegExp(String.raw`(?:${W}postman|${W}pm)\.setGlobalVariable\(`, "g"), "pm.globals.set("],
  [new RegExp(String.raw`(?:${W}postman|${W}pm)\.getGlobalVariable\(`, "g"), "pm.globals.get("],
  [new RegExp(String.raw`(?:${W}postman|${W}pm)\.clearGlobalVariable\(`, "g"), "pm.globals.unset("],
  [new RegExp(String.raw`JSON\.parse\(\s*${W}responseBody\s*\)`, "g"), "pm.response.json()"],
  [new RegExp(`${W}responseBody\\b`, "g"), "pm.response.text()"],
  [new RegExp(`${W}responseCode\\.code\\b`, "g"), "pm.response.code"],
  [new RegExp(`${W}responseCode\\.name\\b`, "g"), "pm.response.status"],
  [new RegExp(`${W}responseTime\\b`, "g"), "pm.response.responseTime"],
  [new RegExp(String.raw`${W}responseHeaders\[([^\]]+)\]`, "g"), "pm.response.headers.get($1)"],
  [new RegExp(String.raw`^([ \t]*)tests\[("[^"\n]*"|'[^'\n]*')\]\s*=\s*([^;\n]+?);?[ \t]*$`, "gm"), "$1pm.test($2, function () { pm.expect($3).to.be.true; });"],
];

export const migrate = (code: string) => rules.reduce((c, [re, to]) => c.replace(re, to), code);
