import { t } from "./i18n";
// Mirrors crates/pulse-core/src/model.rs (serde JSON shape).
export type Method = "GET" | "POST" | "PUT" | "PATCH" | "DELETE" | "HEAD" | "OPTIONS";
export const METHODS: Method[] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

export interface KeyValue { key: string; value: string; enabled: boolean; description?: string; kind?: "text" | "file" | "secret" }
export interface FormField { key: string; value: { type: "text"; value: string } | { type: "file"; value: string }; enabled: boolean }
export type RawKind = "text" | "json" | "xml";

export type Body =
  | { type: "none" }
  | { type: "form_data"; fields: FormField[] }
  | { type: "url_encoded"; fields: KeyValue[] }
  | { type: "raw"; kind: RawKind; content: string }
  | { type: "binary"; path: string }
  | { type: "graphql"; query: string; variables: string };

export type Auth =
  | { type: "none" }
  | { type: "inherit" }
  | { type: "bearer"; token: string }
  | { type: "basic"; username: string; password: string }
  | { type: "api_key"; key: string; value: string; in_header: boolean }
  | { type: "oauth2"; grant: "client_credentials" | "password" | "authorization_code"; token_url: string; client_id: string; client_secret: string; scope: string; username: string; password: string; auth_url?: string; redirect_uri?: string };

export interface Request {
  name: string; method: Method; url: string;
  params: KeyValue[]; headers: KeyValue[]; body: Body; auth: Auth;
  pre_script: string; post_script: string; description?: string;
  timeout_secs?: number;
  /** Lowercase names of auto-generated headers the user switched off. */
  disabled_defaults?: string[];
}
/** What a collection or folder passes down to everything below it. */
export interface Scope { description: string; auth: Auth; pre_script: string; post_script: string; variables: KeyValue[]; environment?: string }
export const emptyScope = (): Scope => ({ description: "", auth: { type: "inherit" }, pre_script: "", post_script: "", variables: [] });
export type Item =
  | { kind: "folder"; name: string; items: Item[]; scope: Scope }
  | ({ kind: "request" } & Request);
export interface Collection { name: string; items: Item[]; scope: Scope }
export interface Environment { name: string; variables: KeyValue[] }
export interface Workspace { path: string; collection: Collection; environments: Environment[] }

export interface SendResult {
  status: number; status_text: string; headers: [string, string][]; body: string;
  size: number; truncated: boolean; time_ms: number; logs: { level: string; message: string }[];
  tests: { name: string; passed: boolean; error: string }[];
  sent: { method: string; url: string; headers: [string, string][]; body: string };
  environment: Record<string, string>;
  globals: Record<string, string>;
  collection_variables: Record<string, string>;
}

export const METHOD_COLOR: Record<Method, string> = {
  GET: "text-[#4fd1c5]", POST: "text-[#f5a524]", PUT: "text-[#5aa9ff]", PATCH: "text-[#b794ff]",
  DELETE: "text-[#ff7a7a]", HEAD: "text-[#b4abc0]", OPTIONS: "text-[#b4abc0]",
};

export const newRequest = (name = t("Neuer Request", "New request")): Item => ({
  kind: "request", name, method: "GET", url: "", params: [], headers: [],
  body: { type: "none" }, auth: { type: "inherit" }, pre_script: "", post_script: "",
});
