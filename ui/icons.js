// Inline SVG icons (stroke = currentColor), 14px grid.
const wrap = (body, s = 14) =>
  `<svg width="${s}" height="${s}" viewBox="0 0 14 14" fill="none" stroke="currentColor" stroke-width="1.3" stroke-linecap="square">${body}</svg>`;

export const icons = {
  emblem: (s = 13) => `<svg width="${s}" height="${s}" viewBox="0 0 13 13"><path d="M6.5 .5 12.5 6.5 6.5 12.5 .5 6.5Z" fill="none" stroke="#454138" stroke-width="1.2"/><path d="M6.5 3.6 9.4 6.5 6.5 9.4 3.6 6.5Z" fill="#454138"/></svg>`,
  search: () => wrap('<circle cx="6" cy="6" r="4" /><path d="M9 9l3.5 3.5"/>', 12),
  min: () => wrap('<path d="M3 10.5h8"/>', 12),
  max: () => wrap('<rect x="3" y="3" width="8" height="8"/>', 12),
  restore: () => wrap('<rect x="3" y="5" width="6" height="6"/><path d="M5 5V3h6v6H9"/>', 12),
  close: () => wrap('<path d="M3 3l8 8M11 3l-8 8"/>', 12),
  warn: () => wrap('<path d="M7 1.5 13 12H1Z"/><path d="M7 5.5v3M7 10v.5"/>', 14),
  copy: () => wrap('<rect x="4.5" y="4.5" width="7" height="7"/><path d="M2.5 9V2.5H9"/>', 12),
};
