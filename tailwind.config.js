/** @type {import('tailwindcss').Config} */
export default {
  darkMode: "class",
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        canvas: "#0a0b0d",
        panel: {
          DEFAULT: "#0f1013",
          2: "#131418",
        },
        line: {
          DEFAULT: "#24262c",
          2: "#31343c",
        },
        ink: "#e8e9ec",
        muted: "#8b8f99",
        dim: "#5c6069",
        amber: "#f2b544",
        signal: "#8ef0a6",
        danger: "#ff6b6b",
      },
      fontFamily: {
        sans: ['"Chakra Petch"', '"Segoe UI Variable Text"', "Segoe UI", "system-ui", "sans-serif"],
        mono: ['"JetBrains Mono"', '"Cascadia Mono"', "ui-monospace", "monospace"],
      },
    },
  },
  plugins: [],
};
