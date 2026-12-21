/** @type {import('tailwindcss').Config} */
export default {
  darkMode: "class",
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        canvas: "#06070a",
        panel: {
          DEFAULT: "#0b0d12",
          2: "#10131a",
        },
        line: {
          DEFAULT: "rgba(255,255,255,0.08)",
          2: "rgba(255,255,255,0.16)",
        },
        ink: "#f4f6f9",
        muted: "rgba(244,246,249,0.5)",
        dim: "rgba(244,246,249,0.28)",
        amber: "#f2b544",
        signal: "#7cf2a8",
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
