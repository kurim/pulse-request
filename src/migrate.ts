/** Rewrites the legacy Postman sandbox API (postman.*, responseBody, tests[...]) to the pr API (alias of pm). */
const W = String.raw`(?<![\w.$])`; // not already part of a longer name or a property access
const rules: [RegExp, string][] = [
  [new RegExp(String.raw`(?:${W}postman|${W}pm)\.setEnvironmentVariable\(`, "g"), "pr.environment.set("],
  [new RegExp(String.raw`(?:${W}postman|${W}pm)\.getEnvironmentVariable\(`, "g"), "pr.environment.get("],
  [new RegExp(String.raw`(?:${W}postman|${W}pm)\.clearEnvironmentVariable\(`, "g"), "pr.environment.unset("],
  [new RegExp(String.raw`(?:${W}postman|${W}pm)\.setGlobalVariable\(`, "g"), "pr.globals.set("],
  [new RegExp(String.raw`(?:${W}postman|${W}pm)\.getGlobalVariable\(`, "g"), "pr.globals.get("],
  [new RegExp(String.raw`(?:${W}postman|${W}pm)\.clearGlobalVariable\(`, "g"), "pr.globals.unset("],
  [new RegExp(String.raw`JSON\.parse\(\s*${W}responseBody\s*\)`, "g"), "pr.response.json()"],
  [new RegExp(`${W}responseBody\\b`, "g"), "pr.response.text()"],
  [new RegExp(`${W}responseCode\\.code\\b`, "g"), "pr.response.code"],
  [new RegExp(`${W}responseCode\\.name\\b`, "g"), "pr.response.status"],
  [new RegExp(`${W}responseTime\\b`, "g"), "pr.response.responseTime"],
  [new RegExp(String.raw`${W}responseHeaders\[([^\]]+)\]`, "g"), "pr.response.headers.get($1)"],
  [new RegExp(String.raw`^([ \t]*)tests\[("[^"\n]*"|'[^'\n]*')\]\s*=\s*([^;\n]+?);?[ \t]*$`, "gm"), "$1pr.test($2, function () { pr.expect($3).to.be.true; });"],
];

export const migrate = (code: string) => rules.reduce((c, [re, to]) => c.replace(re, to), code);
