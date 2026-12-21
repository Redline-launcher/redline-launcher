/** @type {import('tailwindcss').Config} */
export default {
  darkMode: "class",
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        canvas: "#0a0c11",
        panel: {
          DEFAULT: "#10131a",
          2: "#151923",
        },
        line: {
          DEFAULT: "rgba(255,255,255,0.08)",
          2: "rgba(255,255,255,0.16)",
        },
        ink: "#f2f4f8",
        muted: "rgba(244,246,249,0.5)",
        dim: "rgba(244,246,249,0.28)",
        amber: "#f2b544",
        signal: "#5cf2a1",
        danger: "#ff6b6b",
      },
      fontFamily: {
        sans: ['"Manrope"', '"Segoe UI Variable Display"', "Segoe UI", "system-ui", "sans-serif"],
        mono: ['"JetBrains Mono"', '"Cascadia Mono"', "ui-monospace", "monospace"],
      },
    },
  },
  plugins: [],
};
