// Lucide-style 24px stroke icons (paths from the design mockup).
export const P = {
  right: "m9 18 6-6-6-6", down: "m6 9 6 6 6-6", plus: "M12 5v14M5 12h14", x: "M18 6 6 18M6 6l12 12", check: "M20 6 9 17l-5-5",
  swap: "m21 16-4 4-4-4M17 20V4M3 8l4-4 4 4M7 4v16", send: "m22 2-7 20-4-9-9-4Zm0 0L11 13", pulse: "M22 12h-4l-3 9L9 3l-3 9H2",
  folderPlus: "M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2ZM12 10v6M9 13h6",
  folder: "M4 20h16a2 2 0 0 0 2-2V8a2 2 0 0 0-2-2h-7.9a2 2 0 0 1-1.69-.9L9.6 3.9A2 2 0 0 0 7.93 3H4a2 2 0 0 0-2 2v13a2 2 0 0 0 2 2Z",
  info: "M12 22a10 10 0 1 0 0-20 10 10 0 0 0 0 20zM12 16v-4M12 8h.01",
  gear: "M12.22 2h-.44a2 2 0 0 0-2 2v.18a2 2 0 0 1-1 1.73l-.43.25a2 2 0 0 1-2 0l-.15-.08a2 2 0 0 0-2.73.73l-.22.38a2 2 0 0 0 .73 2.73l.15.1a2 2 0 0 1 1 1.72v.51a2 2 0 0 1-1 1.74l-.15.09a2 2 0 0 0-.73 2.73l.22.38a2 2 0 0 0 2.73.73l.15-.08a2 2 0 0 1 2 0l.43.25a2 2 0 0 1 1 1.73V20a2 2 0 0 0 2 2h.44a2 2 0 0 0 2-2v-.18a2 2 0 0 1 1-1.73l.43-.25a2 2 0 0 1 2 0l.15.08a2 2 0 0 0 2.73-.73l.22-.39a2 2 0 0 0-.73-2.73l-.15-.08a2 2 0 0 1-1-1.74v-.5a2 2 0 0 1 1-1.74l.15-.09a2 2 0 0 0 .73-2.73l-.22-.38a2 2 0 0 0-2.73-.73l-.15.08a2 2 0 0 1-2 0l-.43-.25a2 2 0 0 1-1-1.73V4a2 2 0 0 0-2-2zM12 15a3 3 0 1 0 0-6 3 3 0 0 0 0 6z",
};
export const Ico = (p: { d: string; size?: number; sw?: number; class?: string }) => (
  <svg aria-hidden="true" width={p.size ?? 15} height={p.size ?? 15} viewBox="0 0 24 24" fill="none" stroke="currentColor"
    stroke-width={p.sw ?? 1.8} stroke-linecap="round" stroke-linejoin="round" class={p.class}><path d={p.d} /></svg>
);
/** 28px square ghost icon button used for toolbars. */
export const IconBtn = (p: { d: string; title: string; onClick: (e: MouseEvent) => void; size?: number; class?: string }) => (
  <button class={`w-7 h-7 grid place-items-center rounded-[7px] text-mute hover:bg-[#2f2640] hover:text-[#e8e5eb] ${p.class ?? ""}`} title={p.title} aria-label={p.title} onClick={p.onClick}>
    <Ico d={p.d} size={p.size} />
  </button>
);
