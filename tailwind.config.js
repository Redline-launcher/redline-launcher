/** @type {import('tailwindcss').Config} */
export default {
  darkMode: "class",
  content: ["./index.html", "./src/**/*.{ts,tsx}"],
  theme: {
    extend: {
      colors: {
        canvas: "#08090c",
        accent: {
          violet: "#7c5cff",
          cyan: "#22d3ee",
        },
      },
      fontFamily: {
        sans: ['"Segoe UI Variable Text"', "Inter", "system-ui", "sans-serif"],
        mono: ['"JetBrains Mono"', '"Cascadia Mono"', "ui-monospace", "monospace"],
      },
    },
  },
  plugins: [],
};
