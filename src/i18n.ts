import { persisted } from "./Resize";

export type Lang = "de" | "en";
export const [lang, setLangRaw] = persisted<Lang>("pulse.lang", "de");
export const setLang = (l: Lang) => { setLangRaw(l); document.documentElement.lang = l; };
document.documentElement.lang = lang();

/** Inline translation: `t("Deutsch", "English")`; reactive because it reads `lang()`. */
export const t = (de: string, en: string) => (lang() === "en" ? en : de);
